//! Scenario configuration for the simulated ECU.
//!
//! A scenario file is YAML (JSON is accepted too, since it is a YAML subset)
//! describing the values the emulator should report. Command-line flags take
//! precedence over values loaded from a scenario file.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::Path;

/// Default VIN reported by the simulated PCM.
pub const DEFAULT_VIN: &str = "1FA6P8TH5H5123456";
/// Default base idle RPM reported by the simulated PCM.
pub const DEFAULT_RPM: f64 = 800.0;
/// Default base battery voltage reported by the simulated PCM.
pub const DEFAULT_VOLTAGE: f64 = 14.1;

/// Values the emulator reports for VIN, idle RPM, and battery voltage.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SimConfig {
    /// 17-character VIN returned by J1979 mode 09 and UDS DID `0xF190`.
    pub vin: String,
    /// Base idle RPM, jittered per reading by the emulator.
    pub rpm: f64,
    /// Base battery voltage in volts, jittered per reading by the emulator.
    pub voltage: f64,
    /// DTC codes (e.g. `U0100`) returned by J1979 mode 03; empty means no codes.
    pub stored_dtcs: Vec<String>,
    /// Flip one byte of the first read after a write to exercise rollback paths.
    pub mangle_write_readback: bool,
    /// Refuse one write attempt after the first N successful ones, then accept writes
    /// again (models a transient conditionsNotCorrect refusal; recovery stays possible).
    pub fail_write_after: Option<usize>,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            vin: DEFAULT_VIN.to_string(),
            rpm: DEFAULT_RPM,
            voltage: DEFAULT_VOLTAGE,
            stored_dtcs: Vec::new(),
            mangle_write_readback: false,
            fail_write_after: None,
        }
    }
}

impl SimConfig {
    /// Loads and validates a scenario file.
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read scenario: {}", path.display()))?;
        let config: Self = serde_yaml::from_str(&content)
            .with_context(|| format!("failed to parse scenario: {}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    /// Checks that the configured values can be encoded on the wire.
    pub fn validate(&self) -> Result<()> {
        if self.vin.len() != 17 || !self.vin.is_ascii() {
            bail!(
                "scenario vin must be 17 ASCII characters (got {} characters)",
                self.vin.len()
            );
        }
        if !(0.0..=16383.75).contains(&self.rpm) {
            bail!("scenario rpm must be within 0..=16383.75");
        }
        if !(0.0..=65.535).contains(&self.voltage) {
            bail!("scenario voltage must be within 0..=65.535");
        }
        for dtc in &self.stored_dtcs {
            if !is_valid_dtc_code(dtc) {
                bail!(
                    "scenario stored_dtcs entry '{}' is not a valid DTC (expected e.g. P0300, U0100)",
                    dtc
                );
            }
        }
        Ok(())
    }
}

/// Checks a DTC code has the J2012-DA letter-and-hex shape Faraday can encode.
fn is_valid_dtc_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if bytes.len() != 5 {
        return false;
    }
    matches!(bytes[0], b'P' | b'C' | b'B' | b'U')
        && (b'0'..=b'3').contains(&bytes[1])
        && bytes[2..].iter().all(|b| b.is_ascii_hexdigit())
}

/// Encodes a DTC string such as `U0100` into its two on-the-wire bytes.
pub fn encode_dtc(code: &str) -> Option<[u8; 2]> {
    let bytes = code.as_bytes();
    if !is_valid_dtc_code(code) {
        return None;
    }
    let prefix = match bytes[0] {
        b'P' => 0u8,
        b'C' => 1,
        b'B' => 2,
        b'U' => 3,
        _ => return None,
    };
    let first = (prefix << 6) | ((bytes[1] - b'0') << 4) | hex_nibble(bytes[2])?;
    let second = (hex_nibble(bytes[3])? << 4) | hex_nibble(bytes[4])?;
    Some([first, second])
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        SimConfig::default().validate().unwrap();
    }

    #[test]
    fn partial_scenario_uses_defaults() {
        let config: SimConfig = serde_yaml::from_str("vin: \"3FA6P0H7XHR123456\"").unwrap();
        assert_eq!(config.vin, "3FA6P0H7XHR123456");
        assert_eq!(config.rpm, DEFAULT_RPM);
        assert_eq!(config.voltage, DEFAULT_VOLTAGE);
    }

    #[test]
    fn rejects_short_vin() {
        let config = SimConfig {
            vin: "TOOSHORT".to_string(),
            ..SimConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_out_of_range_voltage() {
        let config = SimConfig {
            voltage: 100.0,
            ..SimConfig::default()
        };
        assert!(config.validate().is_err());
    }
}
