//! Error types for the faraday-asbuilt crate.

/// Convenience alias for `Result<T, Error>`.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur when decoding, encoding, or persisting as-built data.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The block data is structurally invalid.
    #[error("Invalid block data: {message}")]
    InvalidBlock { message: String },

    /// The requested block is not in the catalog.
    #[error("Unknown block: {block_id}")]
    UnknownBlock { block_id: String },

    /// A bit position references a bit index outside 0–7.
    #[error("Invalid bit position: byte {byte}, bit {bit}")]
    InvalidBitPosition { byte: usize, bit: usize },

    /// A field width is outside the supported 1–32 bit range.
    #[error("Invalid field width: {width} bits (expected 1–32)")]
    InvalidFieldWidth { width: u8 },

    /// A value does not fit in the field's declared width.
    #[error("Value {value} does not fit in a {width}-bit field (max {max})")]
    FieldOverflow { value: u32, width: u8, max: u32 },

    /// Two catalog features claim the same physical bit.
    #[error("Feature '{feature}' in block {block} overlaps another feature")]
    OverlappingFields { block: String, feature: String },

    /// The data slice is shorter than required by the bit position.
    #[error("Data too short: expected at least {expected} bytes, got {actual}")]
    DataTooShort { expected: usize, actual: usize },

    /// A catalog block declares an invalid checksum location.
    #[error("Invalid checksum byte {byte} for a {length}-byte block")]
    InvalidChecksum { byte: usize, length: usize },
}

impl Error {
    /// Constructs an [`Error::InvalidBlock`] with the given message.
    pub fn invalid_block(message: impl Into<String>) -> Self {
        Self::InvalidBlock {
            message: message.into(),
        }
    }

    /// Constructs an [`Error::UnknownBlock`] with the given block identifier.
    pub fn unknown_block(block_id: impl Into<String>) -> Self {
        Self::UnknownBlock {
            block_id: block_id.into(),
        }
    }

    /// Constructs an [`Error::InvalidBitPosition`] for the given byte and bit index.
    pub fn invalid_bit_position(byte: usize, bit: usize) -> Self {
        Self::InvalidBitPosition { byte, bit }
    }

    /// Constructs an [`Error::InvalidFieldWidth`] for the given width.
    pub fn invalid_field_width(width: u8) -> Self {
        Self::InvalidFieldWidth { width }
    }

    /// Constructs an [`Error::FieldOverflow`] for a value that exceeds the field width.
    pub fn field_overflow(value: u32, width: u8) -> Self {
        let max = if width >= 32 {
            u32::MAX
        } else {
            (1u32 << width) - 1
        };
        Self::FieldOverflow { value, width, max }
    }

    /// Constructs an [`Error::OverlappingFields`] for the given block and feature.
    pub fn overlapping_fields(block: impl Into<String>, feature: impl Into<String>) -> Self {
        Self::OverlappingFields {
            block: block.into(),
            feature: feature.into(),
        }
    }

    /// Constructs an [`Error::InvalidChecksum`] for a checksum byte outside the block.
    pub fn invalid_checksum(byte: usize, length: usize) -> Self {
        Self::InvalidChecksum { byte, length }
    }

    /// Constructs an [`Error::DataTooShort`] with the expected and actual byte counts.
    pub fn data_too_short(expected: usize, actual: usize) -> Self {
        Self::DataTooShort { expected, actual }
    }
}
