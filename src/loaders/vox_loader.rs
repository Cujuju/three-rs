//! Port of `three.js/examples/jsm/loaders/VOXLoader.js` — MagicaVoxel models:
//! greedy-meshed chunks, placed by the file's own scene graph.
//!
//! Differences from three.js:
//!
//! - `load()` is synchronous;
//! - what three logs before returning `undefined`, and the `RangeError` or
//!   `TypeError` a damaged file throws, is an [`Error::Parse`];
//! - a model with a side over 256, which its voxels' byte coordinates cannot
//!   fill, is not meshed: a few bytes could ask for gigabytes;
//! - the deprecated array access to the result, `VOXMesh` and
//!   `VOXData3DTexture` are left out: use [`Vox::chunks`], [`build_mesh`] and
//!   [`build_data_3d_texture`].
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;

use super::byte_view::ByteView;
use super::loader::LoaderSettings;
use super::obj_loader::parse_int;
use super::ultra_hdr_loader::js_number;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace, Matrix4, Vector3};
use crate::objects::{Group, Mesh};
use crate::textures::{Data3DTexture, MinFilter, TextureFilter};

const LOADER: &str = "VOXLoader";
/// `"VOX "`, little endian.
const MAGIC: u32 = 542_658_390;
const VERSIONS: [u32; 2] = [150, 200];
/// `RGBA` holds 256 colours, of which index 0 means "no voxel".
const PALETTE_COLORS: usize = 256;
/// Bytes of a `SIZE` chunk's three dimensions.
const SIZE_BYTES: usize = 12;
/// `x, y, z, colour index`.
const VOXEL_BYTES: usize = 4;
/// A voxel's coordinates are bytes, so no model needs a longer side.
const MAX_SIDE: u32 = 256;
/// Limit nesting of the returned Object3D tree, whose consumers traverse recursively.
const MAX_NODE_DEPTH: usize = 1000;

/// One model of the file: an entry of `result.chunks`.
#[derive(Debug, Clone, PartialEq)]
pub struct VoxChunk {
    /// The colours as `0xAABBGGRR`, by voxel colour index.
    pub palette: Rc<Vec<u32>>,
    /// The dimensions, in the file's Z-up axes.
    pub size: [u32; 3],
    /// Four bytes per voxel: its x, y, z and colour index. Empty for a model
    /// without an `XYZI` chunk, which three fails to mesh.
    pub data: Vec<u8>,
}

/// `VOXLoader.parse()`'s return value.
pub struct Vox {
    /// `result.chunks`.
    pub chunks: Vec<VoxChunk>,
    /// `result.scene`; `None` for a file without scene graph nodes.
    pub scene: Option<ObjectRef>,
}

/// `new VOXLoader()`.
#[derive(Debug, Clone, Default)]
pub struct VoxLoader {
    pub(super) settings: LoaderSettings,
}

type Dict = HashMap<Vec<u8>, Vec<u8>>;

struct Frame {
    rotation: Option<Matrix4>,
    translation: Option<Vector3>,
}

enum Node {
    Transform {
        name: String,
        child: u32,
        /// The first frame, the only one three applies.
        frame: Option<Frame>,
    },
    Group(Vec<u32>),
    Shape(Vec<u32>),
}

/// `String.fromCharCode` per byte.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// The `DataView` and the offset `parse()` calls `i`.
struct Reader<'a> {
    view: ByteView<'a>,
    i: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Result<u32, Error> {
        let value = self.view.u32_le(self.i)?;
        self.i += 4;
        Ok(value)
    }

    fn bytes(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let bytes = self.view.slice(self.i, length)?;
        self.i += length;
        Ok(bytes)
    }

    /// `readString()`.
    fn string(&mut self) -> Result<Vec<u8>, Error> {
        let size = self.u32()? as usize;
        Ok(self.bytes(size)?.to_vec())
    }

    /// `readDict()`.
    fn dict(&mut self) -> Result<Dict, Error> {
        let count = self.u32()?;
        let mut dict = Dict::new();
        for _ in 0..count {
            let key = self.string()?;
            dict.insert(key, self.string()?);
        }
        Ok(dict)
    }

    /// The body of an `nTRN` chunk after its node id.
    fn transform(&mut self) -> Result<Node, Error> {
        let attributes = self.dict()?;
        let child = self.u32()?;
        self.u32()?; // reserved (-1)
        self.u32()?; // layerId
        let mut frame = None;
        for _ in 0..self.u32()? {
            let dict = self.dict()?;
            frame.get_or_insert(Frame {
                rotation: dict
                    .get(&b"_r"[..])
                    .map(|r| decode_rotation(parse_int(&latin1(r)) as i64)),
                translation: dict.get(&b"_t"[..]).map(|t| {
                    let t = latin1(t);
                    let mut parts = t.split(' ').map(js_number);
                    let mut part = || parts.next().unwrap_or(f64::NAN);
                    Vector3::new(part(), part(), part())
                }),
            });
        }
        Ok(Node::Transform {
            name: attributes
                .get(&b"_name"[..])
                .map_or(String::new(), |n| latin1(n)),
            child,
            frame,
        })
    }

    /// The body of an `nGRP` chunk after its node id.
    fn group(&mut self) -> Result<Node, Error> {
        self.dict()?;
        let mut children = Vec::new();
        for _ in 0..self.u32()? {
            children.push(self.u32()?);
        }
        Ok(Node::Group(children))
    }

    /// The body of an `nSHP` chunk after its node id.
    fn shape(&mut self) -> Result<Node, Error> {
        self.dict()?;
        let mut models = Vec::new();
        for _ in 0..self.u32()? {
            models.push(self.u32()?);
            self.dict()?;
        }
        Ok(Node::Shape(models))
    }
}

/// `decodeRotation()`: the row-major signed permutation packed in a byte,
/// taken from VOX's Z-up axes to three's Y-up ones.
fn decode_rotation(byte: i64) -> Matrix4 {
    let index1 = byte & 0x3;
    let index2 = (byte >> 2) & 0x3;
    let sign = |bit: i64| if (byte >> bit) & 0x1 == 1 { -1.0 } else { 1.0 };
    // the row not used by row 0 or row 1; a malformed byte puts it off the
    // matrix, where three's write goes unread
    let index3 = 3 - index1 - index2;

    let mut r = [[0.0; 3]; 3];
    for (row, index, sign) in [
        (0, index1, sign(4)),
        (1, index2, sign(5)),
        (2, index3, sign(6)),
    ] {
        if let Some(entry) = usize::try_from(index).ok().and_then(|i| r[row].get_mut(i)) {
            *entry = sign;
        }
    }

    // x' = x, y' = z, z' = -y
    let mut m = Matrix4::default();
    #[rustfmt::skip]
    m.set(
        r[0][0], r[0][2], -r[0][1], 0.0,
        r[2][0], r[2][2], -r[2][1], 0.0,
        -r[1][0], -r[1][2], r[1][1], 0.0,
        0.0, 0.0, 0.0, 1.0,
    );
    m
}

/// `applyTransform()`.
fn apply_transform(object: &ObjectRef, name: &str, frame: Option<&Frame>) {
    if !name.is_empty() {
        object.borrow_mut().name = name.into();
    }
    let Some(frame) = frame else { return };
    if let Some(rotation) = &frame.rotation {
        object.apply_matrix4(rotation);
    }
    if let Some(t) = frame.translation {
        // VOX uses Z-up, Three.js uses Y-up
        object.borrow_mut().position = Vector3::new(t.x, t.z, -t.y);
    }
}

/// `buildObject()`'s arguments that stay the same down the graph.
struct SceneBuilder<'a> {
    nodes: &'a HashMap<u32, Node>,
    chunks: &'a [VoxChunk],
}

impl SceneBuilder<'_> {
    fn node(&self, id: u32) -> Result<&Node, Error> {
        self.nodes
            .get(&id)
            .ok_or_else(|| Error::parse(LOADER, format!("Missing scene node {id}")))
    }

    fn mesh(&self, model: u32) -> Result<ObjectRef, Error> {
        let chunk = self
            .chunks
            .get(model as usize)
            .ok_or_else(|| Error::parse(LOADER, format!("Missing model {model}")))?;
        build_mesh(chunk)
    }

    /// Build children first. A node can occur on separate branches but never
    /// twice along the same path.
    fn build(&self, root: u32) -> Result<ObjectRef, Error> {
        let mut active = HashSet::new();
        let mut pending = vec![(root, false)];
        let mut objects = Vec::new();
        while let Some((id, finish)) = pending.pop() {
            let node = self.node(id)?;
            if !finish {
                if !active.insert(id) {
                    return Err(Error::parse(LOADER, "The scene graph is cyclic"));
                }
                if active.len() > MAX_NODE_DEPTH {
                    return Err(Error::parse(LOADER, "The scene graph is too deep"));
                }
                pending.push((id, true));
                match node {
                    Node::Transform { child, .. } => pending.push((*child, false)),
                    Node::Group(children) => {
                        pending.extend(children.iter().rev().map(|&id| (id, false)))
                    }
                    Node::Shape(_) => {}
                }
                continue;
            }
            active.remove(&id);
            let object = match node {
                Node::Transform { name, child, frame } => {
                    let object = objects.pop().expect("the transform's child was built");
                    let single =
                        matches!(self.node(*child)?, Node::Shape(models) if models.len() == 1);
                    if single {
                        apply_transform(&object, name, frame.as_ref());
                        object
                    } else if frame
                        .as_ref()
                        .is_none_or(|f| f.rotation.is_none() && f.translation.is_none())
                    {
                        apply_transform(&object, name, None);
                        object
                    } else {
                        let group = Group::new();
                        apply_transform(&group, name, frame.as_ref());
                        group.add(&object);
                        group
                    }
                }
                Node::Group(children) => {
                    let group = Group::new();
                    for child in objects.drain(objects.len() - children.len()..) {
                        group.add(&child);
                    }
                    group
                }
                Node::Shape(models) => match models.as_slice() {
                    [model] => self.mesh(*model)?,
                    _ => {
                        let group = Group::new();
                        for &model in models {
                            group.add(&self.mesh(model)?);
                        }
                        group
                    }
                },
            };
            objects.push(object);
        }
        Ok(objects.pop().expect("the root was built"))
    }
}

impl VoxLoader {
    /// `new VOXLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Vox, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&bytes))
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<Vox, Error> {
        let view = ByteView::new(buffer, LOADER);
        if view.u32_le(0)? != MAGIC {
            return Err(Error::parse(LOADER, "Invalid VOX file."));
        }
        let version = view.u32_le(4)?;
        if !VERSIONS.contains(&version) {
            return Err(Error::parse(
                LOADER,
                format!("Invalid VOX file. Unsupported version: {version}"),
            ));
        }

        let mut palette = Rc::new(DEFAULT_PALETTE.to_vec());
        let mut chunks: Vec<VoxChunk> = Vec::new();
        let mut nodes = HashMap::new();
        let before_size = || Error::parse(LOADER, "A model chunk precedes its SIZE chunk");

        let mut reader = Reader { view, i: 8 };
        while reader.i < view.len() {
            let id = reader.bytes(4)?;
            let chunk_size = reader.u32()? as usize;
            reader.i += 4; // childChunks

            match id {
                b"SIZE" => {
                    let size = [reader.u32()?, reader.u32()?, reader.u32()?];
                    chunks.push(VoxChunk {
                        palette: palette.clone(),
                        size,
                        data: Vec::new(),
                    });
                    reader.i = reader.i - SIZE_BYTES + chunk_size;
                }
                b"XYZI" => {
                    let voxels = reader.u32()? as usize;
                    let data = reader.bytes(voxels.saturating_mul(VOXEL_BYTES))?;
                    chunks.last_mut().ok_or_else(before_size)?.data = data.to_vec();
                }
                b"RGBA" => {
                    let mut colors = vec![0];
                    for _ in 0..PALETTE_COLORS {
                        colors.push(reader.u32()?);
                    }
                    if chunks.is_empty() {
                        return Err(before_size());
                    }
                    palette = Rc::new(colors);
                }
                b"nTRN" => {
                    nodes.insert(reader.u32()?, reader.transform()?);
                }
                b"nGRP" => {
                    nodes.insert(reader.u32()?, reader.group()?);
                }
                b"nSHP" => {
                    nodes.insert(reader.u32()?, reader.shape()?);
                }
                // Skip unknown chunks
                _ => reader.i += chunk_size,
            }
        }

        // Apply palette to all chunks
        for chunk in &mut chunks {
            chunk.palette = palette.clone();
        }

        // Build Three.js scene graph from nodes
        let scene = if nodes.is_empty() {
            None
        } else {
            let builder = SceneBuilder {
                nodes: &nodes,
                chunks: &chunks,
            };
            Some(builder.build(0)?)
        };
        Ok(Vox { chunks, scene })
    }
}

/// The voxel grid of `chunk`, with `value( colour index )` at each voxel.
fn voxel_grid(chunk: &VoxChunk, value: impl Fn(u8) -> u8) -> Result<Vec<u8>, Error> {
    if chunk.size.iter().any(|&side| side > MAX_SIDE) {
        let reason = format!("A model of {:?} voxels is too large", chunk.size);
        return Err(Error::parse(LOADER, reason));
    }
    let [sx, sy, sz] = chunk.size.map(|side| side as usize);
    let mut grid = vec![0; sx * sy * sz];
    for voxel in chunk.data.as_chunks::<VOXEL_BYTES>().0 {
        let [x, y, z] = [voxel[0], voxel[1], voxel[2]].map(usize::from);
        // A voxel past the end of the grid is dropped, as by a typed array.
        if let Some(cell) = grid.get_mut(x + y * sx + z * sx * sy) {
            *cell = value(voxel[3]);
        }
    }
    Ok(grid)
}

/// `buildMesh( chunk )`: the chunk's visible faces, greedily merged into quads,
/// centred on the origin with Y up. Fails for a side over 256.
pub fn build_mesh(chunk: &VoxChunk) -> Result<ObjectRef, Error> {
    let volume = voxel_grid(chunk, |color| color)?;
    let dims = chunk.size.map(|s| s as usize);
    let half = chunk.size.map(|s| f64::from(s) / 2.0);

    let mut vertices: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut colors: Vec<f32> = Vec::new();
    let mut has_colors = false;

    // Process each of the 6 face directions; d is the axis normal to the face
    for d in 0..if volume.is_empty() { 0 } else { 3 } {
        let (u, v) = ((d + 1) % 3, (d + 2) % 3);
        let (dims_d, dims_u, dims_v) = (dims[d], dims[u], dims[v]);
        // The index step along each axis.
        let steps = [1, dims[0], dims[0] * dims[1]];
        // Merged colour indices, negative for faces toward -d.
        let mut mask = vec![0i16; dims_u * dims_v];

        for slice in 0..=dims_d {
            for (n, face) in mask.iter_mut().enumerate() {
                let at = slice * steps[d] + (n % dims_u) * steps[u] + (n / dims_u) * steps[v];
                let behind = if slice > 0 { volume[at - steps[d]] } else { 0 };
                let infront = if slice < dims_d { volume[at] } else { 0 };
                // Face exists if exactly one side is solid
                *face = match (behind, infront) {
                    (1.., 0) => i16::from(behind),
                    (0, 1..) => -i16::from(infront),
                    _ => 0,
                };
            }

            // Greedy merge mask into quads
            for vv in 0..dims_v {
                let mut uu = 0;
                while uu < dims_u {
                    let n = uu + vv * dims_u;
                    let c = mask[n];
                    if c == 0 {
                        uu += 1;
                        continue;
                    }

                    let w = mask[n..(vv + 1) * dims_u]
                        .iter()
                        .take_while(|&&m| m == c)
                        .count();
                    let rows = mask[n..].chunks(dims_u);
                    let h = rows
                        .take_while(|row| row.len() >= w && row[..w].iter().all(|&m| m == c))
                        .count();

                    // Get color
                    let hex = chunk
                        .palette
                        .get(usize::from(c.unsigned_abs()))
                        .copied()
                        .unwrap_or(0);
                    let [r, g, b, _] = hex.to_le_bytes().map(|byte| f64::from(byte) / 255.0);
                    has_colors |= r > 0.0 || g > 0.0 || b > 0.0;
                    let mut color = Color::default();
                    color.set_rgb(r, g, b, ColorSpace::Srgb);

                    // The corner `du` along u and `dv` along v, Y-up
                    let corner = |du: usize, dv: usize| {
                        let mut p = [0.0; 3];
                        p[d] = slice as f64;
                        p[u] = (uu + du) as f64;
                        p[v] = (vv + dv) as f64;
                        [p[0] - half[0], p[2] - half[2], -p[1] + half[1]].map(|v| v as f32)
                    };
                    let idx = (vertices.len() / 3) as u32;
                    // Winding order depends on face direction
                    let (second, last) = if c > 0 {
                        (corner(w, 0), corner(0, h))
                    } else {
                        (corner(0, h), corner(w, 0))
                    };
                    for corner in [corner(0, 0), second, corner(w, h), last] {
                        vertices.extend(corner);
                        colors.extend([color.r, color.g, color.b].map(|v| v as f32));
                    }
                    indices.extend([0, 1, 2, 0, 2, 3].map(|i| idx + i));

                    // Clear mask
                    for row in mask[n..].chunks_mut(dims_u).take(h) {
                        row[..w].fill(0);
                    }
                    uu += w;
                }
            }
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_index(&indices);
    geometry.compute_vertex_normals();

    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    if has_colors {
        geometry.set_attribute("color", BufferAttribute::new(colors, 3));
        material.vertex_colors = true;
    }
    Ok(Mesh::new(Rc::new(geometry), material))
}

/// `buildData3DTexture( chunk )`: a red channel that is 255 at each voxel.
/// Fails for a side over 256.
pub fn build_data_3d_texture(chunk: &VoxChunk) -> Result<Data3DTexture, Error> {
    let [x, y, z] = chunk.size;
    let grid = voxel_grid(chunk, |_| u8::MAX)?;
    let texture = Data3DTexture::new(grid, x, y, z, wgpu::TextureFormat::R8Unorm);
    texture.set_min_filter(MinFilter::Nearest);
    texture.set_mag_filter(TextureFilter::Linear);
    Ok(texture)
}

/// `DEFAULT_PALETTE`, as `0xAABBGGRR`.
#[rustfmt::skip]
const DEFAULT_PALETTE: [u32; 256] = [
    0x0000_0000, 0xffff_ffff, 0xffcc_ffff, 0xff99_ffff, 0xff66_ffff, 0xff33_ffff, 0xff00_ffff, 0xffff_ccff,
    0xffcc_ccff, 0xff99_ccff, 0xff66_ccff, 0xff33_ccff, 0xff00_ccff, 0xffff_99ff, 0xffcc_99ff, 0xff99_99ff,
    0xff66_99ff, 0xff33_99ff, 0xff00_99ff, 0xffff_66ff, 0xffcc_66ff, 0xff99_66ff, 0xff66_66ff, 0xff33_66ff,
    0xff00_66ff, 0xffff_33ff, 0xffcc_33ff, 0xff99_33ff, 0xff66_33ff, 0xff33_33ff, 0xff00_33ff, 0xffff_00ff,
    0xffcc_00ff, 0xff99_00ff, 0xff66_00ff, 0xff33_00ff, 0xff00_00ff, 0xffff_ffcc, 0xffcc_ffcc, 0xff99_ffcc,
    0xff66_ffcc, 0xff33_ffcc, 0xff00_ffcc, 0xffff_cccc, 0xffcc_cccc, 0xff99_cccc, 0xff66_cccc, 0xff33_cccc,
    0xff00_cccc, 0xffff_99cc, 0xffcc_99cc, 0xff99_99cc, 0xff66_99cc, 0xff33_99cc, 0xff00_99cc, 0xffff_66cc,
    0xffcc_66cc, 0xff99_66cc, 0xff66_66cc, 0xff33_66cc, 0xff00_66cc, 0xffff_33cc, 0xffcc_33cc, 0xff99_33cc,
    0xff66_33cc, 0xff33_33cc, 0xff00_33cc, 0xffff_00cc, 0xffcc_00cc, 0xff99_00cc, 0xff66_00cc, 0xff33_00cc,
    0xff00_00cc, 0xffff_ff99, 0xffcc_ff99, 0xff99_ff99, 0xff66_ff99, 0xff33_ff99, 0xff00_ff99, 0xffff_cc99,
    0xffcc_cc99, 0xff99_cc99, 0xff66_cc99, 0xff33_cc99, 0xff00_cc99, 0xffff_9999, 0xffcc_9999, 0xff99_9999,
    0xff66_9999, 0xff33_9999, 0xff00_9999, 0xffff_6699, 0xffcc_6699, 0xff99_6699, 0xff66_6699, 0xff33_6699,
    0xff00_6699, 0xffff_3399, 0xffcc_3399, 0xff99_3399, 0xff66_3399, 0xff33_3399, 0xff00_3399, 0xffff_0099,
    0xffcc_0099, 0xff99_0099, 0xff66_0099, 0xff33_0099, 0xff00_0099, 0xffff_ff66, 0xffcc_ff66, 0xff99_ff66,
    0xff66_ff66, 0xff33_ff66, 0xff00_ff66, 0xffff_cc66, 0xffcc_cc66, 0xff99_cc66, 0xff66_cc66, 0xff33_cc66,
    0xff00_cc66, 0xffff_9966, 0xffcc_9966, 0xff99_9966, 0xff66_9966, 0xff33_9966, 0xff00_9966, 0xffff_6666,
    0xffcc_6666, 0xff99_6666, 0xff66_6666, 0xff33_6666, 0xff00_6666, 0xffff_3366, 0xffcc_3366, 0xff99_3366,
    0xff66_3366, 0xff33_3366, 0xff00_3366, 0xffff_0066, 0xffcc_0066, 0xff99_0066, 0xff66_0066, 0xff33_0066,
    0xff00_0066, 0xffff_ff33, 0xffcc_ff33, 0xff99_ff33, 0xff66_ff33, 0xff33_ff33, 0xff00_ff33, 0xffff_cc33,
    0xffcc_cc33, 0xff99_cc33, 0xff66_cc33, 0xff33_cc33, 0xff00_cc33, 0xffff_9933, 0xffcc_9933, 0xff99_9933,
    0xff66_9933, 0xff33_9933, 0xff00_9933, 0xffff_6633, 0xffcc_6633, 0xff99_6633, 0xff66_6633, 0xff33_6633,
    0xff00_6633, 0xffff_3333, 0xffcc_3333, 0xff99_3333, 0xff66_3333, 0xff33_3333, 0xff00_3333, 0xffff_0033,
    0xffcc_0033, 0xff99_0033, 0xff66_0033, 0xff33_0033, 0xff00_0033, 0xffff_ff00, 0xffcc_ff00, 0xff99_ff00,
    0xff66_ff00, 0xff33_ff00, 0xff00_ff00, 0xffff_cc00, 0xffcc_cc00, 0xff99_cc00, 0xff66_cc00, 0xff33_cc00,
    0xff00_cc00, 0xffff_9900, 0xffcc_9900, 0xff99_9900, 0xff66_9900, 0xff33_9900, 0xff00_9900, 0xffff_6600,
    0xffcc_6600, 0xff99_6600, 0xff66_6600, 0xff33_6600, 0xff00_6600, 0xffff_3300, 0xffcc_3300, 0xff99_3300,
    0xff66_3300, 0xff33_3300, 0xff00_3300, 0xffff_0000, 0xffcc_0000, 0xff99_0000, 0xff66_0000, 0xff33_0000,
    0xff00_00ee, 0xff00_00dd, 0xff00_00bb, 0xff00_00aa, 0xff00_0088, 0xff00_0077, 0xff00_0055, 0xff00_0044,
    0xff00_0022, 0xff00_0011, 0xff00_ee00, 0xff00_dd00, 0xff00_bb00, 0xff00_aa00, 0xff00_8800, 0xff00_7700,
    0xff00_5500, 0xff00_4400, 0xff00_2200, 0xff00_1100, 0xffee_0000, 0xffdd_0000, 0xffbb_0000, 0xffaa_0000,
    0xff88_0000, 0xff77_0000, 0xff55_0000, 0xff44_0000, 0xff22_0000, 0xff11_0000, 0xffee_eeee, 0xffdd_dddd,
    0xffbb_bbbb, 0xffaa_aaaa, 0xff88_8888, 0xff77_7777, 0xff55_5555, 0xff44_4444, 0xff22_2222, 0xff11_1111,
];
