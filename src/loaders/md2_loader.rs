//! Port of `three.js/examples/jsm/loaders/MD2Loader.js` — Quake II models: a
//! mesh, one morph target per frame and the clips the frame names group into.
//!
//! Differences from three.js:
//!
//! - `load()` is synchronous;
//! - [`Md2`] carries the clips alongside the geometry. Both morph attributes
//!   of a frame carry its name for animation binding;
//! - a file three rejects with `console.error` and an `undefined` result, or
//!   whose reads would throw a `RangeError`, is an [`Error::Model`].

use super::loader::{LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;

use crate::animation::AnimationClip;
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;

use super::byte_view::ByteView;

const LOADER: &str = "MD2Loader";
/// `"IDP2"`.
const IDENT: i32 = 844_121_161;
const VERSION: i32 = 8;
const FRAME_NAME_BYTES: usize = 16;
const ANIMATION_FPS: f64 = 10.0;

/// `MD2Loader.parse()`'s return value: the geometry and what three hangs on it.
pub struct Md2 {
    /// Non-indexed `position`, `normal` and `uv`, with the `position` and
    /// `normal` morph attributes of every frame.
    pub geometry: BufferGeometry,
    /// `geometry.animations`: one clip per frame name less its number.
    pub animations: Vec<AnimationClip>,
    /// `geometry.morphAttributes.position[ i ].name`, for the
    /// `morphTargetDictionary` the clips' tracks are resolved against.
    pub morph_target_names: Vec<String>,
}

/// `new MD2Loader()`.
#[derive(Debug, Clone, Default)]
pub struct Md2Loader;

struct Frame {
    name: String,
    vertices: Vec<[f64; 3]>,
    normals: Vec<[f64; 3]>,
}

/// `Float32BufferAttribute` of `pool[ i ]` for each index; one past the end is
/// `undefined`, which a `Float32Array` stores as NaN.
fn gather<const N: usize>(pool: &[[f64; N]], indices: &[u16]) -> BufferAttribute {
    let missing = [f64::NAN; N];
    let array = indices.iter().flat_map(|&i| {
        let item = pool.get(usize::from(i)).unwrap_or(&missing);
        item.map(|v| v as f32)
    });
    BufferAttribute::new(array.collect(), N)
}

fn read_frame(view: &ByteView, offset: usize, num_vertices: usize) -> Result<Frame, Error> {
    let vector = |offset: usize| -> Result<[f64; 3], Error> {
        Ok([
            f64::from(view.f32_le(offset)?),
            f64::from(view.f32_le(offset + 4)?),
            f64::from(view.f32_le(offset + 8)?),
        ])
    };
    let scale = vector(offset)?;
    let translation = vector(offset + 12)?;
    let name = view.slice(offset + 24, FRAME_NAME_BYTES)?;
    let name = name.iter().take_while(|&&c| c != 0).map(|&c| char::from(c));

    let mut frame = Frame {
        name: name.collect(),
        vertices: Vec::new(),
        normals: Vec::new(),
    };
    let packed = view.slice(
        offset + 24 + FRAME_NAME_BYTES,
        num_vertices.saturating_mul(4),
    )?;
    for &[x, y, z, n] in packed.as_chunks::<4>().0 {
        let axis = |value: u8, i: usize| f64::from(value) * scale[i] + translation[i];
        let normal = NORMALS
            .get(usize::from(n))
            .ok_or_else(|| Error::model(LOADER, format!("No normal {n}")))?;
        // convert to Y-up
        frame.vertices.push([axis(x, 0), axis(z, 2), axis(y, 1)]);
        frame.normals.push([normal[0], normal[2], normal[1]]);
    }
    Ok(frame)
}

impl ConfigureLoader for Md2Loader {
    type Output = Md2;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Md2, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }
}

impl Md2Loader {
    /// `new MD2Loader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Md2, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<Md2, Error> {
        let view = ByteView::new(buffer, LOADER);

        // http://tfc.duke.free.fr/coding/md2-specs-en.html
        let mut header = [0; 17];
        for (i, field) in header.iter_mut().enumerate() {
            *field = view.i32_le(i * 4)?;
        }
        let [ident, version, skin_width, skin_height, _frame_size, _num_skins, num_vertices, num_st, num_tris, _num_glcmds, num_frames, _offset_skins, offset_st, offset_tris, offset_frames, _offset_glcmds, offset_end] =
            header;
        if ident != IDENT || version != VERSION {
            return Err(Error::model(LOADER, "Not a valid MD2 file"));
        }
        if usize::try_from(offset_end) != Ok(view.len()) {
            return Err(Error::model(LOADER, "Corrupted MD2 file"));
        }
        // A negative count loops zero times; a negative offset is out of range.
        let count = |value: i32| value.max(0) as usize;
        let at = |value: i32| usize::try_from(value).unwrap_or(usize::MAX / 2);

        // uvs
        let mut uvs = Vec::new();
        for i in 0..count(num_st) {
            let offset = at(offset_st) + i * 4;
            let u = f64::from(view.i16_le(offset)?) / f64::from(skin_width);
            let v = f64::from(view.i16_le(offset + 2)?) / f64::from(skin_height);
            uvs.push([u, 1.0 - v]);
        }

        // triangles
        let mut vertex_indices = Vec::new();
        let mut uv_indices = Vec::new();
        for i in 0..count(num_tris) {
            let offset = at(offset_tris) + i * 12;
            for corner in 0..3 {
                vertex_indices.push(view.u16_le(offset + corner * 2)?);
                uv_indices.push(view.u16_le(offset + 6 + corner * 2)?);
            }
        }

        // frames
        let num_vertices = count(num_vertices);
        let frame_bytes = 24 + FRAME_NAME_BYTES + num_vertices * 4;
        let frames = (0..count(num_frames))
            .map(|i| read_frame(&view, at(offset_frames) + i * frame_bytes, num_vertices))
            .collect::<Result<Vec<_>, _>>()?;
        let first = frames
            .first()
            .ok_or_else(|| Error::model(LOADER, "The file has no frames"))?;

        // static
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", gather(&first.vertices, &vertex_indices));
        geometry.set_attribute("normal", gather(&first.normals, &vertex_indices));
        geometry.set_attribute("uv", gather(&uvs, &uv_indices));

        // animation
        let morphed: &[Frame] = if num_vertices > 0 { &frames } else { &[] };
        let morph = |frame: &Frame, data: &[[f64; 3]]| {
            let mut attribute = gather(data, &vertex_indices);
            attribute.name.clone_from(&frame.name);
            attribute
        };
        let positions = morphed.iter().map(|f| morph(f, &f.vertices));
        geometry.set_morph_attribute("position", positions.collect());
        let normals = morphed.iter().map(|f| morph(f, &f.normals));
        geometry.set_morph_attribute("normal", normals.collect());
        geometry.morph_targets_relative = false;

        let names: Vec<&str> = frames.iter().map(|frame| frame.name.as_str()).collect();
        let mut animations =
            AnimationClip::create_clips_from_morph_target_sequences(&names, ANIMATION_FPS, false)?;

        // Three scales Float32Array key times before determining clip duration.
        for clip in &mut animations {
            for track in &mut clip.tracks {
                for time in &mut track.times {
                    *time = f64::from(*time as f32);
                }
            }
            clip.reset_duration();
        }

        Ok(Md2 {
            geometry,
            animations,
            morph_target_names: morphed.iter().map(|frame| frame.name.clone()).collect(),
        })
    }
}

/// `_normalData`: Quake II's quantised normals.
#[rustfmt::skip]
const NORMALS: [[f64; 3]; 162] = [
    [-0.525731, 0.0, 0.850651],
    [-0.442863, 0.238856, 0.864188],
    [-0.295242, 0.0, 0.955423],
    [-0.309017, 0.5, 0.809017],
    [-0.16246, 0.262866, 0.951056],
    [0.0, 0.0, 1.0],
    [0.0, 0.850651, 0.525731],
    [-0.147621, 0.716567, 0.681718],
    [0.147621, 0.716567, 0.681718],
    [0.0, 0.525731, 0.850651],
    [0.309017, 0.5, 0.809017],
    [0.525731, 0.0, 0.850651],
    [0.295242, 0.0, 0.955423],
    [0.442863, 0.238856, 0.864188],
    [0.16246, 0.262866, 0.951056],
    [-0.681718, 0.147621, 0.716567],
    [-0.809017, 0.309017, 0.5],
    [-0.587785, 0.425325, 0.688191],
    [-0.850651, 0.525731, 0.0],
    [-0.864188, 0.442863, 0.238856],
    [-0.716567, 0.681718, 0.147621],
    [-0.688191, 0.587785, 0.425325],
    [-0.5, 0.809017, 0.309017],
    [-0.238856, 0.864188, 0.442863],
    [-0.425325, 0.688191, 0.587785],
    [-0.716567, 0.681718, -0.147621],
    [-0.5, 0.809017, -0.309017],
    [-0.525731, 0.850651, 0.0],
    [0.0, 0.850651, -0.525731],
    [-0.238856, 0.864188, -0.442863],
    [0.0, 0.955423, -0.295242],
    [-0.262866, 0.951056, -0.16246],
    [0.0, 1.0, 0.0],
    [0.0, 0.955423, 0.295242],
    [-0.262866, 0.951056, 0.16246],
    [0.238856, 0.864188, 0.442863],
    [0.262866, 0.951056, 0.16246],
    [0.5, 0.809017, 0.309017],
    [0.238856, 0.864188, -0.442863],
    [0.262866, 0.951056, -0.16246],
    [0.5, 0.809017, -0.309017],
    [0.850651, 0.525731, 0.0],
    [0.716567, 0.681718, 0.147621],
    [0.716567, 0.681718, -0.147621],
    [0.525731, 0.850651, 0.0],
    [0.425325, 0.688191, 0.587785],
    [0.864188, 0.442863, 0.238856],
    [0.688191, 0.587785, 0.425325],
    [0.809017, 0.309017, 0.5],
    [0.681718, 0.147621, 0.716567],
    [0.587785, 0.425325, 0.688191],
    [0.955423, 0.295242, 0.0],
    [1.0, 0.0, 0.0],
    [0.951056, 0.16246, 0.262866],
    [0.850651, -0.525731, 0.0],
    [0.955423, -0.295242, 0.0],
    [0.864188, -0.442863, 0.238856],
    [0.951056, -0.16246, 0.262866],
    [0.809017, -0.309017, 0.5],
    [0.681718, -0.147621, 0.716567],
    [0.850651, 0.0, 0.525731],
    [0.864188, 0.442863, -0.238856],
    [0.809017, 0.309017, -0.5],
    [0.951056, 0.16246, -0.262866],
    [0.525731, 0.0, -0.850651],
    [0.681718, 0.147621, -0.716567],
    [0.681718, -0.147621, -0.716567],
    [0.850651, 0.0, -0.525731],
    [0.809017, -0.309017, -0.5],
    [0.864188, -0.442863, -0.238856],
    [0.951056, -0.16246, -0.262866],
    [0.147621, 0.716567, -0.681718],
    [0.309017, 0.5, -0.809017],
    [0.425325, 0.688191, -0.587785],
    [0.442863, 0.238856, -0.864188],
    [0.587785, 0.425325, -0.688191],
    [0.688191, 0.587785, -0.425325],
    [-0.147621, 0.716567, -0.681718],
    [-0.309017, 0.5, -0.809017],
    [0.0, 0.525731, -0.850651],
    [-0.525731, 0.0, -0.850651],
    [-0.442863, 0.238856, -0.864188],
    [-0.295242, 0.0, -0.955423],
    [-0.16246, 0.262866, -0.951056],
    [0.0, 0.0, -1.0],
    [0.295242, 0.0, -0.955423],
    [0.16246, 0.262866, -0.951056],
    [-0.442863, -0.238856, -0.864188],
    [-0.309017, -0.5, -0.809017],
    [-0.16246, -0.262866, -0.951056],
    [0.0, -0.850651, -0.525731],
    [-0.147621, -0.716567, -0.681718],
    [0.147621, -0.716567, -0.681718],
    [0.0, -0.525731, -0.850651],
    [0.309017, -0.5, -0.809017],
    [0.442863, -0.238856, -0.864188],
    [0.16246, -0.262866, -0.951056],
    [0.238856, -0.864188, -0.442863],
    [0.5, -0.809017, -0.309017],
    [0.425325, -0.688191, -0.587785],
    [0.716567, -0.681718, -0.147621],
    [0.688191, -0.587785, -0.425325],
    [0.587785, -0.425325, -0.688191],
    [0.0, -0.955423, -0.295242],
    [0.0, -1.0, 0.0],
    [0.262866, -0.951056, -0.16246],
    [0.0, -0.850651, 0.525731],
    [0.0, -0.955423, 0.295242],
    [0.238856, -0.864188, 0.442863],
    [0.262866, -0.951056, 0.16246],
    [0.5, -0.809017, 0.309017],
    [0.716567, -0.681718, 0.147621],
    [0.525731, -0.850651, 0.0],
    [-0.238856, -0.864188, -0.442863],
    [-0.5, -0.809017, -0.309017],
    [-0.262866, -0.951056, -0.16246],
    [-0.850651, -0.525731, 0.0],
    [-0.716567, -0.681718, -0.147621],
    [-0.716567, -0.681718, 0.147621],
    [-0.525731, -0.850651, 0.0],
    [-0.5, -0.809017, 0.309017],
    [-0.238856, -0.864188, 0.442863],
    [-0.262866, -0.951056, 0.16246],
    [-0.864188, -0.442863, 0.238856],
    [-0.809017, -0.309017, 0.5],
    [-0.688191, -0.587785, 0.425325],
    [-0.681718, -0.147621, 0.716567],
    [-0.442863, -0.238856, 0.864188],
    [-0.587785, -0.425325, 0.688191],
    [-0.309017, -0.5, 0.809017],
    [-0.147621, -0.716567, 0.681718],
    [-0.425325, -0.688191, 0.587785],
    [-0.16246, -0.262866, 0.951056],
    [0.442863, -0.238856, 0.864188],
    [0.16246, -0.262866, 0.951056],
    [0.309017, -0.5, 0.809017],
    [0.147621, -0.716567, 0.681718],
    [0.0, -0.525731, 0.850651],
    [0.425325, -0.688191, 0.587785],
    [0.587785, -0.425325, 0.688191],
    [0.688191, -0.587785, 0.425325],
    [-0.955423, 0.295242, 0.0],
    [-0.951056, 0.16246, 0.262866],
    [-1.0, 0.0, 0.0],
    [-0.850651, 0.0, 0.525731],
    [-0.955423, -0.295242, 0.0],
    [-0.951056, -0.16246, 0.262866],
    [-0.864188, 0.442863, -0.238856],
    [-0.951056, 0.16246, -0.262866],
    [-0.809017, 0.309017, -0.5],
    [-0.864188, -0.442863, -0.238856],
    [-0.951056, -0.16246, -0.262866],
    [-0.809017, -0.309017, -0.5],
    [-0.681718, 0.147621, -0.716567],
    [-0.681718, -0.147621, -0.716567],
    [-0.850651, 0.0, -0.525731],
    [-0.688191, 0.587785, -0.425325],
    [-0.587785, 0.425325, -0.688191],
    [-0.425325, 0.688191, -0.587785],
    [-0.425325, -0.688191, -0.587785],
    [-0.587785, -0.425325, -0.688191],
    [-0.688191, -0.587785, -0.425325],
];
