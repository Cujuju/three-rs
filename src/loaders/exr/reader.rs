//! `EXRLoader.js`' little-endian reads, checked against the end of the file.

use super::error;
use crate::error::Error;

pub(super) struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// The bytes not read yet.
    pub fn rest(&self) -> &'a [u8] {
        self.data.get(self.position..).unwrap_or(&[])
    }

    pub fn seek(&mut self, position: usize) {
        self.position = position;
    }

    /// `count` items of `size` bytes.
    pub fn take(&mut self, count: usize, size: usize) -> Result<&'a [u8], Error> {
        let bytes = count
            .checked_mul(size)
            .and_then(|length| self.rest().get(..length))
            .ok_or_else(|| error("unexpected end of file"))?;
        self.position += bytes.len();
        Ok(bytes)
    }

    pub fn skip(&mut self, count: usize) -> Result<(), Error> {
        self.take(count, 1).map(|_| ())
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N, 1)?);
        Ok(array)
    }

    pub fn u8(&mut self) -> Result<u8, Error> {
        self.array().map(|[byte]| byte)
    }

    pub fn u16(&mut self) -> Result<u16, Error> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32, Error> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn i32(&mut self) -> Result<i32, Error> {
        self.array().map(i32::from_le_bytes)
    }

    pub fn f32(&mut self) -> Result<f32, Error> {
        self.array().map(f32::from_le_bytes)
    }

    /// `parseInt64()`, for a count or a size.
    pub fn size(&mut self) -> Result<usize, Error> {
        let value = i64::from_le_bytes(self.array()?);
        usize::try_from(value).map_err(|_| error(format!("invalid size {value}")))
    }

    /// `parseNullTerminatedString()`.
    pub fn string(&mut self) -> Result<String, Error> {
        let length = self
            .rest()
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| error("unexpected end of file"))?;
        let bytes = self.take(length, 1)?;
        self.skip(1)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }
}
