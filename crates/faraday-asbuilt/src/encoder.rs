//! Bit-field encoder: writes feature values back into raw as-built block data.

use crate::{field, Checksum, Error, Feature, FeatureType, Result};

/// Stateless encoder that writes feature values into raw as-built block data.
pub struct AsBuiltEncoder;

impl AsBuiltEncoder {
    /// Validates `raw_value` against `feature`'s type and width, then writes it into `data`.
    pub fn encode_feature(data: &mut [u8], feature: &Feature, raw_value: u32) -> Result<()> {
        Self::validate_value(&feature.feature_type, raw_value)?;
        field::write_field(data, feature.bit_position, raw_value)
    }

    /// Recomputes the block checksum in place, if the block declares one.
    pub fn apply_checksum(data: &mut [u8], checksum: Checksum) -> Result<()> {
        match checksum {
            Checksum::None => Ok(()),
            Checksum::Sum8 { byte } => {
                if byte >= data.len() {
                    return Err(Error::invalid_checksum(byte, data.len()));
                }
                let sum = data
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| *index != byte)
                    .fold(0u8, |acc, (_, value)| acc.wrapping_add(*value));
                data[byte] = sum;
                Ok(())
            }
        }
    }

    /// Checks `value` against the feature type's declared domain.
    pub fn validate_value(feature_type: &FeatureType, value: u32) -> Result<()> {
        match feature_type {
            FeatureType::Boolean { .. } => {
                if value > 1 {
                    return Err(Error::invalid_block(format!(
                        "boolean feature expects 0 or 1, got {}",
                        value
                    )));
                }
            }
            FeatureType::Enumerated { values } => {
                if !values.contains_key(&value) {
                    return Err(Error::invalid_block(format!(
                        "enumerated feature has no variant {}",
                        value
                    )));
                }
            }
            FeatureType::Numeric { min, max, .. } => {
                if value < *min || value > *max {
                    return Err(Error::invalid_block(format!(
                        "numeric value {} out of range [{}, {}]",
                        value, min, max
                    )));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BitOrder, BitPosition};
    use std::collections::HashMap;

    fn feature(bit_position: BitPosition, feature_type: FeatureType) -> Feature {
        Feature {
            name: "test".to_string(),
            description: "test".to_string(),
            bit_position,
            feature_type,
        }
    }

    fn boolean() -> FeatureType {
        FeatureType::Boolean {
            true_description: "On".to_string(),
            false_description: "Off".to_string(),
        }
    }

    #[test]
    fn writes_a_multibit_value() {
        let mut data = [0u8; 4];
        let f = feature(
            BitPosition::new(2, 0, 2),
            FeatureType::Enumerated {
                values: HashMap::from([(1u32, "One".to_string()), (2u32, "Two".to_string())]),
            },
        );
        AsBuiltEncoder::encode_feature(&mut data, &f, 2).unwrap();
        assert_eq!(data[2], 0b10);
    }

    #[test]
    fn writes_cross_byte_values() {
        let mut data = [0u8; 4];
        let f = feature(
            BitPosition::new(0, 6, 4),
            FeatureType::Numeric {
                min: 0,
                max: 15,
                unit: None,
            },
        );
        AsBuiltEncoder::encode_feature(&mut data, &f, 0b1011).unwrap();
        assert_eq!(data[0], 0b1100_0000);
        assert_eq!(data[1], 0b0000_0010);
    }

    #[test]
    fn writes_msb0_cross_byte_values() {
        let mut data = [0u8; 4];
        let f = feature(
            BitPosition::new(0, 6, 4).with_order(BitOrder::Msb0),
            FeatureType::Numeric {
                min: 0,
                max: 15,
                unit: None,
            },
        );
        AsBuiltEncoder::encode_feature(&mut data, &f, 0b1011).unwrap();
        assert_eq!(data[0], 0b0000_0011);
        assert_eq!(data[1], 0b0100_0000);
    }

    #[test]
    fn rejects_boolean_above_one() {
        let mut data = [0u8; 2];
        let f = feature(BitPosition::new(0, 0, 1), boolean());
        assert!(AsBuiltEncoder::encode_feature(&mut data, &f, 2).is_err());
    }

    #[test]
    fn rejects_unknown_enumerated_variant() {
        let mut data = [0u8; 2];
        let f = feature(
            BitPosition::new(0, 0, 3),
            FeatureType::Enumerated {
                values: HashMap::from([(0u32, "Off".to_string()), (1u32, "On".to_string())]),
            },
        );
        assert!(AsBuiltEncoder::encode_feature(&mut data, &f, 5).is_err());
    }

    #[test]
    fn rejects_numeric_out_of_range() {
        let mut data = [0u8; 2];
        let f = feature(
            BitPosition::new(0, 0, 4),
            FeatureType::Numeric {
                min: 1,
                max: 5,
                unit: None,
            },
        );
        assert!(AsBuiltEncoder::encode_feature(&mut data, &f, 0).is_err());
        assert!(AsBuiltEncoder::encode_feature(&mut data, &f, 6).is_err());
    }

    #[test]
    fn rejects_value_wider_than_field() {
        let mut data = [0u8; 2];
        let f = feature(
            BitPosition::new(0, 0, 2),
            FeatureType::Numeric {
                min: 0,
                max: 15,
                unit: None,
            },
        );
        assert!(matches!(
            AsBuiltEncoder::encode_feature(&mut data, &f, 4),
            Err(Error::FieldOverflow { .. })
        ));
    }

    #[test]
    fn computes_sum8_checksum_over_other_bytes() {
        let mut data = [0x01, 0x02, 0x03, 0x00];
        AsBuiltEncoder::apply_checksum(&mut data, Checksum::Sum8 { byte: 3 }).unwrap();
        assert_eq!(data, [0x01, 0x02, 0x03, 0x06]);
    }

    #[test]
    fn rejects_checksum_byte_outside_block() {
        let mut data = [0u8; 2];
        assert!(matches!(
            AsBuiltEncoder::apply_checksum(&mut data, Checksum::Sum8 { byte: 5 }),
            Err(Error::InvalidChecksum { byte: 5, length: 2 })
        ));
    }
}
