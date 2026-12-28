//! `LightMapper`, `SeamStitchGenerator` and `GutterFillGenerator` on the GPU,
//! against three.js r188's frame of `tools/dump-pages/baking_pipeline.html`,
//! which has the same scene and says what the tiles are:
//!
//! ```sh
//! node tools/dump-webgpu.mjs baking_pipeline \
//!     --html tools/dump-pages/baking_pipeline.html
//! cp target/dumps/baking_pipeline/actual_full.png \
//!     tests/fixtures/baking_pipeline/three.png
//! ```
//!
//! Then the light map is baked with half float sums, which should not show, and
//! everything is run again, at another size and back, into the targets of
//! the first run.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::lighting::{LightMapper, LightMapperOptions};
use three_rs::addons::utils::{
    unwrap_uvs, GutterFillGenerator, SeamStitchGenerator, UnwrapUvsOptions,
};
use three_rs::cameras::PerspectiveCamera;
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry};
use three_rs::lights::{DirectionalLight, PointLight};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::Vector3;
use three_rs::nodes::tsl::*;
use three_rs::nodes::NodeRef;
use three_rs::objects::{Group, Mesh, QuadMesh, Scene};
use three_rs::renderer::{RenderTarget, RenderTargetOptions, Renderer, RendererParameters};
use three_rs::textures::{MinFilter, Texture, TextureType};
use three_rs::Color;

const WIDTH: usize = 800;
const HEIGHT: usize = 500;
const SIZE: u32 = 200;

/// The page's tiles: x, y, width and height as far as the canvas goes.
const TILES: [(&str, [usize; 4]); 13] = [
    ("light map", [0, 0, 200, 200]),
    ("stitched", [200, 0, 200, 200]),
    ("filled", [400, 0, 200, 200]),
    ("lit light map", [600, 0, 200, 200]),
    ("variance", [0, 200, 200, 200]),
    ("position", [200, 200, 200, 200]),
    ("normal", [400, 200, 200, 200]),
    ("the box", [600, 200, 200, 200]),
    ("light map alpha", [0, 400, 100, 100]),
    ("stitched alpha", [100, 400, 100, 100]),
    ("filled alpha", [200, 400, 100, 100]),
    ("lit light map alpha", [300, 400, 100, 100]),
    ("filled level 1", [400, 400, 100, 100]),
];

/// The largest difference of a channel, of 255, that is rounding.
const TOLERANCE: u8 = 2;

type Pixels = Vec<[u8; 4]>;

/// A point light at the panel and a tint of the walls, a different share of it
/// in every sample.
fn irradiance(position: NodeRef, normal: NodeRef, sample: NodeRef) -> NodeRef {
    let to_light = to_var(None, vec3(0.0, 4.5, 0.0).sub(position.clone()));
    let lambert = to_light.normalize().dot(normal).max(0.0);
    let direct = lambert
        .mul(24.0)
        .div(to_light.dot(to_light.clone()).add(1.0));
    let tint = vec3_join(vec![
        position.x().mul(-0.1).add(0.4),
        float(0.4),
        position.x().mul(0.1).add(0.4),
    ]);
    tint.add(direct).mul(fract(sample.mul(0.618)).add(0.5))
}

fn cornell_box() -> (Scene, ObjectRef) {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x111111));
    let room = Group::new();
    scene.add(&room);

    let material =
        |color, roughness| MeshBasicNodeMaterial::standard(Color::from_hex(color), roughness, 0.0);
    let wall = material(0xcccccc, 1.0);
    let mut front = material(0xcccccc, 1.0);
    front.side = Side::Back;
    let add = |geometry: BufferGeometry,
               material: &MeshBasicNodeMaterial,
               position: [f64; 3],
               rotation: [f64; 3]| {
        let mesh = Mesh::new(Rc::new(geometry), material.clone());
        {
            let mut mesh = mesh.borrow_mut();
            mesh.position.set(position[0], position[1], position[2]);
            mesh.set_rotation(rotation[0], rotation[1], rotation[2]);
        }
        room.add(&mesh);
    };
    let plane = |height| plane_geometry(6.0, height, 1, 1);
    add(plane(6.0), &wall, [0.0; 3], [-PI / 2.0, 0.0, 0.0]);
    add(plane(6.0), &wall, [0.0, 5.0, 0.0], [PI / 2.0, 0.0, 0.0]);
    add(plane(5.0), &wall, [0.0, 2.5, -3.0], [0.0; 3]);
    add(plane(5.0), &front, [0.0, 2.5, 3.0], [0.0; 3]);
    let red = material(0xff0000, 1.0);
    add(plane(5.0), &red, [-3.0, 2.5, 0.0], [0.0, PI / 2.0, 0.0]);
    let green = material(0x00ff00, 1.0);
    add(plane(5.0), &green, [3.0, 2.5, 0.0], [0.0, -PI / 2.0, 0.0]);
    add(
        box_geometry(1.2, 2.5, 1.2, 1, 1, 1),
        &material(0xeeeeee, 1.0),
        [-0.8, 1.25, -0.8],
        [0.0, PI / 8.0, 0.0],
    );
    add(
        sphere_geometry(0.65, 32, 32),
        &material(0x0044ff, 0.15),
        [1.0, 0.65, 0.5],
        [0.0; 3],
    );

    let options = UnwrapUvsOptions {
        resolution: SIZE,
        padding: 3.0,
        ..Default::default()
    };
    unwrap_uvs(&room, &options).expect("the room has an atlas");
    (scene, room)
}

fn half_float_target(size: u32, depth_buffer: bool) -> RenderTarget {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.depth_buffer = depth_buffer;
    RenderTarget::new_with_options(size, size, options).unwrap()
}

/// The page's quad.
fn tiles(maps: &Maps, view: &Texture) -> QuadMesh {
    let load = |map: &Texture, coord: &NodeRef| texture_load(map, coord.clone());
    let pixel = to_var(None, screen_coordinate().to_ivec2());
    let color = to_var(None, vec3(0.0, 0.0, 0.0));
    let mut statements = vec![pixel.clone(), color.clone()];

    for (name, [x, y, side, _]) in TILES {
        let coord = to_var(None, pixel.sub(ivec2(int(x as i64), int(y as i64))));
        let value = match name {
            "light map" => load(&maps.light_map, &coord).rgb().mul(0.1),
            "stitched" => load(&maps.stitched, &coord).rgb().mul(0.1),
            "filled" => load(&maps.filled, &coord).rgb().mul(0.1),
            "lit light map" => load(&maps.lit, &coord).rgb().mul(0.02),
            "variance" => load(&maps.variance, &coord)
                .x()
                .mul(4.0)
                .add(0.25)
                .to_vec3(),
            "position" => {
                let value = load(&maps.position, &coord);
                let chart = fract(value.w().mul(0.13));
                value.rgb().mul(0.1).add(0.4).mul(chart)
            }
            "normal" => load(&maps.normal, &coord).rgb().mul(0.5).add(0.5),
            "the box" => load(view, &coord).rgb(),
            "light map alpha" => load(&maps.light_map, &coord).w().to_vec3(),
            "stitched alpha" => load(&maps.stitched, &coord).w().to_vec3(),
            "filled alpha" => load(&maps.filled, &coord).w().to_vec3(),
            "lit light map alpha" => load(&maps.lit, &coord).w().to_vec3(),
            // The port has no `textureLoad` of a level of a 2D map: a sample
            // at the center of the texel is its value.
            "filled level 1" => {
                let uv = coord.to_vec2().add(0.5).div(f64::from(SIZE / 2));
                texture_level(&maps.filled, uv, float(1.0)).rgb().mul(0.1)
            }
            _ => unreachable!(),
        };
        let inside = coord
            .x()
            .greater_than_equal(int(0))
            .and(coord.y().greater_than_equal(int(0)))
            .and(coord.x().less_than(int(side as i64)))
            .and(coord.y().less_than(int(side as i64)));
        statements.push(coord);
        statements.push(if_then(inside, vec![color.assign(value)]));
    }

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(block(statements, vec4_join(vec![color, float(1.0)])));
    QuadMesh::new(material)
}

struct Maps {
    light_map: Texture,
    stitched: Texture,
    filled: Texture,
    lit: Texture,
    variance: Texture,
    position: Texture,
    normal: Texture,
}

fn canvas(renderer: &mut Renderer) -> Pixels {
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

fn three() -> Pixels {
    let png: &[u8] = include_bytes!("fixtures/baking_pipeline/three.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width as usize, info.height as usize), (WIDTH, HEIGHT));
    match info.color_type {
        png::ColorType::Rgb => {
            let pixels = pixels.as_chunks::<3>().0;
            pixels.iter().map(|&[r, g, b]| [r, g, b, 255]).collect()
        }
        png::ColorType::Rgba => pixels.as_chunks::<4>().0.to_vec(),
        color => panic!("a screenshot in {color:?}"),
    }
}

#[test]
fn the_maps_match_three() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);
    if !renderer
        .features()
        .contains(wgpu::Features::FLOAT32_BLENDABLE)
    {
        println!("skipped: the adapter cannot blend floats, so three's variance is not there");
        return;
    }

    let (scene, room) = cornell_box();
    let meshes = room.children();

    let options = LightMapperOptions {
        variance: true,
        guides: true,
        ..Default::default()
    };
    let mut light_mapper = LightMapper::new(&renderer, SIZE, irradiance, options).unwrap();
    light_mapper.add_objects(&meshes);
    light_mapper.update(&mut renderer, 6);
    light_mapper.update(&mut renderer, 10);
    assert_eq!(light_mapper.samples(), 16);

    let sun = DirectionalLight::new(Color::from_hex(0xffeecc), 2.0);
    sun.borrow_mut().position.set(1.0, 2.0, 3.0);
    let lamp = PointLight::new(Color::from_hex(0x88aaff), 30.0, 0.0);
    lamp.borrow_mut().position.set(1.0, 3.0, 1.0);
    let options = LightMapperOptions {
        lights: vec![sun, lamp],
        ..Default::default()
    };
    let mut lit_mapper = LightMapper::new(&renderer, SIZE, irradiance, options).unwrap();
    lit_mapper.add_objects(&meshes);
    lit_mapper.update(&mut renderer, 4);

    let mut seam_stitch = SeamStitchGenerator::new();
    seam_stitch.set_geometry(&room);
    let stitched = seam_stitch
        .generate(&mut renderer, &light_mapper.texture(), None)
        .unwrap();

    let filled = half_float_target(1, false);
    filled.set_generate_mipmaps(true);
    filled
        .texture()
        .set_min_filter(MinFilter::LinearMipmapLinear);
    let mut gutter_fill = GutterFillGenerator::new();
    let filled = gutter_fill
        .generate(&mut renderer, &stitched.texture(), Some(filled))
        .unwrap();

    for mesh in &meshes {
        let mut mesh = mesh.borrow_mut();
        mesh.payload.material_mut().unwrap().light_map_node = Some(texture(&filled.texture()));
    }

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 2.5, 8.0);
    camera.look_at(&Vector3::new(0.0, 2.5, 0.0));

    let view = half_float_target(SIZE, true);
    let maps = Maps {
        light_map: light_mapper.texture(),
        stitched: stitched.texture(),
        filled: filled.texture(),
        lit: lit_mapper.texture(),
        variance: light_mapper.variance_texture().unwrap(),
        position: light_mapper.position_texture().unwrap(),
        normal: light_mapper.normal_texture().unwrap(),
    };
    let quad = tiles(&maps, &view.texture());
    let mut frame = |renderer: &mut Renderer| {
        renderer.set_render_target(Some(view.clone()));
        renderer.render(&scene, &mut camera);
        renderer.set_render_target(None);
        renderer.render_quad(&quad);
        canvas(renderer)
    };

    let actual = frame(&mut renderer);
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/baking_pipeline.png");
    let (width, height) = (WIDTH as u32, HEIGHT as u32);
    three_rs::testing::write_png(path, width, height, actual.as_flattened());
    println!("the port's frame: {path}");

    let expected = three();
    let mut failures = Vec::new();
    for (name, [x, y, width, height]) in TILES {
        let (mut off, mut largest) = (0, 0);
        for i in (y..y + height).flat_map(|y| (x..x + width).map(move |x| y * WIDTH + x)) {
            let difference = (0..3)
                .map(|c| actual[i][c].abs_diff(expected[i][c]))
                .max()
                .unwrap();
            off += usize::from(difference > TOLERANCE);
            largest = largest.max(difference);
        }
        println!("{name}: {off} pixels off, the largest difference {largest}");
        if off > 0 {
            failures.push(name);
        }
    }
    assert!(failures.is_empty(), "not three's: {failures:?}");

    // Half float sums, what a device that cannot blend floats gets.
    let mut half =
        LightMapper::with_float_sums(false, SIZE, irradiance, Default::default()).unwrap();
    half.add_objects(&meshes);
    half.update(&mut renderer, 16);
    assert!(half.variance_texture().is_none());
    let half_quad = tiles(
        &Maps {
            light_map: half.texture(),
            ..maps
        },
        &view.texture(),
    );
    renderer.render_quad(&half_quad);
    let half = canvas(&mut renderer);
    let largest = (0..SIZE as usize)
        .flat_map(|y| (0..SIZE as usize).map(move |x| y * WIDTH + x))
        .flat_map(|i| (0..3).map(move |c| (i, c)))
        .map(|(i, c)| half[i][c].abs_diff(actual[i][c]))
        .max();
    println!("half float sums: the largest difference {largest:?}");
    assert!(
        largest <= Some(TOLERANCE),
        "half float sums bake another map"
    );

    // Another map in between, with fewer levels and another system, then all
    // of it again.
    let mut small = LightMapper::new(&renderer, 64, irradiance, Default::default()).unwrap();
    small.add_objects(&meshes);
    small.update(&mut renderer, 1);
    let small_stitched = seam_stitch
        .generate(&mut renderer, &small.texture(), None)
        .unwrap();
    gutter_fill
        .generate(&mut renderer, &small_stitched.texture(), None)
        .unwrap();

    light_mapper.reset();
    light_mapper.update(&mut renderer, 16);
    seam_stitch
        .generate(
            &mut renderer,
            &light_mapper.texture(),
            Some(stitched.clone()),
        )
        .unwrap();
    gutter_fill
        .generate(&mut renderer, &stitched.texture(), Some(filled.clone()))
        .unwrap();
    let again = frame(&mut renderer);
    let off = actual.iter().zip(&again).filter(|(a, b)| a != b).count();
    assert_eq!(off, 0, "pixels that differ when baked again");
}
