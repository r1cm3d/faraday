//! Shared bit-field access used by both the encoder and the decoder.
//!
//! A [`BitPosition`] names a starting byte and bit offset plus a field width.
//! Fields may cross byte boundaries; [`BitOrder`] decides which physical bit
//! each logical bit maps to when that happens.

use crate::{BitOrder, BitPosition, Error, Result};

/// Reads the field described by `position` from `data`.
pub fn read_field(data: &[u8], position: BitPosition) -> Result<u32> {
    validate_position(position, data.len())?;

    let mut value = 0u32;
    for index in 0..position.width as usize {
        let bit = physical_bit(position, index);
        let set = (data[bit.0] >> bit.1) & 1;
        value |= (set as u32) << index;
    }
    Ok(value)
}

/// Writes `value` into the field described by `position`, preserving all other bits.
pub fn write_field(data: &mut [u8], position: BitPosition, value: u32) -> Result<()> {
    validate_position(position, data.len())?;
    if value > position.max_value() {
        return Err(Error::field_overflow(value, position.width));
    }

    for index in 0..position.width as usize {
        let bit = physical_bit(position, index);
        let mask = 1u8 << bit.1;
        if (value >> index) & 1 == 1 {
            data[bit.0] |= mask;
        } else {
            data[bit.0] &= !mask;
        }
    }
    Ok(())
}

/// Returns the physical `(byte, bit)` pair occupied by logical bit `index`.
pub(crate) fn physical_bit(position: BitPosition, index: usize) -> (usize, usize) {
    let offset = position.bit + index;
    let byte = position.byte + offset / 8;
    let within = offset % 8;
    let bit = match position.order {
        BitOrder::Lsb0 => within,
        BitOrder::Msb0 => 7 - within,
    };
    (byte, bit)
}

/// Validates a field descriptor against the available data length.
pub fn validate_position(position: BitPosition, data_len: usize) -> Result<()> {
    if position.width == 0 || position.width > 32 {
        return Err(Error::invalid_field_width(position.width));
    }
    if position.bit > 7 {
        return Err(Error::invalid_bit_position(position.byte, position.bit));
    }
    if position.last_byte() >= data_len {
        return Err(Error::data_too_short(position.last_byte() + 1, data_len));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BitOrder;
    use proptest::prelude::*;

    #[test]
    fn reads_and_writes_a_single_bit() {
        let mut data = [0u8; 2];
        let position = BitPosition::new(0, 3, 1);
        write_field(&mut data, position, 1).unwrap();
        assert_eq!(data[0], 0b0000_1000);
        assert_eq!(read_field(&data, position).unwrap(), 1);

        write_field(&mut data, position, 0).unwrap();
        assert_eq!(data[0], 0);
    }

    #[test]
    fn reads_and_writes_a_multibit_field_in_one_byte() {
        let mut data = [0u8; 2];
        let position = BitPosition::new(0, 2, 4);
        write_field(&mut data, position, 0b1011).unwrap();
        assert_eq!(data[0], 0b0010_1100);
        assert_eq!(read_field(&data, position).unwrap(), 0b1011);
    }

    #[test]
    fn writes_do_not_disturb_neighbouring_bits() {
        let mut data = [0xFFu8; 4];
        let position = BitPosition::new(1, 0, 3);
        write_field(&mut data, position, 0b101).unwrap();
        assert_eq!(data[0], 0xFF);
        assert_eq!(data[1], 0b1111_1101);
        assert_eq!(data[2], 0xFF);
    }

    #[test]
    fn lsb0_field_crosses_a_byte_boundary() {
        let mut data = [0u8; 4];
        let position = BitPosition::new(0, 6, 4);
        write_field(&mut data, position, 0b1011).unwrap();
        assert_eq!(data[0], 0b1100_0000);
        assert_eq!(data[1], 0b0000_0010);
        assert_eq!(read_field(&data, position).unwrap(), 0b1011);
    }

    #[test]
    fn msb0_field_crosses_a_byte_boundary() {
        let mut data = [0u8; 4];
        let position = BitPosition::new(0, 6, 4).with_order(BitOrder::Msb0);
        write_field(&mut data, position, 0b1011).unwrap();
        assert_eq!(data[0], 0b0000_0011);
        assert_eq!(data[1], 0b0100_0000);
        assert_eq!(read_field(&data, position).unwrap(), 0b1011);
    }

    #[test]
    fn full_width_field_roundtrips() {
        let mut data = [0u8; 4];
        let position = BitPosition::new(0, 0, 32);
        write_field(&mut data, position, 0xDEAD_BEEF).unwrap();
        assert_eq!(data, [0xEF, 0xBE, 0xAD, 0xDE]);
        assert_eq!(read_field(&data, position).unwrap(), 0xDEAD_BEEF);
    }

    #[test]
    fn rejects_value_wider_than_field() {
        let mut data = [0u8; 2];
        let position = BitPosition::new(0, 0, 3);
        assert!(matches!(
            write_field(&mut data, position, 8),
            Err(Error::FieldOverflow {
                value: 8,
                width: 3,
                ..
            })
        ));
    }

    #[test]
    fn rejects_zero_width() {
        let data = [0u8; 2];
        assert!(matches!(
            read_field(&data, BitPosition::new(0, 0, 0)),
            Err(Error::InvalidFieldWidth { width: 0 })
        ));
    }

    #[test]
    fn rejects_field_past_the_end_of_data() {
        let data = [0u8; 2];
        assert!(matches!(
            read_field(&data, BitPosition::new(1, 6, 4)),
            Err(Error::DataTooShort {
                expected: 3,
                actual: 2
            })
        ));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn roundtrips_any_width_and_value(
            byte in 0usize..3,
            bit in 0usize..8,
            width in 1u8..=32,
            raw in any::<u32>(),
            msb0 in any::<bool>(),
        ) {
            let mut data = [0u8; 8];
            let position = BitPosition::new(byte, bit, width).with_order(
                if msb0 { BitOrder::Msb0 } else { BitOrder::Lsb0 },
            );
            let value = raw & position.max_value();

            write_field(&mut data, position, value).unwrap();

            prop_assert_eq!(read_field(&data, position).unwrap(), value);
            for (index, byte_value) in data.iter().enumerate() {
                if index < position.first_byte() || index > position.last_byte() {
                    prop_assert_eq!(*byte_value, 0);
                }
            }
        }
    }
}
