//! GPU readback tests for shadow caster deformation (#106), `depth_node` (#70),
//! and the alpha and mask a caster is cut by (#85).
//!
//! A `depthNode`'s value is the depth the shadow map stores, so a caster
//! writing the far plane casts no shadow. Nor does one whose texels all fail
//! the alpha test or the mask.
//!
//! The scene is that of `renderer_shadow_position.rs`: a white receiver on
//! `z = 0`, a light at `(0, 5, 4)` and casters at `y = 2.5`, `z = 2`, whose
//! shadows land on `y = 0` where the camera sees the receiver unobstructed.

#[path = "renderer_shadow_depth/deformation.rs"]
mod deformation;

use std::rc::Rc;
use std::sync::Mutex;

use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::nodes::tsl::{camera_far, camera_near, float, vec4};
use three_rs::nodes::NodeRef;
use three_rs::textures::Texture;
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PointLight, Renderer, RendererParameters, Scene, SpotLight, Vector3,
};

const SIZE: usize = 128;
const HALF_EXTENT: f64 = 4.0;
const LIT_MIN: u8 = 150;
const SHADOW_MAX: u8 = 40;
const SHADOW_NEAR: f64 = 0.5;
const SHADOW_FAR: f64 = 25.0;
/// Where the two casters' shadows land for every light kind.
const SHADOW_X: f64 = 2.0;
const CASTER_Y: f64 = 2.5;
const CASTER_Z: f64 = 2.0;

fn caster_geometry() -> three_rs::BufferGeometry {
    box_geometry(0.9, 0.9, 0.4, 1, 1, 1)
}

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Copy, Debug)]
enum Light {
    Directional,
    Spot,
    Point,
}

impl Light {
    const ALL: [Light; 3] = [Light::Directional, Light::Spot, Light::Point];

    fn build(self) -> ObjectRef {
        let white = Color::new(1.0, 1.0, 1.0);
        let light = match self {
            Light::Directional => DirectionalLight::new(white, 3.0),
            Light::Spot => SpotLight::new(white, 60.0),
            Light::Point => PointLight::new(white, 80.0, SHADOW_FAR),
        };
        {
            let mut object = light.borrow_mut();
            object.position.set(0.0, 5.0, 4.0);
            object.cast_shadow = true;
            let data = object.light_mut().unwrap();
            if let Light::Spot = self {
                data.distance = SHADOW_FAR;
                data.angle = std::f64::consts::FRAC_PI_3;
                data.decay = 1.0;
            }
            let shadow = data.shadow.as_mut().unwrap();
            shadow.map_size.set(512.0, 512.0);
            shadow.bias = -0.0005;
            if let Light::Directional = self {
                shadow.camera.set_bounds(-6.0, 6.0, 6.0, -6.0);
            }
            shadow.camera.set_near(SHADOW_NEAR);
            shadow.camera.set_far(SHADOW_FAR);
        }
        light
    }

    /// The caster `x` whose shadow lands on `shadow_x`: the parallel light
    /// keeps `x`, and the caster is halfway from a positional light to `z = 0`.
    fn caster_x(self, shadow_x: f64) -> f64 {
        match self {
            Light::Directional => shadow_x,
            Light::Spot | Light::Point => shadow_x / 2.0,
        }
    }
}

struct Stage {
    renderer: Renderer,
    camera: OrthographicCamera,
    scene: Scene,
    light: Light,
}

impl Stage {
    fn new(light: Light, shadow_type: ShadowMapType) -> Self {
        Self::with_parameters(light, shadow_type, RendererParameters::default())
    }

    fn with_parameters(
        light: Light,
        shadow_type: ShadowMapType,
        parameters: RendererParameters,
    ) -> Self {
        let mut renderer = Renderer::new(parameters).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(SIZE as f64, SIZE as f64);
        renderer.shadow_map_enabled = true;
        renderer.shadow_map_type = shadow_type;

        let mut camera = OrthographicCamera::new(
            -HALF_EXTENT,
            HALF_EXTENT,
            HALF_EXTENT,
            -HALF_EXTENT,
            0.1,
            20.0,
        );
        camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
        camera.look_at(&Vector3::ZERO);

        let scene = Scene::new();
        scene.add(&light.build());
        let receiver = Mesh::new(
            Rc::new(plane_geometry(10.0, 10.0, 1, 1)),
            MeshBasicNodeMaterial::lambert(Color::new(1.0, 1.0, 1.0)),
        );
        receiver.borrow_mut().receive_shadow = true;
        scene.add(&receiver);
        Self {
            renderer,
            camera,
            scene,
            light,
        }
    }

    fn add_caster(&self, shadow_x: f64, material: MeshBasicNodeMaterial) -> ObjectRef {
        let caster = Mesh::new(Rc::new(caster_geometry()), material);
        self.place_caster(&caster, self.light.caster_x(shadow_x));
        caster
    }

    fn place_caster(&self, caster: &ObjectRef, x: f64) {
        {
            let mut object = caster.borrow_mut();
            object.position.set(x, CASTER_Y, CASTER_Z);
            object.cast_shadow = true;
        }
        self.scene.add(caster);
    }

    /// The red channel at world `(x, 0, 0)`.
    fn render_at<const N: usize>(&mut self, xs: [f64; N]) -> [u8; N] {
        self.render_at_points(xs.map(|x| (x, 0.0)))
    }

    /// The red channel at world `(x, y, 0)`, as the orthographic camera sees it.
    fn render_at_points<const N: usize>(&mut self, points: [(f64, f64); N]) -> [u8; N] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (_, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        let texel = |offset: f64| (offset / (2.0 * HALF_EXTENT) * SIZE as f64) as usize;
        points.map(|(x, y)| {
            let (column, row) = (texel(x + HALF_EXTENT), texel(HALF_EXTENT - y));
            pixels[(row * SIZE + column) * 4]
        })
    }
}

fn with_depth(node: Option<NodeRef>) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.depth_node = node;
    material
}

#[track_caller]
fn assert_shadowed(value: u8, label: &str) {
    assert!(value <= SHADOW_MAX, "{label}: expected shadow, got {value}");
}

#[track_caller]
fn assert_lit(value: u8, label: &str) {
    assert!(value >= LIT_MIN, "{label}: expected lit, got {value}");
}

/// The receiver is about 6 units from the light, between log depth 0.6
/// and 0.7 but beyond perspective depth 0.9 with these clip planes.
#[test]
fn shadow_comparisons_follow_the_light_depth_encoding() {
    let _gpu = gpu();
    let mut parameters = RendererParameters::default();
    parameters.logarithmic_depth_buffer = true;
    const BEHIND_RECEIVER: f64 = 0.8;
    for light in Light::ALL {
        let mut stage = Stage::with_parameters(light, ShadowMapType::Pcf, parameters);
        stage.add_caster(-SHADOW_X, with_depth(None));
        stage.add_caster(SHADOW_X, with_depth(Some(float(BEHIND_RECEIVER))));
        let [plain, behind] = stage.render_at([-SHADOW_X, SHADOW_X]);
        assert_shadowed(plain, &format!("{light:?} caster"));
        assert_lit(behind, &format!("{light:?} behind the receiver"));
    }
}

/// A `depth_node` replaces the caster's depth in every light's shadow map and
/// under every filter, beside a plain caster drawn by the same pass.
#[test]
fn depth_node_replaces_the_shadow_depth() {
    let _gpu = gpu();
    for light in Light::ALL {
        for shadow_type in [ShadowMapType::Basic, ShadowMapType::Pcf, ShadowMapType::Vsm] {
            let mut stage = Stage::new(light, shadow_type);
            stage.add_caster(-SHADOW_X, with_depth(None));
            stage.add_caster(SHADOW_X, with_depth(Some(float(1.0))));
            let [plain, far] = stage.render_at([-SHADOW_X, SHADOW_X]);
            assert_shadowed(plain, &format!("{light:?} {shadow_type:?} plain"));
            assert_lit(far, &format!("{light:?} {shadow_type:?} far depth_node"));
        }
    }
}

/// `cameraNear` / `cameraFar` in a `depth_node` are the shadow camera's: the
/// caster writes the far plane only when it reads the light's own values.
#[test]
fn depth_node_reads_the_shadow_camera_planes() {
    let _gpu = gpu();
    let near = |node: NodeRef, value: f64| {
        const TOLERANCE: f64 = 0.001;
        node.clone()
            .greater_than(float(value - TOLERANCE))
            .and(node.less_than(float(value + TOLERANCE)))
    };
    let is_shadow_camera = near(camera_near(), SHADOW_NEAR).and(near(camera_far(), SHADOW_FAR));
    let depth = is_shadow_camera.select(float(1.0), float(0.0));
    for light in Light::ALL {
        let mut stage = Stage::new(light, ShadowMapType::Pcf);
        stage.add_caster(-SHADOW_X, with_depth(None));
        stage.add_caster(SHADOW_X, with_depth(Some(depth.clone())));
        let [plain, planes] = stage.render_at([-SHADOW_X, SHADOW_X]);
        assert_shadowed(plain, &format!("{light:?} plain"));
        assert_lit(planes, &format!("{light:?} shadow camera planes"));
    }
}

/// The override material's own depth state decides whether `setupDepth()`
/// runs, not the source's, and an edited node rebuilds the shadow program.
#[test]
fn depth_node_ignores_source_depth_state_and_updates() {
    let _gpu = gpu();
    let mut stage = Stage::new(Light::Directional, ShadowMapType::Pcf);
    let mut material = with_depth(Some(float(1.0)));
    material.depth_write = false;
    material.depth_test = false;
    let caster = stage.add_caster(SHADOW_X, material);
    let [_, before] = stage.render_at([-SHADOW_X, SHADOW_X]);
    assert_lit(before, "far depth_node without source depth state");

    {
        let mut object = caster.borrow_mut();
        let material = object.mesh_mut().unwrap().material.as_mut().unwrap();
        material.depth_node = Some(float(0.0));
        material.set_needs_update();
    }
    let [_, near] = stage.render_at([-SHADOW_X, SHADOW_X]);
    assert_shadowed(near, "edited to the near plane");
}

/// The shadow alpha is the map's times the `color_node`'s: each passes the
/// alpha test alone, and their product fails it.
#[test]
fn map_and_color_node_alphas_multiply() {
    const ALPHA_TEST: f64 = 0.5;
    const MAP_ALPHA: u8 = 160; // 0.63
    const COLOR_ALPHA: f64 = 0.7;
    let _gpu = gpu();
    let caster = |map: bool, color: bool| {
        let mut material = MeshBasicNodeMaterial::new();
        material.alpha_test = ALPHA_TEST;
        material.map = map.then(|| Texture::new(1, 1, Some(vec![255, 255, 255, MAP_ALPHA])));
        material.color_node = color.then(|| vec4(1.0, 1.0, 1.0, COLOR_ALPHA));
        material
    };
    for light in Light::ALL {
        let mut stage = Stage::new(light, ShadowMapType::Pcf);
        stage.add_caster(-SHADOW_X, caster(true, false));
        stage.add_caster(0.0, caster(false, true));
        stage.add_caster(SHADOW_X, caster(true, true));
        let [map, color, both] = stage.render_at([-SHADOW_X, 0.0, SHADOW_X]);
        assert_shadowed(map, &format!("{light:?} map alone"));
        assert_shadowed(color, &format!("{light:?} color_node alone"));
        assert_lit(both, &format!("{light:?} map and color_node"));
    }
}

/// `mask_shadow_node ?? mask_node` cuts the shadow, and only `mask_node` cuts
/// the visible surface.
#[test]
fn mask_shadow_node_replaces_the_mask_in_the_shadow_only() {
    let _gpu = gpu();
    let keep = |kept: bool| float(if kept { 1.0 } else { 0.0 }).greater_than(float(0.5));
    let caster = |mask: Option<bool>, mask_shadow: Option<bool>| {
        let mut material = MeshBasicNodeMaterial::new();
        // Black, against the lit receiver behind it.
        material.color = Color::new(0.0, 0.0, 0.0);
        material.mask_node = mask.map(keep);
        material.mask_shadow_node = mask_shadow.map(keep);
        material
    };
    for light in Light::ALL {
        let mut stage = Stage::new(light, ShadowMapType::Pcf);
        stage.add_caster(-SHADOW_X, caster(None, Some(false)));
        stage.add_caster(0.0, caster(Some(false), Some(true)));
        stage.add_caster(SHADOW_X, caster(Some(false), None));
        let surface = |shadow_x: f64| (light.caster_x(shadow_x), CASTER_Y);
        let [cut, kept, fallback, cut_surface, kept_surface] = stage.render_at_points([
            (-SHADOW_X, 0.0),
            (0.0, 0.0),
            (SHADOW_X, 0.0),
            surface(-SHADOW_X),
            surface(0.0),
        ]);
        assert_lit(cut, &format!("{light:?} mask_shadow_node cuts the shadow"));
        assert_shadowed(kept, &format!("{light:?} mask_shadow_node over mask_node"));
        assert_lit(fallback, &format!("{light:?} mask_node fallback"));
        assert!(
            cut_surface <= SHADOW_MAX,
            "{light:?}: mask_shadow_node cut the visible surface, got {cut_surface}"
        );
        assert!(
            kept_surface > SHADOW_MAX,
            "{light:?}: mask_node left the visible surface, got {kept_surface}"
        );
    }
}

#[test]
fn opted_out_casters_keep_their_side_and_depth_write() {
    let _gpu = gpu();
    for light in Light::ALL {
        let mut stage = Stage::new(light, ShadowMapType::Pcf);
        let mut source = MeshBasicNodeMaterial::new();
        source.allow_override = false;
        // The default shadow override would cull this front-facing plane.
        let plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), source.clone());
        stage.place_caster(&plane, light.caster_x(-SHADOW_X));
        source.depth_write = false;
        stage.add_caster(SHADOW_X, source);
        let [front, no_write] = stage.render_at([-SHADOW_X, SHADOW_X]);
        assert_shadowed(front, "source front side");
        assert_lit(no_write, "source depth_write=false");
    }
}

#[test]
fn opted_out_sprite_casts_from_its_anchor() {
    let _gpu = gpu();
    let mut stage = Stage::new(Light::Directional, ShadowMapType::Pcf);
    let mut material = MeshBasicNodeMaterial::sprite();
    material.allow_override = false;
    let sprite = three_rs::objects::Sprite::new(material);
    sprite.borrow_mut().payload.sprite_mut().unwrap().center.x = 0.0;
    stage.place_caster(&sprite, 0.0);
    // The unit sprite spans [0, 1] across the light's x axis.
    let [left, right] = stage.render_at([-0.25, 0.75]);
    assert_lit(left, "left of the anchor");
    assert_shadowed(right, "inside the anchored sprite");
}
