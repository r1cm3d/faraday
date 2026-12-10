use super::CommandExecutor;
use crate::{
    protocol::{
        seed_key,
        uds::{DataIdentifier, DiagnosticSession, SecurityAccessType, Uds},
    },
    transport::IsoTpTransport,
    Error, Module, Result,
};
use std::time::Duration;
use tracing::{info, warn};

const ASBUILT_ACCESS_LEVEL: u8 = SecurityAccessType::RequestSeed as u8;
const MAX_BUS_ERROR_RETRIES: usize = 3;
const BUS_ERROR_BACKOFF_BASE: Duration = Duration::from_millis(100);

impl<T: IsoTpTransport> CommandExecutor<T> {
    /// Read a raw as-built configuration block from a module via UDS DID.
    ///
    /// Switches the CAN bus to the correct speed for the module, enters
    /// extended diagnostic session, then reads the given DID. Transient
    /// adapter bus errors are retried with exponential backoff.
    pub async fn read_asbuilt_block(&mut self, module: Module, did: u16) -> Result<Vec<u8>> {
        info!("Reading as-built block DID {:04X} from {:?}", did, module);

        self.ensure_session(module, DiagnosticSession::Extended)
            .await?;

        self.read_did_with_backoff(module, did).await
    }

    /// Write a raw as-built configuration block to a module via UDS DID.
    ///
    /// Switches the CAN bus, enters extended session, acquires security access
    /// using the Ford seed→key algorithm, then writes the DID. Programming
    /// DIDs (0xF0xx, 0xF1xx) are blocked as a safety measure.
    ///
    /// The write is verified: the current block is read first (skipping the
    /// write entirely when it already matches), the new data is written, and
    /// the block is read back. On a read-back mismatch the original bytes are
    /// written back and verified; the returned error reports whether the
    /// rollback succeeded. A transport failure during read-back is propagated
    /// without a rollback attempt, because the block state is then unknown.
    pub async fn write_asbuilt_block(
        &mut self,
        module: Module,
        did: u16,
        data: &[u8],
    ) -> Result<()> {
        let prefix = (did >> 8) as u8;
        if prefix == DataIdentifier::PROGRAMMING_DID_PREFIX
            || prefix == DataIdentifier::IDENTIFICATION_DID_PREFIX
        {
            return Err(Error::unsupported(format!(
                "writing programming DID {:04X} is blocked for safety",
                did
            )));
        }

        info!("Writing as-built block DID {:04X} to {:?}", did, module);

        let original = self.read_did_with_backoff(module, did).await?;
        if original == data {
            info!(
                "DID {:04X} already holds the requested data; skipping write",
                did
            );
            return Ok(());
        }

        self.write_block_raw(module, did, data).await?;

        let readback = self.read_did_with_backoff(module, did).await?;
        if readback == data {
            info!("DID {:04X} write verified by read-back", did);
            return Ok(());
        }

        warn!(
            "DID {:04X} read back {} instead of {}; rolling back",
            did,
            hex::encode_upper(&readback),
            hex::encode_upper(data)
        );

        match self.write_block_raw(module, did, &original).await {
            Ok(()) => {
                let restored = self.read_did_with_backoff(module, did).await?;
                if restored == original {
                    Err(Error::write_verification(
                        did,
                        format!(
                            "read back {} instead of {}; block rolled back to {}",
                            hex::encode_upper(&readback),
                            hex::encode_upper(data),
                            hex::encode_upper(&original)
                        ),
                    ))
                } else {
                    Err(Error::write_verification(
                        did,
                        format!(
                            "read back {} instead of {}; rollback left the block at {} instead of {}",
                            hex::encode_upper(&readback),
                            hex::encode_upper(data),
                            hex::encode_upper(&restored),
                            hex::encode_upper(&original)
                        ),
                    ))
                }
            }
            Err(rollback_error) => Err(Error::write_verification(
                did,
                format!(
                    "read back {} instead of {}; rollback failed: {}",
                    hex::encode_upper(&readback),
                    hex::encode_upper(data),
                    rollback_error
                ),
            )),
        }
    }

    /// Performs the full write sequence (session, security access, 0x2E) without verification.
    async fn write_block_raw(&mut self, module: Module, did: u16, data: &[u8]) -> Result<()> {
        self.enforce_write_rate_limit().await;

        self.ensure_session(module, DiagnosticSession::Extended)
            .await?;

        let req = module.request_id();
        let resp = module.response_id();

        let seed = {
            let mut uds = Uds::new(&mut self.transport);
            uds.security_access_request_seed(req, resp, ASBUILT_ACCESS_LEVEL)
                .await?
        };

        let key = seed_key::compute_key(&seed, ASBUILT_ACCESS_LEVEL)?;

        {
            let mut uds = Uds::new(&mut self.transport);
            uds.security_access_send_key(req, resp, ASBUILT_ACCESS_LEVEL, &key)
                .await?;
            uds.write_data_by_identifier(req, resp, DataIdentifier(did), data)
                .await?;
        }

        self.sessions_mut().touch();
        Ok(())
    }

    /// Reads a DID, retrying adapter bus errors with exponential backoff.
    async fn read_did_with_backoff(&mut self, module: Module, did: u16) -> Result<Vec<u8>> {
        let mut delay = BUS_ERROR_BACKOFF_BASE;
        let mut attempt = 0usize;

        loop {
            match self.read_did(module, did).await {
                Ok(data) => return Ok(data),
                Err(error) if error.is_bus_error() && attempt < MAX_BUS_ERROR_RETRIES => {
                    attempt += 1;
                    warn!(
                        "bus error reading DID {:04X} (attempt {}/{})",
                        did, attempt, MAX_BUS_ERROR_RETRIES
                    );
                    tokio::time::sleep(delay).await;
                    delay *= 2;
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// Single un-retried DID read against the already-selected module.
    async fn read_did(&mut self, module: Module, did: u16) -> Result<Vec<u8>> {
        let mut uds = Uds::new(&mut self.transport);
        let data = uds
            .read_data_by_identifier(
                module.request_id(),
                module.response_id(),
                DataIdentifier(did),
            )
            .await?;
        self.sessions_mut().touch();
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CanBus, CanId};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    struct WriteMock {
        bus_calls: Arc<Mutex<Vec<CanBus>>>,
        request_log: Arc<Mutex<Vec<Vec<u8>>>>,
        last_request: Vec<u8>,
        stored: Vec<u8>,
        mangle_enabled: bool,
        mangle_consumed: bool,
        write_seen: bool,
        bus_errors_remaining: usize,
    }

    impl WriteMock {
        fn new() -> Self {
            Self {
                bus_calls: Arc::new(Mutex::new(Vec::new())),
                request_log: Arc::new(Mutex::new(Vec::new())),
                last_request: Vec::new(),
                stored: vec![0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00],
                mangle_enabled: false,
                mangle_consumed: false,
                write_seen: false,
                bus_errors_remaining: 0,
            }
        }

        fn with_mangled_readback(mut self) -> Self {
            self.mangle_enabled = true;
            self
        }

        fn with_bus_errors(mut self, count: usize) -> Self {
            self.bus_errors_remaining = count;
            self
        }

        fn writes(&self) -> Vec<Vec<u8>> {
            self.request_log
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r[0] == 0x2E)
                .map(|r| r[3..].to_vec())
                .collect()
        }
    }

    #[async_trait]
    impl IsoTpTransport for WriteMock {
        async fn send(&mut self, _req: CanId, _resp: CanId, data: &[u8]) -> Result<()> {
            self.request_log.lock().unwrap().push(data.to_vec());
            self.last_request = data.to_vec();
            Ok(())
        }

        async fn receive(&mut self, _req: CanId, _resp: CanId) -> Result<Vec<u8>> {
            if self.bus_errors_remaining > 0 && self.last_request.first() == Some(&0x22) {
                self.bus_errors_remaining -= 1;
                return Err(Error::bus("Adapter reported: BUS ERROR"));
            }
            let data = &self.last_request;
            match data.first().copied() {
                Some(0x10) => Ok(vec![0x50, data[1], 0x00, 0x19, 0x01, 0xF4]),
                Some(0x27) if data[1] == 0x01 => Ok(vec![0x67, 0x01, 0x00, 0x00, 0x00, 0x00]),
                Some(0x27) if data[1] == 0x02 => Ok(vec![0x67, 0x02]),
                Some(0x2E) => {
                    self.stored = data[3..].to_vec();
                    self.write_seen = true;
                    Ok(vec![0x6E, data[1], data[2]])
                }
                Some(0x22) => {
                    let mut payload = self.stored.clone();
                    if self.mangle_enabled && self.write_seen && !self.mangle_consumed {
                        self.mangle_consumed = true;
                        if let Some(first) = payload.first_mut() {
                            *first ^= 0xFF;
                        }
                    }
                    let mut resp = vec![0x62, data[1], data[2]];
                    resp.extend_from_slice(&payload);
                    Ok(resp)
                }
                Some(0x3E) => Ok(vec![0x7E, 0x00]),
                Some(service) => Ok(vec![0x7F, service, 0x11]),
                None => Err(Error::protocol("no request sent")),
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
    async fn blocks_programming_dids() {
        let mut executor = CommandExecutor::new(WriteMock::new());
        let result = executor
            .write_asbuilt_block(Module::Bcm, 0xF101, &[0x01])
            .await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("blocked"));
    }

    #[tokio::test]
    async fn switches_to_mscan_for_bcm() {
        let transport = WriteMock::new();
        let bus_calls = transport.bus_calls.clone();
        let mut executor = CommandExecutor::new(transport);
        executor.set_min_write_interval(Duration::ZERO);

        executor
            .write_asbuilt_block(
                Module::Bcm,
                0x0701,
                &[0xAB, 0xCD, 0xEF, 0x01, 0x02, 0x03, 0x04, 0x05],
            )
            .await
            .unwrap();

        assert_eq!(bus_calls.lock().unwrap()[0], CanBus::MsCan);
    }

    #[tokio::test]
    async fn security_access_precedes_write() {
        let transport = WriteMock::new();
        let request_log = transport.request_log.clone();
        let mut executor = CommandExecutor::new(transport);
        executor.set_min_write_interval(Duration::ZERO);

        executor
            .write_asbuilt_block(
                Module::Bcm,
                0x0701,
                &[0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07],
            )
            .await
            .unwrap();

        let log = request_log.lock().unwrap();
        let services: Vec<u8> = log.iter().map(|r| r[0]).collect();

        let write_pos = services.iter().rposition(|&s| s == 0x2E).unwrap();
        let last_sa_pos = services.iter().rposition(|&s| s == 0x27).unwrap();

        assert!(
            last_sa_pos < write_pos,
            "security access must precede write"
        );
    }

    #[tokio::test]
    async fn verifies_written_block_by_read_back() {
        let mut executor = CommandExecutor::new(WriteMock::new());
        executor.set_min_write_interval(Duration::ZERO);

        executor
            .write_asbuilt_block(
                Module::Bcm,
                0x0701,
                &[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn skips_write_when_block_already_matches() {
        let transport = WriteMock::new();
        let mut executor = CommandExecutor::new(transport);

        executor
            .write_asbuilt_block(
                Module::Bcm,
                0x0701,
                &[0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00],
            )
            .await
            .unwrap();

        assert!(
            executor.transport().writes().is_empty(),
            "identical data must not trigger a 0x2E write"
        );
    }

    #[tokio::test]
    async fn rolls_back_on_read_back_mismatch() {
        let transport = WriteMock::new().with_mangled_readback();
        let mut executor = CommandExecutor::new(transport);
        executor.set_min_write_interval(Duration::ZERO);

        let new_data = [0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
        let err = executor
            .write_asbuilt_block(Module::Bcm, 0x0701, &new_data)
            .await
            .unwrap_err();

        match &err {
            Error::WriteVerificationFailed { did, message } => {
                assert_eq!(*did, 0x0701);
                assert!(message.contains("rolled back"), "message: {message}");
            }
            other => panic!("unexpected error: {other:?}"),
        }

        assert_eq!(
            executor.transport().writes(),
            vec![
                new_data.to_vec(),
                vec![0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00]
            ],
            "rollback must restore the original bytes"
        );
    }

    #[tokio::test]
    async fn retries_reads_on_bus_error() {
        let transport = WriteMock::new().with_bus_errors(2);
        let mut executor = CommandExecutor::new(transport);

        let data = executor
            .read_asbuilt_block(Module::Bcm, 0x0701)
            .await
            .unwrap();

        assert_eq!(data, vec![0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00]);
    }

    #[tokio::test]
    async fn gives_up_after_bus_error_retry_budget() {
        let transport = WriteMock::new().with_bus_errors(10);
        let mut executor = CommandExecutor::new(transport);

        let err = executor
            .read_asbuilt_block(Module::Bcm, 0x0701)
            .await
            .unwrap_err();

        assert!(err.is_bus_error());
    }

    #[tokio::test]
    async fn rate_limiter_spaces_consecutive_writes() {
        let mut executor = CommandExecutor::new(WriteMock::new());
        executor.set_min_write_interval(Duration::from_millis(30));

        let start = std::time::Instant::now();
        executor.enforce_write_rate_limit().await;
        executor.enforce_write_rate_limit().await;
        let elapsed = start.elapsed();

        assert!(
            elapsed >= Duration::from_millis(30),
            "second write must wait for the interval, took {elapsed:?}"
        );
    }
}
