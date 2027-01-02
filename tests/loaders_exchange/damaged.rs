//! Cut short or with a byte changed, a binary file is read or refused, never a
//! panic.

use three_rs::loaders::*;

use crate::materials::Requests;
use crate::{input, oracle};

const CUTS: usize = 24;
const CHANGES: usize = 64;
/// Half of the changes are this near the start, where the headers are.
const HEADER_BYTES: usize = 128;

/// Damages every input of a format's oracle that is not a vendor asset, which
/// are large.
fn damage<T>(format: &str, parse: impl Fn(&[u8]) -> T) {
    let mut state = 1u32;
    let mut random = |below: usize| {
        state = state.wrapping_mul(48271);
        (state >> 8) as usize % below.max(1)
    };
    let cases = oracle(format);
    for case in cases.values().filter(|case| case["asset"].is_null()) {
        let bytes = input(case);
        for _ in 0..CUTS {
            parse(&bytes[..random(bytes.len())]);
        }
        for change in 0..CHANGES {
            let mut bytes = bytes.clone();
            let end = if change % 2 == 0 {
                HEADER_BYTES
            } else {
                usize::MAX
            };
            let at = random(bytes.len().min(end));
            if let Some(byte) = bytes.get_mut(at) {
                *byte = random(256) as u8;
            }
            parse(&bytes);
        }
    }
}

macro_rules! damaged {
    ($($format:ident: $parse:expr;)*) => {$(
        #[test]
        fn $format() {
            damage(stringify!($format), $parse);
        }
    )*};
}

damaged! {
    amf: |bytes| AmfLoader::new().parse(bytes);
    collada: |bytes| ColladaLoader::new().parse(&String::from_utf8_lossy(bytes), "");
    dds: |bytes| DdsLoader::new().parse(bytes, true);
    drc: |bytes| DracoLoader::new().parse(bytes);
    fbx: |bytes| FbxLoader::with_manager(Requests::default().manager()).parse(bytes, "");
    kmz: |bytes| KmzLoader::new().parse(bytes);
    ksplat: |bytes| KsplatLoader::new().parse(bytes);
    ktx: |bytes| KtxLoader::new().parse(bytes, true);
    md2: |bytes| Md2Loader::new().parse(bytes);
    mdd: |bytes| MddLoader::new().parse(bytes);
    nrrd: |bytes| NrrdLoader::new().parse(bytes);
    pcd: |bytes| PcdLoader::new().parse(bytes);
    pvr: |bytes| PvrLoader::new().parse(bytes, true);
    splat: |bytes| SplatLoader::new().parse(bytes);
    spz: |bytes| SpzLoader::new().parse(bytes);
    svg: |bytes| SvgLoader::new().parse(&String::from_utf8_lossy(bytes));
    tds: |bytes| TdsLoader::new().parse(bytes, "");
    tga: |bytes| TgaLoader::new().parse(bytes);
    three_mf: |bytes| ThreeMfLoader::new().parse(bytes);
    tiff: |bytes| TiffLoader::new().parse(bytes);
    tiff_jpeg: |bytes| TiffLoader::new().parse(bytes);
    usd: |bytes| UsdLoader::with_manager(Requests::default().manager()).parse(bytes, "");
    vox: |bytes| VoxLoader::new().parse(bytes);
}
