//! In-process keep-alive and session-timeout tests driving the emulator directly.
//!
//! These exercise the full stack — `CommandExecutor` session management, ISO-TP
//! flow control in both directions, and the emulator's S3 session timeout —
//! without a PTY.

use async_trait::async_trait;
use faraday_core::{
    commands::CommandExecutor,
    link::LinkLayer,
    protocol::uds::{DataIdentifier, SecurityAccessType, SessionManager, Uds},
    transport::isotp::IsoTp,
    CanBus, CanFrame, CanId, Error, Module, Result,
};
use faraday_emu::handler::{EcuHandler, StnCommand};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type FrameLog = Arc<Mutex<Vec<(u32, Vec<u8>)>>>;

struct HandlerLink {
    handler: Arc<Mutex<EcuHandler>>,
    requests: FrameLog,
}

impl HandlerLink {
    fn new() -> (Self, Arc<Mutex<EcuHandler>>, FrameLog) {
        let handler = Arc::new(Mutex::new(EcuHandler::with_fault(
            faraday_emu::ecu::FaultMode::None,
        )));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let link = Self {
            handler: handler.clone(),
            requests: requests.clone(),
        };
        (link, handler, requests)
    }

    fn stpx(&self, can_id: u32, data: &[u8]) -> String {
        format!("STPX H:{can_id:03X},0,{}", hex::encode_upper(data))
    }
}

#[async_trait]
impl LinkLayer for HandlerLink {
    async fn connect(&mut self) -> Result<()> {
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<()> {
        Ok(())
    }

    async fn send_frame(&mut self, frame: &CanFrame) -> Result<()> {
        self.requests
            .lock()
            .unwrap()
            .push((frame.id.id(), frame.data.clone()));
        let command = self.stpx(frame.id.id(), &frame.data);
        self.handler
            .lock()
            .unwrap()
            .handle(EcuHandler::parse_command(&command));
        Ok(())
    }

    async fn receive_frame(&mut self) -> Result<CanFrame> {
        for _ in 0..200 {
            let response = self.handler.lock().unwrap().handle(StnCommand::Strx);
            let text = String::from_utf8_lossy(&response);
            let line = text.trim().trim_end_matches('>');
            if line.is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
                continue;
            }
            let (id_str, data_str) = line
                .split_once(',')
                .ok_or_else(|| Error::link("unexpected adapter response"))?;
            let id = u32::from_str_radix(id_str.trim(), 16)
                .map_err(|_| Error::invalid_frame("invalid CAN ID"))?;
            let data = hex::decode(data_str.trim())
                .map_err(|_| Error::invalid_frame("invalid hex data"))?;
            return Ok(CanFrame::new(CanId::new(id), data));
        }
        Err(Error::Timeout)
    }

    async fn set_can_bus(&mut self, _bus: CanBus) -> Result<()> {
        Ok(())
    }

    fn is_connected(&self) -> bool {
        true
    }
}

fn bcm_ids() -> (CanId, CanId) {
    (CanId::new(0x726), CanId::new(0x72E))
}

#[tokio::test]
async fn tester_present_keepalive_survives_beyond_s3_timeout() {
    let (link, handler, _requests) = HandlerLink::new();
    let transport = IsoTp::new(link);
    let mut executor = CommandExecutor::new(transport);
    executor
        .sessions_mut()
        .set_keepalive_interval(Duration::from_millis(20));

    executor
        .read_asbuilt_block(Module::Bcm, 0x0701)
        .await
        .expect("initial read enters extended session");

    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(30)).await;
        handler.lock().unwrap().tick(Duration::from_secs(1));
        let data = executor
            .read_data_by_identifier(bcm_ids().0, bcm_ids().1, DataIdentifier(0xF101))
            .await
            .expect("session must stay alive via TesterPresent");
        assert_eq!(data, vec![0x01]);
    }
}

#[tokio::test]
async fn expired_session_is_detected_and_reentered() {
    let (link, handler, requests) = HandlerLink::new();
    let transport = IsoTp::new(link);
    let mut executor = CommandExecutor::new(transport);
    *executor.sessions_mut() =
        SessionManager::with_timings(Duration::from_secs(3600), Duration::from_millis(50));

    executor
        .read_asbuilt_block(Module::Bcm, 0x0701)
        .await
        .expect("initial read enters extended session");

    for _ in 0..6 {
        handler.lock().unwrap().tick(Duration::from_secs(1));
    }
    tokio::time::sleep(Duration::from_millis(60)).await;

    let (req, resp) = bcm_ids();
    {
        let mut uds = Uds::new(executor.transport());
        let err = uds
            .security_access_request_seed(req, resp, SecurityAccessType::RequestSeed as u8)
            .await
            .expect_err("seed request must fail once the emulator dropped the session");
        match err {
            Error::UdsNegativeResponse { code, .. } => {
                assert_eq!(code, 0x7F, "serviceNotSupportedInSession expected");
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    executor
        .read_asbuilt_block(Module::Bcm, 0x0701)
        .await
        .expect("core must re-enter the expired session");

    let log = requests.lock().unwrap().clone();
    let seed_probe_index = log
        .iter()
        .position(|(_, data)| data.len() >= 3 && data[1] == 0x27 && data[2] == 0x01)
        .expect("seed probe recorded");
    let reentry = log
        .iter()
        .skip(seed_probe_index)
        .position(|(_, data)| data.starts_with(&[0x02, 0x10, 0x03]))
        .expect("a fresh 0x10 03 must follow the expired session");
    assert!(reentry > 0);
}
