/*!
Write-safety preconditions for as-built configuration changes.

Every configuration write requires the vehicle to be in a known safe state:
engine off with ignition on (KOEO), battery voltage at or above 12.4 V, and
no active communication DTCs in the target module. All three checks fail
closed: if a required reading cannot be taken, the write is refused.
*/

use super::CommandExecutor;
use crate::{
    protocol::j1979::Dtc, protocol::j1979::Pid, transport::IsoTpTransport, Error, Module, Result,
};
use tracing::info;

const MIN_BATTERY_VOLTAGE: f64 = 12.4;
const ENGINE_RUNNING_RPM: f64 = 100.0;

/// Outcome of evaluating the write preconditions for one module.
#[derive(Debug, Clone, Default)]
pub struct WritePreconditionReport {
    /// Engine RPM reported by the PCM, if readable.
    pub engine_rpm: Option<f64>,
    /// Control-module supply voltage in volts, if readable.
    pub battery_voltage: Option<f64>,
    /// Communication (U-code) DTCs currently stored in the target module.
    pub communication_dtcs: Vec<String>,
    /// Human-readable reasons the write must not proceed; empty when safe.
    pub failures: Vec<String>,
}

impl WritePreconditionReport {
    /// Returns `true` when every precondition passed.
    pub fn ok(&self) -> bool {
        self.failures.is_empty()
    }
}

impl<T: IsoTpTransport> CommandExecutor<T> {
    /// Evaluates all write preconditions for `module` and returns the report.
    ///
    /// A transport error while taking any required reading is propagated, so a
    /// module that cannot be interrogated never yields a false "safe" verdict.
    pub async fn check_write_preconditions(
        &mut self,
        module: Module,
    ) -> Result<WritePreconditionReport> {
        let mut report = WritePreconditionReport::default();

        let readings = self
            .read_live_data(Module::Pcm, &[Pid::ENGINE_RPM, Pid::CONTROL_MODULE_VOLTAGE])
            .await?;
        for value in readings {
            match value.pid {
                Pid::ENGINE_RPM => report.engine_rpm = value.interpreted_value,
                Pid::CONTROL_MODULE_VOLTAGE => report.battery_voltage = value.interpreted_value,
                _ => {}
            }
        }

        let dtcs = self.read_stored_dtcs(module).await?;
        report.communication_dtcs = dtcs
            .iter()
            .filter(|dtc| is_communication_dtc(dtc))
            .map(|dtc| dtc.code.clone())
            .collect();

        report.failures = evaluate_failures(&report);
        Ok(report)
    }

    /// Refuses with [`Error::PreconditionsNotMet`] unless every write precondition holds.
    pub async fn ensure_write_preconditions(&mut self, module: Module) -> Result<()> {
        let report = self.check_write_preconditions(module).await?;
        if report.ok() {
            info!(
                "Write preconditions met: RPM {:?}, voltage {:?}, no communication DTCs",
                report.engine_rpm.map(|r| r as u32),
                report.battery_voltage
            );
            return Ok(());
        }
        Err(Error::preconditions(report.failures))
    }
}

fn evaluate_failures(report: &WritePreconditionReport) -> Vec<String> {
    let mut failures = Vec::new();

    match report.engine_rpm {
        None => {
            failures.push("could not read engine RPM to verify KOEO; refusing to write".to_string())
        }
        Some(rpm) if rpm > ENGINE_RUNNING_RPM => failures.push(format!(
            "engine is running at {rpm:.0} rpm; ignition must be in KOEO (engine off)"
        )),
        Some(_) => {}
    }

    match report.battery_voltage {
        None => failures.push("could not read battery voltage; refusing to write".to_string()),
        Some(v) if v < MIN_BATTERY_VOLTAGE => failures.push(format!(
            "battery voltage {v:.1} V is below the {MIN_BATTERY_VOLTAGE} V minimum"
        )),
        Some(_) => {}
    }

    for code in &report.communication_dtcs {
        failures.push(format!(
            "module has an active communication DTC {code}; clear it before writing"
        ));
    }

    failures
}

fn is_communication_dtc(dtc: &Dtc) -> bool {
    dtc.code.starts_with('U')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::IsoTpTransport;
    use crate::{CanBus, CanId};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    struct PreconditionMock {
        rpm_raw: u16,
        voltage_raw: u16,
        dtc_payload: Vec<u8>,
        requests: Arc<Mutex<Vec<Vec<u8>>>>,
        last_request: Vec<u8>,
    }

    impl PreconditionMock {
        fn new(rpm_raw: u16, voltage_raw: u16, dtc_payload: Vec<u8>) -> Self {
            Self {
                rpm_raw,
                voltage_raw,
                dtc_payload,
                requests: Arc::new(Mutex::new(Vec::new())),
                last_request: Vec::new(),
            }
        }
    }

    #[async_trait]
    impl IsoTpTransport for PreconditionMock {
        async fn send(&mut self, _req: CanId, _resp: CanId, data: &[u8]) -> Result<()> {
            self.requests.lock().unwrap().push(data.to_vec());
            self.last_request = data.to_vec();
            Ok(())
        }

        async fn receive(&mut self, _req: CanId, _resp: CanId) -> Result<Vec<u8>> {
            match self.last_request.first().copied() {
                Some(0x01) => {
                    let mut resp = vec![0x41];
                    for &pid in &self.last_request[1..] {
                        resp.push(pid);
                        match pid {
                            0x0C => {
                                resp.push((self.rpm_raw >> 8) as u8);
                                resp.push(self.rpm_raw as u8);
                            }
                            0x42 => {
                                resp.push((self.voltage_raw >> 8) as u8);
                                resp.push(self.voltage_raw as u8);
                            }
                            _ => resp.push(0),
                        }
                    }
                    Ok(resp)
                }
                Some(0x03) => {
                    let mut resp = vec![0x43, (self.dtc_payload.len() / 2) as u8];
                    resp.extend_from_slice(&self.dtc_payload);
                    Ok(resp)
                }
                Some(0x10) => Ok(vec![0x50, self.last_request[1], 0x00, 0x19, 0x01, 0xF4]),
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

        async fn set_can_bus(&mut self, _bus: CanBus) -> Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn all_preconditions_pass_in_koeo() {
        let mut executor = CommandExecutor::new(PreconditionMock::new(0, 14100, vec![]));
        let report = executor
            .check_write_preconditions(Module::Bcm)
            .await
            .unwrap();

        assert_eq!(report.engine_rpm, Some(0.0));
        assert!((report.battery_voltage.unwrap() - 14.1).abs() < 0.01);
        assert!(report.communication_dtcs.is_empty());
        assert!(report.ok());
        executor
            .ensure_write_preconditions(Module::Bcm)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn running_engine_is_refused() {
        let mut executor = CommandExecutor::new(PreconditionMock::new(3200, 14100, vec![]));
        let report = executor
            .check_write_preconditions(Module::Bcm)
            .await
            .unwrap();

        assert!(!report.ok());
        assert!(report.failures[0].contains("engine is running"));

        let err = executor
            .ensure_write_preconditions(Module::Bcm)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("engine is running"));
    }

    #[tokio::test]
    async fn low_battery_voltage_is_refused() {
        let mut executor = CommandExecutor::new(PreconditionMock::new(0, 11300, vec![]));
        let report = executor
            .check_write_preconditions(Module::Bcm)
            .await
            .unwrap();

        assert!(!report.ok());
        assert!(report.failures[0].contains("below the 12.4 V minimum"));
    }

    #[tokio::test]
    async fn communication_dtcs_are_refused() {
        let mut executor = CommandExecutor::new(PreconditionMock::new(
            0,
            14100,
            vec![0xC1, 0x00, 0xC1, 0x01],
        ));
        let report = executor
            .check_write_preconditions(Module::Bcm)
            .await
            .unwrap();

        assert_eq!(report.communication_dtcs, vec!["U0100", "U0101"]);
        assert_eq!(report.failures.len(), 2);
    }

    #[tokio::test]
    async fn non_communication_dtcs_do_not_block() {
        // P0300 = 0x03 0x00 misfire code
        let mut executor = CommandExecutor::new(PreconditionMock::new(0, 14100, vec![0x03, 0x00]));
        let report = executor
            .check_write_preconditions(Module::Bcm)
            .await
            .unwrap();

        assert!(report.communication_dtcs.is_empty());
        assert!(report.ok());
    }

    #[test]
    fn dtc_encoding_matches_u_codes() {
        let dtc = Dtc::from_bytes(&[0xC1, 0x00]).unwrap();
        assert_eq!(dtc.code, "U0100");
        assert!(is_communication_dtc(&dtc));
    }
}
