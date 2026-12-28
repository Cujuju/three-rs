//! `unzipSync()` of `three.js/examples/jsm/libs/fflate.module.js`, which the
//! loaders of zipped formats use. An entry whose size differs from the one the
//! archive states is an error, where fflate pads or cuts it.

use super::byte_view::ByteView;
use super::inflate::inflate_raw;
use super::js_object::JsObject;
use crate::error::Error;

const END_SIGNATURE: u32 = 0x0605_4b50;
const END_BYTES: usize = 22;
/// The longest comment there can be after the end record.
const MAX_COMMENT_BYTES: usize = u16::MAX as usize;
const ZIP64_END_SIGNATURE: u32 = 0x0606_4b50;
/// From the end record back to the ZIP64 locator's offset.
const ZIP64_LOCATOR_OFFSET: usize = 12;
const ZIP64_EXTRA_FIELD: u16 = 1;
const ENTRY_BYTES: usize = 46;
const LOCAL_ENTRY_BYTES: usize = 30;
const UTF8_NAME: u16 = 1 << 11;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// The files of an archive by name, in the order of its directory. A failure
/// is attributed to `loader`.
pub(super) fn unzip(data: &[u8], loader: &'static str) -> Result<JsObject<Vec<u8>>, Error> {
    let error = |reason: &str| Error::model(loader, reason);
    let view = ByteView::new(data, loader);
    let offset_of = |v: u64| usize::try_from(v).unwrap_or(usize::MAX);

    let last = data.len().checked_sub(END_BYTES);
    let last = last.ok_or_else(|| error("invalid zip data"))?;
    let first = last.saturating_sub(MAX_COMMENT_BYTES);
    let mut ends = (first..=last).rev();
    let end = ends
        .find(|&at| view.u32_le(at).is_ok_and(|v| v == END_SIGNATURE))
        .ok_or_else(|| error("invalid zip data"))?;

    let mut count = u32::from(view.u16_le(end + 8)?);
    let mut at = view.u32_le(end + 16)? as usize;
    let mut zip64 = false;
    if count != 0 && (at == u32::MAX as usize || count == u32::from(u16::MAX)) {
        let locator = end.checked_sub(ZIP64_LOCATOR_OFFSET);
        let record = view.u32_le(locator.ok_or_else(|| error("invalid zip data"))?)? as usize;
        zip64 = view.u32_le(record)? == ZIP64_END_SIGNATURE;
        if zip64 {
            count = view.u32_le(record + 32)?;
            at = view.u32_le(record + 48)? as usize;
        }
    }

    let mut remaining = super::MAX_DECODED_BYTES;
    let mut files = JsObject::default();
    for _ in 0..count {
        let entry = view.slice(at, ENTRY_BYTES)?;
        let entry = ByteView::new(entry, loader);
        let name_length = usize::from(entry.u16_le(28)?);
        let extra_length = usize::from(entry.u16_le(30)?);
        let name = view.slice(at + ENTRY_BYTES, name_length)?;
        let name = if entry.u16_le(8)? & UTF8_NAME == 0 {
            name.iter().copied().map(char::from).collect()
        } else {
            String::from_utf8_lossy(name).into_owned()
        };
        let extra = at + ENTRY_BYTES + name_length;
        let mut packed = entry.u32_le(20)? as usize;
        let mut size = entry.u32_le(24)? as usize;
        let mut offset = entry.u32_le(42)? as usize;
        if zip64 && packed == u32::MAX as usize {
            let mut field = extra;
            while view.u16_le(field)? != ZIP64_EXTRA_FIELD {
                field += 4 + usize::from(view.u16_le(field + 2)?);
            }
            size = offset_of(view.u64_le(field + 4)?);
            packed = offset_of(view.u64_le(field + 12)?);
            offset = offset_of(view.u64_le(field + 20)?);
        }

        let local = ByteView::new(view.slice(offset, LOCAL_ENTRY_BYTES)?, loader);
        let skipped = usize::from(local.u16_le(26)?) + usize::from(local.u16_le(28)?);
        let packed = view.slice(offset + LOCAL_ENTRY_BYTES + skipped, packed)?;
        remaining = remaining
            .checked_sub(size)
            .ok_or_else(|| error("archive exceeds the decoded size limit"))?;
        let bytes = match entry.u16_le(10)? {
            STORED if packed.len() == size => packed.to_vec(),
            STORED => return Err(error("a file does not have its stated length")),
            DEFLATED => inflate_raw(packed, size).map_err(error)?,
            method => return Err(error(&format!("unknown compression type {method}"))),
        };
        if bytes.len() != size {
            return Err(error("a file does not have its stated length"));
        }
        files.set(name, bytes);
        at = extra + extra_length + usize::from(entry.u16_le(32)?);
    }
    Ok(files)
}
