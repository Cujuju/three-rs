//! Port of `three.js/examples/webgpu_volume_cloud.html`, calling the three-rs
//! API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A 128³ `Data3DTexture` of stretched Perlin noise with a squared falloff
//! from its centre is raymarched inside a unit box drawn `BackSide` and
//! blended over a sky sphere. Where `webgpu_volume_perlin` stops at the first
//! hit, every step here composites under the ones before it, and the march
//! ends when the pixel is 95% opaque. The `Inspector`'s four sliders write
//! uniforms, which [`Parameters`] exposes.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::addons::raymarching::raymarching_box;
use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, break_loop, float, if_then, smoothstep, texture_3d, to_var, uniform_settable,
    uniform_value, vec3s, vec4, vec4_join, Texture3DNode,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::{
    box_geometry, Color, ColorSpace, Data3DTexture, Mesh, MeshBasicNodeMaterial, MinFilter,
    ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene, Texture, TextureFilter,
    Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const size = 128;`
pub const SIZE: u32 = 128;

/// The page's 1×32 canvas, filled with a linear gradient through `#014a84`,
/// `#0561a0` and `#437ab6`: `getImageData()`'s bytes in Chrome 153, top row
/// first. They are the browser's rather than computed, because Skia's
/// gradient is not the rounded interpolation: that is one off in a third of
/// the rows.
#[rustfmt::skip]
const SKY: [[u8; 3]; 32] = [
    [1, 74, 132], [1, 76, 135], [1, 77, 136], [2, 79, 138],
    [2, 80, 139], [2, 82, 142], [2, 83, 143], [3, 85, 145],
    [3, 86, 146], [3, 88, 149], [3, 89, 150], [4, 91, 152],
    [4, 92, 153], [4, 93, 156], [4, 95, 157], [5, 96, 159],
    [6, 97, 160], [11, 99, 162], [14, 101, 163], [19, 103, 165],
    [22, 104, 166], [26, 106, 168], [30, 107, 169], [34, 109, 170],
    [37, 110, 171], [42, 112, 173], [45, 113, 174], [50, 115, 176],
    [53, 116, 177], [57, 118, 179], [61, 119, 180], [65, 121, 181],
];

/// `new THREE.CanvasTexture( canvas )` with `colorSpace = SRGBColorSpace`.
fn sky_texture() -> Texture {
    let pixels = SKY.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
    let texture = Texture::new(1, 32, Some(pixels));
    texture.set_color_space(ColorSpace::Srgb);
    texture
}

/// The page's volume, x fastest. The store into a `Uint8Array` truncates; the
/// value never leaves `[ 0, 256 )` here.
pub fn volume_data() -> Vec<u8> {
    let size = f64::from(SIZE);
    let mut data = Vec::with_capacity((SIZE * SIZE * SIZE) as usize);
    let scale = 0.05;
    let perlin = ImprovedNoise::new();
    let mut vector = Vector3::new(0.0, 0.0, 0.0);
    for z in 0..SIZE {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (x, y, z) = (f64::from(x), f64::from(y), f64::from(z));
                // `1.0 - vector.set( x, y, z ).subScalar( size / 2 )
                //     .divideScalar( size ).length()`
                let d = 1.0
                    - vector
                        .set(x, y, z)
                        .sub_scalar(size / 2.0)
                        .divide_scalar(size)
                        .length();
                let noise = perlin.noise(x * scale / 1.5, y * scale, z * scale / 1.5);
                data.push(((128.0 + 128.0 * noise) * d * d) as u8);
            }
        }
    }
    data
}

/// `new THREE.Data3DTexture( data, size, size, size )` with `RedFormat`
/// (`r8unorm`) and `LinearFilter` both ways.
pub fn volume_texture() -> Data3DTexture {
    let texture = Data3DTexture::new(
        volume_data(),
        SIZE,
        SIZE,
        SIZE,
        wgpu::TextureFormat::R8Unorm,
    );
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_needs_update();
    texture
}

/// The uniforms the page's four sliders write.
pub struct Parameters {
    pub threshold: SettableValue,
    pub opacity: SettableValue,
    pub range: SettableValue,
    pub steps: SettableValue,
}

/// `transparentRaymarchingTexture( { texture, range, threshold, opacity,
/// steps } )`: the page's `Fn()`, which has no layout, so three inlines it
/// into the fragment flow. Returns its statements and `finalColor`.
fn transparent_raymarching_texture(
    texture: &Texture3DNode,
    range: &NodeRef,
    threshold: &NodeRef,
    opacity: &NodeRef,
    steps: &NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    // `const finalColor = vec4( 0 ).toVar();`
    let final_color = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let mut statements = vec![final_color.clone()];

    statements.extend(raymarching_box(steps, |position_ray, _step_size| {
        // `float( texture.sample( positionRay.add( 0.5 ) ).r ).toVar()`
        let map_value = to_var(None, texture.sample_r(position_ray.add(0.5)));

        // Only the density is read half a box over; the two shading taps are
        // at the ray's own position, as the page has them, so they clamp to
        // the volume's edge over most of the box.
        let shading = texture
            .sample_r(position_ray.add(vec3s(-0.01)))
            .sub(texture.sample_r(position_ray.add(vec3s(0.01))));

        let col = shading
            .mul(3.0)
            .add(position_ray.x().add(position_ray.y()).mul(0.25))
            .add(0.2);

        let transmitted = || final_color.a().one_minus().mul(&map_value);

        vec![
            map_value.clone(),
            map_value.assign(
                smoothstep(threshold.sub(range), threshold.add(range), &map_value).mul(opacity),
            ),
            final_color.rgb().add_assign(transmitted().mul(col)),
            final_color.a().add_assign(transmitted()),
            if_then(final_color.a().greater_than_equal(0.95), vec![break_loop()]),
        ]
    }));

    (statements, final_color)
}

/// The page's `NodeMaterial`: `colorNode` the raymarch, `BackSide`,
/// `transparent`. The basic material stands in for the plain one, as in
/// `webgpu_volume_perlin`.
pub fn material(texture: &Data3DTexture) -> (MeshBasicNodeMaterial, Parameters) {
    let base = Color::from_hex(0x798aa0);
    let base_color = uniform_value(Type::Vec3, vec![base.r, base.g, base.b]);
    let (range, range_value) = uniform_settable(Type::F32, vec![0.1]);
    let (threshold, threshold_value) = uniform_settable(Type::F32, vec![0.25]);
    let (opacity, opacity_value) = uniform_settable(Type::F32, vec![0.25]);
    let (steps, steps_value) = uniform_settable(Type::F32, vec![100.0]);

    // `texture3D( texture, null, 0 )`
    let volume = texture_3d(texture, float(0.0));
    let (statements, cloud) =
        transparent_raymarching_texture(&volume, &range, &threshold, &opacity, &steps);

    let mut material = MeshBasicNodeMaterial::new();
    // `cloud3d.setRGB( cloud3d.rgb.add( baseColor ) )`
    material.color_node = Some(block(
        statements,
        vec4_join(vec![cloud.rgb().add(base_color), cloud.a()]),
    ));
    material.side = Side::Back;
    material.transparent = true;
    (
        material,
        Parameters {
            threshold: threshold_value,
            opacity: opacity_value,
            range: range_value,
            steps: steps_value,
        },
    )
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub mesh: ObjectRef,
    pub parameters: Parameters,
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 1.5);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    // Sky

    let mut sky_material = MeshBasicNodeMaterial::new();
    sky_material.map = Some(sky_texture());
    sky_material.side = Side::Back;
    let sky = Mesh::new(Rc::new(sphere_geometry(10.0, 32, 16)), sky_material);
    scene.add(&sky);

    // Texture

    let texture = volume_texture();

    // Material

    let (material, parameters) = material(&texture);

    let mesh = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material);
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        mesh,
        parameters,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let y = -three_rs::utils::now_ms() / 7500.0;
    app.mesh.borrow_mut().set_rotation(0.0, y, 0.0);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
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
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_volume_cloud.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
