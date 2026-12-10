//! Bit-field decoder: extracts feature values from raw as-built block data.

use crate::{field, AsBuiltBlock, Feature, FeatureType, FeatureValue, Result};

/// Stateless decoder that extracts feature values from raw as-built block data.
pub struct AsBuiltDecoder;

impl AsBuiltDecoder {
    /// Decodes all features in `block` and returns a value for each one.
    pub fn decode_block(block: &AsBuiltBlock) -> Result<Vec<FeatureValue>> {
        block
            .features
            .iter()
            .map(|feature| Self::decode_feature(&block.data, feature))
            .collect()
    }

    /// Decodes a single `feature` from the raw `data` slice.
    pub fn decode_feature(data: &[u8], feature: &Feature) -> Result<FeatureValue> {
        let raw_value = field::read_field(data, feature.bit_position)?;
        let interpreted_value = Self::interpret_value(&feature.feature_type, raw_value);

        Ok(FeatureValue {
            feature: feature.clone(),
            raw_value,
            interpreted_value,
        })
    }

    fn interpret_value(feature_type: &FeatureType, raw_value: u32) -> String {
        match feature_type {
            FeatureType::Boolean {
                true_description,
                false_description,
            } => {
                if raw_value != 0 {
                    true_description.clone()
                } else {
                    false_description.clone()
                }
            }
            FeatureType::Enumerated { values } => values
                .get(&raw_value)
                .cloned()
                .unwrap_or_else(|| format!("Unknown value: {}", raw_value)),
            FeatureType::Numeric { min, max, unit } => {
                let clamped_value = raw_value.clamp(*min, *max);
                if let Some(unit) = unit {
                    format!("{} {}", clamped_value, unit)
                } else {
                    clamped_value.to_string()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BitPosition, Error, Feature, FeatureType};
    use std::collections::HashMap;

    fn boolean_feature(byte: usize, bit: usize, width: u8) -> Feature {
        Feature {
            name: "flag".to_string(),
            description: "flag".to_string(),
            bit_position: BitPosition::new(byte, bit, width),
            feature_type: FeatureType::Boolean {
                true_description: "Enabled".to_string(),
                false_description: "Disabled".to_string(),
            },
        }
    }

    #[test]
    fn decodes_multibit_enumerated_field() {
        let feature = Feature {
            name: "unlock_beeps".to_string(),
            description: "unlock beeps".to_string(),
            bit_position: BitPosition::new(2, 0, 2),
            feature_type: FeatureType::Enumerated {
                values: HashMap::from([(0u32, "None".to_string()), (2u32, "Double".to_string())]),
            },
        };
        let data = [0x00, 0x00, 0x02, 0x00];
        let value = AsBuiltDecoder::decode_feature(&data, &feature).unwrap();
        assert_eq!(value.raw_value, 2);
        assert_eq!(value.interpreted_value, "Double");
    }

    #[test]
    fn decodes_multibit_numeric_field() {
        let feature = Feature {
            name: "welcome_lighting".to_string(),
            description: "welcome lighting".to_string(),
            bit_position: BitPosition::new(4, 0, 3),
            feature_type: FeatureType::Numeric {
                min: 0,
                max: 7,
                unit: Some("seconds".to_string()),
            },
        };
        let data = [0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00];
        let value = AsBuiltDecoder::decode_feature(&data, &feature).unwrap();
        assert_eq!(value.raw_value, 3);
        assert_eq!(value.interpreted_value, "3 seconds");
    }

    #[test]
    fn decodes_single_bit_boolean() {
        let feature = boolean_feature(0, 5, 1);
        let value = AsBuiltDecoder::decode_feature(&[0b0010_0000], &feature).unwrap();
        assert_eq!(value.raw_value, 1);
        assert_eq!(value.interpreted_value, "Enabled");
    }

    #[test]
    fn reports_unknown_enumerated_value() {
        let feature = Feature {
            name: "units".to_string(),
            description: "units".to_string(),
            bit_position: BitPosition::new(0, 0, 4),
            feature_type: FeatureType::Enumerated {
                values: HashMap::from([(4u32, "psi".to_string())]),
            },
        };
        let value = AsBuiltDecoder::decode_feature(&[0x03], &feature).unwrap();
        assert_eq!(value.interpreted_value, "Unknown value: 3");
    }

    #[test]
    fn rejects_field_past_the_end_of_data() {
        let feature = boolean_feature(4, 0, 1);
        assert!(matches!(
            AsBuiltDecoder::decode_feature(&[0u8; 2], &feature),
            Err(Error::DataTooShort { .. })
        ));
    }
}
