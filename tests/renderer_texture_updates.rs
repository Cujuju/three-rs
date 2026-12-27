//! Texture mutations without `set_needs_update()` in copies and compute passes (issue #57).
//!
//! One test function: each renderer builds its own device, and cargo runs test
//! functions inside a binary concurrently. Scenarios run in sequence under one
//! renderer, catching panics so every failure is reported in one run.

use std::rc::Rc;

use three_rs::math::{Box2, Vector2};
use three_rs::nodes::tsl::{
    float, instance_index, storage_texture, texture, texture_level, texture_store, uint, uv,
    vec2_join, vec4_join,
};
use three_rs::nodes::ComputeFlow;
use three_rs::textures::{Image, MinFilter, TextureFilter};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    Renderer, RendererParameters, Scene, Texture,
};

const SIZE: u32 = 32;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const YELLOW: [u8; 4] = [255, 255, 0, 255];

type Scenario = (&'static str, fn(&mut Renderer, &mut OrthographicCamera));

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 10.0;
    camera.update_matrix_world();
    camera
}

fn quad(material: MeshBasicNodeMaterial, x: f64, y: f64, scale: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(scale, scale, 1, 1)), Some(material));
    mesh.borrow_mut().position.set(x, y, 0.0);
    mesh
}

fn solid_texture(width: u32, height: u32, rgba: [u8; 4]) -> Texture {
    Texture::new(width, height, Some(rgba.repeat((width * height) as usize)))
}

fn quadrant_rgba() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(4 * 4 * 4);
    for y in 0..4 {
        for x in 0..4 {
            let color = match (y < 2, x < 2) {
                (true, true) => RED,
                (true, false) => GREEN,
                (false, true) => BLUE,
                (false, false) => YELLOW,
            };
            bytes.extend_from_slice(&color);
        }
    }
    bytes
}

fn pixel(renderer: &mut Renderer, x: u32, y: u32) -> [u8; 3] {
    let (w, _, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = (y as usize * w as usize + x as usize) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn clear_scene(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let empty = Scene::new();
    for _ in 0..6 {
        renderer.render(&empty, &mut *camera);
    }
}

fn fill_storage(
    renderer: &mut Renderer,
    storage: &Texture,
    width: u32,
    height: u32,
    rgba: [f32; 4],
) {
    let pos_x = instance_index().modulo(uint(width));
    let pos_y = instance_index().div(uint(width));
    let index_uv = vec2_join(vec![pos_x, pos_y]);
    let store = texture_store(
        &storage_texture(storage),
        index_uv,
        vec4_join(vec![
            float(rgba[0]),
            float(rgba[1]),
            float(rgba[2]),
            float(rgba[3]),
        ]),
    );
    let kernel = ComputeFlow::new(vec![store], (width * height) as usize);
    renderer.compute(&kernel).unwrap();
}

#[test]
fn texture_updates_without_needs_update() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    let mut camera = camera();

    let scenarios: &[Scenario] = &[
        (
            "seq1_copy_from_source_resized_without_needs_update",
            seq1_copy_from_source_resized_without_needs_update,
        ),
        (
            "seq2_copy_into_manual_mipmaps_with_generate_mipmaps_on",
            seq2_copy_into_manual_mipmaps_with_generate_mipmaps_on,
        ),
        (
            "seq3_storage_texture_resized_or_mipmaps_enabled_without_needs_update",
            seq3_storage_texture_resized_or_mipmaps_enabled_without_needs_update,
        ),
    ];

    let mut failures = Vec::new();
    for &(name, run) in scenarios {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(&mut renderer, &mut camera);
            clear_scene(&mut renderer, &mut camera);
        }));
        if let Err(payload) = result {
            let msg = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("non-string panic");
            failures.push(format!("  - {name}: {msg}"));
            renderer =
                Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
            renderer.set_pixel_ratio(1.0);
            renderer.set_size(SIZE as f64, SIZE as f64);
        }
    }

    assert!(
        failures.is_empty(),
        "{} scenario(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Issue #57 sequence 1: `copy_texture_to_texture` with no region, from a
/// source whose `set_size` was not followed by `set_needs_update()`.
fn seq1_copy_from_source_resized_without_needs_update(
    renderer: &mut Renderer,
    camera: &mut OrthographicCamera,
) {
    // 1a. Source resized larger without `set_needs_update()`: default copy uses
    // the uploaded GPU texture's 4x4 size instead of panicking on 8x8.
    {
        let src = solid_texture(4, 4, BLUE);
        let dst = solid_texture(4, 4, RED);
        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&src));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&dst));
        scene.add(&quad(m1, -0.5, 0.0, 1.0));
        scene.add(&quad(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);

        src.set_size(8, 8);
        renderer.copy_texture_to_texture(&src, &dst, None, None);

        renderer.render(&scene, &mut *camera);
        assert_eq!(
            pixel(renderer, 24, 16),
            [0, 0, 255],
            "1a: dst received 4x4 BLUE from uploaded src"
        );
    }
    clear_scene(renderer, camera);

    // 1b. Source resized smaller without `set_needs_update()`: default copy
    // still copies the full uploaded 4x4 GPU texture, not just 2x2.
    {
        let src = Texture::new(4, 4, Some(quadrant_rgba()));
        src.set_mag_filter(TextureFilter::Nearest);
        src.set_min_filter(MinFilter::Nearest);
        let dst = solid_texture(4, 4, RED);
        dst.set_mag_filter(TextureFilter::Nearest);
        dst.set_min_filter(MinFilter::Nearest);

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&src));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&dst));
        scene.add(&quad(m1, -0.5, 0.0, 1.0));
        scene.add(&quad(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        src.set_size(2, 2);
        renderer.copy_texture_to_texture(&src, &dst, None, None);

        renderer.render(&scene, &mut *camera);
        assert_eq!(
            pixel(renderer, 28, 22),
            [255, 255, 0],
            "1b: bottom-right quadrant YELLOW copied from full 4x4 GPU source"
        );
    }
    clear_scene(renderer, camera);

    // 1c. Destination resized larger without `set_needs_update()` cannot fit an
    // 8x8 source: panics with a message naming `set_needs_update()`.
    {
        let src = solid_texture(8, 8, BLUE);
        let dst = solid_texture(4, 4, RED);
        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(texture(&dst));
        scene.add(&quad(mat, 0.0, 0.0, 2.0));
        renderer.render(&scene, &mut *camera);

        dst.set_size(8, 8);
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            renderer.copy_texture_to_texture(&src, &dst, None, None);
        }))
        .expect_err("1c: copying 8x8 into 4x4 GPU destination must panic");
        let msg = err
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| err.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            msg.contains("set_needs_update()"),
            "1c: expected message naming set_needs_update(), got: {msg}"
        );
    }
    clear_scene(renderer, camera);

    // 1d. Explicit `src_region` outside the uploaded GPU source after
    // `set_size` without `set_needs_update()` names `set_needs_update()`.
    {
        let src = solid_texture(4, 4, BLUE);
        let dst = solid_texture(8, 8, RED);
        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(texture(&src));
        scene.add(&quad(mat, 0.0, 0.0, 2.0));
        renderer.render(&scene, &mut *camera);

        src.set_size(8, 8);
        let region = Box2::new(Vector2::new(0.0, 0.0), Vector2::new(8.0, 8.0));
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            renderer.copy_texture_to_texture(&src, &dst, Some(&region), None);
        }))
        .expect_err("1d: explicit 8x8 region on 4x4 GPU source must panic");
        let msg = err
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| err.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            msg.contains("set_needs_update()"),
            "1d: expected message naming set_needs_update(), got: {msg}"
        );
    }
}

/// Issue #57 sequence 2: `copy_texture_to_texture` into a texture that has its
/// own mipmaps while `generate_mipmaps` is on.
fn seq2_copy_into_manual_mipmaps_with_generate_mipmaps_on(
    renderer: &mut Renderer,
    camera: &mut OrthographicCamera,
) {
    // 2a. `Texture::new` leaves `generate_mipmaps = true`, then `set_mipmaps`
    // supplies manual levels (no `RENDER_ATTACHMENT` on the GPU texture).
    {
        let dst = solid_texture(4, 4, RED);
        dst.set_mipmaps(vec![
            Image::rgba8(4, 4, RED.repeat(16)),
            Image::rgba8(2, 2, YELLOW.repeat(4)),
            Image::rgba8(1, 1, GREEN.to_vec()),
        ]);
        let src = solid_texture(4, 4, BLUE);

        renderer.copy_texture_to_texture(&src, &dst, None, None);

        let scene = Scene::new();
        let mut m0 = MeshBasicNodeMaterial::new();
        m0.color_node = Some(texture_level(&dst, uv(), float(0.0)));
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture_level(&dst, uv(), float(1.0)));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&dst, uv(), float(2.0)));
        scene.add(&quad(m0, -0.5, 0.5, 1.0));
        scene.add(&quad(m1, 0.5, 0.5, 1.0));
        scene.add(&quad(m2, 0.0, -0.5, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 8), [0, 0, 255], "2a: mip 0 is BLUE");
        assert_eq!(
            pixel(renderer, 24, 8),
            [255, 255, 0],
            "2a: mip 1 keeps manual YELLOW"
        );
        assert_eq!(
            pixel(renderer, 16, 24),
            [0, 255, 0],
            "2a: mip 2 keeps manual GREEN"
        );
    }
    clear_scene(renderer, camera);

    // 2b. Manual mipmaps uploaded with `generate_mipmaps = false`, then
    // `set_generate_mipmaps(true)` (and even clearing CPU `mipmaps`) without
    // `set_needs_update()` must still respect the uploaded GPU texture.
    {
        let dst = solid_texture(4, 4, RED);
        dst.set_generate_mipmaps(false);
        dst.set_mipmaps(vec![
            Image::rgba8(4, 4, RED.repeat(16)),
            Image::rgba8(2, 2, YELLOW.repeat(4)),
            Image::rgba8(1, 1, GREEN.to_vec()),
        ]);
        let src = solid_texture(4, 4, BLUE);

        let scene = Scene::new();
        let mut m0 = MeshBasicNodeMaterial::new();
        m0.color_node = Some(texture_level(&dst, uv(), float(0.0)));
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture_level(&dst, uv(), float(1.0)));
        scene.add(&quad(m0, -0.5, 0.0, 1.0));
        scene.add(&quad(m1, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        dst.set_generate_mipmaps(true);
        dst.set_mipmaps(Vec::new());
        renderer.copy_texture_to_texture(&src, &dst, None, None);

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [0, 0, 255], "2b: mip 0 is BLUE");
        assert_eq!(
            pixel(renderer, 24, 16),
            [255, 255, 0],
            "2b: mip 1 keeps manual YELLOW"
        );
    }
    clear_scene(renderer, camera);

    // 2c. Normal generated-mipmap texture still regenerates mips after a copy.
    {
        let dst = solid_texture(4, 4, RED);
        let src = solid_texture(4, 4, BLUE);
        renderer.copy_texture_to_texture(&src, &dst, None, None);

        let scene = Scene::new();
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&dst, uv(), float(2.0)));
        scene.add(&quad(m2, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(
            pixel(renderer, 16, 16),
            [0, 0, 255],
            "2c: mip 2 regenerated to BLUE"
        );
    }
    clear_scene(renderer, camera);

    // 2d. Turning `generate_mipmaps` off after upload suppresses mipmap
    // regeneration on `copy_texture_to_texture`, matching three.js.
    {
        let dst = solid_texture(4, 4, RED);
        let src = solid_texture(4, 4, BLUE);

        let scene = Scene::new();
        let mut m0 = MeshBasicNodeMaterial::new();
        m0.color_node = Some(texture_level(&dst, uv(), float(0.0)));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&dst, uv(), float(2.0)));
        scene.add(&quad(m0, -0.5, 0.0, 1.0));
        scene.add(&quad(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);

        dst.set_generate_mipmaps(false);
        renderer.copy_texture_to_texture(&src, &dst, None, None);

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [0, 0, 255], "2d: mip 0 is BLUE");
        assert_eq!(
            pixel(renderer, 24, 16),
            [255, 0, 0],
            "2d: mip 2 stays RED while generate_mipmaps is false"
        );
    }
}

/// Issue #57 sequence 3: a storage texture whose size is changed, or whose
/// mipmaps are turned on, without `set_needs_update()`, then used by a compute
/// pass and drawn.
fn seq3_storage_texture_resized_or_mipmaps_enabled_without_needs_update(
    renderer: &mut Renderer,
    camera: &mut OrthographicCamera,
) {
    // 3a. Storage texture resized larger without `set_needs_update()`, then
    // written by compute and drawn (including mip 2).
    {
        let storage = Texture::storage(4, 4);
        fill_storage(renderer, &storage, 4, 4, [1.0, 0.0, 0.0, 1.0]);

        let scene = Scene::new();
        let mut m0 = MeshBasicNodeMaterial::new();
        m0.color_node = Some(texture_level(&storage, uv(), float(0.0)));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&storage, uv(), float(2.0)));
        scene.add(&quad(m0, -0.5, 0.0, 1.0));
        scene.add(&quad(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);

        storage.set_size(16, 16);
        fill_storage(renderer, &storage, 4, 4, [0.0, 1.0, 0.0, 1.0]);
        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [0, 255, 0], "3a: mip 0 is GREEN");
        assert_eq!(
            pixel(renderer, 24, 16),
            [0, 255, 0],
            "3a: mip 2 regenerated from uploaded 4x4 GPU texture"
        );
    }
    clear_scene(renderer, camera);

    // 3b. Storage texture resized smaller without `set_needs_update()`: mip 2
    // of the uploaded 4x4 GPU texture is still regenerated.
    {
        let storage = Texture::storage(4, 4);
        fill_storage(renderer, &storage, 4, 4, [1.0, 0.0, 0.0, 1.0]);

        let scene = Scene::new();
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&storage, uv(), float(2.0)));
        scene.add(&quad(m2, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 16, 16), [255, 0, 0]);

        storage.set_size(2, 2);
        fill_storage(renderer, &storage, 4, 4, [0.0, 0.0, 1.0, 1.0]);
        renderer.render(&scene, &mut *camera);
        assert_eq!(
            pixel(renderer, 16, 16),
            [0, 0, 255],
            "3b: mip 2 regenerated to BLUE despite smaller CPU size"
        );
    }
    clear_scene(renderer, camera);

    // 3c. Storage texture with `generate_mipmaps = false` turned on without
    // `set_needs_update()`, then written by compute and drawn.
    {
        let storage = Texture::storage(4, 4);
        storage.set_generate_mipmaps(false);
        fill_storage(renderer, &storage, 4, 4, [1.0, 0.0, 0.0, 1.0]);

        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(texture(&storage));
        scene.add(&quad(mat, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(storage.with_gpu(|g| g.mip_level_count()), 1);
        assert_eq!(pixel(renderer, 16, 16), [255, 0, 0]);

        storage.set_generate_mipmaps(true);
        fill_storage(renderer, &storage, 4, 4, [0.0, 1.0, 0.0, 1.0]);
        renderer.render(&scene, &mut *camera);
        assert_eq!(storage.with_gpu(|g| g.mip_level_count()), 1);
        assert_eq!(
            pixel(renderer, 16, 16),
            [0, 255, 0],
            "3c: 1-mip GPU storage texture draws GREEN without panicking"
        );
    }
    clear_scene(renderer, camera);

    // 3d. Storage texture whose color space (format) changed without
    // `set_needs_update()`, then written by compute and drawn.
    {
        let storage = Texture::storage(4, 4);
        let pos_x = instance_index().modulo(uint(4));
        let pos_y = instance_index().div(uint(4));
        let index_uv = vec2_join(vec![pos_x, pos_y]);
        let store = texture_store(
            &storage_texture(&storage),
            index_uv,
            vec4_join(vec![float(0.0), float(1.0), float(0.0), float(1.0)]),
        );
        let kernel = ComputeFlow::new(vec![store], 16);
        renderer.compute(&kernel).unwrap();

        let scene = Scene::new();
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&storage, uv(), float(2.0)));
        scene.add(&quad(m2, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 16, 16), [0, 255, 0]);

        storage.set_color_space(ColorSpace::Srgb);
        renderer.compute(&kernel).unwrap();
        renderer.render(&scene, &mut *camera);
        assert_eq!(
            pixel(renderer, 16, 16),
            [0, 255, 0],
            "3d: mipmap pass uses uploaded GPU format"
        );
    }
    clear_scene(renderer, camera);

    // 3e. Calling `set_needs_update()` after resizing a storage texture
    // reallocates the GPU texture to the new size and mip chain.
    {
        let storage = Texture::storage(4, 4);
        fill_storage(renderer, &storage, 4, 4, [1.0, 0.0, 0.0, 1.0]);

        let scene = Scene::new();
        let mut m3 = MeshBasicNodeMaterial::new();
        m3.color_node = Some(texture_level(&storage, uv(), float(3.0)));
        scene.add(&quad(m3, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(
            storage.with_gpu(|g| (g.width(), g.height(), g.mip_level_count())),
            (4, 4, 3)
        );

        storage.set_size(8, 8);
        storage.set_needs_update();
        fill_storage(renderer, &storage, 8, 8, [1.0, 1.0, 0.0, 1.0]);
        renderer.render(&scene, &mut *camera);
        assert_eq!(
            storage.with_gpu(|g| (g.width(), g.height(), g.mip_level_count())),
            (8, 8, 4)
        );
        assert_eq!(
            pixel(renderer, 16, 16),
            [255, 255, 0],
            "3e: resized storage texture with set_needs_update() builds mip 3"
        );
    }
    clear_scene(renderer, camera);

    // 3f. Changing a storage texture's format without `set_needs_update()` and
    // binding it to a new compute shader panics naming `set_needs_update()`.
    {
        let storage = Texture::storage(4, 4);
        fill_storage(renderer, &storage, 4, 4, [1.0, 0.0, 0.0, 1.0]);

        storage.set_texture_type(three_rs::textures::TextureType::HalfFloat);
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fill_storage(renderer, &storage, 4, 4, [0.0, 1.0, 0.0, 1.0]);
        }))
        .expect_err("3f: mismatched storage format without set_needs_update() must panic");
        let msg = err
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| err.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            msg.contains("set_needs_update()"),
            "3f: expected message naming set_needs_update(), got: {msg}"
        );
    }
    clear_scene(renderer, camera);

    // 3g. Turning `generate_mipmaps` off after upload suppresses storage mipmap
    // regeneration and leaves it pending until the flag is turned back on.
    {
        let storage = Texture::storage(4, 4);
        fill_storage(renderer, &storage, 4, 4, [1.0, 0.0, 0.0, 1.0]);

        let scene = Scene::new();
        let mut m0 = MeshBasicNodeMaterial::new();
        m0.color_node = Some(texture_level(&storage, uv(), float(0.0)));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture_level(&storage, uv(), float(2.0)));
        scene.add(&quad(m0, -0.5, 0.0, 1.0));
        scene.add(&quad(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);

        storage.set_generate_mipmaps(false);
        fill_storage(renderer, &storage, 4, 4, [0.0, 1.0, 0.0, 1.0]);
        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [0, 255, 0], "3g: mip 0 is GREEN");
        assert_eq!(
            pixel(renderer, 24, 16),
            [255, 0, 0],
            "3g: mip 2 stays RED while generate_mipmaps is false"
        );

        storage.set_generate_mipmaps(true);
        renderer.render(&scene, &mut *camera);
        assert_eq!(
            pixel(renderer, 24, 16),
            [0, 255, 0],
            "3g: pending mipmap rebuild runs once generate_mipmaps is re-enabled"
        );
    }
}
