/*!
SAE J1979 (OBD-II) protocol implementation.

Provides standard diagnostic services including:
- Mode 01: Request current powertrain diagnostic data
- Mode 03: Request stored diagnostic trouble codes
- Mode 04: Clear diagnostic trouble codes
- Mode 07: Request pending diagnostic trouble codes
- Mode 09: Request vehicle information
- Mode 0A: Request permanent diagnostic trouble codes
*/

use crate::{transport::IsoTpTransport, CanId, Error, Result};
use serde::{Deserialize, Serialize};
use tracing::{debug, trace};

/// An OBD-II Parameter Identifier (PID) byte used in Mode 01/02 requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Pid(pub u8);

impl Pid {
    /// Calculated engine load (0–100 %).
    pub const ENGINE_LOAD: Pid = Pid(0x04);
    /// Engine coolant temperature (−40 to +215 °C).
    pub const COOLANT_TEMP: Pid = Pid(0x05);
    /// Short-term fuel trim, bank 1 (−100 to +99.2 %).
    pub const SHORT_FUEL_TRIM_B1: Pid = Pid(0x06);
    /// Long-term fuel trim, bank 1 (−100 to +99.2 %).
    pub const LONG_FUEL_TRIM_B1: Pid = Pid(0x07);
    /// Short-term fuel trim, bank 2 (−100 to +99.2 %).
    pub const SHORT_FUEL_TRIM_B2: Pid = Pid(0x08);
    /// Long-term fuel trim, bank 2 (−100 to +99.2 %).
    pub const LONG_FUEL_TRIM_B2: Pid = Pid(0x09);
    /// Engine speed (0–16 383.75 RPM).
    pub const ENGINE_RPM: Pid = Pid(0x0C);
    /// Vehicle speed (0–255 km/h).
    pub const VEHICLE_SPEED: Pid = Pid(0x0D);
    /// Ignition timing advance relative to TDC (−64 to +63.5 °).
    pub const TIMING_ADVANCE: Pid = Pid(0x0E);
    /// Intake air temperature (−40 to +215 °C).
    pub const INTAKE_TEMP: Pid = Pid(0x0F);
    /// Mass air-flow rate (0–655.35 g/s).
    pub const MAF_RATE: Pid = Pid(0x10);
    /// Absolute throttle position (0–100 %).
    pub const THROTTLE_POS: Pid = Pid(0x11);
    /// Oxygen sensors present (bitmask).
    pub const O2_SENSORS_PRESENT: Pid = Pid(0x13);
    /// O2 sensor voltage — bank 1, sensor 1 (0–1.275 V).
    pub const O2_B1S1_VOLTAGE: Pid = Pid(0x14);
    /// O2 sensor voltage — bank 1, sensor 2 (0–1.275 V).
    pub const O2_B1S2_VOLTAGE: Pid = Pid(0x15);
    /// Commanded EGR valve position (0–100 %).
    pub const EGR_COMMANDED: Pid = Pid(0x2C);
    /// EGR error (−100 to +99.2 %).
    pub const EGR_ERROR: Pid = Pid(0x2D);
    /// Fuel tank level input (0–100 %).
    pub const FUEL_TANK_LEVEL: Pid = Pid(0x2F);
    /// Control module supply voltage (0–65.535 V).
    pub const CONTROL_MODULE_VOLTAGE: Pid = Pid(0x42);
    /// Commanded equivalence ratio (0–2).
    pub const FUEL_AIR_EQUIV_RATIO: Pid = Pid(0x44);
    /// Ambient air temperature (−40 to +215 °C).
    pub const AMBIENT_TEMP: Pid = Pid(0x46);
    /// Time run with MIL on (minutes).
    pub const RUNTIME_MIL_ON: Pid = Pid(0x4D);
    /// Time since diagnostic trouble codes were cleared (minutes).
    pub const RUNTIME_SINCE_CLEAR: Pid = Pid(0x4E);
    /// Relative throttle position (0–100 %).
    pub const REL_THROTTLE_POS: Pid = Pid(0x5A);
    /// Engine oil temperature (−40 to +215 °C).
    pub const ENGINE_OIL_TEMP: Pid = Pid(0x5C);
    /// Engine fuel rate (0–3 276.75 L/h).
    pub const ENGINE_FUEL_RATE: Pid = Pid(0x5E);
    /// Driver's demand engine torque (−125 to +130 %).
    pub const DRIVER_DEMAND_TORQUE: Pid = Pid(0x61);
    /// Actual engine torque (−125 to +130 %).
    pub const ACTUAL_ENGINE_TORQUE: Pid = Pid(0x62);
}

impl From<u8> for Pid {
    fn from(value: u8) -> Self {
        Pid(value)
    }
}

/// A decoded Diagnostic Trouble Code.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Dtc {
    /// Five-character DTC string in the form `P0300` / `C0001` / `B0001` / `U0100`.
    pub code: String,
    /// Human-readable description derived from the code.
    pub description: String,
}

impl Dtc {
    /// Decodes a two-byte DTC payload from an OBD-II response into a `Dtc`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != 2 {
            return Err(Error::invalid_data("DTC must be 2 bytes"));
        }

        let first_byte = bytes[0];
        let second_byte = bytes[1];

        let prefix = match (first_byte & 0xC0) >> 6 {
            0 => "P",
            1 => "C",
            2 => "B",
            3 => "U",
            _ => unreachable!(),
        };

        let first_digit = (first_byte & 0x30) >> 4;
        let second_digit = first_byte & 0x0F;
        let third_fourth_digits = second_byte;

        let code = format!(
            "{}{:X}{:X}{:02X}",
            prefix, first_digit, second_digit, third_fourth_digits
        );
        let description = crate::protocol::dtc_catalog::description_or_generic(&code);

        Ok(Dtc { code, description })
    }
}

/// A decoded OBD-II PID measurement with optional engineering-unit interpretation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PidValue {
    /// The PID that was queried.
    pub pid: Pid,
    /// The raw bytes returned by the ECU.
    pub raw_value: Vec<u8>,
    /// The scaled, physical-unit value (e.g. RPM, °C, %) if interpretation is defined.
    pub interpreted_value: Option<f64>,
    /// The engineering unit string (e.g. `"RPM"`, `"°C"`, `"%"`).
    pub unit: Option<String>,
}

impl PidValue {
    /// Constructs a `PidValue` by interpreting `raw_value` for the given `pid`.
    pub fn new(pid: Pid, raw_value: Vec<u8>) -> Self {
        let (interpreted_value, unit) = Self::interpret_value(pid, &raw_value);
        Self {
            pid,
            raw_value,
            interpreted_value,
            unit,
        }
    }

    fn interpret_value(pid: Pid, raw_value: &[u8]) -> (Option<f64>, Option<String>) {
        match pid {
            Pid::ENGINE_LOAD | Pid::FUEL_TANK_LEVEL => {
                if !raw_value.is_empty() {
                    let value = (raw_value[0] as f64 * 100.0) / 255.0;
                    (Some(value), Some("%".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::COOLANT_TEMP | Pid::INTAKE_TEMP | Pid::AMBIENT_TEMP | Pid::ENGINE_OIL_TEMP => {
                if !raw_value.is_empty() {
                    let value = raw_value[0] as f64 - 40.0;
                    (Some(value), Some("°C".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::SHORT_FUEL_TRIM_B1
            | Pid::LONG_FUEL_TRIM_B1
            | Pid::SHORT_FUEL_TRIM_B2
            | Pid::LONG_FUEL_TRIM_B2
            | Pid::EGR_ERROR => {
                if !raw_value.is_empty() {
                    let value = (raw_value[0] as f64 - 128.0) * 100.0 / 128.0;
                    (Some(value), Some("%".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::ENGINE_RPM => {
                if raw_value.len() >= 2 {
                    let value = ((raw_value[0] as u16) << 8 | raw_value[1] as u16) as f64 / 4.0;
                    (Some(value), Some("rpm".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::VEHICLE_SPEED => {
                if !raw_value.is_empty() {
                    let value = raw_value[0] as f64;
                    (Some(value), Some("km/h".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::TIMING_ADVANCE => {
                if !raw_value.is_empty() {
                    let value = raw_value[0] as f64 / 2.0 - 64.0;
                    (Some(value), Some("°".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::THROTTLE_POS | Pid::REL_THROTTLE_POS | Pid::EGR_COMMANDED => {
                if !raw_value.is_empty() {
                    let value = (raw_value[0] as f64 * 100.0) / 255.0;
                    (Some(value), Some("%".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::O2_SENSORS_PRESENT => {
                if !raw_value.is_empty() {
                    (Some(raw_value[0] as f64), None)
                } else {
                    (None, None)
                }
            }
            Pid::O2_B1S1_VOLTAGE | Pid::O2_B1S2_VOLTAGE => {
                if raw_value.len() >= 2 {
                    let voltage = raw_value[0] as f64 * 0.005;
                    (Some(voltage), Some("V".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::MAF_RATE => {
                if raw_value.len() >= 2 {
                    let value = ((raw_value[0] as u16) << 8 | raw_value[1] as u16) as f64 / 100.0;
                    (Some(value), Some("g/s".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::FUEL_AIR_EQUIV_RATIO => {
                if raw_value.len() >= 4 {
                    let value =
                        ((raw_value[0] as u32) << 8 | raw_value[1] as u32) as f64 * 2.0 / 65536.0;
                    (Some(value), Some("λ".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::CONTROL_MODULE_VOLTAGE => {
                if raw_value.len() >= 2 {
                    let value = ((raw_value[0] as u16) << 8 | raw_value[1] as u16) as f64 / 1000.0;
                    (Some(value), Some("V".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::RUNTIME_MIL_ON | Pid::RUNTIME_SINCE_CLEAR => {
                if raw_value.len() >= 2 {
                    let value = ((raw_value[0] as u16) << 8 | raw_value[1] as u16) as f64;
                    (Some(value), Some("min".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::ENGINE_FUEL_RATE => {
                if raw_value.len() >= 2 {
                    let value = ((raw_value[0] as u16) << 8 | raw_value[1] as u16) as f64 * 0.05;
                    (Some(value), Some("L/h".to_string()))
                } else {
                    (None, None)
                }
            }
            Pid::DRIVER_DEMAND_TORQUE | Pid::ACTUAL_ENGINE_TORQUE => {
                if !raw_value.is_empty() {
                    let value = raw_value[0] as f64 - 125.0;
                    (Some(value), Some("%".to_string()))
                } else {
                    (None, None)
                }
            }
            _ => (None, None),
        }
    }
}

/// One on-board monitoring test result (Mode 06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorTestResult {
    /// Test identifier within the monitor.
    pub tid: u8,
    /// Unit and scaling code for the test value (SAE J1979 unit table).
    pub unit: u8,
    /// Measured test value.
    pub value: u16,
    /// Minimum legal limit (`0xFFFF` = not reported).
    pub min: Option<u16>,
    /// Maximum legal limit (`0xFFFF` = not reported).
    pub max: Option<u16>,
}

/// One O2 sensor reading (Mode 05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct O2SensorReading {
    /// The requested sensor number (1-based).
    pub sensor: u8,
    /// Rich/lean sensor voltage in volts.
    pub voltage: f64,
    /// Short-term fuel trim in percent.
    pub trim: f64,
}

/// Low-level J1979 (OBD-II) protocol driver.
pub struct J1979<'a, T: IsoTpTransport> {
    transport: &'a mut T,
}

impl<'a, T: IsoTpTransport> J1979<'a, T> {
    /// Wraps an existing transport in a new `J1979` driver instance.
    pub fn new(transport: &'a mut T) -> Self {
        Self { transport }
    }

    /// Requests live Mode 01 data for `pids` from the ECU at `response_id`.
    ///
    /// The request is sent physically to `request_id` so only the addressed ECU
    /// answers; functional broadcast via `0x7DF` would make several ECUs collide
    /// on the bus during a multi-frame response.
    pub async fn read_live_data(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        pids: &[Pid],
    ) -> Result<Vec<PidValue>> {
        if pids.is_empty() {
            return Err(Error::invalid_data("No PIDs requested"));
        }
        for pid in pids {
            self.pid_data_length(*pid)?;
        }

        let mut request = vec![0x01];
        for pid in pids {
            request.push(pid.0);
        }

        trace!("Reading live data for PIDs: {:?}", pids);

        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        self.parse_mode_01_response(&response, pids)
    }

    /// Reads stored (confirmed) DTCs via Mode 03 from the ECU at `response_id`.
    pub async fn read_stored_dtcs(
        &mut self,
        request_id: CanId,
        response_id: CanId,
    ) -> Result<Vec<Dtc>> {
        debug!("Reading stored DTCs");

        let request = vec![0x03];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        self.parse_dtc_response(0x03, &response)
    }

    /// Sends Mode 04 to clear all DTCs from the module.
    pub async fn clear_dtcs(&mut self, request_id: CanId, response_id: CanId) -> Result<()> {
        debug!("Clearing DTCs");

        let request = vec![0x04];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if !response.is_empty() && response[0] == 0x44 {
            debug!("DTCs cleared successfully");
            Ok(())
        } else {
            Err(Error::protocol("Failed to clear DTCs"))
        }
    }

    /// Reads pending (not yet confirmed) DTCs via Mode 07.
    pub async fn read_pending_dtcs(
        &mut self,
        request_id: CanId,
        response_id: CanId,
    ) -> Result<Vec<Dtc>> {
        debug!("Reading pending DTCs");

        let request = vec![0x07];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        self.parse_dtc_response(0x07, &response)
    }

    /// Reads the Vehicle Identification Number via Mode 09 PID 02.
    pub async fn read_vin(&mut self, request_id: CanId, response_id: CanId) -> Result<String> {
        debug!("Reading VIN");

        let request = vec![0x09, 0x02];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x09, &response));
        }

        if response.len() >= 3 && response[0] == 0x49 && response[1] == 0x02 {
            let vin_bytes = &response[3..];
            if vin_bytes.len() > 17 {
                return Err(Error::invalid_data(format!(
                    "VIN response is {} bytes, maximum is 17",
                    vin_bytes.len()
                )));
            }
            let vin = String::from_utf8(vin_bytes.to_vec())
                .map_err(|_| Error::invalid_data("Invalid VIN encoding"))?;
            debug!("VIN: {}", vin);
            Ok(vin.trim_end_matches('\0').to_string())
        } else {
            Err(Error::protocol("Invalid VIN response"))
        }
    }

    /// Reads permanent DTCs via Mode 0A (cannot be cleared by Mode 04).
    pub async fn read_permanent_dtcs(
        &mut self,
        request_id: CanId,
        response_id: CanId,
    ) -> Result<Vec<Dtc>> {
        debug!("Reading permanent DTCs");

        let request = vec![0x0A];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        self.parse_dtc_response(0x0A, &response)
    }

    /// Reads a freeze frame (Mode 02) snapshot for `pid` from the ECU at `response_id`.
    ///
    /// Freeze frames capture the conditions present when a DTC was confirmed.
    pub async fn read_freeze_frame(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        pid: Pid,
    ) -> Result<PidValue> {
        self.pid_data_length(pid)?;
        debug!("Reading freeze frame PID {:#04X}", pid.0);

        let request = vec![0x02, pid.0];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x02, &response));
        }
        if response.len() < 3 || response[0] != 0x42 || response[1] != pid.0 {
            return Err(Error::invalid_data(format!(
                "Invalid Mode 02 response for PID {:#04X}",
                pid.0
            )));
        }

        let length = self.pid_data_length(pid)?;
        if response.len() < 2 + length {
            return Err(Error::invalid_data(format!(
                "Mode 02 response truncated for PID {:#04X}",
                pid.0
            )));
        }

        Ok(PidValue::new(pid, response[2..2 + length].to_vec()))
    }

    /// Reads one O2 sensor monitoring result (Mode 05) from the ECU at `response_id`.
    pub async fn read_o2_sensor(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        sensor: u8,
    ) -> Result<O2SensorReading> {
        if !(1..=8).contains(&sensor) {
            return Err(Error::invalid_data(format!(
                "O2 sensor number must be 1-8 (got {sensor})"
            )));
        }
        debug!("Reading O2 sensor {} monitoring data", sensor);

        let request = vec![0x05, sensor];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x05, &response));
        }
        if response.len() < 5 || response[0] != 0x45 || response[1] != sensor {
            return Err(Error::invalid_data(format!(
                "Invalid Mode 05 response for sensor {sensor}"
            )));
        }

        let voltage_mv = ((response[2] as u16) << 8) | response[3] as u16;
        let trim = (response[4] as f64 - 128.0) * 100.0 / 128.0;
        Ok(O2SensorReading {
            sensor,
            voltage: voltage_mv as f64 / 1000.0,
            trim,
        })
    }

    /// Reads on-board monitoring test results (Mode 06) for `mid` from the ECU at `response_id`.
    pub async fn read_monitoring_results(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        mid: u8,
    ) -> Result<Vec<MonitorTestResult>> {
        debug!("Reading monitoring test results for MID {:#04X}", mid);

        let request = vec![0x06, mid];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x06, &response));
        }
        if response.len() < 2 || response[0] != 0x46 || response[1] != mid {
            return Err(Error::invalid_data(format!(
                "Invalid Mode 06 response for MID {:#04X}",
                mid
            )));
        }

        let mut results = Vec::new();
        let mut offset = 2;
        while offset + 8 <= response.len() {
            let min = u16::from_be_bytes([response[offset + 4], response[offset + 5]]);
            let max = u16::from_be_bytes([response[offset + 6], response[offset + 7]]);
            results.push(MonitorTestResult {
                tid: response[offset],
                unit: response[offset + 1],
                value: u16::from_be_bytes([response[offset + 2], response[offset + 3]]),
                min: (min != 0xFFFF).then_some(min),
                max: (max != 0xFFFF).then_some(max),
            });
            offset += 8;
        }

        if results.is_empty() {
            return Err(Error::invalid_data(format!(
                "Mode 06 response for MID {:#04X} carries no test results",
                mid
            )));
        }
        Ok(results)
    }

    /// Requests an on-board control operation (Mode 08) from the ECU at `response_id`.
    ///
    /// Control operations make the vehicle actuate hardware; callers must ensure
    /// the vehicle is in a safe state before invoking this.
    pub async fn control_operation(
        &mut self,
        request_id: CanId,
        response_id: CanId,
        tid: u8,
        data: &[u8],
    ) -> Result<()> {
        debug!("Requesting control operation TID {:#04X}", tid);

        let mut request = vec![0x08, tid];
        request.extend_from_slice(data);
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x08, &response));
        }
        if response.len() < 2 || response[0] != 0x48 || response[1] != tid {
            return Err(Error::invalid_data(format!(
                "Invalid Mode 08 response for TID {:#04X}",
                tid
            )));
        }
        Ok(())
    }

    /// Reads calibration identifiers (Mode 09 PID 04) from the ECU at `response_id`.
    pub async fn read_calibration_ids(
        &mut self,
        request_id: CanId,
        response_id: CanId,
    ) -> Result<Vec<String>> {
        debug!("Reading calibration identifiers");

        let request = vec![0x09, 0x04];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x09, &response));
        }
        if response.len() < 3 || response[0] != 0x49 || response[1] != 0x04 {
            return Err(Error::invalid_data("Invalid Mode 09 04 response"));
        }

        let count = response[2] as usize;
        let records = parse_mode_09_records(&response[3..], count, 16)?;
        let ids = records
            .into_iter()
            .map(|bytes| {
                String::from_utf8(bytes)
                    .map_err(|_| Error::invalid_data("Calibration ID is not valid ASCII"))
                    .map(|s| s.trim_end_matches('\0').trim().to_string())
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(ids)
    }

    /// Reads calibration verification numbers (Mode 09 PID 06) from the ECU at `response_id`.
    pub async fn read_cvns(
        &mut self,
        request_id: CanId,
        response_id: CanId,
    ) -> Result<Vec<String>> {
        debug!("Reading calibration verification numbers");

        let request = vec![0x09, 0x06];
        let response = self
            .transport
            .request_response(request_id, response_id, &request)
            .await?;

        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x09, &response));
        }
        if response.len() < 3 || response[0] != 0x49 || response[1] != 0x06 {
            return Err(Error::invalid_data("Invalid Mode 09 06 response"));
        }

        let count = response[2] as usize;
        let records = parse_mode_09_records(&response[3..], count, 4)?;
        Ok(records.into_iter().map(hex::encode_upper).collect())
    }

    fn parse_mode_01_response(&self, response: &[u8], pids: &[Pid]) -> Result<Vec<PidValue>> {
        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(0x01, response));
        }
        if response.len() < 2 || response[0] != 0x41 {
            return Err(Error::protocol("Invalid Mode 01 response"));
        }

        let mut values = Vec::new();
        let mut offset = 1;

        for &pid in pids {
            if offset >= response.len() {
                break;
            }

            if response[offset] == pid.0 {
                offset += 1;
                let data_length = self.pid_data_length(pid)?;

                if offset + data_length <= response.len() {
                    let raw_value = response[offset..offset + data_length].to_vec();
                    values.push(PidValue::new(pid, raw_value));
                    offset += data_length;
                } else {
                    return Err(Error::invalid_data(format!(
                        "Mode 01 response truncated for PID {:#04X}",
                        pid.0
                    )));
                }
            } else {
                return Err(Error::invalid_data(format!(
                    "ECU returned unexpected PID {:#04X} instead of {:#04X}",
                    response[offset], pid.0
                )));
            }
        }

        Ok(values)
    }

    fn parse_dtc_response(&self, service: u8, response: &[u8]) -> Result<Vec<Dtc>> {
        if response.len() >= 3 && response[0] == 0x7F {
            return Err(self.negative_response_error(service, response));
        }
        if response.len() < 2 || response[0] != service + 0x40 {
            return Err(Error::protocol("Invalid DTC response"));
        }

        let num_dtcs = response[1] as usize;
        if num_dtcs > (response.len().saturating_sub(2)) / 2 {
            return Err(Error::invalid_data(format!(
                "DTC response declares {num_dtcs} codes but carries only {} bytes of data",
                response.len().saturating_sub(2)
            )));
        }

        let mut dtcs = Vec::new();

        let mut offset = 2;
        for _ in 0..num_dtcs {
            if offset + 2 <= response.len() {
                let dtc_bytes = &response[offset..offset + 2];
                if let Ok(dtc) = Dtc::from_bytes(dtc_bytes) {
                    dtcs.push(dtc);
                }
                offset += 2;
            }
        }

        Ok(dtcs)
    }

    fn negative_response_error(&self, service: u8, response: &[u8]) -> Error {
        if response.len() >= 3 {
            let nrc = response[2];
            let description = match nrc {
                0x10 => "General reject",
                0x11 => "Service not supported",
                0x12 => "Sub-function not supported",
                0x13 => "Incorrect message length or invalid format",
                0x21 => "Busy repeat request",
                0x22 => "Conditions not correct",
                0x31 => "Request out of range",
                _ => "Unknown error code",
            };
            Error::UdsNegativeResponse {
                service,
                code: nrc,
                description: description.to_string(),
            }
        } else {
            Error::protocol("Invalid negative response format")
        }
    }

    fn pid_data_length(&self, pid: Pid) -> Result<usize> {
        match pid {
            Pid::ENGINE_LOAD
            | Pid::COOLANT_TEMP
            | Pid::VEHICLE_SPEED
            | Pid::INTAKE_TEMP
            | Pid::THROTTLE_POS
            | Pid::FUEL_TANK_LEVEL
            | Pid::AMBIENT_TEMP
            | Pid::ENGINE_OIL_TEMP
            | Pid::SHORT_FUEL_TRIM_B1
            | Pid::LONG_FUEL_TRIM_B1
            | Pid::SHORT_FUEL_TRIM_B2
            | Pid::LONG_FUEL_TRIM_B2
            | Pid::TIMING_ADVANCE
            | Pid::O2_SENSORS_PRESENT
            | Pid::EGR_COMMANDED
            | Pid::EGR_ERROR
            | Pid::REL_THROTTLE_POS
            | Pid::DRIVER_DEMAND_TORQUE
            | Pid::ACTUAL_ENGINE_TORQUE => Ok(1),

            Pid::ENGINE_RPM
            | Pid::MAF_RATE
            | Pid::CONTROL_MODULE_VOLTAGE
            | Pid::O2_B1S1_VOLTAGE
            | Pid::O2_B1S2_VOLTAGE
            | Pid::RUNTIME_MIL_ON
            | Pid::RUNTIME_SINCE_CLEAR
            | Pid::ENGINE_FUEL_RATE => Ok(2),

            Pid::FUEL_AIR_EQUIV_RATIO => Ok(4),

            _ => Err(Error::invalid_data(format!(
                "PID {:#04X} has no known data length; refusing to parse",
                pid.0
            ))),
        }
    }
}

/// Parses `count` fixed-width records out of a Mode 09 payload.
fn parse_mode_09_records(payload: &[u8], count: usize, record_len: usize) -> Result<Vec<Vec<u8>>> {
    let needed = count * record_len;
    if payload.len() < needed {
        return Err(Error::invalid_data(format!(
            "Mode 09 response declares {count} records but carries only {} of {} needed bytes",
            payload.len(),
            needed
        )));
    }
    Ok((0..count)
        .map(|i| payload[i * record_len..(i + 1) * record_len].to_vec())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CanBus, Error};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    type RequestLog = Arc<Mutex<Vec<(CanId, CanId, Vec<u8>)>>>;

    #[derive(Default)]
    struct MockTransport {
        requests: RequestLog,
        response: Vec<u8>,
    }

    impl MockTransport {
        fn responding_with(response: Vec<u8>) -> Self {
            Self {
                response,
                ..MockTransport::default()
            }
        }

        fn last_request(&self) -> (CanId, CanId, Vec<u8>) {
            self.requests.lock().unwrap().last().cloned().unwrap()
        }
    }

    #[async_trait]
    impl IsoTpTransport for MockTransport {
        async fn send(&mut self, request_id: CanId, response_id: CanId, data: &[u8]) -> Result<()> {
            self.requests
                .lock()
                .unwrap()
                .push((request_id, response_id, data.to_vec()));
            Ok(())
        }

        async fn receive(&mut self, _request_id: CanId, _response_id: CanId) -> Result<Vec<u8>> {
            Ok(self.response.clone())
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

        async fn set_timeout(&mut self, _timeout: std::time::Duration) {}

        async fn set_can_bus(&mut self, _bus: CanBus) -> Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn uses_physical_request_id_for_pcm() {
        let mut transport = MockTransport::responding_with(vec![0x41, 0x0C, 0x12, 0x34]);
        let mut j1979 = J1979::new(&mut transport);

        j1979
            .read_live_data(CanId::new(0x7E0), CanId::new(0x7E8), &[Pid::ENGINE_RPM])
            .await
            .unwrap();

        let (request_id, _, payload) = transport.last_request();
        assert_eq!(request_id, CanId::new(0x7E0), "physical request, not 7DF");
        assert_eq!(payload, vec![0x01, 0x0C]);
    }

    #[tokio::test]
    async fn rejects_unknown_pid_before_sending() {
        let mut transport = MockTransport::default();
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_live_data(CanId::new(0x7E0), CanId::new(0x7E8), &[Pid(0xAB)])
            .await
            .unwrap_err();

        assert!(matches!(err, Error::InvalidData { .. }));
        assert!(transport.requests.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_unexpected_pid_in_response() {
        let mut transport = MockTransport::responding_with(vec![0x41, 0x0D, 0x50]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_live_data(CanId::new(0x7E0), CanId::new(0x7E8), &[Pid::ENGINE_RPM])
            .await
            .unwrap_err();

        assert!(matches!(err, Error::InvalidData { .. }));
        assert!(err.to_string().contains("unexpected PID 0x0D"));
    }

    #[tokio::test]
    async fn rejects_truncated_pid_data() {
        let mut transport = MockTransport::responding_with(vec![0x41, 0x0C, 0x12]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_live_data(CanId::new(0x7E0), CanId::new(0x7E8), &[Pid::ENGINE_RPM])
            .await
            .unwrap_err();

        assert!(err.to_string().contains("truncated"));
    }

    #[tokio::test]
    async fn parses_known_pid_response() {
        let mut transport =
            MockTransport::responding_with(vec![0x41, 0x0C, 0x12, 0x34, 0x05, 0x64]);
        let mut j1979 = J1979::new(&mut transport);

        let values = j1979
            .read_live_data(
                CanId::new(0x7E0),
                CanId::new(0x7E8),
                &[Pid::ENGINE_RPM, Pid::COOLANT_TEMP],
            )
            .await
            .unwrap();

        assert_eq!(values.len(), 2);
        assert_eq!(values[0].interpreted_value, Some(1165.0));
        assert_eq!(values[1].interpreted_value, Some(60.0));
    }

    #[tokio::test]
    async fn surfaces_negative_response_for_dtcs() {
        let mut transport = MockTransport::responding_with(vec![0x7F, 0x03, 0x11]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_stored_dtcs(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap_err();

        match err {
            Error::UdsNegativeResponse { service, code, .. } => {
                assert_eq!(service, 0x03);
                assert_eq!(code, 0x11);
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[tokio::test]
    async fn rejects_dtc_count_beyond_payload() {
        let mut transport = MockTransport::responding_with(vec![0x43, 0x05, 0x01, 0x00]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_stored_dtcs(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap_err();

        assert!(err.to_string().contains("declares 5 codes"));
    }

    #[tokio::test]
    async fn rejects_oversized_vin_response() {
        let mut transport = MockTransport::responding_with(vec![
            0x49, 0x02, 0x01, b'V', b'I', b'N', b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7',
            b'8', b'9', b'A', b'B', b'C', b'D', b'E',
        ]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_vin(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap_err();

        assert!(err.to_string().contains("maximum is 17"));
    }

    #[tokio::test]
    async fn reads_vin_from_physical_request() {
        let vin: Vec<u8> = b"1FA6P8TH5H5123456".to_vec();
        let mut response = vec![0x49, 0x02, 0x01];
        response.extend_from_slice(&vin);
        let mut transport = MockTransport::responding_with(response);
        let mut j1979 = J1979::new(&mut transport);

        let vin = j1979
            .read_vin(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap();

        assert_eq!(vin, "1FA6P8TH5H5123456");
        assert_eq!(transport.last_request().0, CanId::new(0x7E0));
    }
    #[tokio::test]
    async fn reads_freeze_frame() {
        let mut transport =
            MockTransport::responding_with(vec![0x42, 0x0C, 0x0F, 0xA0, 0x05, 0x64]);
        let mut j1979 = J1979::new(&mut transport);

        let value = j1979
            .read_freeze_frame(CanId::new(0x7E0), CanId::new(0x7E8), Pid::ENGINE_RPM)
            .await
            .unwrap();

        assert_eq!(value.pid, Pid::ENGINE_RPM);
        assert_eq!(value.interpreted_value, Some(1000.0));
        let (request_id, _, payload) = transport.last_request();
        assert_eq!(
            (request_id, payload.as_slice()),
            (CanId::new(0x7E0), [0x02, 0x0C].as_slice())
        );
    }

    #[tokio::test]
    async fn rejects_invalid_freeze_frame_response() {
        let mut transport = MockTransport::responding_with(vec![0x42, 0x0D, 0x50]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_freeze_frame(CanId::new(0x7E0), CanId::new(0x7E8), Pid::ENGINE_RPM)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Invalid Mode 02"));
    }

    #[tokio::test]
    async fn reads_o2_sensor_monitoring() {
        let mut transport = MockTransport::responding_with(vec![0x45, 0x01, 0x01, 0xF4, 0x80]);
        let mut j1979 = J1979::new(&mut transport);

        let reading = j1979
            .read_o2_sensor(CanId::new(0x7E0), CanId::new(0x7E8), 1)
            .await
            .unwrap();

        assert_eq!(reading.sensor, 1);
        assert_eq!(reading.voltage, 0.5);
        assert_eq!(reading.trim, 0.0);
    }

    #[tokio::test]
    async fn rejects_o2_sensor_out_of_range() {
        let mut transport = MockTransport::default();
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_o2_sensor(CanId::new(0x7E0), CanId::new(0x7E8), 9)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("1-8"));
    }

    #[tokio::test]
    async fn reads_monitoring_test_results() {
        let mut transport = MockTransport::responding_with(vec![
            0x46, 0x21, 0x01, 0x02, 0x03, 0xE8, 0xFF, 0xFF, 0x05, 0xDC, 0x02, 0x02, 0x00, 0x64,
            0xFF, 0xFF, 0x07, 0xD0,
        ]);
        let mut j1979 = J1979::new(&mut transport);

        let results = j1979
            .read_monitoring_results(CanId::new(0x7E0), CanId::new(0x7E8), 0x21)
            .await
            .unwrap();

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].tid, 0x01);
        assert_eq!(results[0].unit, 0x02);
        assert_eq!(results[0].value, 1000);
        assert_eq!(results[0].min, None, "0xFFFF means not reported");
        assert_eq!(results[0].max, Some(1500));
        assert_eq!(results[1].value, 100);
        assert_eq!(results[1].max, Some(2000));
    }

    #[tokio::test]
    async fn rejects_monitoring_response_without_results() {
        let mut transport = MockTransport::responding_with(vec![0x46, 0x21]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_monitoring_results(CanId::new(0x7E0), CanId::new(0x7E8), 0x21)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("no test results"));
    }

    #[tokio::test]
    async fn control_operation_confirms_tid_echo() {
        let mut transport = MockTransport::responding_with(vec![0x48, 0x01]);
        let mut j1979 = J1979::new(&mut transport);

        j1979
            .control_operation(CanId::new(0x7E0), CanId::new(0x7E8), 0x01, &[0x02])
            .await
            .unwrap();

        assert_eq!(
            transport.last_request().2,
            vec![0x08, 0x01, 0x02],
            "TID and control data must be sent"
        );
    }

    #[tokio::test]
    async fn control_operation_rejects_tid_mismatch() {
        let mut transport = MockTransport::responding_with(vec![0x48, 0x02]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .control_operation(CanId::new(0x7E0), CanId::new(0x7E8), 0x01, &[])
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Invalid Mode 08"));
    }

    #[tokio::test]
    async fn reads_calibration_ids() {
        let mut calid = b"FORD-KR3T-14C204".to_vec();
        calid.resize(16, 0);
        let mut response = vec![0x49, 0x04, 0x01];
        response.extend_from_slice(&calid);
        let mut transport = MockTransport::responding_with(response);
        let mut j1979 = J1979::new(&mut transport);

        let ids = j1979
            .read_calibration_ids(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap();

        assert_eq!(ids, vec!["FORD-KR3T-14C204"]);
    }

    #[tokio::test]
    async fn rejects_calid_count_beyond_payload() {
        let mut transport = MockTransport::responding_with(vec![0x49, 0x04, 0x02, 1, 2, 3]);
        let mut j1979 = J1979::new(&mut transport);

        let err = j1979
            .read_calibration_ids(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("declares 2 records"));
    }

    #[tokio::test]
    async fn reads_cvns() {
        let mut transport =
            MockTransport::responding_with(vec![0x49, 0x06, 0x01, 0xDE, 0xAD, 0xBE, 0xEF]);
        let mut j1979 = J1979::new(&mut transport);

        let cvns = j1979
            .read_cvns(CanId::new(0x7E0), CanId::new(0x7E8))
            .await
            .unwrap();

        assert_eq!(cvns, vec!["DEADBEEF"]);
    }
}
