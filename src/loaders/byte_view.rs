//! `DataView` and typed array allocation as the binary format loaders use them:
//! what throws a `RangeError` in JavaScript is an error rather than a panic.

use crate::error::Error;

/// `new DataView( buffer )`, with the loader to name in a `RangeError`.
#[derive(Clone, Copy)]
pub(super) struct ByteView<'a> {
    bytes: &'a [u8],
    loader: &'static str,
}

/// Each `name: type = conversion` becomes a reader returning `Result<type>`.
macro_rules! readers {
    ($($name:ident: $ty:ty = $from:ident;)*) => {
        $(
            #[doc = concat!("Reads a `", stringify!($ty), "` with `", stringify!($from), "`.")]
            pub(super) fn $name(&self, offset: usize) -> Result<$ty, Error> {
                Ok(<$ty>::$from(self.array(offset)?))
            }
        )*
    };
}

impl<'a> ByteView<'a> {
    pub(super) fn new(bytes: &'a [u8], loader: &'static str) -> Self {
        Self { bytes, loader }
    }

    /// `view.byteLength`.
    pub(super) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// `new Uint8Array( buffer, offset, length )`.
    pub(super) fn slice(&self, offset: usize, length: usize) -> Result<&'a [u8], Error> {
        offset
            .checked_add(length)
            .and_then(|end| self.bytes.get(offset..end))
            .ok_or_else(|| {
                Error::model(
                    self.loader,
                    format!("{length} bytes at offset {offset} are outside the file"),
                )
            })
    }

    fn array<const N: usize>(&self, offset: usize) -> Result<[u8; N], Error> {
        let mut out = [0; N];
        out.copy_from_slice(self.slice(offset, N)?);
        Ok(out)
    }

    readers! {
        u8: u8 = from_le_bytes;
        u16_le: u16 = from_le_bytes;
        i16_le: i16 = from_le_bytes;
        u32_le: u32 = from_le_bytes;
        i32_le: i32 = from_le_bytes;
        f32_le: f32 = from_le_bytes;
        f64_le: f64 = from_le_bytes;
        u64_le: u64 = from_le_bytes;
        u32_be: u32 = from_be_bytes;
    }
}

/// `new Uint8Array( length )` and friends: the `RangeError` JavaScript throws
/// for a length it cannot allocate, instead of an abort.
pub(super) fn zeroed<T: Copy + Default>(
    loader: &'static str,
    length: Option<usize>,
) -> Result<Vec<T>, Error> {
    let mut out = Vec::new();
    match length {
        Some(length) if out.try_reserve_exact(length).is_ok() => {
            out.resize(length, T::default());
            Ok(out)
        }
        _ => Err(Error::model(loader, "Invalid typed array length")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_bounds_checked() {
        let view = ByteView::new(&[1, 2, 3, 4, 5], "TestLoader");
        assert_eq!(view.u32_le(1).unwrap(), 0x0504_0302);
        assert_eq!(view.u32_be(0).unwrap(), 0x0102_0304);
        assert!(view.u32_le(2).is_err());
        assert!(view.u8(usize::MAX).is_err());
        assert!(zeroed::<u8>("TestLoader", None).is_err());
        assert!(zeroed::<f64>("TestLoader", Some(usize::MAX)).is_err());
    }
}
