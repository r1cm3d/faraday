//! Output formatting for CLI commands: text, JSON, and raw hex modes.

use faraday_asbuilt::{AsBuiltBlock, FeatureValue};
use faraday_core::protocol::j1979::{Dtc, PidValue};
use serde::Serialize;
use std::io::{self, Write};
use termcolor::{Color, ColorChoice, ColorSpec, StandardStream, WriteColor};

/// Selects the rendering used by data-bearing commands.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, clap::ValueEnum)]
pub enum OutputFormat {
    /// Human-readable coloured output (default).
    #[default]
    Text,
    /// Stable pretty-printed JSON for scripting.
    Json,
    /// Bare machine-parsable values (hex, one record per line).
    Raw,
}

/// Renders CLI command output as coloured text, JSON, or raw values.
pub struct OutputFormatter {
    stdout: StandardStream,
    format: OutputFormat,
}

impl OutputFormatter {
    /// Creates a new formatter rendering in `format`.
    pub fn new(format: OutputFormat) -> Self {
        Self {
            stdout: StandardStream::stdout(ColorChoice::Auto),
            format,
        }
    }

    /// Prints a list of DTCs, or a success message when the list is empty.
    pub fn print_dtcs(&mut self, dtcs: &[Dtc]) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!(
                "{}",
                serde_json::to_string_pretty(dtcs).expect("DTC JSON serializes")
            ),
            _ => self.print_dtcs_text(dtcs)?,
        }
        Ok(())
    }

    fn print_dtcs_text(&mut self, dtcs: &[Dtc]) -> io::Result<()> {
        if dtcs.is_empty() {
            self.print_success("No diagnostic trouble codes found")?;
            return Ok(());
        }

        self.print_header(&format!("Found {} DTC(s)", dtcs.len()))?;

        for dtc in dtcs {
            self.print_error(&format!("  {} - {}", dtc.code, dtc.description))?;
        }

        Ok(())
    }

    /// Prints a table of live PID values with engineering units where available.
    pub fn print_live_data(&mut self, values: &[PidValue]) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", serde_json::to_string_pretty(values)?),
            _ => {
                for value in values {
                    match (&value.interpreted_value, &value.unit) {
                        (Some(val), Some(unit)) => {
                            println!("PID {:02X}: {:.2} {}", value.pid.0, val, unit);
                        }
                        (Some(val), None) => {
                            println!("PID {:02X}: {:.2}", value.pid.0, val);
                        }
                        _ => {
                            println!(
                                "PID {:02X}: {} (raw)",
                                value.pid.0,
                                hex::encode(&value.raw_value)
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Prints the vehicle VIN string.
    pub fn print_vin(&mut self, vin: &str) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({ "vin": vin }))?
            ),
            OutputFormat::Raw => println!("{}", vin),
            OutputFormat::Text => self.print_info(&format!("VIN: {}", vin))?,
        }
        Ok(())
    }

    /// Prints a UDS DID value as uppercase hex.
    pub fn print_did_data(&mut self, module: &str, did: u16, data: &[u8]) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", did_data_json(module, did, data)),
            OutputFormat::Raw => println!("{}", did_data_raw(data)),
            OutputFormat::Text => println!("DID {:04X}: {}", did, hex::encode_upper(data)),
        }
        Ok(())
    }

    /// Prints all decoded blocks of a module.
    pub fn print_asbuilt_dump(
        &mut self,
        blocks: &[(AsBuiltBlock, Vec<FeatureValue>)],
    ) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", dump_json(blocks)),
            OutputFormat::Raw => {
                for (block, _) in blocks {
                    println!("{:04X}:{}", block.did, dump_raw_line(block));
                }
            }
            OutputFormat::Text => print!("{}", dump_yaml(blocks)),
        }
        Ok(())
    }

    /// Prints a single decoded as-built feature value.
    pub fn print_asbuilt_feature(&mut self, module: &str, fv: &FeatureValue) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", feature_json(module, fv)),
            OutputFormat::Raw => println!("{}", feature_raw(fv)),
            OutputFormat::Text => println!(
                "{}: {} (raw: {})",
                fv.feature.name, fv.interpreted_value, fv.raw_value
            ),
        }
        Ok(())
    }

    /// Prints collected ECU identification data.
    pub fn print_ecu_info(&mut self, info: &EcuInfoOutput) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", ecu_info_json(info)),
            OutputFormat::Raw => {
                println!("{}", info.software_number.as_deref().unwrap_or("-"));
                println!("{}", info.hardware_number.as_deref().unwrap_or("-"));
                println!("{}", info.supplier_id.as_deref().unwrap_or("-"));
                println!("{}", info.manufacturing_date.as_deref().unwrap_or("-"));
                println!("{}", info.serial_number.as_deref().unwrap_or("-"));
            }
            OutputFormat::Text => {
                self.print_header(&format!("ECU information: {}", info.module))?;
                println!(
                    "  Software number : {}",
                    info.software_number.as_deref().unwrap_or("N/A")
                );
                println!(
                    "  Hardware number : {}",
                    info.hardware_number.as_deref().unwrap_or("N/A")
                );
                println!(
                    "  Supplier        : {}",
                    info.supplier_id.as_deref().unwrap_or("N/A")
                );
                println!(
                    "  Manufactured    : {}",
                    info.manufacturing_date.as_deref().unwrap_or("N/A")
                );
                println!(
                    "  Serial number   : {}",
                    info.serial_number.as_deref().unwrap_or("N/A")
                );
            }
        }
        Ok(())
    }

    /// Prints the result of comparing a vehicle module against a snapshot.
    pub fn print_diff(&mut self, diff: &DiffOutput) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", diff_json(diff)),
            OutputFormat::Raw => {
                for block in &diff.blocks {
                    println!(
                        "{},{:04X},{}",
                        if block.changed { "CHANGED" } else { "SAME" },
                        block.did,
                        block.vehicle_hex
                    );
                }
            }
            OutputFormat::Text => {
                self.print_header(&format!(
                    "Diff for {:?} against snapshot {}",
                    diff.module, diff.snapshot
                ))?;
                for block in &diff.blocks {
                    if block.changed {
                        self.print_error(&format!(
                            "  {} ({:04X}): vehicle {} != snapshot {}",
                            block.id, block.did, block.vehicle_hex, block.snapshot_hex
                        ))?;
                        for feature in &block.features {
                            self.print_error(&format!(
                                "    {}: {} -> {}",
                                feature.name, feature.snapshot_value, feature.vehicle_value
                            ))?;
                        }
                    } else {
                        self.print_success(&format!(
                            "  {} ({:04X}) identical: {}",
                            block.id, block.did, block.vehicle_hex
                        ))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Prints a decoded feature listing for a module.
    pub fn print_feature_list(&mut self, features: &[FeatureListEntry]) -> io::Result<()> {
        match self.format {
            OutputFormat::Json => println!("{}", feature_list_json(features)),
            OutputFormat::Raw => {
                for feature in features {
                    println!("{}={:08X}", feature.name, feature.raw);
                }
            }
            OutputFormat::Text => {
                for feature in features {
                    println!(
                        "{}: {} (raw: {}, block {})",
                        feature.name, feature.value, feature.raw, feature.block
                    );
                }
            }
        }
        Ok(())
    }

    /// Prints a green success message prefixed with `✓`.
    pub fn print_success(&mut self, message: &str) -> io::Result<()> {
        self.stdout
            .set_color(ColorSpec::new().set_fg(Some(Color::Green)))?;
        writeln!(self.stdout, "✓ {}", message)?;
        self.stdout.reset()?;
        Ok(())
    }

    /// Prints a blue informational message prefixed with `ℹ`.
    pub fn print_info(&mut self, message: &str) -> io::Result<()> {
        self.stdout
            .set_color(ColorSpec::new().set_fg(Some(Color::Blue)))?;
        writeln!(self.stdout, "ℹ {}", message)?;
        self.stdout.reset()?;
        Ok(())
    }

    /// Prints a red error message prefixed with `✗`.
    pub fn print_error(&mut self, message: &str) -> io::Result<()> {
        self.stdout
            .set_color(ColorSpec::new().set_fg(Some(Color::Red)))?;
        writeln!(self.stdout, "✗ {}", message)?;
        self.stdout.reset()?;
        Ok(())
    }

    /// Prints a bold header line.
    pub fn print_header(&mut self, message: &str) -> io::Result<()> {
        self.stdout
            .set_color(ColorSpec::new().set_fg(Some(Color::White)).set_bold(true))?;
        writeln!(self.stdout, "{}", message)?;
        self.stdout.reset()?;
        Ok(())
    }
}

/// Serializable view of one DID read.
#[derive(Serialize)]
pub struct DidDataOutput<'a> {
    pub module: &'a str,
    pub did: String,
    pub data: String,
}

/// Builds the stable JSON document for a DID read.
pub fn did_data_json(module: &str, did: u16, data: &[u8]) -> String {
    let output = DidDataOutput {
        module,
        did: format!("{:04X}", did),
        data: hex::encode_upper(data),
    };
    serde_json::to_string_pretty(&output).expect("DID JSON serializes")
}

/// Builds the stable raw line for a DID read.
pub fn did_data_raw(data: &[u8]) -> String {
    hex::encode_upper(data)
}

#[derive(Serialize)]
struct DumpOutput {
    blocks: Vec<BlockOutput>,
}

#[derive(Serialize)]
struct BlockOutput {
    id: String,
    description: String,
    did: String,
    data: String,
    features: Vec<FeatureOutput>,
}

#[derive(Serialize)]
struct FeatureOutput {
    name: String,
    description: String,
    value: String,
    raw: u32,
}

fn dump_blocks(blocks: &[(AsBuiltBlock, Vec<FeatureValue>)]) -> Vec<BlockOutput> {
    blocks
        .iter()
        .map(|(block, features)| BlockOutput {
            id: block.id.to_string(),
            description: block.description.clone(),
            did: format!("0x{:04X}", block.did),
            data: hex::encode_upper(&block.data),
            features: features
                .iter()
                .map(|fv| FeatureOutput {
                    name: fv.feature.name.clone(),
                    description: fv.feature.description.clone(),
                    value: fv.interpreted_value.clone(),
                    raw: fv.raw_value,
                })
                .collect(),
        })
        .collect()
}

/// Builds the stable JSON document for an as-built dump.
pub fn dump_json(blocks: &[(AsBuiltBlock, Vec<FeatureValue>)]) -> String {
    let output = DumpOutput {
        blocks: dump_blocks(blocks),
    };
    serde_json::to_string_pretty(&output).expect("dump JSON serializes")
}

/// Builds the stable YAML text for an as-built dump.
pub fn dump_yaml(blocks: &[(AsBuiltBlock, Vec<FeatureValue>)]) -> String {
    let output = DumpOutput {
        blocks: dump_blocks(blocks),
    };
    serde_yaml::to_string(&output).expect("dump YAML serializes")
}

/// Builds the stable raw line (block hex only) for one block.
pub fn dump_raw_line(block: &AsBuiltBlock) -> String {
    hex::encode_upper(&block.data)
}

/// Builds the stable JSON document for one decoded feature.
pub fn feature_json(module: &str, fv: &FeatureValue) -> String {
    let output = serde_json::json!({
        "module": module,
        "feature": fv.feature.name,
        "description": fv.feature.description,
        "value": fv.interpreted_value,
        "raw": fv.raw_value,
    });
    serde_json::to_string_pretty(&output).expect("feature JSON serializes")
}

/// Builds the stable raw line for one decoded feature.
pub fn feature_raw(fv: &FeatureValue) -> String {
    format!("{:08X}", fv.raw_value)
}

/// Serializable ECU identification data for CLI output.
#[derive(Serialize)]
pub struct EcuInfoOutput {
    pub module: String,
    pub software_number: Option<String>,
    pub hardware_number: Option<String>,
    pub supplier_id: Option<String>,
    pub manufacturing_date: Option<String>,
    pub serial_number: Option<String>,
}

/// Builds the stable JSON document for ECU identification data.
pub fn ecu_info_json(info: &EcuInfoOutput) -> String {
    serde_json::to_string_pretty(info).expect("ECU info JSON serializes")
}

/// One compared block in a vehicle-vs-snapshot diff.
#[derive(Serialize)]
pub struct DiffBlockOutput {
    pub id: String,
    pub did: u16,
    pub changed: bool,
    pub vehicle_hex: String,
    pub snapshot_hex: String,
    pub features: Vec<DiffFeatureOutput>,
}

/// One compared feature within a changed block.
#[derive(Serialize)]
pub struct DiffFeatureOutput {
    pub name: String,
    pub snapshot_value: String,
    pub vehicle_value: String,
}

/// Serializable view of a whole-module diff.
#[derive(Serialize)]
pub struct DiffOutput {
    pub module: String,
    pub snapshot: String,
    pub blocks: Vec<DiffBlockOutput>,
}

/// Builds the stable JSON document for a module diff.
pub fn diff_json(diff: &DiffOutput) -> String {
    serde_json::to_string_pretty(diff).expect("diff JSON serializes")
}

/// One listed feature with its current decoded value.
#[derive(Serialize)]
pub struct FeatureListEntry {
    pub name: String,
    pub description: String,
    pub value: String,
    pub raw: u32,
    pub block: String,
}

/// Builds the stable JSON document for a feature listing.
pub fn feature_list_json(features: &[FeatureListEntry]) -> String {
    serde_json::to_string_pretty(features).expect("feature list JSON serializes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_asbuilt::{
        types::{BitPosition, Feature, FeatureType},
        AsBuiltBlock, BlockId,
    };
    use std::collections::BTreeMap;

    fn sample_block() -> (AsBuiltBlock, Vec<FeatureValue>) {
        let mut values = BTreeMap::new();
        values.insert(0, "Disabled".to_string());
        values.insert(1, "Enabled".to_string());
        let block = AsBuiltBlock {
            id: BlockId::new("726", "01"),
            description: "BCM configuration".to_string(),
            did: 0x0701,
            data: vec![0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00],
            expected_len: 8,
            checksum: faraday_asbuilt::Checksum::None,
            features: vec![Feature {
                name: "drl_enabled".to_string(),
                description: "Daytime running lights".to_string(),
                bit_position: BitPosition::new(3, 2, 1),
                feature_type: FeatureType::Boolean {
                    true_description: "Enabled".to_string(),
                    false_description: "Disabled".to_string(),
                },
            }],
        };
        let features = faraday_asbuilt::decoder::AsBuiltDecoder::decode_block(&block).unwrap();
        (block, features)
    }

    #[test]
    fn did_json_is_stable() {
        let json = did_data_json("Bcm", 0x0701, &[0x00, 0x01, 0xFF]);
        assert_eq!(
            json,
            "{\n  \"module\": \"Bcm\",\n  \"did\": \"0701\",\n  \"data\": \"0001FF\"\n}"
        );
    }

    #[test]
    fn did_raw_is_bare_hex() {
        assert_eq!(did_data_raw(&[0x00, 0x01, 0xFF]), "0001FF");
    }

    #[test]
    fn dump_json_and_raw_are_stable() {
        let (block, features) = sample_block();
        let blocks = vec![(block, features)];

        let json = dump_json(&blocks);
        assert!(json.contains("\"did\": \"0x0701\""));
        assert!(json.contains("\"value\": \"Enabled\""));
        assert!(json.contains("\"raw\": 1"));

        let raw = dump_raw_line(&blocks[0].0);
        assert_eq!(raw, "0000000403000000");
    }

    #[test]
    fn feature_json_and_raw_are_stable() {
        let (_, features) = sample_block();
        let fv = &features[0];

        assert!(feature_json("Bcm", fv).contains("\"feature\": \"drl_enabled\""));
        assert_eq!(feature_raw(fv), "00000001");
    }

    #[test]
    fn ecu_info_json_is_stable() {
        let info = EcuInfoOutput {
            module: "Bcm".to_string(),
            software_number: Some("HU5T-14G370-AAB".to_string()),
            hardware_number: None,
            supplier_id: Some("FORD".to_string()),
            manufacturing_date: Some("170101".to_string()),
            serial_number: None,
        };
        let json = ecu_info_json(&info);
        assert!(json.contains("\"software_number\": \"HU5T-14G370-AAB\""));
        assert!(json.contains("\"hardware_number\": null"));
    }

    #[test]
    fn diff_json_is_stable() {
        let diff = DiffOutput {
            module: "Bcm".to_string(),
            snapshot: "bcm.json".to_string(),
            blocks: vec![DiffBlockOutput {
                id: "726-01".to_string(),
                did: 0x0701,
                changed: true,
                vehicle_hex: "00".to_string(),
                snapshot_hex: "FF".to_string(),
                features: vec![DiffFeatureOutput {
                    name: "drl_enabled".to_string(),
                    snapshot_value: "Enabled".to_string(),
                    vehicle_value: "Disabled".to_string(),
                }],
            }],
        };
        let json = diff_json(&diff);
        assert!(json.contains("\"snapshot_value\": \"Enabled\""));
        assert!(json.contains("\"changed\": true"));
    }
}
