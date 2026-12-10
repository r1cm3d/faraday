//! Core data types for as-built block catalogs and feature decoding.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Uniquely identifies an as-built block by module CAN ID and block index.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlockId {
    /// CAN ID of the ECU module (e.g. `"726"` for BCM).
    pub module: String,
    /// Block index within the module (e.g. `"01"`).
    pub id: String,
}

impl BlockId {
    /// Creates a new [`BlockId`] from the given module CAN ID and block index.
    pub fn new(module: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            module: module.into(),
            id: id.into(),
        }
    }
}

impl std::fmt::Display for BlockId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}", self.module, self.id)
    }
}

/// One as-built block read from a vehicle ECU, along with its feature catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsBuiltBlock {
    /// Logical identifier for this block (module + index).
    pub id: BlockId,
    /// Human-readable description of the block's purpose.
    pub description: String,
    /// UDS Data Identifier used to read and write this block.
    pub did: u16,
    /// Raw bytes returned by the ECU for this block.
    pub data: Vec<u8>,
    /// Number of bytes this block occupies on the ECU. Zero means unspecified.
    #[serde(default)]
    pub expected_len: usize,
    /// Checksum algorithm the ECU applies to this block, if any.
    #[serde(default)]
    pub checksum: Checksum,
    /// Catalog of features encoded in this block.
    pub features: Vec<Feature>,
}

/// Checksum applied to an as-built block after modifying a field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Checksum {
    /// The block carries no computed checksum.
    #[default]
    None,
    /// The byte at `byte` holds the low 8 bits of the sum of all other bytes.
    Sum8 { byte: usize },
}

/// A configurable feature encoded as a bit field within an as-built block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feature {
    /// Short machine-readable name used for CLI lookup (e.g. `"drl_enabled"`).
    pub name: String,
    /// Human-readable description of the feature.
    pub description: String,
    /// Location and width of the bit field within the block data.
    pub bit_position: BitPosition,
    /// Type and valid values for this feature.
    pub feature_type: FeatureType,
}

/// Bit numbering order for a field that spans more than one byte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BitOrder {
    /// Bit 0 is the least significant bit of the starting byte; later bits climb upward.
    #[default]
    Lsb0,
    /// Bit 0 is the most significant bit of the starting byte; later bits descend.
    Msb0,
}

/// Location and width of a feature's bit field within a byte array.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BitPosition {
    /// Zero-based byte index within the block data.
    pub byte: usize,
    /// Bit offset within the starting byte (0–7).
    pub bit: usize,
    /// Number of consecutive bits occupied by the field (1–32).
    pub width: u8,
    /// Bit numbering order when the field crosses a byte boundary.
    #[serde(default)]
    pub order: BitOrder,
}

impl BitPosition {
    /// Creates a field descriptor with [`BitOrder::Lsb0`] bit numbering.
    pub fn new(byte: usize, bit: usize, width: u8) -> Self {
        Self {
            byte,
            bit,
            width,
            order: BitOrder::Lsb0,
        }
    }

    /// Sets the bit numbering order used when the field crosses a byte boundary.
    pub fn with_order(mut self, order: BitOrder) -> Self {
        self.order = order;
        self
    }

    /// Highest value representable in this field.
    pub fn max_value(&self) -> u32 {
        if self.width >= 32 {
            u32::MAX
        } else {
            (1u32 << self.width) - 1
        }
    }

    /// Lowest byte index touched by this field.
    pub fn first_byte(&self) -> usize {
        self.byte
    }

    /// Highest byte index touched by this field.
    pub fn last_byte(&self) -> usize {
        self.byte + (self.bit + self.width as usize - 1) / 8
    }
}

/// Describes the valid encoding for a feature's bit field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FeatureType {
    /// A single-bit on/off flag.
    Boolean {
        true_description: String,
        false_description: String,
    },
    /// A multi-bit field mapping raw values to named variants.
    Enumerated { values: HashMap<u32, String> },
    /// A numeric field with an inclusive valid range and optional unit.
    Numeric {
        min: u32,
        max: u32,
        unit: Option<String>,
    },
}

/// A decoded feature value along with its source feature definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureValue {
    /// The feature definition that produced this value.
    pub feature: Feature,
    /// Raw bit-field value extracted from the block data.
    pub raw_value: u32,
    /// Human-readable interpretation of the raw value.
    pub interpreted_value: String,
}

/// A point-in-time snapshot of one or more as-built blocks read from a vehicle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsBuiltSnapshot {
    /// ISO 8601 timestamp when the snapshot was taken.
    pub timestamp: String,
    /// Vehicle VIN, if available at snapshot time.
    pub vehicle_vin: Option<String>,
    /// As-built blocks included in this snapshot.
    pub blocks: Vec<AsBuiltBlock>,
}
