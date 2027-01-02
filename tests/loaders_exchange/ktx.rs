use three_rs::loaders::KtxLoader;

use crate::check;
use crate::compressed::compressed;

#[test]
fn ktx_matches_three() {
    check("ktx", |bytes, _, _| {
        Ok(compressed(&KtxLoader::new().parse(bytes, true)?))
    });
}

/// The file has the faces of a level together; three takes them for levels.
#[test]
fn levels_of_a_ktx_cube_are_put_under_their_faces() {
    const LEVELS: u32 = 2;
    const FACES: u32 = 6;
    const BLOCK_BYTES: u32 = 8;
    let mut file = b"\xABKTX 11\xBB\r\n\x1A\n".to_vec();
    let header = [
        0x0403_0201,
        0,
        1,
        0,
        0x83f0,
        0x1907,
        4,
        4,
        0,
        0,
        FACES,
        LEVELS,
        0,
    ];
    file.extend(header.iter().flat_map(|word: &u32| word.to_le_bytes()));
    for level in 0..LEVELS {
        file.extend(BLOCK_BYTES.to_le_bytes());
        for face in 0..FACES {
            file.extend([(face * 10 + level) as u8; BLOCK_BYTES as usize]);
        }
    }
    let cube = KtxLoader::new().parse(&file, true).unwrap();
    let order: Vec<_> = cube.mipmaps.iter().map(|m| (m.data[0], m.width)).collect();
    let want: Vec<_> = (0..6)
        .flat_map(|f| [(f * 10, 4), (f * 10 + 1, 2)])
        .collect();
    assert_eq!(order, want);
}
