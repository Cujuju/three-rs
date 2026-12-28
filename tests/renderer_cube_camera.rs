//! `CubeCamera`'s faces, against the cube it captured.
//!
//! A `CubeCamera` at the origin of a scene whose only content is the pisa cube
//! as its background captures that cube again, so projecting the capture onto
//! spherical harmonics must give the coefficients projecting the PNGs gives. They differ only by the
//! capture: the render target is RGBA8 in `NoColorSpace`, so the linear
//! radiance is rounded to 1/255 where the PNGs round the sRGB-encoded value,
//! and the background is sampled with linear filtering at a different
//! resolution (256² against the PNGs' own). That is a fraction of a percent
//! of `c0`; a face read back mirrored, swapped with its opposite or upside
//! down moves the odd bands by far more.
//!
//! The two projections are `LightProbeGenerator`'s `fromCubeRenderTarget()` and
//! `fromCubeTexture()` as three.js had them before r188 emptied that class;
//! they live here because the comparison is all that still needs them.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use three_rs::math::{Color, SphericalHarmonics3, Vector3};
use three_rs::textures::TextureType;
use three_rs::{
    CubeCamera, CubeRenderTarget, CubeTextureLoader, Renderer, RendererParameters, Scene,
};

/// Six square RGBA8 faces onto the SH basis, each texel weighted by the solid
/// angle it subtends. `u` runs -1..1 left to right, `v` 1..-1 top to bottom.
fn project(faces: &[Vec<u8>], srgb: bool) -> SphericalHarmonics3 {
    let mut sh = SphericalHarmonics3::default();
    let mut total_weight = 0.0;
    for (face, data) in faces.iter().enumerate() {
        let width = (data.len() / 4).isqrt(); // assumed to be square
        let pixel_size = 2.0 / width as f64;
        for (index, texel) in data.as_chunks::<4>().0.iter().enumerate() {
            let [r, g, b] = [texel[0], texel[1], texel[2]].map(|c| f64::from(c) / 255.0);
            let mut color = Color::new(r, g, b);
            if srgb {
                color.convert_srgb_to_linear();
            }
            let u = -1.0 + ((index % width) as f64 + 0.5) * pixel_size;
            let v = 1.0 - ((index / width) as f64 + 0.5) * pixel_size;
            let mut dir = coord(face, u, v);
            let length_sq = dir.length_sq();
            let weight = 4.0 / (length_sq.sqrt() * length_sq);
            total_weight += weight;
            dir.normalize();
            let basis = SphericalHarmonics3::static_get_basis_at(&dir);
            for (c, b) in sh.coefficients.iter_mut().zip(basis) {
                c.x += b * color.r * weight;
                c.y += b * color.g * weight;
                c.z += b * color.b * weight;
            }
        }
    }
    let norm = 4.0 * std::f64::consts::PI / total_weight;
    for c in &mut sh.coefficients {
        c.x *= norm;
        c.y *= norm;
        c.z *= norm;
    }
    sh
}

/// The point on the unit cube of a texel of `face`. The generator writes this
/// table twice, once per method and with different signs, but at `flip = 1`
/// (WebGPU) both come to this one.
fn coord(face: usize, u: f64, v: f64) -> Vector3 {
    match face {
        0 => Vector3::new(-1.0, v, -u),
        1 => Vector3::new(1.0, v, u),
        2 => Vector3::new(-u, 1.0, -v),
        3 => Vector3::new(-u, -1.0, v),
        4 => Vector3::new(-u, v, 1.0),
        _ => Vector3::new(u, v, -1.0),
    }
}

#[test]
fn cube_camera_capture_projects_like_the_cube_it_captured() {
    let dir = three_rs::testing::three_js_dir().join("examples/textures/cube/pisa/");
    if !dir.exists() {
        eprintln!("skipping: no pisa cube at {}", dir.display());
        return;
    }
    let cube_texture = CubeTextureLoader::new()
        .set_path(dir)
        .load(["px.png", "nx.png", "py.png", "ny.png", "pz.png", "nz.png"])
        .unwrap();
    let images: Vec<Vec<u8>> = cube_texture
        .borrow()
        .images
        .iter()
        .map(|image| image.data.to_vec())
        .collect();
    let want = project(&images, true);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let mut scene = Scene::new();
    scene.set_background(cube_texture);

    let mut cube_camera = CubeCamera::new(
        1.0,
        1000.0,
        CubeRenderTarget::new(256, TextureType::UnsignedByte).unwrap(),
    );
    cube_camera.update(&mut renderer, &mut scene);
    let faces: Vec<Vec<u8>> = (0..6)
        .map(|face| {
            let texture = &cube_camera.render_target.texture;
            renderer.read_cube_pixels_rgba8(texture, face, 0).unwrap().2
        })
        .collect();
    let got = project(&faces, false);

    let scale = want.coefficients[0].x.abs();
    for (index, (want, got)) in want.coefficients.iter().zip(&got.coefficients).enumerate() {
        for (channel, (want, got)) in [(want.x, got.x), (want.y, got.y), (want.z, got.z)]
            .into_iter()
            .enumerate()
        {
            assert!(
                (want - got).abs() <= 0.01 * scale,
                "c{index}[{channel}]: the capture gives {got}, the PNGs {want} \
                 (c0.r is {scale})"
            );
        }
    }
}
