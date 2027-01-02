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
                Error::parse(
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

    /// The `N` little-endian 32-bit words at `offset`, a container's header.
    pub(super) fn words_le<const N: usize>(&self, offset: usize) -> Result<[u32; N], Error> {
        let bytes = self.slice(offset, N * size_of::<u32>())?;
        let mut words = [0; N];
        for (word, bytes) in words.iter_mut().zip(bytes.as_chunks().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        Ok(words)
    }

    readers! {
        u8: u8 = from_le_bytes;
        u16_le: u16 = from_le_bytes;
        i16_le: i16 = from_le_bytes;
        u32_le: u32 = from_le_bytes;
        i32_le: i32 = from_le_bytes;
        u64_le: u64 = from_le_bytes;
        f32_le: f32 = from_le_bytes;
        f64_le: f64 = from_le_bytes;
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
        _ => Err(Error::parse(loader, "Invalid typed array length")),
    }
}

/// The most bytes an image may decode to: 16384 texels a side, the most WebGPU
/// offers, of eight bytes. A few bytes of header can ask for any size.
pub(super) const MAX_IMAGE_BYTES: usize = 16384 * 16384 * 8;

/// An image's buffer, its length the product of `sizes`: an error where that
/// passes [`MAX_IMAGE_BYTES`] or there is no memory for it.
pub(super) fn image_buffer<T: Copy>(
    loader: &'static str,
    sizes: &[usize],
    fill: T,
) -> Result<Vec<T>, Error> {
    let length = sizes.iter().try_fold(1usize, |all, n| all.checked_mul(*n));
    let mut out = Vec::new();
    match length.filter(|n| *n <= MAX_IMAGE_BYTES / size_of::<T>()) {
        Some(length) if out.try_reserve_exact(length).is_ok() => {
            out.resize(length, fill);
            Ok(out)
        }
        _ => Err(Error::parse(loader, "the image is too large")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_bounds_checked() {
        let view = ByteView::new(&[1, 2, 3, 4, 5], "TestLoader");
        assert_eq!(view.u32_be(1).unwrap(), 0x0203_0405);
        assert!(view.u32_be(2).is_err());
        assert!(view.u32_be(usize::MAX).is_err());
        assert!(view.slice(5, 0).unwrap().is_empty());
        assert!(zeroed::<u8>("TestLoader", None).is_err());
        assert!(zeroed::<f64>("TestLoader", Some(usize::MAX)).is_err());
        assert_eq!(image_buffer("TestLoader", &[2, 3], 7).unwrap(), [7; 6]);
        for sizes in [[65535, 65535], [usize::MAX, 2]] {
            assert!(image_buffer("TestLoader", &sizes, 0u8).is_err());
        }
    }
}
