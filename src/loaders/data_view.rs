//! JavaScript's `DataView` over a byte slice, for the binary model loaders: a
//! read past the end is an error where JavaScript throws a `RangeError`.

use crate::error::Error;

pub(super) struct DataView<'a> {
    bytes: &'a [u8],
    /// The three.js loader class errors are reported against.
    loader: &'static str,
}

impl<'a> DataView<'a> {
    pub(super) fn new(bytes: &'a [u8], loader: &'static str) -> Self {
        Self { bytes, loader }
    }

    /// `N` bytes at `offset`, most significant first. `ToIndex()` reads a NaN
    /// offset as 0.
    fn read<const N: usize>(&self, offset: f64, little_endian: bool) -> Result<[u8; N], Error> {
        let offset = if offset.is_nan() { 0.0 } else { offset.trunc() };
        let out_of_range = || Error::Model {
            loader: self.loader,
            reason: format!(
                "offset {offset} is outside the bounds of the {}-byte data",
                self.bytes.len()
            ),
        };
        if offset < 0.0 || offset >= self.bytes.len() as f64 {
            return Err(out_of_range());
        }
        let mut word: [u8; N] = self.bytes[offset as usize..]
            .first_chunk()
            .copied()
            .ok_or_else(out_of_range)?;
        if little_endian {
            word.reverse();
        }
        Ok(word)
    }

    pub(super) fn u8(&self, offset: f64) -> Result<u8, Error> {
        Ok(u8::from_be_bytes(self.read(offset, false)?))
    }

    pub(super) fn i8(&self, offset: f64) -> Result<i8, Error> {
        Ok(i8::from_be_bytes(self.read(offset, false)?))
    }

    pub(super) fn u16(&self, offset: f64, little_endian: bool) -> Result<u16, Error> {
        Ok(u16::from_be_bytes(self.read(offset, little_endian)?))
    }

    pub(super) fn i16(&self, offset: f64, little_endian: bool) -> Result<i16, Error> {
        Ok(i16::from_be_bytes(self.read(offset, little_endian)?))
    }

    pub(super) fn u32(&self, offset: f64, little_endian: bool) -> Result<u32, Error> {
        Ok(u32::from_be_bytes(self.read(offset, little_endian)?))
    }

    pub(super) fn i32(&self, offset: f64, little_endian: bool) -> Result<i32, Error> {
        Ok(i32::from_be_bytes(self.read(offset, little_endian)?))
    }

    pub(super) fn f32(&self, offset: f64, little_endian: bool) -> Result<f32, Error> {
        Ok(f32::from_be_bytes(self.read(offset, little_endian)?))
    }

    pub(super) fn f64(&self, offset: f64, little_endian: bool) -> Result<f64, Error> {
        Ok(f64::from_be_bytes(self.read(offset, little_endian)?))
    }
}
