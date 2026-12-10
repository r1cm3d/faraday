/*!
ISO-TP (ISO 15765-2) implementation over CAN frames.

Supports single frame and multi-frame message transport with proper
flow control and error handling.
*/

use crate::{link::LinkLayer, CanBus, CanFrame, CanId, Error, Result};
use async_trait::async_trait;
use std::time::Duration;
use tokio::time::timeout;
use tracing::{debug, trace, warn};

const DEFAULT_TIMEOUT: Duration = Duration::from_millis(1000);
const DEFAULT_PADDING: u8 = 0x55;
const MAX_PAYLOAD_LEN: usize = 4095;
const MAX_CAN_DATA_LEN: usize = 8;

const FLOW_STATUS_CONTINUE: u8 = 0;
const FLOW_STATUS_WAIT: u8 = 1;
const FLOW_STATUS_OVERFLOW: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
enum PciType {
    SingleFrame = 0,
    FirstFrame = 1,
    ConsecutiveFrame = 2,
    FlowControl = 3,
}

impl PciType {
    fn from_byte(byte: u8) -> Option<Self> {
        match (byte & 0xF0) >> 4 {
            0 => Some(PciType::SingleFrame),
            1 => Some(PciType::FirstFrame),
            2 => Some(PciType::ConsecutiveFrame),
            3 => Some(PciType::FlowControl),
            _ => None,
        }
    }
}

/// How ISO-TP frames carry their target address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addressing {
    /// Address information lives in the CAN identifier (ISO 15765-2 normal addressing).
    Normal,
    /// The first payload byte carries the target address (ISO 15765-2 extended addressing).
    Extended {
        /// Address byte used on frames sent by the tester.
        tx: u8,
        /// Address byte expected on frames sent by the ECU.
        rx: u8,
    },
}

impl Addressing {
    fn tx_address(self) -> Option<u8> {
        match self {
            Addressing::Normal => None,
            Addressing::Extended { tx, .. } => Some(tx),
        }
    }

    fn rx_address(self) -> Option<u8> {
        match self {
            Addressing::Normal => None,
            Addressing::Extended { rx, .. } => Some(rx),
        }
    }

    /// Number of payload bytes available in a single frame.
    fn single_frame_capacity(self) -> usize {
        if self.tx_address().is_some() {
            6
        } else {
            7
        }
    }

    /// Number of payload bytes available in the first frame.
    fn first_frame_capacity(self) -> usize {
        self.single_frame_capacity().saturating_sub(1)
    }

    /// Number of payload bytes available in a consecutive frame.
    fn consecutive_frame_capacity(self) -> usize {
        self.single_frame_capacity()
    }
}

/// ISO-TP (ISO 15765-2) transport implemented over a [`LinkLayer`].
pub struct IsoTp<L: LinkLayer> {
    link: L,
    timeout: Duration,
    padding: Option<u8>,
    addressing: Addressing,
    rx_block_size: u8,
    rx_st_min: Duration,
    max_flow_control_wait: usize,
}

impl<L: LinkLayer> IsoTp<L> {
    /// Wraps a link-layer adapter in a new `IsoTp` transport with the default 1-second timeout.
    pub fn new(link: L) -> Self {
        Self {
            link,
            timeout: DEFAULT_TIMEOUT,
            padding: Some(DEFAULT_PADDING),
            addressing: Addressing::Normal,
            rx_block_size: 0,
            rx_st_min: Duration::ZERO,
            max_flow_control_wait: 10,
        }
    }

    /// Replaces the padding byte written into the unused bytes of every frame.
    ///
    /// `None` sends frames at their natural length instead of padding to eight bytes.
    pub fn set_padding(&mut self, padding: Option<u8>) {
        self.padding = padding;
    }

    /// Selects normal or extended addressing.
    pub fn set_addressing(&mut self, addressing: Addressing) {
        self.addressing = addressing;
    }

    /// Configures the flow-control parameters advertised to a sender.
    pub fn set_receive_flow_control(&mut self, block_size: u8, st_min: Duration) {
        self.rx_block_size = block_size;
        self.rx_st_min = st_min;
    }

    fn build_frame(&self, id: CanId, mut data: Vec<u8>) -> Result<CanFrame> {
        if let Some(address) = self.addressing.tx_address() {
            data.insert(0, address);
        }

        if data.len() > MAX_CAN_DATA_LEN {
            return Err(Error::transport(format!(
                "CAN frame payload is {} bytes, maximum is {MAX_CAN_DATA_LEN}",
                data.len()
            )));
        }

        if let Some(padding) = self.padding {
            data.resize(MAX_CAN_DATA_LEN, padding);
        }

        Ok(CanFrame::new(id, data))
    }

    fn strip_address<'a>(&self, data: &'a [u8]) -> Result<&'a [u8]> {
        match self.addressing.rx_address() {
            None => Ok(data),
            Some(expected) => match data.split_first() {
                Some((address, rest)) if *address == expected => Ok(rest),
                Some((address, _)) => Err(Error::invalid_frame(format!(
                    "Extended address mismatch: expected {expected:#04X}, got {address:#04X}"
                ))),
                None => Err(Error::invalid_frame("Empty extended-addressing frame")),
            },
        }
    }

    fn create_single_frame(&self, request_id: CanId, data: &[u8]) -> Result<CanFrame> {
        if data.is_empty() {
            return Err(Error::transport("ISO-TP payload must not be empty"));
        }
        if data.len() > self.addressing.single_frame_capacity() {
            return Err(Error::transport("Data too long for single frame"));
        }

        let mut frame_data = vec![data.len() as u8];
        frame_data.extend_from_slice(data);
        self.build_frame(request_id, frame_data)
    }

    fn create_first_frame(&self, request_id: CanId, data: &[u8]) -> Result<CanFrame> {
        let capacity = self.addressing.first_frame_capacity();
        if data.len() <= capacity {
            return Err(Error::transport("Use single frame for short data"));
        }
        if data.len() > MAX_PAYLOAD_LEN {
            return Err(Error::transport(format!(
                "ISO-TP payload is {} bytes, maximum is {MAX_PAYLOAD_LEN}",
                data.len()
            )));
        }

        let length = data.len() as u16;
        let pci = 0x10 | ((length >> 8) & 0x0F) as u8;
        let length_low = (length & 0xFF) as u8;

        let mut frame_data = vec![pci, length_low];
        frame_data.extend_from_slice(&data[..capacity]);
        self.build_frame(request_id, frame_data)
    }

    fn create_consecutive_frame(
        &self,
        request_id: CanId,
        sequence: u8,
        data: &[u8],
    ) -> Result<CanFrame> {
        let pci = 0x20 | (sequence & 0x0F);
        let mut frame_data = vec![pci];
        frame_data.extend_from_slice(data);
        self.build_frame(request_id, frame_data)
    }

    fn create_flow_control_frame(&self, request_id: CanId) -> Result<CanFrame> {
        let st_min = st_min_to_byte(self.rx_st_min);
        self.build_frame(request_id, vec![0x30, self.rx_block_size, st_min])
    }

    async fn send_single_frame(&mut self, request_id: CanId, data: &[u8]) -> Result<()> {
        let frame = self.create_single_frame(request_id, data)?;
        trace!("Sending single frame: {:?}", frame);
        self.link.send_frame(&frame).await?;
        Ok(())
    }

    async fn send_multi_frame(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        data: &[u8],
    ) -> Result<()> {
        let first_frame = self.create_first_frame(request_id, data)?;
        trace!("Sending first frame: {:?}", first_frame);
        self.link.send_frame(&first_frame).await?;

        let capacity = self.addressing.consecutive_frame_capacity();
        let mut remaining_data = &data[self.addressing.first_frame_capacity()..];
        let mut sequence = 1u8;
        let (mut block_size, mut st_min) = self.wait_for_flow_control(response_id).await?;
        let mut frames_in_block = 0u8;

        while !remaining_data.is_empty() {
            if block_size != 0 && frames_in_block == block_size {
                (block_size, st_min) = self.wait_for_flow_control(response_id).await?;
                frames_in_block = 0;
            }

            if frames_in_block > 0 && !st_min.is_zero() {
                tokio::time::sleep(st_min).await;
            }

            let chunk_size = std::cmp::min(remaining_data.len(), capacity);
            let chunk = &remaining_data[..chunk_size];

            let consecutive_frame = self.create_consecutive_frame(request_id, sequence, chunk)?;
            trace!(
                "Sending consecutive frame {}: {:?}",
                sequence,
                consecutive_frame
            );
            self.link.send_frame(&consecutive_frame).await?;

            remaining_data = &remaining_data[chunk_size..];
            sequence = (sequence + 1) % 16;
            frames_in_block = frames_in_block.saturating_add(1);
        }

        Ok(())
    }

    async fn wait_for_flow_control(&mut self, response_id: CanId) -> Result<(u8, Duration)> {
        let mut waits = 0usize;

        loop {
            let timeout_duration = self.timeout;
            let frame = timeout(timeout_duration, self.receive_frame_with_id(response_id))
                .await
                .map_err(|_| Error::Timeout)??;
            let data = self.strip_address(&frame.data)?;

            if data.len() < 3 {
                debug!("Ignoring short frame while waiting for flow control");
                continue;
            }
            if PciType::from_byte(data[0]) != Some(PciType::FlowControl) {
                debug!("Ignoring non-flow-control frame while waiting for flow control");
                continue;
            }

            match data[0] & 0x0F {
                FLOW_STATUS_CONTINUE => {
                    let block_size = data[1];
                    let st_min = st_min_from_byte(data[2]);
                    trace!(
                        "Flow control CTS: block size {}, STmin {:?}",
                        block_size,
                        st_min
                    );
                    return Ok((block_size, st_min));
                }
                FLOW_STATUS_WAIT => {
                    waits += 1;
                    if waits > self.max_flow_control_wait {
                        return Err(Error::transport(
                            "Receiver sent too many flow-control WAIT frames",
                        ));
                    }
                    debug!(
                        "Flow control WAIT ({}/{})",
                        waits, self.max_flow_control_wait
                    );
                    continue;
                }
                FLOW_STATUS_OVERFLOW => {
                    return Err(Error::transport(
                        "Receiver reported a flow-control overflow",
                    ));
                }
                status => {
                    return Err(Error::invalid_frame(format!(
                        "Unknown flow-control status {status:#X}"
                    )));
                }
            }
        }
    }

    async fn receive_frame_with_id(&mut self, expected_id: CanId) -> Result<CanFrame> {
        loop {
            let frame = self.link.receive_frame().await?;
            if frame.id == expected_id {
                return Ok(frame);
            }
            trace!("Ignoring frame with unexpected ID: {:03X}", frame.id.id());
        }
    }
}

#[async_trait]
impl<L: LinkLayer> super::IsoTpTransport for IsoTp<L> {
    async fn send(&mut self, request_id: CanId, response_id: CanId, data: &[u8]) -> Result<()> {
        trace!("Sending ISO-TP message: {} bytes", data.len());

        if data.is_empty() {
            return Err(Error::transport("ISO-TP payload must not be empty"));
        }
        if data.len() > MAX_PAYLOAD_LEN {
            return Err(Error::transport(format!(
                "ISO-TP payload is {} bytes, maximum is {MAX_PAYLOAD_LEN}",
                data.len()
            )));
        }

        if data.len() <= self.addressing.single_frame_capacity() {
            self.send_single_frame(request_id, data).await
        } else {
            self.send_multi_frame(request_id, response_id, data).await
        }
    }

    async fn receive(&mut self, request_id: CanId, response_id: CanId) -> Result<Vec<u8>> {
        trace!("Receiving ISO-TP message from ID {:03X}", response_id.id());

        let timeout_duration = self.timeout;
        let first_frame = timeout(timeout_duration, self.receive_frame_with_id(response_id))
            .await
            .map_err(|_| Error::Timeout)??;

        if first_frame.data.len() > MAX_CAN_DATA_LEN {
            return Err(Error::invalid_frame(format!(
                "CAN frame payload is {} bytes, maximum is {MAX_CAN_DATA_LEN}",
                first_frame.data.len()
            )));
        }

        let data = self.strip_address(&first_frame.data)?;
        if data.is_empty() {
            return Err(Error::invalid_frame("Empty frame received"));
        }

        let pci_type =
            PciType::from_byte(data[0]).ok_or_else(|| Error::invalid_frame("Invalid PCI type"))?;

        match pci_type {
            PciType::SingleFrame => {
                let length = (data[0] & 0x0F) as usize;
                if length == 0 {
                    return Err(Error::invalid_frame("Single frame declares zero length"));
                }
                if length > self.addressing.single_frame_capacity() {
                    return Err(Error::invalid_frame(format!(
                        "Single frame length {length} exceeds capacity {}",
                        self.addressing.single_frame_capacity()
                    )));
                }
                if length > data.len() - 1 {
                    return Err(Error::invalid_frame("Invalid single frame length"));
                }
                Ok(data[1..=length].to_vec())
            }
            PciType::FirstFrame => {
                if data.len() < 2 {
                    return Err(Error::invalid_frame("First frame too short"));
                }
                let length = (((data[0] & 0x0F) as u16) << 8) | data[1] as u16;
                let length = length as usize;
                if !(self.addressing.first_frame_capacity() + 1..=MAX_PAYLOAD_LEN).contains(&length)
                {
                    return Err(Error::invalid_frame(format!(
                        "First frame length {length} is out of range"
                    )));
                }

                let capacity = self.addressing.first_frame_capacity();
                if data.len() < 2 + capacity {
                    return Err(Error::invalid_frame("First frame payload is truncated"));
                }

                let mut payload = data[2..2 + capacity].to_vec();

                let fc_frame = self.create_flow_control_frame(request_id)?;
                self.link.send_frame(&fc_frame).await?;
                trace!("Sent Flow Control frame to {:03X}", request_id.id());

                let cf_capacity = self.addressing.consecutive_frame_capacity();
                let mut expected_sequence = 1u8;
                let mut frames_in_block = 0u8;

                while payload.len() < length {
                    let timeout_duration = self.timeout;
                    let frame = timeout(timeout_duration, self.receive_frame_with_id(response_id))
                        .await
                        .map_err(|_| Error::Timeout)??;
                    if frame.data.len() > MAX_CAN_DATA_LEN {
                        return Err(Error::invalid_frame(format!(
                            "CAN frame payload is {} bytes, maximum is {MAX_CAN_DATA_LEN}",
                            frame.data.len()
                        )));
                    }
                    let data = self.strip_address(&frame.data)?;
                    if data.is_empty() {
                        return Err(Error::invalid_frame("Empty consecutive frame"));
                    }

                    let pci_type = PciType::from_byte(data[0])
                        .ok_or_else(|| Error::invalid_frame("Invalid PCI type"))?;

                    match pci_type {
                        PciType::ConsecutiveFrame => {
                            let sequence = data[0] & 0x0F;
                            if sequence != expected_sequence {
                                return Err(Error::transport(format!(
                                    "Sequence mismatch: expected {}, got {}",
                                    expected_sequence, sequence
                                )));
                            }

                            let remaining = length - payload.len();
                            let chunk_size = std::cmp::min(remaining, cf_capacity);
                            if data.len() < 1 + chunk_size {
                                return Err(Error::invalid_frame(
                                    "Consecutive frame payload is truncated",
                                ));
                            }
                            payload.extend_from_slice(&data[1..=chunk_size]);

                            expected_sequence = (expected_sequence + 1) % 16;
                            frames_in_block = frames_in_block.saturating_add(1);

                            if self.rx_block_size != 0
                                && frames_in_block == self.rx_block_size
                                && payload.len() < length
                            {
                                let fc_frame = self.create_flow_control_frame(request_id)?;
                                self.link.send_frame(&fc_frame).await?;
                                frames_in_block = 0;
                            }
                        }
                        _ => return Err(Error::invalid_frame("Expected consecutive frame")),
                    }
                }

                payload.truncate(length);
                Ok(payload)
            }
            PciType::FlowControl => Err(Error::invalid_frame(
                "Received a flow control frame while waiting for data",
            )),
            PciType::ConsecutiveFrame => Err(Error::invalid_frame(
                "Received a consecutive frame without a first frame",
            )),
        }
    }

    async fn request_response(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        data: &[u8],
    ) -> Result<Vec<u8>> {
        debug!(
            "ISO-TP request-response: REQ={:03X} RSP={:03X} {} bytes",
            request_id.id(),
            response_id.id(),
            data.len()
        );

        self.send(request_id, response_id, data).await?;
        self.receive(request_id, response_id).await
    }

    async fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    async fn get_timeout(&self) -> Duration {
        self.timeout
    }

    async fn set_can_bus(&mut self, bus: CanBus) -> Result<()> {
        self.link.set_can_bus(bus).await
    }
}

fn st_min_from_byte(value: u8) -> Duration {
    match value {
        0x00..=0x7F => Duration::from_millis(value as u64),
        0xF1..=0xF9 => Duration::from_micros((value as u64 - 0xF0) * 100),
        _ => {
            warn!("Reserved STmin value {value:#04X}; treating as zero");
            Duration::ZERO
        }
    }
}

fn st_min_to_byte(value: Duration) -> u8 {
    if value.is_zero() {
        return 0;
    }
    let micros = value.as_micros();
    if micros <= 900 && micros.is_multiple_of(100) && micros >= 100 {
        (0xF0 + (micros / 100) as u8).max(0xF1)
    } else {
        value.as_millis().min(0x7F) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::IsoTpTransport;
    use crate::{CanBus, CanFrame, CanId};
    use async_trait::async_trait;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    struct MockLinkLayer {
        sent_frames: Arc<Mutex<Vec<CanFrame>>>,
        recv_queue: Arc<Mutex<VecDeque<CanFrame>>>,
    }

    impl MockLinkLayer {
        fn new(recv_frames: Vec<CanFrame>) -> Self {
            Self {
                sent_frames: Arc::new(Mutex::new(Vec::new())),
                recv_queue: Arc::new(Mutex::new(VecDeque::from(recv_frames))),
            }
        }
    }

    #[async_trait]
    impl crate::link::LinkLayer for MockLinkLayer {
        async fn connect(&mut self) -> crate::Result<()> {
            Ok(())
        }
        async fn disconnect(&mut self) -> crate::Result<()> {
            Ok(())
        }

        async fn send_frame(&mut self, frame: &CanFrame) -> crate::Result<()> {
            self.sent_frames.lock().unwrap().push(frame.clone());
            Ok(())
        }

        async fn receive_frame(&mut self) -> crate::Result<CanFrame> {
            self.recv_queue
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| crate::Error::link("mock recv queue exhausted"))
        }

        async fn set_can_bus(&mut self, _bus: CanBus) -> crate::Result<()> {
            Ok(())
        }

        fn is_connected(&self) -> bool {
            true
        }
    }

    fn fc_frame(id: CanId, status: u8, block_size: u8, st_min: u8) -> CanFrame {
        CanFrame::new(
            id,
            vec![
                0x30 | status,
                block_size,
                st_min,
                0x55,
                0x55,
                0x55,
                0x55,
                0x55,
            ],
        )
    }

    #[tokio::test]
    async fn receive_multi_frame_sends_flow_control_and_reassembles() {
        let request_id = CanId::new(0x7E0);
        let response_id = CanId::new(0x7E8);

        let first_frame = CanFrame::new(
            response_id,
            vec![0x10, 0x0D, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06],
        );
        let consec_frame = CanFrame::new(
            response_id,
            vec![0x21, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D],
        );

        let mock = MockLinkLayer::new(vec![first_frame, consec_frame]);
        let sent_ref = mock.sent_frames.clone();

        let mut transport = IsoTp::new(mock);
        let result: Vec<u8> = transport.receive(request_id, response_id).await.unwrap();

        assert_eq!(result, (1u8..=13).collect::<Vec<u8>>());

        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent.len(), 1, "expected exactly one FC frame sent");
        assert_eq!(sent[0].id, request_id, "FC must be addressed to request_id");
        assert_eq!(
            sent[0].data,
            vec![0x30, 0x00, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
            "FC must be ContinueToSend with block_size=0 and STmin=0"
        );
    }

    #[tokio::test]
    async fn transmit_waits_for_flow_control_before_consecutive_frames() {
        let request_id = CanId::new(0x726);
        let response_id = CanId::new(0x72E);
        let payload = vec![0x2E, 0x07, 0x01, 0, 1, 2, 3, 4, 5, 6, 7, 8];

        let mock = MockLinkLayer::new(vec![fc_frame(response_id, FLOW_STATUS_CONTINUE, 0, 0)]);
        let sent_ref = mock.sent_frames.clone();

        let mut transport = IsoTp::new(mock);
        transport
            .send(request_id, response_id, &payload)
            .await
            .unwrap();

        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent[0].data[0] & 0xF0, 0x10, "first frame first");
        assert_eq!(sent[1].data[0] & 0xF0, 0x20, "consecutive frame second");
        assert_eq!(sent[1].data[0] & 0x0F, 1);
    }

    #[tokio::test]
    async fn transmit_waits_for_flow_control_wait_then_continue() {
        let request_id = CanId::new(0x726);
        let response_id = CanId::new(0x72E);
        let payload = vec![0x2E, 0x07, 0x01, 0, 1, 2, 3, 4, 5, 6, 7, 8];

        let mock = MockLinkLayer::new(vec![
            fc_frame(response_id, FLOW_STATUS_WAIT, 0, 0),
            fc_frame(response_id, FLOW_STATUS_CONTINUE, 0, 0),
        ]);
        let sent_ref = mock.sent_frames.clone();

        let mut transport = IsoTp::new(mock);
        transport
            .send(request_id, response_id, &payload)
            .await
            .unwrap();

        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent.len(), 2, "first frame plus one consecutive frame");
    }

    #[tokio::test]
    async fn transmit_rejects_flow_control_overflow() {
        let request_id = CanId::new(0x726);
        let response_id = CanId::new(0x72E);
        let payload = vec![0x2E, 0x07, 0x01, 0, 1, 2, 3, 4, 5, 6, 7, 8];

        let mock = MockLinkLayer::new(vec![fc_frame(response_id, FLOW_STATUS_OVERFLOW, 0, 0)]);
        let mut transport = IsoTp::new(mock);

        let err = transport
            .send(request_id, response_id, &payload)
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Transport { .. }));
    }

    #[tokio::test]
    async fn transmit_honors_block_size() {
        let request_id = CanId::new(0x726);
        let response_id = CanId::new(0x72E);
        let payload = vec![0u8; 27];

        let mock = MockLinkLayer::new(vec![
            fc_frame(response_id, FLOW_STATUS_CONTINUE, 2, 0),
            fc_frame(response_id, FLOW_STATUS_CONTINUE, 2, 0),
            fc_frame(response_id, FLOW_STATUS_CONTINUE, 2, 0),
        ]);
        let sent_ref = mock.sent_frames.clone();

        let mut transport = IsoTp::new(mock);
        transport
            .send(request_id, response_id, &payload)
            .await
            .unwrap();

        let sent = sent_ref.lock().unwrap();
        let cf_count = sent.iter().filter(|f| f.data[0] & 0xF0 == 0x20).count();
        assert_eq!(cf_count, 3);
    }

    #[tokio::test]
    async fn transmit_honors_st_min() {
        let request_id = CanId::new(0x726);
        let response_id = CanId::new(0x72E);
        let payload = vec![0u8; 20];

        let mock = MockLinkLayer::new(vec![fc_frame(response_id, FLOW_STATUS_CONTINUE, 0, 10)]);
        let mut transport = IsoTp::new(mock);

        let start = std::time::Instant::now();
        transport
            .send(request_id, response_id, &payload)
            .await
            .unwrap();
        assert!(
            start.elapsed() >= Duration::from_millis(10),
            "STmin was not honored"
        );
    }

    #[tokio::test]
    async fn extended_addressing_round_trips() {
        let request_id = CanId::new(0x726);
        let response_id = CanId::new(0x72E);

        let mock = MockLinkLayer::new(vec![CanFrame::new(
            response_id,
            vec![0xF1, 0x02, 0x62, 0xF1],
        )]);
        let sent_ref = mock.sent_frames.clone();

        let mut transport = IsoTp::new(mock);
        transport.set_addressing(Addressing::Extended { tx: 0xE0, rx: 0xF1 });
        let response = transport
            .request_response(request_id, response_id, &[0x22, 0xF1, 0x90])
            .await
            .unwrap();

        assert_eq!(response, vec![0x62, 0xF1]);
        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent[0].data[0], 0xE0);
    }

    #[tokio::test]
    async fn receive_ignores_frames_from_other_ecus() {
        let request_id = CanId::new(0x7E0);
        let response_id = CanId::new(0x7E8);

        let other_ecu = CanFrame::new(CanId::new(0x7EA), vec![0x04, 0x41, 0x0C, 0xFF, 0xFF]);
        let target_ecu = CanFrame::new(response_id, vec![0x04, 0x41, 0x0C, 0x12, 0x34]);

        let mock = MockLinkLayer::new(vec![other_ecu, target_ecu]);
        let mut transport = IsoTp::new(mock);
        let payload = transport.receive(request_id, response_id).await.unwrap();

        assert_eq!(payload, vec![0x41, 0x0C, 0x12, 0x34]);
    }

    #[tokio::test]
    async fn receive_rejects_truncated_single_frame() {
        let request_id = CanId::new(0x7E0);
        let response_id = CanId::new(0x7E8);
        let mock = MockLinkLayer::new(vec![CanFrame::new(response_id, vec![0x04, 0x41, 0x0C])]);
        let mut transport = IsoTp::new(mock);

        assert!(transport.receive(request_id, response_id).await.is_err());
    }

    #[tokio::test]
    async fn receive_rejects_oversized_can_frame() {
        let request_id = CanId::new(0x7E0);
        let response_id = CanId::new(0x7E8);
        let mock = MockLinkLayer::new(vec![CanFrame::new(response_id, vec![0x00; 9])]);
        let mut transport = IsoTp::new(mock);

        assert!(transport.receive(request_id, response_id).await.is_err());
    }

    #[tokio::test]
    async fn padding_is_configurable() {
        let request_id = CanId::new(0x7E0);
        let mock = MockLinkLayer::new(Vec::new());
        let sent_ref = mock.sent_frames.clone();
        let mut transport = IsoTp::new(mock);
        transport.set_padding(Some(0xAA));

        transport
            .send(request_id, CanId::new(0x7E8), &[0x01])
            .await
            .unwrap();

        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent[0].data.len(), 8);
        assert!(sent[0].data[2..].iter().all(|b| *b == 0xAA));
    }

    #[tokio::test]
    async fn sends_unpadded_frames_when_padding_disabled() {
        let request_id = CanId::new(0x7E0);
        let mock = MockLinkLayer::new(Vec::new());
        let sent_ref = mock.sent_frames.clone();
        let mut transport = IsoTp::new(mock);
        transport.set_padding(None);

        transport
            .send(request_id, CanId::new(0x7E8), &[0x01])
            .await
            .unwrap();

        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent[0].data.len(), 2);
    }

    #[tokio::test]
    async fn receive_respects_advertised_block_size() {
        let request_id = CanId::new(0x7E0);
        let response_id = CanId::new(0x7E8);

        let first = CanFrame::new(response_id, vec![0x10, 0x15, 0, 1, 2, 3, 4, 5]);
        let cf1 = CanFrame::new(response_id, vec![0x21, 6, 7, 8, 9, 10, 11, 12]);
        let cf2 = CanFrame::new(response_id, vec![0x22, 13, 14, 15, 16, 17, 18, 19]);
        let cf3 = CanFrame::new(response_id, vec![0x23, 20]);

        let mock = MockLinkLayer::new(vec![first, cf1, cf2, cf3]);
        let sent_ref = mock.sent_frames.clone();
        let mut transport = IsoTp::new(mock);
        transport.set_receive_flow_control(2, Duration::ZERO);
        let payload = transport.receive(request_id, response_id).await.unwrap();

        assert_eq!(payload.len(), 0x15);
        let sent = sent_ref.lock().unwrap();
        assert_eq!(sent.len(), 2, "initial FC plus one block-boundary FC");
        assert_eq!(sent[1].data[1], 2, "advertised block size is preserved");
    }

    proptest::proptest! {
        #[test]
        fn single_frame_receive_no_fc_sent(
            payload in proptest::collection::vec(proptest::num::u8::ANY, 1usize..=7usize)
        ) {
            tokio::runtime::Runtime::new().unwrap().block_on(async {
                let request_id = CanId::new(0x7E0);
                let response_id = CanId::new(0x7E8);

                let len = payload.len() as u8;
                let mut frame_data = vec![len];
                frame_data.extend_from_slice(&payload);
                while frame_data.len() < 8 {
                    frame_data.push(0x55);
                }

                let mock = MockLinkLayer::new(vec![CanFrame::new(response_id, frame_data)]);
                let sent_ref = mock.sent_frames.clone();

                let mut transport = IsoTp::new(mock);
                let result: Vec<u8> = transport.receive(request_id, response_id).await.unwrap();

                assert_eq!(result, payload);
                assert!(sent_ref.lock().unwrap().is_empty(), "no FC for single-frame");
            });
        }

        #[test]
        fn multi_frame_round_trip_for_all_sizes(
            payload in proptest::collection::vec(proptest::num::u8::ANY, 8usize..=4095usize)
        ) {
            tokio::runtime::Runtime::new().unwrap().block_on(async {
                let request_id = CanId::new(0x726);
                let response_id = CanId::new(0x72E);

                let mock = MockLinkLayer::new(vec![
                    fc_frame(response_id, FLOW_STATUS_CONTINUE, 0, 0)
                ]);
                let sent_ref = mock.sent_frames.clone();

                let mut sender = IsoTp::new(mock);
                sender.send(request_id, response_id, &payload).await.unwrap();

                let frames = sent_ref.lock().unwrap().clone();

                let mut receiver = IsoTp::new(MockLinkLayer::new(frames));
                let received = receiver.receive(request_id, request_id).await.unwrap();
                assert_eq!(received, payload);
            });
        }
    }
}
