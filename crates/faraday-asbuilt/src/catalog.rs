//! Catalog validation for as-built blocks.
//!
//! Validation runs when the CLI starts so a malformed catalog fails loudly
//! instead of producing plausible-looking but wrong values.

use std::collections::HashSet;

use crate::{bcm, field, ipc, pcm, AsBuiltBlock, Checksum, Error, Feature, FeatureType, Result};

/// Validates every built-in block in every module.
pub fn validate_all() -> Result<()> {
    for block in bcm::get_known_blocks()
        .into_iter()
        .chain(ipc::get_known_blocks())
        .chain(pcm::get_known_blocks())
    {
        validate_block(&block)?;
    }
    Ok(())
}

/// Validates one block: dimensions, feature domains, overlaps, and checksum placement.
pub fn validate_block(block: &AsBuiltBlock) -> Result<()> {
    if block.id.module.is_empty() || block.id.id.is_empty() {
        return Err(Error::invalid_block("block id must not be empty"));
    }
    if block.expected_len == 0 {
        return Err(Error::invalid_block(format!(
            "block {} must declare a non-zero expected_len",
            block.id
        )));
    }
    if block.data.len() != block.expected_len {
        return Err(Error::invalid_block(format!(
            "block {} has {} data bytes but declares expected_len {}",
            block.id,
            block.data.len(),
            block.expected_len
        )));
    }

    let mut names = HashSet::new();
    let mut occupied = vec![false; block.expected_len * 8];

    for feature in &block.features {
        if !names.insert(feature.name.as_str()) {
            return Err(Error::invalid_block(format!(
                "block {} defines feature '{}' more than once",
                block.id, feature.name
            )));
        }

        field::validate_position(feature.bit_position, block.expected_len)?;
        validate_domain(feature)?;

        for index in 0..feature.bit_position.width as usize {
            let (byte, bit) = field::physical_bit(feature.bit_position, index);
            let slot = byte * 8 + bit;
            if occupied[slot] {
                return Err(Error::overlapping_fields(
                    block.id.to_string(),
                    &feature.name,
                ));
            }
            occupied[slot] = true;
        }

        if let Checksum::Sum8 { byte } = block.checksum {
            if (feature.bit_position.first_byte()..=feature.bit_position.last_byte())
                .contains(&byte)
            {
                return Err(Error::invalid_block(format!(
                    "block {} uses checksum byte {} for feature '{}'",
                    block.id, byte, feature.name
                )));
            }
        }
    }

    if let Checksum::Sum8 { byte } = block.checksum {
        if byte >= block.expected_len {
            return Err(Error::invalid_checksum(byte, block.expected_len));
        }
    }

    Ok(())
}

fn validate_domain(feature: &Feature) -> Result<()> {
    let max = feature.bit_position.max_value();
    let too_wide = |value: u32| {
        Error::invalid_block(format!(
            "feature '{}' value {} does not fit in {} bits",
            feature.name, value, feature.bit_position.width
        ))
    };

    match &feature.feature_type {
        FeatureType::Boolean { .. } => {}
        FeatureType::Enumerated { values } => {
            if values.is_empty() {
                return Err(Error::invalid_block(format!(
                    "feature '{}' has no enumerated variants",
                    feature.name
                )));
            }
            if values.keys().any(|value| *value > max) {
                return Err(too_wide(
                    *values
                        .keys()
                        .filter(|value| **value > max)
                        .max()
                        .unwrap_or(&0),
                ));
            }
        }
        FeatureType::Numeric {
            min, max: upper, ..
        } => {
            if min > upper {
                return Err(Error::invalid_block(format!(
                    "feature '{}' has min {} above max {}",
                    feature.name, min, upper
                )));
            }
            if *upper > max {
                return Err(too_wide(*upper));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BitPosition, BlockId};

    fn block(features: Vec<Feature>) -> AsBuiltBlock {
        AsBuiltBlock {
            id: BlockId::new("726", "01"),
            description: "test".to_string(),
            did: 0x0701,
            data: vec![0u8; 4],
            expected_len: 4,
            checksum: Checksum::None,
            features,
        }
    }

    fn numeric(byte: usize, bit: usize, width: u8, max: u32) -> Feature {
        Feature {
            name: format!("field_{}_{}", byte, bit),
            description: "numeric".to_string(),
            bit_position: BitPosition::new(byte, bit, width),
            feature_type: FeatureType::Numeric {
                min: 0,
                max,
                unit: None,
            },
        }
    }

    #[test]
    fn builtin_catalog_is_valid() {
        validate_all().unwrap();
    }

    #[test]
    fn rejects_missing_width() {
        let mut f = numeric(0, 0, 4, 15);
        f.bit_position.width = 0;
        assert!(matches!(
            validate_block(&block(vec![f])),
            Err(Error::InvalidFieldWidth { .. })
        ));
    }

    #[test]
    fn rejects_overlapping_fields() {
        assert!(matches!(
            validate_block(&block(vec![numeric(0, 0, 4, 15), numeric(0, 2, 4, 15)])),
            Err(Error::OverlappingFields { .. })
        ));
    }

    #[test]
    fn rejects_enum_value_wider_than_field() {
        let mut f = numeric(0, 0, 2, 15);
        f.feature_type = FeatureType::Enumerated {
            values: std::collections::HashMap::from([(8u32, "wide".to_string())]),
        };
        assert!(matches!(
            validate_block(&block(vec![f])),
            Err(Error::InvalidBlock { .. })
        ));
    }

    #[test]
    fn rejects_numeric_max_wider_than_field() {
        assert!(matches!(
            validate_block(&block(vec![numeric(0, 0, 2, 15)])),
            Err(Error::InvalidBlock { .. })
        ));
    }

    #[test]
    fn rejects_block_length_mismatch() {
        let mut b = block(vec![numeric(0, 0, 1, 1)]);
        b.expected_len = 8;
        assert!(matches!(
            validate_block(&b),
            Err(Error::InvalidBlock { .. })
        ));
    }

    #[test]
    fn rejects_field_on_checksum_byte() {
        let mut b = block(vec![numeric(3, 0, 4, 15)]);
        b.checksum = Checksum::Sum8 { byte: 3 };
        assert!(matches!(
            validate_block(&b),
            Err(Error::InvalidBlock { .. })
        ));
    }
}
