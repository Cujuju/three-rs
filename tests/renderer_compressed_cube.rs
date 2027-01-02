//! `CompressedCubeTexture` on the GPU: one BC1 cube map with all its levels,
//! read from a DDS, a KTX and a KTX2 file. The three store faces and levels in
//! different orders, and every face of every level has its own colour.

use std::rc::Rc;

use three_rs::loaders::{DdsLoader, Ktx2Loader, KtxLoader};
use three_rs::nodes::tsl::{cube_texture_level, float, vec3};
use three_rs::textures::CubeTexture;
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters,
    Scene, ToneMapping,
};

/// The base level's side: 8, 4, 2 and 1 texels, so two levels are smaller than
/// the 4x4 block that holds them.
const SIDE: u32 = 8;
const LEVELS: u32 = 4;
const FACES: u32 = 6;
/// The side of the canvas square each face of each level is drawn to.
const CELL: u32 = 8;
const BLOCK_SIDE: u32 = 4;
/// BC1 keeps five or six bits a channel, and hardware may widen them its own way.
const TOLERANCE: u8 = 3;

/// The face directions, in px, nx, py, ny, pz, nz order. `cubeTexture()`
/// negates `x`, so the first two look the other way.
const DIRECTIONS: [[f64; 3]; FACES as usize] = [
    [-1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];

/// The RGB565 channels of a face of a level: no two are the same colour.
fn channels(face: u32, level: u32) -> [u32; 3] {
    [[0, 15, 31][face as usize % 3], face / 3 * 63, level * 10]
}

/// Every block of a face of a level, both endpoints its colour.
fn blocks(face: u32, level: u32) -> Vec<u8> {
    let [r, g, b] = channels(face, level);
    let endpoint = ((r << 11 | g << 5 | b) as u16).to_le_bytes();
    let block = [endpoint, endpoint, [0; 2], [0; 2]].concat();
    let across = (SIDE >> level).div_ceil(BLOCK_SIDE);
    block.repeat((across * across) as usize)
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// All six faces of a level.
fn level(level: u32) -> Vec<u8> {
    (0..FACES).flat_map(|face| blocks(face, level)).collect()
}

/// A DDS of `faces`: all levels of a face, then the next face.
fn dds(faces: std::ops::Range<u32>) -> Vec<u8> {
    let mut header = [0; 32];
    header[0] = u32::from_le_bytes(*b"DDS ");
    header[1] = 124; // dwSize
    header[2] = 0x20000; // DDSD_MIPMAPCOUNT
    header[3] = SIDE;
    header[4] = SIDE;
    header[7] = LEVELS;
    header[21] = u32::from_le_bytes(*b"DXT1");
    if faces.len() > 1 {
        header[28] = 0xfe00; // DDSCAPS2_CUBEMAP and its six faces
    }
    let mut file = words(&header);
    file.extend(faces.flat_map(|face| (0..LEVELS).flat_map(move |l| blocks(face, l))));
    file
}

/// All faces of a level, after the size of one, then the next level.
fn ktx() -> Vec<u8> {
    const RGBA_S3TC_DXT1: u32 = 33777;
    let mut file = b"\xabKTX 11\xbb\r\n\x1a\n".to_vec();
    file.extend(words(&[
        0x0403_0201,
        0,
        1,
        0,
        RGBA_S3TC_DXT1,
        0x1908,
        SIDE,
        SIDE,
        0,
        0,
        FACES,
        LEVELS,
        0,
    ]));
    for l in 0..LEVELS {
        file.extend(words(&[blocks(0, l).len() as u32]));
        file.extend(level(l));
    }
    file
}

/// All faces of a level, smallest level first, found through an index.
fn ktx2() -> Vec<u8> {
    const VK_FORMAT_BC1_RGBA_SRGB_BLOCK: u32 = 134;
    const HEADER_BYTES: usize = 80;
    const INDEX_BYTES: usize = 24;
    // A basic data format descriptor: BC1A, BT.709 primaries, sRGB transfer.
    let descriptor = words(&[
        44,
        0,
        0x28_0002,
        0x2_0180,
        0x303,
        8,
        0,
        0x3f_0000,
        0,
        0,
        u32::MAX,
    ]);
    let descriptor_offset = HEADER_BYTES + INDEX_BYTES * LEVELS as usize;

    let mut index = vec![Vec::new(); LEVELS as usize];
    let mut data = Vec::new();
    for l in (0..LEVELS).rev() {
        let offset = (descriptor_offset + descriptor.len() + data.len()) as u32;
        let length = level(l).len() as u32;
        index[l as usize] = words(&[offset, 0, length, 0, length, 0]);
        data.extend(level(l));
    }

    let mut file = b"\xabKTX 20\xbb\r\n\x1a\n".to_vec();
    file.extend(words(&[
        VK_FORMAT_BC1_RGBA_SRGB_BLOCK,
        1,
        SIDE,
        SIDE,
        0,
        0,
        FACES,
        LEVELS,
        0,
    ]));
    file.extend(words(&[
        descriptor_offset as u32,
        descriptor.len() as u32,
        0,
        0,
        0,
        0,
        0,
        0,
    ]));
    file.extend(index.concat());
    file.extend(descriptor);
    file.extend(data);
    file
}

fn linear_to_srgb(linear: f64) -> f64 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

/// Draws faces across and levels down, and compares each with its colour. An
/// sRGB texture comes back as it was stored, a linear one is encoded.
fn check(renderer: &mut Renderer, name: &str, texture: &CubeTexture, srgb: bool) {
    let (columns, rows) = (f64::from(FACES), f64::from(LEVELS));
    let mut camera = OrthographicCamera::new(
        -columns / 2.0,
        columns / 2.0,
        rows / 2.0,
        -rows / 2.0,
        0.1,
        10.0,
    );
    camera.object.position.z = 5.0;

    let square = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
    let scene = Scene::new();
    for l in 0..LEVELS {
        for (face, [x, y, z]) in DIRECTIONS.into_iter().enumerate() {
            let mut material = MeshBasicNodeMaterial::new();
            material.color_node = Some(cube_texture_level(texture, vec3(x, y, z), float(l)));
            let mesh = Mesh::new(Rc::clone(&square), material);
            mesh.borrow_mut().position.set(
                face as f64 + 0.5 - columns / 2.0,
                rows / 2.0 - 0.5 - f64::from(l),
                0.0,
            );
            scene.add(&mesh);
        }
    }
    renderer.render(&scene, &mut camera);

    let (width, _, pixels) = renderer.read_canvas_pixels().unwrap();
    for l in 0..LEVELS {
        for face in 0..FACES {
            let x = face * CELL + CELL / 2;
            let y = l * CELL + CELL / 2;
            let at = ((y * width + x) * 4) as usize;
            let [r, g, b] = channels(face, l);
            let expected = [(r, 31), (g, 63), (b, 31)].map(|(value, max)| {
                let stored = f64::from(value) / f64::from(max);
                let shown = if srgb { stored } else { linear_to_srgb(stored) };
                (shown * 255.0).round() as u8
            });
            assert!(
                (0..3).all(|c| pixels[at + c].abs_diff(expected[c]) <= TOLERANCE),
                "{name}, face {face}, level {l}: {:?}, not {expected:?}",
                &pixels[at..at + 3]
            );
        }
    }
}

#[test]
fn every_face_and_level_reaches_the_gpu() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(FACES * CELL), f64::from(LEVELS * CELL));
    renderer.tone_mapping = ToneMapping::None;
    if !renderer
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        eprintln!("skipped: this adapter has no BC textures");
        return;
    }

    let cube = DdsLoader::new().parse(&dds(0..FACES), true).unwrap();
    check(
        &mut renderer,
        "DDS",
        &cube.into_cube_texture().unwrap(),
        false,
    );
    let directory = std::env::temp_dir().join(format!("three-rs-cube-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let paths: [_; FACES as usize] = std::array::from_fn(|face| {
        let path = directory.join(format!("{face}.dds"));
        std::fs::write(&path, dds(face as u32..face as u32 + 1)).unwrap();
        path
    });
    let faces = DdsLoader::new().load_cube_faces(paths);
    std::fs::remove_dir_all(&directory).unwrap();
    check(&mut renderer, "six DDS files", &faces.unwrap(), false);
    let ktx = KtxLoader::new().parse(&ktx(), true).unwrap();
    check(
        &mut renderer,
        "KTX",
        &ktx.into_cube_texture().unwrap(),
        false,
    );
    let ktx2 = Ktx2Loader::new().parse(&ktx2()).unwrap();
    check(
        &mut renderer,
        "KTX2",
        &ktx2.into_cube_texture().unwrap(),
        true,
    );
}
