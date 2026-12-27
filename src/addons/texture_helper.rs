//! Port of `three.js/examples/jsm/helpers/TextureHelperGPU.js` — a mesh that
//! shows what a texture holds: every layer of an array or slice of a volume as
//! one translucent quad of a stack, a cube map on a box, and a 2D texture on a
//! single quad.

use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::geometries::{box_geometry, plane_geometry};
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::nodes::tsl::{
    attribute, cube_texture, float, texture, texture_3d_sample, texture_array, vec4_join,
};
use crate::nodes::Type;
use crate::objects::Mesh;
use crate::textures::{CubeTexture, Data3DTexture, Texture};

/// The `texture` argument of [`TextureHelper::new`]: three tells the kinds
/// apart by their `is…Texture` flags.
#[derive(Clone, Debug)]
pub enum HelperTexture {
    /// A 2D texture, or an array texture if it has layers.
    Texture(Texture),
    /// A volume, `Data3DTexture` or the texture of a `RenderTarget3D`.
    Data3D(Data3DTexture),
    /// A cube map.
    Cube(CubeTexture),
}

impl From<&Texture> for HelperTexture {
    fn from(texture: &Texture) -> Self {
        Self::Texture(texture.clone())
    }
}

impl From<&Data3DTexture> for HelperTexture {
    fn from(texture: &Data3DTexture) -> Self {
        Self::Data3D(texture.clone())
    }
}

impl From<&CubeTexture> for HelperTexture {
    fn from(texture: &CubeTexture) -> Self {
        Self::Cube(texture.clone())
    }
}

impl HelperTexture {
    /// `getImageCount( texture )` for the kinds a stack of slices shows.
    fn slice_count(&self) -> u32 {
        match self {
            Self::Texture(texture) if texture.is_array() => texture.borrow().depth,
            Self::Data3D(texture) => texture.size().2,
            Self::Texture(_) => 1,
            Self::Cube(_) => 6,
        }
    }

    /// `getAlpha( texture )`.
    fn alpha(&self) -> f64 {
        match self {
            Self::Texture(texture) if !texture.is_array() => 1.0,
            Self::Cube(_) => 1.0,
            _ => (1.0 / self.slice_count() as f64).max(0.25),
        }
    }
}

/// `class TextureHelper extends Mesh`.
pub struct TextureHelper {
    /// The `Mesh` itself. The page may replace its material's `outputNode`:
    /// `node.borrow_mut().payload.material_mut()`.
    pub node: ObjectRef,
    /// `this.texture`.
    pub texture: HelperTexture,
}

impl TextureHelper {
    /// `new TextureHelper( texture, width = 1, height = 1, depth = 1 )`.
    pub fn new(source: impl Into<HelperTexture>, width: f64, height: f64, depth: f64) -> Self {
        let map = source.into();

        let mut material = MeshBasicNodeMaterial::new();
        material.side = Side::Double;
        material.transparent = true;
        material.name = "TextureHelper";

        let uvw = attribute("uvw", Type::Vec3);
        let color_node = match &map {
            HelperTexture::Cube(cube) => cube_texture(cube, uvw),
            HelperTexture::Data3D(volume) => texture_3d_sample(volume, uvw),
            HelperTexture::Texture(array) if array.is_array() => {
                texture_array(array, uvw.xy(), uvw.z())
            }
            HelperTexture::Texture(map) => texture(map),
        };
        material.color_node = Some(vec4_join(vec![color_node.rgb(), float(map.alpha())]));

        let geometry = match &map {
            HelperTexture::Cube(_) => create_cube_geometry(width, height, depth),
            _ => create_slice_geometry(&map, width, height, depth),
        };

        let node = Mesh::new(Rc::new(geometry), material);
        node.borrow_mut().object_type = "TextureHelper";
        Self { node, texture: map }
    }
}

/// `createCubeGeometry( width, height, depth )`: a box whose `uvw` is the
/// direction from its centre.
fn create_cube_geometry(width: f64, height: f64, depth: f64) -> BufferGeometry {
    let mut geometry = box_geometry(width, height, depth, 1, 1, 1);
    let uvw = {
        let position = geometry
            .get_attribute("position")
            .expect("three-rs: BoxGeometry has positions")
            .array();
        position
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| {
                let [x, y, z] = [p[0] as f64, p[1] as f64, p[2] as f64];
                // `Vector3.normalize()`: `divideScalar( length() || 1 )`.
                let length = match (x * x + y * y + z * z).sqrt() {
                    0.0 => 1.0,
                    length => length,
                };
                // `divideScalar( s )` is `multiplyScalar( 1 / s )`.
                [x, y, z].map(|v| (v * (1.0 / length)) as f32)
            })
            .collect::<Vec<f32>>()
    };
    geometry.delete_attribute("uv");
    geometry.set_attribute("uvw", BufferAttribute::new(uvw, 3));
    geometry
}

/// `createSliceGeometry( texture, width, height, depth )`: one plane per slice,
/// spread over `depth`, already merged as `mergeGeometries()` merges them —
/// the attributes end to end, and each plane's indices moved past the vertices
/// before it.
fn create_slice_geometry(
    texture: &HelperTexture,
    width: f64,
    height: f64,
    depth: f64,
) -> BufferGeometry {
    let slice_count = texture.slice_count();
    let flip_y = match texture {
        HelperTexture::Texture(texture) => texture.borrow().flip_y,
        // `Data3DTexture.flipY` is false.
        _ => false,
    };
    let is_array = matches!(texture, HelperTexture::Texture(texture) if texture.is_array());

    let plane = plane_geometry(width, height, 1, 1);
    let read = |name: &str| {
        plane
            .get_attribute(name)
            .expect("three-rs: PlaneGeometry has the attribute")
            .array()
            .clone()
    };
    let (plane_position, plane_normal, plane_uv) = (read("position"), read("normal"), read("uv"));
    let plane_index = indices(&plane);
    let vertex_count = plane_uv.len() as u32 / 2;

    let mut position = Vec::new();
    let mut normal = Vec::new();
    let mut uvw = Vec::new();
    let mut index = Vec::new();
    for i in 0..slice_count {
        let at = i as f64 / (slice_count - 1).max(1) as f64;
        let z = if slice_count > 1 {
            depth * (at - 0.5)
        } else {
            0.0
        };
        for p in plane_position.as_chunks::<3>().0 {
            position.extend([p[0], p[1], (p[2] as f64 + z) as f32]);
        }
        normal.extend_from_slice(&plane_normal);
        for uv in plane_uv.as_chunks::<2>().0 {
            let v = if flip_y { uv[1] } else { 1.0 - uv[1] };
            let w = if slice_count == 1 {
                1.0
            } else if is_array {
                i as f64
            } else {
                at
            };
            uvw.extend([uv[0], v, w as f32]);
        }
        index.extend(plane_index.iter().map(|v| v + i * vertex_count));
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(position, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normal, 3));
    geometry.set_attribute("uvw", BufferAttribute::new(uvw, 3));
    geometry.set_index(&index);
    geometry
}

/// `geometry.index.array`, widened.
fn indices(geometry: &BufferGeometry) -> Vec<u32> {
    let index = geometry
        .index
        .as_ref()
        .expect("three-rs: PlaneGeometry is indexed");
    (0..index.count()).map(|i| index.get_x(i) as u32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uvw(helper: &TextureHelper) -> Vec<f32> {
        let node = helper.node.borrow();
        let geometry = &node.mesh().unwrap().geometry;
        let uvw = geometry.get_attribute("uvw").unwrap().array().clone();
        uvw
    }

    fn z(helper: &TextureHelper) -> Vec<f32> {
        let node = helper.node.borrow();
        let geometry = &node.mesh().unwrap().geometry;
        let position = geometry.get_attribute("position").unwrap().array();
        position.as_chunks::<12>().0.iter().map(|p| p[2]).collect()
    }

    const R8: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

    /// A layer is addressed by its number, a slice by its place in `[ 0, 1 ]`.
    #[test]
    fn an_array_counts_layers_and_a_volume_spans_one() {
        let array = Texture::data_array(1, 1, 3, R8, vec![0; 3]);
        let volume = Data3DTexture::new(vec![0; 3], 1, 1, 3, R8);
        let array = TextureHelper::new(&array, 2.0, 2.0, 4.0);
        let volume = TextureHelper::new(&volume, 2.0, 2.0, 4.0);
        assert_eq!(z(&array), [-2.0, 0.0, 2.0]);
        assert_eq!(z(&volume), [-2.0, 0.0, 2.0]);
        // Neither is flipped: the top left corner reads v = 0.
        assert_eq!(uvw(&array)[24..27], [0.0, 0.0, 2.0]);
        assert_eq!(uvw(&volume)[24..27], [0.0, 0.0, 1.0]);
        assert_eq!(uvw(&volume)[12..15], [0.0, 0.0, 0.5]);
        let node = array.node.borrow();
        let index = indices(&node.mesh().unwrap().geometry);
        assert_eq!(index[6..12], [4, 6, 5, 6, 7, 5]);
        assert_eq!(array.texture.alpha(), 1.0 / 3.0);
    }

    /// One quad at the origin, opaque, with the texture's own flip.
    #[test]
    fn a_2d_texture_is_a_single_quad() {
        let texture = Texture::new(1, 1, Some(vec![0; 4]));
        let helper = TextureHelper::new(&texture, 1.0, 1.0, 1.0);
        assert_eq!(z(&helper), [0.0]);
        assert_eq!(uvw(&helper)[..3], [0.0, 1.0, 1.0]);
        assert_eq!(helper.texture.alpha(), 1.0);
    }
}
