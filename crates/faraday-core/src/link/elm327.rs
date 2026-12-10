/*!
Generic ELM327 adapter implementation.

Uses only the original ELM327 command set (`ATZ`, `ATE0`, `ATSH`, ...) so any
ELM327-compatible adapter works without STN extensions. Frames are transmitted
by setting the transmit header with `ATSH` and writing the payload hex;
responses are captured from the command reply with headers on (`ATH1`) and
spaces off (`ATS0`), where each line is `ID` + `length` + `data`.

Limitations versus the STN path: no MS-CAN switching (`set_can_bus(MsCan)`
fails with an actionable error) and responses are only delivered as the
reply to a transmitted frame, which matches how ISO-TP request/response
cycles use the link.
*/

use super::CommandInterface;
use crate::{CanBus, CanFrame, CanId, Error, Result};
use async_trait::async_trait;
use std::collections::VecDeque;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_serial::SerialStream;
use tracing::{debug, trace, warn};

const MAX_RECEIVE_RETRIES: u32 = 100;

/// Generic ELM327-compatible OBD-II adapter.
pub struct Elm327 {
    port: Option<SerialStream>,
    current_bus: Option<CanBus>,
    connected: bool,
    tx_header: Option<u32>,
    pending_frames: VecDeque<CanFrame>,
}

impl Elm327 {
    /// Creates an uninitialised `Elm327`; call [`Elm327::with_port_name`] to open a port.
    pub fn new() -> Self {
        Self {
            port: None,
            current_bus: None,
            connected: false,
            tx_header: None,
            pending_frames: VecDeque::new(),
        }
    }

    /// Opens the serial port at `port_name` with the standard 38 400 baud configuration.
    pub fn with_port_name(port_name: &str) -> Result<Self> {
        let builder = tokio_serial::new(port_name, 38400)
            .timeout(Duration::from_millis(1000))
            .data_bits(tokio_serial::DataBits::Eight)
            .stop_bits(tokio_serial::StopBits::One)
            .parity(tokio_serial::Parity::None)
            .flow_control(tokio_serial::FlowControl::None);

        let port = SerialStream::open(&builder)?;

        Ok(Self {
            port: Some(port),
            current_bus: None,
            connected: false,
            tx_header: None,
            pending_frames: VecDeque::new(),
        })
    }

    async fn send_command_text(&mut self, command: &str) -> Result<String> {
        let port = self
            .port
            .as_mut()
            .ok_or_else(|| Error::link("Port not initialized"))?;

        trace!("Sending command: {}", command);

        port.write_all(format!("{}\r", command).as_bytes()).await?;

        let mut raw: Vec<u8> = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            match tokio::time::timeout(Duration::from_millis(2000), port.read(&mut byte)).await {
                Ok(Ok(0)) => break,
                Ok(Ok(_)) => {
                    if byte[0] == b'>' {
                        break;
                    }
                    raw.push(byte[0]);
                }
                Ok(Err(e)) => return Err(Error::link(format!("Serial read error: {}", e))),
                Err(_) => return Err(Error::Timeout),
            }
        }

        let text = String::from_utf8_lossy(&raw).to_string();
        trace!("Received response: {:?}", text);
        Ok(text)
    }

    /// Sends one command and fails with an actionable message when the adapter
    /// answers `?` (unsupported command).
    async fn expect_ok(&mut self, command: &str) -> Result<String> {
        let response = self.send_command_text(command).await?;
        let flattened = response.to_uppercase();
        if flattened.contains('?') && !command.starts_with("ATZ") {
            return Err(Error::unsupported(format!(
                "adapter rejected the '{}' command; the ELM327 build may be too old or non-compliant",
                command
            )));
        }
        if flattened.contains("ERROR") {
            return Err(Error::link(format!(
                "adapter rejected '{}': {}",
                command,
                response.trim()
            )));
        }
        Ok(response)
    }

    /// Parses `ID` + `length` + `data` frame lines out of a command response.
    fn capture_frames(&mut self, text: &str) {
        for line in text.split(['\r', '\n']) {
            let line = line.trim().replace(' ', "");
            if line.len() < 5 || !line.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            let Ok(id) = u32::from_str_radix(&line[..3], 16) else {
                continue;
            };
            let Ok(len) = usize::from_str_radix(&line[3..5], 16) else {
                continue;
            };
            if len == 0 || len > 8 || line.len() < 5 + 2 * len {
                continue;
            }
            let Ok(data) = hex::decode(&line[5..5 + 2 * len]) else {
                continue;
            };
            trace!(
                "Captured ELM frame: {:03X} {}",
                id,
                hex::encode_upper(&data)
            );
            self.pending_frames
                .push_back(CanFrame::new(CanId::new(id), data));
        }
    }

    async fn set_header(&mut self, id: u32) -> Result<()> {
        if self.tx_header == Some(id) {
            return Ok(());
        }
        self.expect_ok(&format!("ATSH {:03X}", id)).await?;
        self.tx_header = Some(id);
        debug!("ELM transmit header set to {:03X}", id);
        Ok(())
    }
}

impl Default for Elm327 {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl CommandInterface for Elm327 {
    async fn send_command(&mut self, command: &str) -> Result<String> {
        self.send_command_text(command).await
    }
}

#[async_trait]
impl super::LinkLayer for Elm327 {
    async fn connect(&mut self) -> Result<()> {
        if self.port.is_none() {
            return Err(Error::link("Port not configured"));
        }

        self.expect_ok("ATZ").await?;
        self.expect_ok("ATE0").await?;
        self.expect_ok("ATL0").await?;
        self.expect_ok("ATS0").await?;
        self.expect_ok("ATH1").await?;
        self.expect_ok("ATSP6").await?;

        self.connected = true;
        debug!("ELM327 connected (HS-CAN, headers on, spaces off)");
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<()> {
        self.connected = false;
        self.port = None;
        debug!("ELM327 disconnected");
        Ok(())
    }

    async fn send_frame(&mut self, frame: &CanFrame) -> Result<()> {
        self.set_header(frame.id.id()).await?;
        let payload = hex::encode_upper(&frame.data);
        let response = self.send_command_text(&payload).await?;
        self.capture_frames(&response);
        Ok(())
    }

    async fn receive_frame(&mut self) -> Result<CanFrame> {
        for _ in 0..MAX_RECEIVE_RETRIES {
            if let Some(frame) = self.pending_frames.pop_front() {
                trace!(
                    "Received CAN frame: ID={:03X}, Data={}",
                    frame.id.id(),
                    hex::encode_upper(&frame.data)
                );
                return Ok(frame);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Err(Error::Timeout)
    }

    async fn set_can_bus(&mut self, bus: CanBus) -> Result<()> {
        if self.current_bus == Some(bus) {
            return Ok(());
        }

        match bus {
            CanBus::HsCan => {
                self.expect_ok("ATSP6").await?;
            }
            CanBus::MsCan => {
                warn!("MS-CAN requested on an ELM327 adapter");
                return Err(Error::unsupported(
                    "MS-CAN switching requires an STN-based adapter (vLinker FS, OBDLink); \
                     ELM327 adapters are limited to HS-CAN",
                ));
            }
        }

        self.current_bus = Some(bus);
        debug!("Switched to {:?}", bus);
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_frames_from_response_lines() {
        let mut elm = Elm327::new();
        let line1 = format!(
            "7E8{:02X}{}",
            8,
            hex::encode_upper([0x41, 0x0C, 0x1E, 0x84, 0x00, 0x55, 0x55, 0x55])
        );
        let line2 = format!(
            "7E8{:02X}{}",
            8,
            hex::encode_upper([0x21, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77])
        );
        elm.capture_frames(&format!("{line1}\r\n{line2}\r\nSEARCHING...\r\n"));

        assert_eq!(elm.pending_frames.len(), 2);
        let first = elm.pending_frames.pop_front().unwrap();
        assert_eq!(first.id.id(), 0x7E8);
        assert_eq!(
            first.data,
            vec![0x41, 0x0C, 0x1E, 0x84, 0x00, 0x55, 0x55, 0x55]
        );
        let second = elm.pending_frames.pop_front().unwrap();
        assert_eq!(second.id.id(), 0x7E8);
        assert_eq!(
            second.data,
            vec![0x21, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77]
        );
    }

    #[test]
    fn ignores_garbage_and_short_lines() {
        let mut elm = Elm327::new();
        elm.capture_frames("?\r\nSEARCHING\r\nSTOPPED\r\n7E8\r\n7E806\r\n");
        assert!(elm.pending_frames.is_empty());
    }

    #[test]
    fn captures_spaces_separated_lines() {
        let mut elm = Elm327::new();
        elm.capture_frames("7E8 06 41 0C 1E 84 00 55 55\r\n");
        assert_eq!(elm.pending_frames.len(), 1);
        let frame = elm.pending_frames.pop_front().unwrap();
        assert_eq!(frame.id.id(), 0x7E8);
        assert_eq!(frame.data[0], 0x41);
    }
}
