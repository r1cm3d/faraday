/*!
ISO 14229 (UDS - Unified Diagnostic Services) implementation.

Supports services including:
- 0x10: DiagnosticSessionControl
- 0x22: ReadDataByIdentifier
- 0x27: SecurityAccess
- 0x2E: WriteDataByIdentifier
- 0x3E: TesterPresent

UDS operates at a higher level than J1979 and provides direct access
to manufacturer-specific diagnostic data and functions.
*/

use crate::{transport::IsoTpTransport, CanId, Error, Result};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tracing::{debug, trace, warn};

const MAX_REQUEST_LEN: usize = 4095;
const MAX_PENDING_RETRIES: usize = 10;
const PENDING_TIMEOUT: Duration = Duration::from_millis(5000);
const PENDING_BACKOFF_BASE: Duration = Duration::from_millis(50);
const PENDING_BACKOFF_MAX: Duration = Duration::from_millis(500);

/// UDS diagnostic session types (service 0x10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DiagnosticSession {
    /// Default session — normal vehicle operation.
    Default = 0x01,
    /// Programming session — allows reprogramming of ECU software.
    Programming = 0x02,
    /// Extended diagnostic session — unlocks additional read/write services.
    Extended = 0x03,
}

/// A UDS Data Identifier (DID) used with service 0x22 / 0x2E.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DataIdentifier(pub u16);

impl DataIdentifier {
    /// Vehicle Identification Number (DID `0xF190`).
    pub const VIN: DataIdentifier = DataIdentifier(0xF190);
    /// ECU software (calibration) part number (DID `0xF194`).
    pub const ECU_SOFTWARE_NUMBER: DataIdentifier = DataIdentifier(0xF194);
    /// ECU hardware part number (DID `0xF191`).
    pub const ECU_HARDWARE_NUMBER: DataIdentifier = DataIdentifier(0xF191);
    /// Tier-1 supplier identifier (DID `0xF18A`).
    pub const SUPPLIER_IDENTIFIER: DataIdentifier = DataIdentifier(0xF18A);
    /// ECU manufacturing date in `YYMMDD` format (DID `0xF18B`).
    pub const ECU_MANUFACTURING_DATE: DataIdentifier = DataIdentifier(0xF18B);
    /// ECU serial number (DID `0xF18C`).
    pub const ECU_SERIAL_NUMBER: DataIdentifier = DataIdentifier(0xF18C);

    /// High nibble prefix for programming / flashing DIDs (`0xF0xx`).
    pub const PROGRAMMING_DID_PREFIX: u8 = 0xF0;
    /// High nibble prefix for identification DIDs (`0xF1xx`).
    pub const IDENTIFICATION_DID_PREFIX: u8 = 0xF1;
}

impl From<u16> for DataIdentifier {
    fn from(value: u16) -> Self {
        DataIdentifier(value)
    }
}

/// Sub-function type for the UDS Security Access service (0x27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecurityAccessType {
    /// Step 1 — request a seed from the ECU.
    RequestSeed = 0x01,
    /// Step 2 — send the computed key back to the ECU.
    SendKey = 0x02,
}

/// A decoded UDS negative response (service ID `0x7F`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegativeResponse {
    /// The service ID that was rejected.
    pub service: u8,
    /// The Negative Response Code (NRC) byte.
    pub nrc: u8,
    /// Human-readable description of the NRC.
    pub description: String,
}

impl NegativeResponse {
    /// Constructs a `NegativeResponse` from the raw service and NRC bytes.
    pub fn new(service: u8, nrc: u8) -> Self {
        let description = match nrc {
            0x10 => "General reject",
            0x11 => "Service not supported",
            0x12 => "Sub-function not supported",
            0x13 => "Incorrect message length or invalid format",
            0x14 => "Response too long",
            0x21 => "Busy repeat request",
            0x22 => "Conditions not correct",
            0x24 => "Request sequence error",
            0x25 => "No response from subnet component",
            0x26 => "Failure prevents execution of requested action",
            0x31 => "Request out of range",
            0x33 => "Security access denied",
            0x35 => "Invalid key",
            0x36 => "Exceeded number of attempts",
            0x37 => "Required time delay not expired",
            0x78 => "Request correctly received - response pending",
            _ => "Unknown error code",
        };

        Self {
            service,
            nrc,
            description: description.to_string(),
        }
    }

    /// Returns `true` when NRC `0x78` (response pending) is set.
    pub fn is_response_pending(&self) -> bool {
        self.nrc == 0x78
    }
}

/// Tracks the diagnostic session that the ECU currently has open.
///
/// The manager knows when the session needs a TesterPresent keep-alive and
/// re-enters the session if the S3 timer has already expired.
#[derive(Debug, Clone)]
pub struct SessionManager {
    record: Option<SessionRecord>,
    keepalive_interval: Duration,
    session_timeout: Duration,
}

#[derive(Debug, Clone, Copy)]
struct SessionRecord {
    request_id: CanId,
    response_id: CanId,
    session: DiagnosticSession,
    last_activity: Instant,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    /// Creates a manager with the documented 2-second keep-alive and 5-second S3 timeout.
    pub fn new() -> Self {
        Self::with_timings(Duration::from_secs(2), Duration::from_secs(5))
    }

    /// Creates a manager with explicit keep-alive and session-timeout values.
    pub fn with_timings(keepalive_interval: Duration, session_timeout: Duration) -> Self {
        Self {
            record: None,
            keepalive_interval,
            session_timeout,
        }
    }

    /// Overrides the keep-alive interval.
    pub fn set_keepalive_interval(&mut self, interval: Duration) {
        self.keepalive_interval = interval;
    }

    /// Records that `session` is active for the given module.
    pub fn track(&mut self, request_id: CanId, response_id: CanId, session: DiagnosticSession) {
        self.record = Some(SessionRecord {
            request_id,
            response_id,
            session,
            last_activity: Instant::now(),
        });
    }

    /// Refreshes the activity timestamp without sending anything.
    pub fn touch(&mut self) {
        if let Some(record) = self.record.as_mut() {
            record.last_activity = Instant::now();
        }
    }

    /// Returns the session active for `request_id`, if any.
    pub fn active_for(&self, request_id: CanId) -> Option<DiagnosticSession> {
        self.record
            .filter(|record| record.request_id == request_id)
            .map(|record| record.session)
    }

    /// Returns the currently tracked session, if any.
    pub fn current(&self) -> Option<DiagnosticSession> {
        self.record.map(|record| record.session)
    }

    /// Keeps the tracked session alive, re-entering it if the S3 timer expired.
    pub async fn maintain<T: IsoTpTransport>(&mut self, transport: &mut T) -> Result<()> {
        let Some(record) = self.record else {
            return Ok(());
        };
        if record.session != DiagnosticSession::Extended {
            return Ok(());
        }

        let elapsed = record.last_activity.elapsed();
        if elapsed >= self.session_timeout {
            debug!(
                "Session timeout elapsed for {:?}; re-entering extended session",
                record.request_id
            );
            let mut uds = Uds::new(transport);
            uds.diagnostic_session_control(record.request_id, record.response_id, record.session)
                .await?;
            self.touch();
        } else if elapsed >= self.keepalive_interval {
            trace!("Sending TesterPresent keep-alive");
            let mut uds = Uds::new(transport);
            uds.tester_present(record.request_id, record.response_id)
                .await?;
            self.touch();
        }

        Ok(())
    }

    /// Returns the ECU to the default session, if an extended session is tracked.
    pub async fn end<T: IsoTpTransport>(&mut self, transport: &mut T) -> Result<()> {
        let Some(record) = self.record.take() else {
            return Ok(());
        };
        if record.session != DiagnosticSession::Default {
            let mut uds = Uds::new(transport);
            uds.diagnostic_session_control(
                record.request_id,
                record.response_id,
                DiagnosticSession::Default,
            )
            .await?;
        }
        Ok(())
    }

    /// Drops the tracked session without contacting the ECU.
    pub fn clear(&mut self) {
        self.record = None;
    }
}

/// Low-level UDS (ISO 14229) protocol driver.
pub struct Uds<'a, T: IsoTpTransport> {
    transport: &'a mut T,
    current_session: DiagnosticSession,
    security_access_granted: bool,
}

impl<'a, T: IsoTpTransport> Uds<'a, T> {
    /// Wraps an existing transport in a new `Uds` driver instance.
    pub fn new(transport: &'a mut T) -> Self {
        Self {
            transport,
            current_session: DiagnosticSession::Default,
            security_access_granted: false,
        }
    }

    async fn request(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        payload: &[u8],
    ) -> Result<Vec<u8>> {
        validate_request_len(payload)?;

        let original_timeout = self.transport.get_timeout().await;
        self.transport
            .send(request_id, response_id, payload)
            .await?;

        let mut pending_attempts = 0usize;
        loop {
            let response = match self.transport.receive(request_id, response_id).await {
                Ok(response) => response,
                Err(error) => {
                    self.transport.set_timeout(original_timeout).await;
                    return Err(error);
                }
            };

            if is_response_pending(&response) {
                pending_attempts += 1;
                if pending_attempts > MAX_PENDING_RETRIES {
                    self.transport.set_timeout(original_timeout).await;
                    return Err(Error::protocol(format!(
                        "ECU sent response pending more than {MAX_PENDING_RETRIES} times"
                    )));
                }

                warn!("ECU response pending ({pending_attempts}/{MAX_PENDING_RETRIES}); retrying");
                self.transport.set_timeout(PENDING_TIMEOUT).await;
                let backoff =
                    (PENDING_BACKOFF_BASE * pending_attempts as u32).min(PENDING_BACKOFF_MAX);
                tokio::time::sleep(backoff).await;
                continue;
            }

            self.transport.set_timeout(original_timeout).await;
            return Ok(response);
        }
    }

    /// Sends service 0x10 to switch the ECU into the requested diagnostic session.
    pub async fn diagnostic_session_control(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        session: DiagnosticSession,
    ) -> Result<()> {
        debug!("Setting diagnostic session to {:?}", session);

        let request = vec![0x10, session as u8];
        let response = self.request(request_id, response_id, &request).await?;

        self.check_positive_response(&response, 0x10, 2)?;
        self.check_sub_function(&response, session as u8)?;

        self.current_session = session;
        debug!("Diagnostic session set to {:?}", session);
        Ok(())
    }

    /// Reads raw data for `did` from the ECU via service 0x22.
    pub async fn read_data_by_identifier(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        did: DataIdentifier,
    ) -> Result<Vec<u8>> {
        debug!("Reading DID {:04X}", did.0);

        let request = vec![0x22, (did.0 >> 8) as u8, (did.0 & 0xFF) as u8];
        let response = self.request(request_id, response_id, &request).await?;

        if response.len() < 3 {
            return Err(Error::protocol("Response too short"));
        }

        self.check_positive_response(&response, 0x22, 3)?;

        let returned_did = ((response[1] as u16) << 8) | (response[2] as u16);
        if returned_did != did.0 {
            return Err(Error::protocol(format!(
                "DID mismatch: requested {:04X}, got {:04X}",
                did.0, returned_did
            )));
        }

        let data = response[3..].to_vec();
        debug!("Read DID {:04X}: {} bytes", did.0, data.len());
        Ok(data)
    }

    /// Step 1 of security access: sends service 0x27 sub-function `access_type` and returns the seed.
    pub async fn security_access_request_seed(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        access_type: u8,
    ) -> Result<Vec<u8>> {
        debug!(
            "Requesting security access seed for type {:02X}",
            access_type
        );

        let request = vec![0x27, access_type];
        let response = self.request(request_id, response_id, &request).await?;

        self.check_positive_response(&response, 0x27, 2)?;
        self.check_sub_function(&response, access_type)?;

        let seed = response[2..].to_vec();
        debug!("Received seed: {} bytes", seed.len());
        Ok(seed)
    }

    /// Step 2 of security access: sends the computed `key` for `access_type + 1`.
    pub async fn security_access_send_key(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        access_type: u8,
        key: &[u8],
    ) -> Result<()> {
        debug!("Sending security access key for type {:02X}", access_type);

        let mut request = vec![0x27, access_type + 1];
        request.extend_from_slice(key);

        let response = self.request(request_id, response_id, &request).await?;

        self.check_positive_response(&response, 0x27, 2)?;
        self.check_sub_function(&response, access_type + 1)?;

        self.security_access_granted = true;
        debug!("Security access granted");
        Ok(())
    }

    /// Writes `data` to `did` via service 0x2E (requires prior security access).
    pub async fn write_data_by_identifier(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        did: DataIdentifier,
        data: &[u8],
    ) -> Result<()> {
        if !self.security_access_granted {
            return Err(Error::protocol(
                "Security access required for write operations",
            ));
        }

        debug!("Writing DID {:04X}: {} bytes", did.0, data.len());

        let mut request = vec![0x2E, (did.0 >> 8) as u8, (did.0 & 0xFF) as u8];
        request.extend_from_slice(data);

        let response = self.request(request_id, response_id, &request).await?;

        self.check_positive_response(&response, 0x2E, 3)?;

        let returned_did = ((response[1] as u16) << 8) | (response[2] as u16);
        if returned_did != did.0 {
            return Err(Error::protocol(format!(
                "DID mismatch: requested {:04X}, got {:04X}",
                did.0, returned_did
            )));
        }

        debug!("Successfully wrote DID {:04X}", did.0);
        Ok(())
    }

    /// Sends a single TesterPresent (0x3E) keep-alive to the ECU.
    pub async fn tester_present(&mut self, request_id: CanId, response_id: CanId) -> Result<()> {
        trace!("Sending tester present");

        let request = vec![0x3E, 0x00];
        let response = self.request(request_id, response_id, &request).await?;

        self.check_positive_response(&response, 0x3E, 2)?;
        self.check_sub_function(&response, 0x00)?;
        Ok(())
    }

    fn check_positive_response(
        &self,
        response: &[u8],
        expected_service: u8,
        min_length: usize,
    ) -> Result<()> {
        if response.len() < min_length {
            return Err(Error::protocol("Response too short"));
        }

        if response[0] == 0x7F {
            if response.len() >= 3 {
                let service = response[1];
                let nrc = response[2];
                let neg_response = NegativeResponse::new(service, nrc);

                if neg_response.is_response_pending() {
                    warn!("Received response pending after retry budget was exhausted");
                }

                return Err(Error::UdsNegativeResponse {
                    service,
                    code: nrc,
                    description: neg_response.description,
                });
            } else {
                return Err(Error::protocol("Invalid negative response format"));
            }
        }

        let expected_response = expected_service + 0x40;
        if response[0] != expected_response {
            return Err(Error::protocol(format!(
                "Unexpected response service: expected {:02X}, got {:02X}",
                expected_response, response[0]
            )));
        }

        Ok(())
    }

    fn check_sub_function(&self, response: &[u8], expected: u8) -> Result<()> {
        match response.get(1) {
            Some(actual) if *actual == expected => Ok(()),
            Some(actual) => Err(Error::protocol(format!(
                "Sub-function echo mismatch: expected {expected:#04X}, got {actual:#04X}"
            ))),
            None => Err(Error::protocol("Response is missing a sub-function echo")),
        }
    }

    /// Returns the currently active diagnostic session.
    pub fn current_session(&self) -> DiagnosticSession {
        self.current_session
    }

    /// Returns `true` if security access has been successfully granted this session.
    pub fn is_security_access_granted(&self) -> bool {
        self.security_access_granted
    }
}

fn validate_request_len(payload: &[u8]) -> Result<()> {
    if payload.is_empty() {
        return Err(Error::protocol("UDS request must not be empty"));
    }
    if payload.len() > MAX_REQUEST_LEN {
        return Err(Error::protocol(format!(
            "UDS request is {} bytes, maximum is {MAX_REQUEST_LEN}",
            payload.len()
        )));
    }
    Ok(())
}

fn is_response_pending(response: &[u8]) -> bool {
    response.len() >= 3 && response[0] == 0x7F && response[2] == 0x78
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::IsoTpTransport;
    use crate::{CanBus, Error};
    use async_trait::async_trait;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MockTransport {
        responses: Arc<Mutex<VecDeque<Result<Vec<u8>>>>>,
        sent: Arc<Mutex<Vec<Vec<u8>>>>,
        timeout: Duration,
    }

    impl MockTransport {
        fn with_responses(responses: Vec<Result<Vec<u8>>>) -> Self {
            Self {
                responses: Arc::new(Mutex::new(VecDeque::from(responses))),
                sent: Arc::new(Mutex::new(Vec::new())),
                timeout: Duration::from_secs(1),
            }
        }
    }

    #[async_trait]
    impl IsoTpTransport for MockTransport {
        async fn send(
            &mut self,
            _request_id: CanId,
            _response_id: CanId,
            data: &[u8],
        ) -> Result<()> {
            self.sent.lock().unwrap().push(data.to_vec());
            Ok(())
        }

        async fn receive(&mut self, _request_id: CanId, _response_id: CanId) -> Result<Vec<u8>> {
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Err(Error::Timeout))
        }

        async fn request_response(
            &mut self,
            request_id: CanId,
            response_id: CanId,
            data: &[u8],
        ) -> Result<Vec<u8>> {
            self.send(request_id, response_id, data).await?;
            self.receive(request_id, response_id).await
        }

        async fn set_timeout(&mut self, timeout: Duration) {
            self.timeout = timeout;
        }

        async fn get_timeout(&self) -> Duration {
            self.timeout
        }

        async fn set_can_bus(&mut self, _bus: CanBus) -> Result<()> {
            Ok(())
        }
    }

    fn ids() -> (CanId, CanId) {
        (CanId::new(0x7E0), CanId::new(0x7E8))
    }

    #[tokio::test]
    async fn retries_after_response_pending() {
        let (req, resp) = ids();
        let mut transport = MockTransport::with_responses(vec![
            Ok(vec![0x7F, 0x22, 0x78]),
            Ok(vec![0x62, 0xF1, 0x90, b'V', b'I', b'N']),
        ]);
        let mut uds = Uds::new(&mut transport);

        let data = uds
            .read_data_by_identifier(req, resp, DataIdentifier::VIN)
            .await
            .unwrap();
        assert_eq!(data, b"VIN");
        assert_eq!(transport.sent.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn rejects_too_many_response_pending_retries() {
        let (req, resp) = ids();
        let responses = (0..=MAX_PENDING_RETRIES)
            .map(|_| Ok(vec![0x7F, 0x22, 0x78]))
            .collect();
        let mut transport = MockTransport::with_responses(responses);
        let mut uds = Uds::new(&mut transport);

        let err = uds
            .read_data_by_identifier(req, resp, DataIdentifier::VIN)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("response pending"));
    }

    #[tokio::test]
    async fn rejects_sub_function_echo_mismatch() {
        let (req, resp) = ids();
        let mut transport = MockTransport::with_responses(vec![Ok(vec![0x50, 0x02, 0x00, 0x19])]);
        let mut uds = Uds::new(&mut transport);

        let err = uds
            .diagnostic_session_control(req, resp, DiagnosticSession::Extended)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Sub-function echo mismatch"));
    }

    #[tokio::test]
    async fn rejects_empty_and_oversized_requests() {
        let _transport = MockTransport::default();
        assert!(validate_request_len(&[]).is_err());
        assert!(validate_request_len(&vec![0u8; MAX_REQUEST_LEN + 1]).is_err());
        assert!(validate_request_len(&[0x22, 0xF1, 0x90]).is_ok());
    }

    #[test]
    fn session_manager_reenters_expired_session() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let (req, resp) = ids();
            let mut manager =
                SessionManager::with_timings(Duration::from_millis(10), Duration::from_millis(50));
            let mut transport = MockTransport::with_responses(vec![Ok(vec![0x50, 0x03, 0, 0])]);
            manager.track(req, resp, DiagnosticSession::Extended);

            tokio::time::sleep(Duration::from_millis(60)).await;
            manager.maintain(&mut transport).await.unwrap();

            assert_eq!(transport.sent.lock().unwrap()[0], vec![0x10, 0x03]);
        });
    }
}
