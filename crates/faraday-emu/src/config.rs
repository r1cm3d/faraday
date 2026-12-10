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
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            vin: DEFAULT_VIN.to_string(),
            rpm: DEFAULT_RPM,
            voltage: DEFAULT_VOLTAGE,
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
        Ok(())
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
