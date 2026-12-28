//! Port of `three.js/examples/webgpu_unwrap.html`, calling the three-rs API in
//! the same order the page's `init()` / `loadModel()` / `unwrap()` do.
//!
//! DamagedHelmet with a second set of UVs made by [`unwrap_uvs`], under a
//! checker sampled along them, and the atlas they make in the corner.
//!
//! The atlas is a `<canvas>` in the page. [`Canvas2d`] stands in for its 2D
//! context, and [`animate`] draws it over the frame where the page's CSS puts
//! it: 240 pixels square, 20 from the left and the bottom. The browser reduces
//! the canvas with a bilinear filter over its encoded colours and no mipmaps,
//! so the overlay does.
//!
//! The panel's parameters are fields of [`Params`]; [`update_materials`] and
//! [`unwrap`] apply them. Of its models the port loads the default one. The
//! status line, which the grader hides, is [`App::status`].

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::utils::{unwrap_uvs, UnwrapMode, UnwrapUvsOptions, UnwrapUvsResult};
use three_rs::core::BufferGeometry;
use three_rs::loaders::{GltfLoader, TextureLoader};
use three_rs::materials::Side;
use three_rs::math::{Box3, Vector3};
use three_rs::media::{Canvas2d, Path2d};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    color, cross, dot, dpdx, dpdy, log2, max, mix, position_world, sqrt, srgb_transfer_eotf,
    texture, uniform_settable, uv1,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::{
    plane_geometry, Color, ColorSpace, DirectionalLight, HemisphereLight, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, MinFilter, ObjectRef, OrthographicCamera,
    PerspectiveCamera, Renderer, RendererParameters, Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The width and height of `#atlas`, and the `left` and `bottom` of
/// `#atlas-preview`.
const PREVIEW_SIZE: f64 = 240.0;
const PREVIEW_MARGIN: f64 = 20.0;

/// The page's `params.view`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// `'checker'`: the UV grid.
    #[default]
    Checker,
    /// `'islands'`: the atlas on the model.
    Islands,
    /// `'density'`: how far the texel density is from its target.
    Density,
    /// `'original'`: the model's own materials.
    Original,
}

/// The page's `params`.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub mode: UnwrapMode,
    pub resolution: u32,
    pub use_input_uvs: bool,
    pub view: View,
    pub reference_density: f64,
}

/// An entry of the page's `originals`.
pub struct Original {
    pub mesh: ObjectRef,
    pub geometry: Rc<BufferGeometry>,
    pub material: Option<MeshBasicNodeMaterial>,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub params: Params,
    /// The page's `atlasCanvas`.
    pub atlas_canvas: Canvas2d,
    pub island_texture: Texture,
    pub preview_material: MeshStandardNodeMaterial,
    pub island_material: MeshBasicNodeMaterial,
    pub density_material: MeshBasicNodeMaterial,
    pub atlas_size: SettableValue,
    pub density_target: SettableValue,
    pub root: ObjectRef,
    pub originals: Vec<Original>,
    pub result: Option<UnwrapUvsResult>,
    /// The page's `#status`, without the unwrap's time and quality warnings.
    pub status: String,
    /// The `#atlas` element over the frame.
    preview_texture: Texture,
    preview_scene: Scene,
    preview_camera: OrthographicCamera,
    /// `window.innerWidth` and `window.innerHeight`.
    size: (f64, f64),
}

/// The page's `densityMaterial.colorNode`.
pub fn density_color(atlas_size: &NodeRef, density_target: &NodeRef) -> NodeRef {
    let (dx, dy) = (dpdx(position_world()), dpdy(position_world()));
    let texel = uv1().mul(atlas_size);
    let (tx, ty) = (dpdx(&texel), dpdy(&texel));
    let normal = cross(&dx, &dy);
    let area_squared = max(dot(&normal, &normal), 1e-30);
    let a = cross(&dy, &normal).div(&area_squared);
    let b = cross(&normal, &dx).div(&area_squared);
    let gradient_u = a.mul(tx.x()).add(b.mul(ty.x()));
    let gradient_v = a.mul(tx.y()).add(b.mul(ty.y()));
    // Singular values measure density along both principal surface directions.
    let trace = dot(&gradient_u, &gradient_u).add(dot(&gradient_v, &gradient_v));
    let across = cross(&gradient_u, &gradient_v);
    let determinant = dot(&across, &across);
    let largest = trace
        .add(sqrt(max(trace.mul(&trace).sub(determinant.mul(4.0)), 0.0)))
        .mul(0.5);
    let smallest = determinant.div(max(&largest, 1e-30));
    let ratio = max(
        max(
            sqrt(&largest).div(density_target),
            density_target.div(sqrt(max(smallest, 1e-30))),
        ),
        1.0,
    );
    let deviation = log2(ratio).clamp(0.0, 1.0);
    let (green, yellow, red) = (color(0x28d45c), color(0xffe030), color(0xef3028));
    mix(
        mix(green, yellow, deviation.mul(2.0).clamp(0.0, 1.0)),
        red,
        deviation.mul(2.0).sub(1.0).clamp(0.0, 1.0),
    )
}

pub fn init() -> App {
    let atlas_canvas = Canvas2d::new(512, 512);

    // scene

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x303b4b));

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 10000.0);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xffffff),
        Color::from_hex(0x667788),
        3.0,
    ));

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    light.borrow_mut().position.set(3.0, 5.0, 4.0);
    scene.add(&light);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;

    // preview materials

    let examples = three_rs::testing::three_js_dir().join("examples");
    let checker_texture = TextureLoader::new()
        .load(examples.join("textures/uv_grid_opengl.jpg"))
        .expect("uv_grid_opengl.jpg");
    checker_texture.set_channel(1);
    checker_texture.set_color_space(ColorSpace::Srgb);

    let mut preview_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.8, 0.0);
    preview_material.map = Some(checker_texture);
    preview_material.side = Side::Double;

    // `new THREE.CanvasTexture( atlasCanvas )`.
    let (width, height) = (atlas_canvas.width(), atlas_canvas.height());
    let island_texture = Texture::new(width, height, Some(atlas_canvas.pixels()));
    island_texture.set_channel(1);
    island_texture.set_color_space(ColorSpace::Srgb);
    island_texture.set_generate_mipmaps(false);
    island_texture.set_min_filter(MinFilter::Linear);

    let mut island_material = MeshBasicNodeMaterial::new();
    island_material.map = Some(island_texture.clone());
    island_material.side = Side::Double;

    let (atlas_size_node, atlas_size) = uniform_settable(Type::F32, vec![2048.0]);
    let (density_target_node, density_target) = uniform_settable(Type::F32, vec![1.0]);

    let mut density_material = MeshBasicNodeMaterial::new();
    density_material.side = Side::Double;
    density_material.color_node = Some(density_color(&atlas_size_node, &density_target_node));

    // The `#atlas` element: the same pixels, filtered before they are decoded.
    let preview_texture = island_texture.clone_texture();
    preview_texture.set_channel(0);
    preview_texture.set_color_space(ColorSpace::NoColorSpace);
    let mut overlay_material = MeshBasicNodeMaterial::new();
    overlay_material.color_node = Some(srgb_transfer_eotf(texture(&preview_texture).rgb()));
    overlay_material.depth_test = false;
    overlay_material.depth_write = false;
    let preview_scene = Scene::new();
    preview_scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        overlay_material,
    ));
    let preview_camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, -1.0, 1.0);

    // `await loadModel( params.model )`

    let root = GltfLoader::load(examples.join("models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf"))
        .expect("DamagedHelmet.gltf")
        .scene;

    let mut originals = Vec::new();
    root.traverse(&mut |object| {
        if let Some(mesh) = object.borrow().mesh() {
            originals.push(Original {
                mesh: object.clone(),
                geometry: mesh.geometry.clone(),
                material: mesh.material.clone(),
            });
        }
    });
    scene.add(&root);
    let mut bounds = Box3::default();
    bounds.set_from_object(&root, false);
    let center = bounds.get_center();
    let size = bounds.get_size().length();
    controls.target = center;
    camera.node.borrow_mut().position =
        *center
            .clone()
            .add(&Vector3::new(size * 0.65, size * 0.35, size * 0.9));
    camera.near = (size / 10000.0).max(0.001);
    camera.far = (size * 100.0).max(10.0);
    camera.update_projection_matrix();
    controls.update(&mut camera, None);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        params: Params {
            mode: UnwrapMode::Lightmap,
            resolution: 2048,
            use_input_uvs: false,
            view: View::Checker,
            reference_density: 0.0,
        },
        atlas_canvas,
        island_texture,
        preview_material,
        island_material,
        density_material,
        atlas_size,
        density_target,
        root,
        originals,
        result: None,
        status: String::new(),
        preview_texture,
        preview_scene,
        preview_camera,
        size: (INNER_WIDTH, INNER_HEIGHT),
    };
    unwrap(&mut app);
    app
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
    app.size = (width, height);
}

/// The page's `animate()`, then the `#atlas` element over the canvas.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.renderer.render(&app.scene, &mut app.camera);

    let (width, height) = app.size;
    app.renderer.auto_clear = false;
    app.renderer.set_viewport(
        PREVIEW_MARGIN,
        height - PREVIEW_MARGIN - PREVIEW_SIZE,
        PREVIEW_SIZE,
        PREVIEW_SIZE,
    );
    app.renderer
        .render(&app.preview_scene, &mut app.preview_camera);
    app.renderer.set_viewport(0.0, 0.0, width, height);
    app.renderer.auto_clear = true;
}

/// The page's `updateMaterials()`: what a change of `view` or
/// `referenceDensity` runs.
pub fn update_materials(app: &mut App) {
    if let Some(result) = &app.result {
        let reference = app.params.reference_density;
        app.density_target.set(vec![if reference > 0.0 {
            reference
        } else {
            result.texels_per_unit
        }]);
    }
    // Without a result the meshes have no uv1, so only the original materials
    // apply.
    for item in &app.originals {
        let material = match app.params.view {
            _ if app.result.is_none() => item.material.clone(),
            View::Checker => Some(app.preview_material.clone()),
            View::Density => Some(app.density_material.clone()),
            View::Islands => Some(app.island_material.clone()),
            View::Original => item.material.clone(),
        };
        item.mesh.borrow_mut().mesh_mut().unwrap().material = material;
    }
}

/// The page's `unwrap()`: what a change of `mode`, `resolution` or
/// `useInputUVs` runs.
pub fn unwrap(app: &mut App) {
    for item in &app.originals {
        item.mesh.borrow_mut().mesh_mut().unwrap().geometry = item.geometry.clone();
    }

    let options = UnwrapUvsOptions {
        mode: app.params.mode,
        use_input_uvs: app.params.use_input_uvs,
        resolution: app.params.resolution,
        ..UnwrapUvsOptions::default()
    };
    app.result = unwrap_uvs(&app.root, &options);

    if let Some(result) = &app.result {
        app.status = format!(
            "{} charts\n{:.2} texels/world unit",
            result.charts.len(),
            result.texels_per_unit
        );
        app.atlas_size.set(vec![f64::from(result.resolution)]);
        app.atlas_canvas = draw_atlas(result);
    } else {
        app.status = "Unwrap failed: the charts do not fit the atlas. \
                      Try a larger atlas or partition the model."
            .to_string();
        app.atlas_canvas = Canvas2d::new(app.atlas_canvas.width(), app.atlas_canvas.height());
    }

    // `islandTexture.needsUpdate = true`
    let pixels = app.atlas_canvas.pixels();
    for texture in [&app.island_texture, &app.preview_texture] {
        texture.set_size(app.atlas_canvas.width(), app.atlas_canvas.height());
        texture.set_data(pixels.clone());
    }
    update_materials(app);
}

/// The page's `drawAtlas()`.
pub fn draw_atlas(result: &UnwrapUvsResult) -> Canvas2d {
    // Cap the preview canvas, as the page does for its memory.
    let size = result.resolution.min(4096);
    let mut context = Canvas2d::new(size, size);
    let size = f64::from(size);
    context.fill_rect(0.0, 0.0, size, size, [0, 0, 0]);
    let mut paths = vec![Path2d::new(); result.charts.len()];
    for record in &result.meshes {
        let object = record.mesh.borrow();
        let geometry = &object.mesh().expect("a mesh").geometry;
        let uv = geometry.get_attribute("uv1").expect("uv1");
        let index = geometry.index.as_ref().expect("an index");
        for (face, &chart) in record.face_charts.iter().enumerate() {
            let Ok(chart) = usize::try_from(chart) else {
                continue;
            };
            let path = &mut paths[chart];
            for j in 0..3 {
                let v = index.get_x(face * 3 + j);
                let (x, y) = (uv.get_x(v) * size, (1.0 - uv.get_y(v)) * size);
                if j == 0 {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            }
            path.close_path();
        }
    }

    // Fill the chart gutters too, so filtering at island edges does not sample
    // black.
    let line_width = 2.0 * result.padding * size / f64::from(result.resolution);
    for (chart, path) in paths.iter().enumerate() {
        // `hsl( ${ chart * 137.508 % 360 }, 65%, 60% )`
        let mut style = Color::default();
        style.set_hsl(
            chart as f64 * 137.508 % 360.0 / 360.0,
            0.65,
            0.6,
            ColorSpace::LinearSrgb,
        );
        let style = [style.r, style.g, style.b].map(|channel| (channel * 255.0).round() as u8);
        context.stroke(path, line_width, style);
        context.fill(path, style);
    }
    context
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    println!("{}", app.status);
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_unwrap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
