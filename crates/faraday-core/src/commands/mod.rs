/*!
High-level command implementations.

This module provides the command layer that combines protocol operations
into user-facing commands like ReadDTCs, ReadAsBuilt, etc. Each command
handles the complete workflow including module connection, error handling,
and data interpretation.
*/

use crate::{
    protocol::uds::{DiagnosticSession, Uds},
    transport::IsoTpTransport,
    Module, Result,
};

pub mod asbuilt;
pub mod diagnostics;
pub mod live_data;
pub mod vehicle_info;
pub mod write_asbuilt;
pub mod write_safety;

/// Top-level executor that exposes all faraday commands over a given transport.
pub struct CommandExecutor<T: IsoTpTransport> {
    transport: T,
    sessions: crate::protocol::uds::SessionManager,
    min_write_interval: std::time::Duration,
    last_write: Option<std::time::Instant>,
}

/// Minimum spacing enforced between consecutive write requests to the same vehicle.
pub const DEFAULT_MIN_WRITE_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

impl<T: IsoTpTransport> CommandExecutor<T> {
    /// Wraps an existing transport in a new `CommandExecutor`.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            sessions: crate::protocol::uds::SessionManager::new(),
            min_write_interval: DEFAULT_MIN_WRITE_INTERVAL,
            last_write: None,
        }
    }

    /// Returns a mutable reference to the underlying transport.
    pub fn transport(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Overrides the minimum interval between consecutive write requests.
    pub fn set_min_write_interval(&mut self, interval: std::time::Duration) {
        self.min_write_interval = interval;
    }

    /// Sleeps until the configured write interval has elapsed since the last write.
    pub(crate) async fn enforce_write_rate_limit(&mut self) {
        if let Some(last) = self.last_write {
            let elapsed = last.elapsed();
            if elapsed < self.min_write_interval {
                tokio::time::sleep(self.min_write_interval - elapsed).await;
            }
        }
        self.last_write = Some(std::time::Instant::now());
    }

    /// Returns the session manager so callers can tune its timings.
    pub fn sessions_mut(&mut self) -> &mut crate::protocol::uds::SessionManager {
        &mut self.sessions
    }

    /// Returns the ECU to the default session before the executor is dropped.
    pub async fn shutdown(&mut self) -> Result<()> {
        self.sessions.end(&mut self.transport).await
    }

    pub(crate) async fn select_bus(&mut self, module: Module) -> Result<()> {
        self.transport.set_can_bus(module.bus()).await
    }

    pub(crate) async fn maintain_session(&mut self, module: Module) -> Result<()> {
        if self.sessions.active_for(module.request_id()).is_some() {
            self.select_bus(module).await?;
            self.sessions.maintain(&mut self.transport).await?;
            self.sessions.touch();
        }
        Ok(())
    }

    pub(crate) async fn ensure_session(
        &mut self,
        module: Module,
        session: DiagnosticSession,
    ) -> Result<()> {
        if self.sessions.active_for(module.request_id()) == Some(session) {
            self.select_bus(module).await?;
            self.sessions.maintain(&mut self.transport).await?;
            self.sessions.touch();
            return Ok(());
        }

        if self.sessions.current().is_some() {
            self.sessions.end(&mut self.transport).await?;
        }

        self.select_bus(module).await?;
        let mut uds = Uds::new(&mut self.transport);
        uds.diagnostic_session_control(module.request_id(), module.response_id(), session)
            .await?;
        self.sessions
            .track(module.request_id(), module.response_id(), session);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CanBus, CanId};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    type RequestLog = Arc<Mutex<Vec<(u32, Vec<u8>)>>>;

    struct RecordingTransport {
        bus_calls: Arc<Mutex<Vec<CanBus>>>,
        requests: RequestLog,
        last_request: Vec<u8>,
    }

    impl RecordingTransport {
        fn new() -> Self {
            Self {
                bus_calls: Arc::new(Mutex::new(Vec::new())),
                requests: Arc::new(Mutex::new(Vec::new())),
                last_request: Vec::new(),
            }
        }

        fn bus_calls(&self) -> Vec<CanBus> {
            self.bus_calls.lock().unwrap().clone()
        }

        fn requests(&self) -> Vec<(u32, Vec<u8>)> {
            self.requests.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl IsoTpTransport for RecordingTransport {
        async fn send(&mut self, request_id: CanId, _resp: CanId, data: &[u8]) -> Result<()> {
            self.requests
                .lock()
                .unwrap()
                .push((request_id.id(), data.to_vec()));
            self.last_request = data.to_vec();
            Ok(())
        }

        async fn receive(&mut self, _req: CanId, _resp: CanId) -> Result<Vec<u8>> {
            let data = &self.last_request;
            match data.first().copied() {
                Some(0x10) => Ok(vec![0x50, data[1], 0x00, 0x19, 0x01, 0xF4]),
                Some(0x3E) => Ok(vec![0x7E, 0x00]),
                Some(0x22) if data[1] == 0xF1 && data[2] == 0x90 => {
                    let mut resp = vec![0x62, 0xF1, 0x90];
                    resp.extend_from_slice(b"1FA6P8TH5H5123456");
                    Ok(resp)
                }
                Some(0x22) => {
                    let mut resp = vec![0x62, data[1], data[2]];
                    resp.extend_from_slice(&[0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00]);
                    Ok(resp)
                }
                Some(0x03) => Ok(vec![0x43, 0x00]),
                Some(service) => Ok(vec![0x7F, service, 0x11]),
                None => Err(crate::Error::protocol("no request sent")),
            }
        }

        async fn request_response(
            &mut self,
            req: CanId,
            resp: CanId,
            data: &[u8],
        ) -> Result<Vec<u8>> {
            self.send(req, resp, data).await?;
            self.receive(req, resp).await
        }

        async fn set_timeout(&mut self, _timeout: std::time::Duration) {}

        async fn set_can_bus(&mut self, bus: CanBus) -> Result<()> {
            self.bus_calls.lock().unwrap().push(bus);
            Ok(())
        }
    }

    #[tokio::test]
    async fn dtc_reads_select_the_module_bus() {
        let mut executor = CommandExecutor::new(RecordingTransport::new());

        executor.read_stored_dtcs(Module::Pcm).await.unwrap();
        assert_eq!(executor.transport().bus_calls(), vec![CanBus::HsCan]);
        assert_eq!(
            executor.transport().requests()[0],
            (0x7E0, vec![0x03]),
            "physical request to PCM"
        );

        executor.read_stored_dtcs(Module::Bcm).await.unwrap();
        assert_eq!(
            executor.transport().bus_calls(),
            vec![CanBus::HsCan, CanBus::MsCan]
        );
        assert_eq!(
            executor.transport().requests()[1],
            (0x726, vec![0x03]),
            "physical request to BCM"
        );
    }

    #[tokio::test]
    async fn vin_uds_selects_the_module_bus() {
        let mut executor = CommandExecutor::new(RecordingTransport::new());

        let vin = executor.read_vin_uds(Module::Bcm).await.unwrap();
        assert_eq!(vin, "1FA6P8TH5H5123456");
        assert_eq!(executor.transport().bus_calls(), vec![CanBus::MsCan]);
        assert_eq!(
            executor.transport().requests()[0],
            (0x726, vec![0x22, 0xF1, 0x90])
        );
    }

    #[tokio::test]
    async fn session_control_selects_bus_and_reuses_active_session() {
        let mut executor = CommandExecutor::new(RecordingTransport::new());

        executor
            .diagnostic_session_control(
                Module::Bcm.request_id(),
                Module::Bcm.response_id(),
                DiagnosticSession::Extended,
            )
            .await
            .unwrap();
        assert_eq!(executor.transport().bus_calls(), vec![CanBus::MsCan]);
        assert_eq!(executor.transport().requests().len(), 1);

        executor
            .diagnostic_session_control(
                Module::Bcm.request_id(),
                Module::Bcm.response_id(),
                DiagnosticSession::Extended,
            )
            .await
            .unwrap();

        assert_eq!(
            executor.transport().requests().len(),
            1,
            "active session must be reused without a second 0x10 request"
        );
    }

    #[tokio::test]
    async fn switching_modules_ends_the_previous_session() {
        let mut executor = CommandExecutor::new(RecordingTransport::new());

        executor
            .read_asbuilt_block(Module::Pcm, 0xE001)
            .await
            .unwrap();
        executor
            .read_asbuilt_block(Module::Bcm, 0x0701)
            .await
            .unwrap();

        let requests = executor.transport().requests();
        assert_eq!(
            requests,
            vec![
                (0x7E0, vec![0x10, 0x03]),
                (0x7E0, vec![0x22, 0xE0, 0x01]),
                (0x7E0, vec![0x10, 0x01]),
                (0x726, vec![0x10, 0x03]),
                (0x726, vec![0x22, 0x07, 0x01]),
            ],
            "BCM read must return the PCM to default session before entering BCM extended"
        );
        assert_eq!(
            executor.transport().bus_calls(),
            vec![CanBus::HsCan, CanBus::MsCan]
        );
    }

    #[tokio::test]
    async fn shutdown_returns_tracked_session_to_default() {
        let mut executor = CommandExecutor::new(RecordingTransport::new());

        executor
            .diagnostic_session_control(
                Module::Bcm.request_id(),
                Module::Bcm.response_id(),
                DiagnosticSession::Extended,
            )
            .await
            .unwrap();
        executor.shutdown().await.unwrap();

        let requests = executor.transport().requests();
        assert_eq!(
            requests,
            vec![(0x726, vec![0x10, 0x03]), (0x726, vec![0x10, 0x01])]
        );
    }

    #[tokio::test]
    async fn maintainer_sends_tester_present_when_due() {
        let mut executor = CommandExecutor::new(RecordingTransport::new());
        executor
            .sessions_mut()
            .set_keepalive_interval(std::time::Duration::ZERO);

        executor
            .diagnostic_session_control(
                Module::Bcm.request_id(),
                Module::Bcm.response_id(),
                DiagnosticSession::Extended,
            )
            .await
            .unwrap();
        executor.maintain_session(Module::Bcm).await.unwrap();

        let requests = executor.transport().requests();
        assert_eq!(
            requests.last(),
            Some(&(0x726, vec![0x3E, 0x00])),
            "keepalive interval elapsed, TesterPresent expected"
        );
    }
}
