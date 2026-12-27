//! Port of `three.js/examples/jsm/objects/LensflareMesh.js` — a lens flare:
//! textured quads on the line from a point, usually a light, through the
//! centre of the screen, dimmed by how much of the point the scene hides.
//!
//! Everything happens in the mesh's `onBeforeRender`, which draws into the
//! pass that is open. For a point on screen it copies the 16×16 pixels around
//! it, covers them with a pink quad at the point's depth, copies them again,
//! and puts the first copy back over the quad. The second copy is pink where
//! the point was in view, and each flare's vertex shader reads nine texels of
//! it for its brightness. The mesh's own draw is at opacity 0.
//!
//! ```no_run
//! # use three_rs::addons::objects::{LensflareColor, LensflareElement, LensflareMesh};
//! # use three_rs::Texture;
//! # fn f(light: three_rs::core::ObjectRef, flare0: Texture, flare3: Texture) {
//! let lensflare = LensflareMesh::new();
//! lensflare.add_element(LensflareElement {
//!     color: LensflareColor::Light(light.clone()),
//!     ..LensflareElement::new(flare0, 512.0, 0.0)
//! });
//! lensflare.add_element(LensflareElement::new(flare3, 60.0, 0.6));
//! light.add(&lensflare.mesh);
//! # }
//! ```
//!
//! # Divergences
//!
//! * **[`LensflareColor`].** Upstream's page passes `light.color`, the light's
//!   own `Color` object, which the first draw of the flare then converts in
//!   place with `convertSRGBToLinear()`: from the second frame on the *light*
//!   has the converted colour too. [`LensflareColor::Light`] does the same.
//!   The port gathers the lights after the hooks have run, where three has
//!   already uploaded them, so the light is changed in `onAfterRender`.
//! * **Values per draw.** Upstream writes one shared uniform before each
//!   `renderObject()`. The port records the pass later, so the values are kept
//!   by object, which here is by draw.
//! * **The textures' type.** Upstream makes the two 16×16 textures again when
//!   the render target's type changes. The renderer's copy does that here.
//! * **`dispose()`** is dropping the mesh, as everywhere in the port.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::RenderCamera;
use crate::core::{BufferAttribute, BufferGeometry, InterleavedBuffer, ObjectRef, WeakObjectRef};
use crate::materials::{Blending, MeshBasicNodeMaterial};
use crate::math::{Color, Vector3};
use crate::nodes::display::framebuffer_texture;
use crate::nodes::node::TextureSource;
use crate::nodes::tsl::{
    block, float, ivec2, position_geometry, texture_load, texture_uv, to_var, uniform_object, uv,
    varying_property, vec3_join, vec4, vec4_join,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::Mesh;
use crate::renderer::Renderer;
use crate::textures::Texture;

/// The side of the square of pixels the flare looks at.
const SIZE: u32 = 16;

/// The colour of a [`LensflareElement`].
#[derive(Clone, Debug)]
pub enum LensflareColor {
    /// A colour of the element's own.
    Color(Color),
    /// `light.color`, which the first draw converts in place; see the module
    /// docs. Held weakly, as the light holds the flare.
    Light(ObjectRef),
}

/// `new LensflareElement( texture, size, distance, color )`.
#[derive(Clone, Debug)]
pub struct LensflareElement {
    /// The flare's image. It is sampled with a filter, so not one that is
    /// `NearestFilter` both ways.
    pub texture: Texture,
    /// The size in pixels. Default `1`.
    pub size: f64,
    /// Where on the line it is: `0` is the light and `1` the point opposite
    /// it about the centre of the screen. Default `0`.
    pub distance: f64,
    /// The colour that tints the image. Default white. As upstream, it is
    /// taken as sRGB: the first draw calls `convertSRGBToLinear()` on it.
    pub color: LensflareColor,
}

impl LensflareElement {
    /// `new LensflareElement( texture, size, distance )`, in white.
    pub fn new(texture: Texture, size: f64, distance: f64) -> Self {
        Self {
            texture,
            size,
            distance,
            color: LensflareColor::Color(Color::from_hex(0xffffff)),
        }
    }
}

/// `new LensflareMesh()`.
pub struct LensflareMesh {
    /// The `Mesh` itself, to add to the light.
    pub mesh: ObjectRef,
    flare: Rc<RefCell<Flare>>,
}

/// What a draw's uniforms read.
#[derive(Clone, Debug, Default)]
struct DrawValues {
    /// `scale`.
    scale: [f64; 2],
    /// `positionScreen` / `screenPosition`.
    screen_position: [f64; 3],
    /// `mesh2.color`.
    color: [f64; 3],
    /// `mesh2.map.matrix`, padded for the uniform block.
    uv_matrix: Vec<f64>,
}

/// The [`DrawValues`] of the draws of one flare, by `object.id`.
type Values = Rc<RefCell<HashMap<u32, DrawValues>>>;

/// An element once it is on the flare: `this._elements[ i ]` and
/// `this._elementMeshes[ i ]`.
struct Element {
    texture: Texture,
    size: f64,
    distance: f64,
    color: ElementColor,
    /// `mesh2`, made by the first draw.
    mesh: Option<ObjectRef>,
}

enum ElementColor {
    Color(Color),
    Light(WeakObjectRef),
}

struct Flare {
    materials: Materials,
    values: Values,
    /// `this._mesh1` — used for occlusionMap generation.
    mesh1: ObjectRef,
    elements: Vec<Element>,
    /// The light colours this render converted, for `onAfterRender`.
    converted: Vec<(WeakObjectRef, Color)>,
}

/// The three materials of the flare's own draws and the textures they read.
struct Materials {
    temp_map: Texture,
    occlusion_map: Texture,
    /// The texture [`Self::flare`]'s graph names, in whose place each draw
    /// binds its element's.
    map: Texture,
    /// `material1a`: the pink quad, tested against the depth buffer.
    pink: MeshBasicNodeMaterial,
    /// `material1b`: puts back what the pink quad covered.
    restore: MeshBasicNodeMaterial,
    /// `material2`: one element.
    flare: MeshBasicNodeMaterial,
}

impl Materials {
    fn new(values: &Values) -> Self {
        let temp_map = framebuffer_texture(SIZE, SIZE);
        let occlusion_map = framebuffer_texture(SIZE, SIZE);
        let map = Texture::new(1, 1, Some(vec![255; 4]));

        let value = |ty: Type, read: fn(&DrawValues) -> Vec<f64>| {
            let values = Rc::clone(values);
            uniform_object(ty, move |object| {
                values
                    .borrow()
                    .get(&object.id)
                    .map(read)
                    .unwrap_or_else(|| read(&DrawValues::default()))
            })
        };

        let material = |name: &'static str| {
            let mut material = MeshBasicNodeMaterial::new();
            material.depth_write = false;
            material.fog = false;
            material.name = name;
            material
        };

        // In upstream's order.
        let scale = value(Type::Vec2, |v| v.scale.to_vec());
        let screen_position = value(Type::Vec3, |v| v.screen_position.to_vec());

        let vertex_node = vec4_join(vec![
            position_geometry()
                .xy()
                .mul(&scale)
                .add(screen_position.xy()),
            screen_position.z(),
            float(1.0),
        ]);

        let mut pink = material("Lensflare-1a");
        pink.vertex_node = Some(vertex_node.clone());
        pink.color_node = Some(vec4(1.0, 0.0, 1.0, 1.0));

        let mut restore = material("Lensflare-1b");
        restore.depth_test = false;
        restore.vertex_node = Some(vertex_node);
        restore.color_node = Some(texture_uv(&temp_map, uv().flip_y()));

        let mut flare = material("Lensflare-2");
        flare.transparent = true;
        flare.blending = Blending::Additive;
        flare.depth_test = false;

        let visibility = || varying_property("vVisibility", Type::F32, false);

        flare.vertex_node = Some({
            let scale = value(Type::Vec2, |v| v.scale.to_vec());
            let screen_position = value(Type::Vec3, |v| v.screen_position.to_vec());

            let pos = to_var(None, position_geometry().xy());

            let texel = |x: f64, y: f64| texture_load(&occlusion_map, ivec2(x, y));
            let sum = to_var(None, texel(2.0, 2.0));
            let mut statements: Vec<NodeRef> = vec![pos.clone(), sum.clone()];
            statements.extend(
                [
                    (8.0, 2.0),
                    (14.0, 2.0),
                    (14.0, 8.0),
                    (14.0, 14.0),
                    (8.0, 14.0),
                    (2.0, 14.0),
                    (2.0, 8.0),
                    (8.0, 8.0),
                ]
                .map(|(x, y)| sum.add_assign(texel(x, y))),
            );

            let v_visibility = visibility();
            statements.push(v_visibility.assign(sum.x().div(float(9.0))));
            statements.push(v_visibility.mul_assign(sum.y().div(float(9.0)).one_minus()));
            statements.push(v_visibility.mul_assign(sum.z().div(float(9.0))));

            block(
                statements,
                vec4_join(vec![
                    pos.mul(&scale).add(screen_position.xy()).xy(),
                    screen_position.z(),
                    float(1.0),
                ]),
            )
        });

        flare.color_node = Some({
            let color = value(Type::Vec3, |v| v.color.to_vec());
            // `reference( 'map', 'texture' )`, with the matrix of the texture
            // the draw binds.
            let uv_matrix = value(Type::Mat3, |v| v.uv_matrix.clone());
            let sample = texture_uv(&map, uv_matrix.mul(vec3_join(vec![uv(), float(1.0)])).xy());

            let output = to_var(None, sample);
            block(
                vec![
                    output.clone(),
                    output.w().mul_assign(visibility()),
                    output.rgb().mul_assign(&color),
                ],
                output,
            )
        });

        Self {
            temp_map,
            occlusion_map,
            map,
            pink,
            restore,
            flare,
        }
    }
}

/// `LensflareMesh.Geometry`, one for every flare.
fn geometry() -> Rc<BufferGeometry> {
    thread_local! {
        static GEOMETRY: Rc<BufferGeometry> = {
            #[rustfmt::skip]
            let array: Vec<f32> = vec![
                -1.0, -1.0, 0.0, 0.0, 0.0,
                 1.0, -1.0, 0.0, 1.0, 0.0,
                 1.0,  1.0, 0.0, 1.0, 1.0,
                -1.0,  1.0, 0.0, 0.0, 1.0,
            ];
            let buffer = Rc::new(InterleavedBuffer::new(array, 5));
            let mut geometry = BufferGeometry::new();
            geometry.set_index(&[0, 1, 2, 0, 2, 3]);
            geometry.set_attribute(
                "position",
                BufferAttribute::interleaved(Rc::clone(&buffer), 3, 0, false),
            );
            geometry.set_attribute("uv", BufferAttribute::interleaved(buffer, 2, 3, false));
            Rc::new(geometry)
        };
    }
    GEOMETRY.with(Rc::clone)
}

impl LensflareMesh {
    /// `new LensflareMesh()`.
    pub fn new() -> Self {
        let mut material = MeshBasicNodeMaterial::new();
        material.opacity = 0.0;
        material.transparent = true;
        let mesh = Mesh::new(geometry(), material);

        let values = Values::default();
        let flare = Rc::new(RefCell::new(Flare {
            materials: Materials::new(&values),
            values,
            mesh1: Mesh::new(geometry(), None),
            elements: Vec::new(),
            converted: Vec::new(),
        }));

        {
            let mut object = mesh.borrow_mut();
            object.object_type = "LensflareMesh";
            // View-frustum culling is off, and the flare is drawn last.
            object.frustum_culled = false;
            object.render_order = f64::INFINITY;

            let before = Rc::clone(&flare);
            object.set_on_before_render(move |mesh, renderer, _scene, camera, _group| {
                before.borrow_mut().render(mesh, renderer, camera);
            });
            let after = Rc::clone(&flare);
            object.set_on_after_render(move |_mesh, _renderer, _scene, _camera, _group| {
                for (light, color) in after.borrow_mut().converted.drain(..) {
                    let Some(light) = light.upgrade() else {
                        continue;
                    };
                    if let Some(light) = light.borrow_mut().light_mut() {
                        light.light.color = color;
                    };
                }
            });
        }

        Self { mesh, flare }
    }

    /// `lensflare.addElement( element )`.
    pub fn add_element(&self, element: LensflareElement) {
        let color = match element.color {
            LensflareColor::Color(color) => ElementColor::Color(color),
            LensflareColor::Light(light) => ElementColor::Light(light.downgrade()),
        };
        self.flare.borrow_mut().elements.push(Element {
            texture: element.texture,
            size: element.size,
            distance: element.distance,
            color,
            mesh: None,
        });
    }
}

impl Default for LensflareMesh {
    fn default() -> Self {
        Self::new()
    }
}

impl Flare {
    /// `onBeforeRender( renderer, scene, camera )`.
    fn render(&mut self, mesh: &ObjectRef, renderer: &Renderer, camera: &dyn RenderCamera) {
        self.converted.clear();

        let ratio = renderer.pixel_ratio();
        let viewport = renderer.viewport();
        let [x, y, width, height] =
            [viewport.x, viewport.y, viewport.z, viewport.w].map(|v| (v * ratio).floor());

        let inv_aspect = height / width;
        let half_width = width / 2.0;
        let half_height = height / 2.0;

        let size = f64::from(SIZE) / height;
        let scale = [size * inv_aspect, size];

        // calculate position in screen space

        let mut position = Vector3::default();
        position.set_from_matrix_position(&mesh.borrow().matrix_world);
        position.apply_matrix4(&camera.matrix_world_inverse());

        if position.z > 0.0 {
            return; // lensflare is behind the camera
        }

        position.apply_matrix4(&camera.projection_matrix());

        // the top left corner of the pixels to copy

        let half = f64::from(SIZE) / 2.0;
        let pixel_x = x + (position.x * half_width) + half_width - half;
        let pixel_y = y - (position.y * half_height) + half_height - half;

        // screen cull

        let side = f64::from(SIZE);
        if !(x..=x + (width - side)).contains(&pixel_x)
            || !(y..=y + (height - side)).contains(&pixel_y)
        {
            return;
        }

        let geometry = geometry();
        let Materials {
            temp_map,
            occlusion_map,
            map,
            pink,
            restore,
            flare,
        } = &self.materials;
        let mut values = self.values.borrow_mut();

        values.insert(
            self.mesh1.borrow().id,
            DrawValues {
                scale,
                screen_position: [position.x, position.y, position.z],
                ..DrawValues::default()
            },
        );

        // save current RGB to temp texture

        renderer.copy_framebuffer_to_texture_at(temp_map, pixel_x, pixel_y);

        // render pink quad

        renderer.render_object(&self.mesh1, &geometry, pink, Vec::new());

        // copy result to occlusionMap

        renderer.copy_framebuffer_to_texture_at(occlusion_map, pixel_x, pixel_y);

        // restore graphics

        renderer.render_object(&self.mesh1, &geometry, restore, Vec::new());

        // render elements

        let vec_x = -position.x * 2.0;
        let vec_y = -position.y * 2.0;

        for element in &mut self.elements {
            let first = element.mesh.is_none();
            let mesh2 = element
                .mesh
                .get_or_insert_with(|| Mesh::new(Rc::clone(&geometry), None));

            let color = match &mut element.color {
                ElementColor::Color(color) => {
                    if first {
                        color.convert_srgb_to_linear();
                    }
                    *color
                }
                ElementColor::Light(light) => light_color(light, first, &mut self.converted)
                    .unwrap_or(Color::from_hex(0x000000)),
            };

            let size = element.size / height;
            values.insert(
                mesh2.borrow().id,
                DrawValues {
                    scale: [size * inv_aspect, size],
                    screen_position: [
                        position.x + vec_x * element.distance,
                        position.y - vec_y * element.distance,
                        position.z,
                    ],
                    color: [color.r, color.g, color.b],
                    uv_matrix: element.texture.matrix_reader()(),
                },
            );

            renderer.render_object(
                mesh2,
                &geometry,
                flare,
                vec![(map.id(), TextureSource::Texture2D(element.texture.clone()))],
            );
        }
    }
}

/// `light.color` as this render has left it, after the conversion the first
/// draw of an element makes. `None` when the light is gone.
fn light_color(
    light: &WeakObjectRef,
    convert: bool,
    converted: &mut Vec<(WeakObjectRef, Color)>,
) -> Option<Color> {
    let object = light.upgrade()?;
    let id = object.borrow().id;
    let pending = converted
        .iter_mut()
        .find(|(light, _)| light.upgrade().is_some_and(|light| light.borrow().id == id))
        .map(|(_, color)| color);
    let mut color = match &pending {
        Some(color) => **color,
        None => object.borrow().light()?.light.color,
    };
    if convert {
        color.convert_srgb_to_linear();
        match pending {
            Some(pending) => *pending = color,
            None => converted.push((light.clone(), color)),
        }
    }
    Some(color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::{setup, SetupContext};
    use crate::nodes::NodeBuilder;

    /// The lines of a module, without the header, the empty ones and
    /// `// directives`, which the port leaves out when it has none; the `nodeVar`s numbered in the order they are declared.
    ///
    /// The port gives the clip-space position a `nodeVar` of its own, which
    /// three writes where it is used: it is put back there.
    fn lines(wgsl: &str) -> Vec<String> {
        let mut lines: Vec<String> = wgsl
            .lines()
            .skip(1)
            .map(|line| line.trim_end().to_string())
            .filter(|line| !line.is_empty() && line != "// directives")
            .collect();
        let result = "\tvaryings.builtinClipSpace = ";
        if let Some(at) = lines.iter().position(|line| line.starts_with(result)) {
            let name = lines[at][result.len()..].trim_end_matches(';').to_string();
            if name.starts_with("nodeVar") {
                let assign = format!("\t{name} = ");
                let from = lines.iter().position(|l| l.starts_with(&assign)).unwrap();
                lines[at] = format!("{result}{}", &lines[from][assign.len()..]);
                lines.remove(from);
                let declared = format!("var<private> {name} :");
                lines.retain(|line| !line.starts_with(&declared));
            }
        }
        // By first use, and the declarations in that order.
        let mut names: Vec<String> = Vec::new();
        for line in lines.iter().filter(|line| line.starts_with('\t')) {
            for rest in line.split("nodeVar").skip(1) {
                let name: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if !name.is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        for line in &mut lines {
            for (index, name) in names.iter().enumerate() {
                for after in [" ", ";", ".", "["] {
                    *line = line.replace(
                        &format!("nodeVar{name}{after}"),
                        &format!("nodeVar#{index}{after}"),
                    );
                }
            }
            // `flipY()`, which three writes without the parentheses.
            *line = line.replace("( 1.0 - nodeVar#0.y ) )", "1.0 - nodeVar#0.y )");
        }
        let declared = |line: &String| line.starts_with("var<private> nodeVar");
        if let Some(from) = lines.iter().position(declared) {
            let count = lines[from..].iter().take_while(|l| declared(l)).count();
            lines[from..from + count].sort_by_key(|line| {
                let number = line.split(['#', ' ']).nth(2).unwrap();
                number.parse::<usize>().unwrap()
            });
        }
        lines
    }

    /// What the node system makes of `material` against three's own two
    /// modules at r188, `webgpu_lensflares`' dump by `tools/dump-webgpu.mjs`.
    #[track_caller]
    fn assert_modules(material: &MeshBasicNodeMaterial, vertex: &str, fragment: &str) {
        let program = NodeBuilder::new().build(&setup(material, &SetupContext::default(), None));
        for (port, three, stage) in [
            (&program.vertex_wgsl, vertex, "vertex"),
            (&program.fragment_wgsl, fragment, "fragment"),
        ] {
            let (port, three) = (lines(port).join("\n"), lines(three).join("\n"));
            assert_eq!(port, three, "{stage}\n{port}\n--- three ---\n{three}");
        }
    }

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!(
                "../../../tests/fixtures/webgpu_lensflares/",
                $name,
                ".wgsl"
            ))
        };
    }

    #[test]
    fn the_materials_match_three() {
        let materials = Materials::new(&Values::default());
        assert_modules(
            &materials.pink,
            fixture!("pink.vertex"),
            fixture!("pink.fragment"),
        );
        assert_modules(
            &materials.restore,
            fixture!("restore.vertex"),
            fixture!("restore.fragment"),
        );
        assert_modules(
            &materials.flare,
            fixture!("flare.vertex"),
            fixture!("flare.fragment"),
        );
    }

    /// `mesh2.color = element.color.convertSRGBToLinear()`: each element that
    /// shares the light's colour converts it once more, on its first draw.
    #[test]
    fn a_shared_light_color_is_converted_by_each_element_once() {
        let color = Color::new(0.5, 0.25, 1.0);
        let light = crate::lights::PointLight::new(color, 1.0, 0.0);
        let weak = light.downgrade();
        let mut converted = Vec::new();

        let mut expected = color;
        expected.convert_srgb_to_linear();
        assert_eq!(light_color(&weak, true, &mut converted), Some(expected));
        assert_eq!(light_color(&weak, false, &mut converted), Some(expected));
        expected.convert_srgb_to_linear();
        assert_eq!(light_color(&weak, true, &mut converted), Some(expected));
        assert_eq!(converted.len(), 1);
        assert_eq!(converted[0].1, expected);
    }
}
