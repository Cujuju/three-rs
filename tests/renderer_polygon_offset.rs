//! `Material.polygonOffset`, `.polygonOffsetFactor` and `.polygonOffsetUnits`:
//! a red quad is drawn first and a green one in the same plane second, with a
//! strict depth test, so green shows only where red's depth was pushed back.

use std::rc::Rc;

use three_rs::core::BufferGeometry;
use three_rs::geometries::plane_geometry;
use three_rs::materials::DepthFunc;
use three_rs::{
    Color, Line, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, Renderer,
    RendererParameters, Scene, Vector3,
};

const SIZE: u32 = 32;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
/// Radians about y, which gives the quads a depth slope.
const TILT: f64 = 0.5;

struct Page {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
    red: ObjectRef,
}

impl Page {
    fn new(reversed_depth_buffer: bool, tilt: f64) -> Self {
        let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
        camera.object.position.z = 5.0;

        let mut parameters = RendererParameters::default();
        parameters.reversed_depth_buffer = reversed_depth_buffer;
        let mut renderer = Renderer::new(parameters).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(f64::from(SIZE), f64::from(SIZE));

        let geometry = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
        let quad = |color: [u8; 3], render_order| {
            let mut material = MeshBasicNodeMaterial::new();
            let [r, g, b] = color.map(|channel| f64::from(channel) / 255.0);
            material.color = Color::new(r, g, b);
            material.depth_func = DepthFunc::Less;
            let mesh = Mesh::new(geometry.clone(), material);
            mesh.borrow_mut().render_order = render_order;
            mesh.borrow_mut().set_rotation(0.0, tilt, 0.0);
            mesh
        };
        let red = quad(RED, 0.0);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        scene.add(&red);
        scene.add(&quad(GREEN, 1.0));

        Self {
            renderer,
            scene,
            camera,
            red,
        }
    }

    fn offset_red(&self, on: bool, factor: f64, units: f64) {
        let mut red = self.red.borrow_mut();
        let material = red.payload.material_mut().unwrap();
        material.polygon_offset = on;
        material.polygon_offset_factor = factor;
        material.polygon_offset_units = units;
    }

    fn center(&mut self) -> [u8; 3] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (_, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        let at = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    }
}

#[test]
fn units_move_the_depth_of_a_flat_surface() {
    for reversed in [false, true] {
        let mut page = Page::new(reversed, 0.0);
        assert_eq!(page.center(), RED, "reversed {reversed}, no offset");
        // No `set_needs_update()`: the offset is pipeline state.
        page.offset_red(true, 0.0, 2.0);
        assert_eq!(page.center(), GREEN, "reversed {reversed}, pushed back");
        page.offset_red(true, 0.0, -2.0);
        assert_eq!(page.center(), RED, "reversed {reversed}, pulled forward");
        page.offset_red(false, 0.0, 2.0);
        assert_eq!(page.center(), RED, "reversed {reversed}, switched off");
    }
}

#[test]
fn factor_scales_with_the_slope() {
    for reversed in [false, true] {
        let mut page = Page::new(reversed, TILT);
        page.offset_red(true, 2.0, 0.0);
        assert_eq!(page.center(), GREEN, "reversed {reversed}, pushed back");
        page.offset_red(true, -2.0, 0.0);
        assert_eq!(page.center(), RED, "reversed {reversed}, pulled forward");
    }
}

/// WebGPU rejects a pipeline with a bias on a line topology.
#[test]
fn a_line_ignores_it() {
    let mut page = Page::new(false, 0.0);
    // The centre of the pixel row that `Page::center` reads.
    let y = -1.0 / f64::from(SIZE);
    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(&[Vector3::new(-1.0, y, 0.5), Vector3::new(1.0, y, 0.5)]);
    let mut material = MeshBasicNodeMaterial::line(Color::new(0.0, 0.0, 1.0));
    material.polygon_offset = true;
    material.polygon_offset_factor = 1.0;
    material.polygon_offset_units = 2.0;
    page.scene.add(&Line::new(Rc::new(geometry), material));
    assert_eq!(page.center(), BLUE);
}
