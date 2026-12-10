//! End-to-end catalog checks: every published feature must survive a
//! write/read cycle, and the three known multi-bit regressions must decode
//! to the value that was written.

use faraday_asbuilt::{
    bcm, catalog, decoder::AsBuiltDecoder, encoder::AsBuiltEncoder, ipc, pcm, types::FeatureType,
    AsBuiltBlock, BitPosition, Checksum, Error, Feature,
};

fn all_blocks() -> Vec<AsBuiltBlock> {
    bcm::get_known_blocks()
        .into_iter()
        .chain(ipc::get_known_blocks())
        .chain(pcm::get_known_blocks())
        .collect()
}

fn sample_value(feature: &Feature) -> u32 {
    match &feature.feature_type {
        FeatureType::Boolean { .. } => 1,
        FeatureType::Enumerated { values } => *values.keys().min().unwrap(),
        FeatureType::Numeric { min, .. } => *min,
    }
}

fn find_block(module: &str, id: &str) -> AsBuiltBlock {
    all_blocks()
        .into_iter()
        .find(|block| block.id.module == module && block.id.id == id)
        .expect("block in catalog")
}

fn find_feature(block: &AsBuiltBlock, name: &str) -> Feature {
    block
        .features
        .iter()
        .find(|feature| feature.name == name)
        .cloned()
        .expect("feature in catalog")
}

#[test]
fn every_catalog_feature_roundtrips() {
    for block in all_blocks() {
        for feature in &block.features {
            let expected = sample_value(feature);
            let mut data = vec![0u8; block.expected_len];

            AsBuiltEncoder::encode_feature(&mut data, feature, expected)
                .unwrap_or_else(|err| panic!("encode {}: {}", feature.name, err));

            let decoded = AsBuiltDecoder::decode_feature(&data, feature)
                .unwrap_or_else(|err| panic!("decode {}: {}", feature.name, err));

            assert_eq!(
                decoded.raw_value, expected,
                "feature {} in block {} did not round-trip",
                feature.name, block.id
            );

            for other in &block.features {
                if other.name == feature.name {
                    continue;
                }
                let before =
                    AsBuiltDecoder::decode_feature(&vec![0u8; block.expected_len], other).unwrap();
                let after = AsBuiltDecoder::decode_feature(&data, other).unwrap();
                assert_eq!(
                    before.raw_value, after.raw_value,
                    "encoding {} disturbed {} in block {}",
                    feature.name, other.name, block.id
                );
            }
        }
    }
}

#[test]
fn unlock_beeps_two_roundtrips_as_two() {
    let block = find_block("726", "02");
    let feature = find_feature(&block, "unlock_beeps");
    let mut data = vec![0u8; block.expected_len];

    AsBuiltEncoder::encode_feature(&mut data, &feature, 2).unwrap();
    let decoded = AsBuiltDecoder::decode_feature(&data, &feature).unwrap();

    assert_eq!(decoded.raw_value, 2);
    assert_eq!(decoded.interpreted_value, "Double Beep");
}

#[test]
fn tpms_display_units_kpa_roundtrips() {
    let block = find_block("720", "04");
    let feature = find_feature(&block, "tpms_display_units");
    let mut data = vec![0u8; block.expected_len];

    AsBuiltEncoder::encode_feature(&mut data, &feature, 8).unwrap();
    let decoded = AsBuiltDecoder::decode_feature(&data, &feature).unwrap();

    assert_eq!(decoded.raw_value, 8);
    assert_eq!(decoded.interpreted_value, "kpa");
}

#[test]
fn welcome_lighting_three_decodes_as_three() {
    let block = find_block("726", "01");
    let feature = find_feature(&block, "welcome_lighting");
    let mut data = vec![0u8; block.expected_len];

    AsBuiltEncoder::encode_feature(&mut data, &feature, 3).unwrap();
    let decoded = AsBuiltDecoder::decode_feature(&data, &feature).unwrap();

    assert_eq!(decoded.raw_value, 3);
    assert_eq!(decoded.interpreted_value, "3 seconds");
}

#[test]
fn every_catalog_block_is_valid() {
    catalog::validate_all().unwrap();
}

fn numeric(width: u8) -> Feature {
    Feature {
        name: "field".to_string(),
        description: "field".to_string(),
        bit_position: BitPosition::new(0, 0, width),
        feature_type: FeatureType::Numeric {
            min: 0,
            max: 1,
            unit: None,
        },
    }
}

fn block(features: Vec<Feature>) -> AsBuiltBlock {
    AsBuiltBlock {
        id: faraday_asbuilt::BlockId::new("726", "01"),
        description: "test".to_string(),
        did: 0x0701,
        data: vec![0u8; 2],
        expected_len: 2,
        checksum: Checksum::None,
        features,
    }
}

#[test]
fn catalog_rejects_zero_width() {
    let mut feature = numeric(4);
    feature.bit_position.width = 0;
    assert!(matches!(
        catalog::validate_block(&block(vec![feature])),
        Err(Error::InvalidFieldWidth { width: 0 })
    ));
}

#[test]
fn catalog_rejects_overlap() {
    let mut first = numeric(4);
    first.name = "first".to_string();
    let mut second = numeric(4);
    second.name = "second".to_string();
    second.bit_position = BitPosition::new(0, 2, 4);

    assert!(matches!(
        catalog::validate_block(&block(vec![first, second])),
        Err(Error::OverlappingFields { .. })
    ));
}
