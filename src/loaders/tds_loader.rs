//! Port of `three.js/examples/jsm/loaders/TDSLoader.js` — Autodesk 3DS files:
//! meshes with uvs, material groups and Phong materials.
//!
//! Differences from three.js:
//!
//! - `load()` is synchronous, and a texture that cannot be read is an error
//!   where three logs it and draws without;
//! - material names place the materials on the meshes but are not kept on
//!   them: the port's `name` is a `&'static str`;
//! - `MAT_WIRE_SIZE` is read and dropped: materials here have no
//!   `wireframeLinewidth`, which WebGPU ignores anyway;
//! - a mesh whose material groups all name unknown materials keeps the default
//!   Phong material, where three leaves it with an empty array and skips it;
//! - a zero-length chunk, on which three never returns, and a face with a
//!   vertex the mesh does not have are errors.
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use super::byte_view::ByteView;
use super::loader::LoaderSettings;
use super::LoadingManager;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::{Blending, MeshBasicNodeMaterial, Side};
use crate::math::{Color, ColorSpace, Matrix4};
use crate::objects::{Group, Mesh};
use crate::textures::Texture;

const LOADER: &str = "TDSLoader";

const M3DMAGIC: u16 = 0x4D4D;
const MLIBMAGIC: u16 = 0x3DAA;
const CMAGIC: u16 = 0xC23D;
const COLOR_F: u16 = 0x0010;
const COLOR_24: u16 = 0x0011;
const LIN_COLOR_24: u16 = 0x0012;
const LIN_COLOR_F: u16 = 0x0013;
const INT_PERCENTAGE: u16 = 0x0030;
const FLOAT_PERCENTAGE: u16 = 0x0031;
const MDATA: u16 = 0x3D3D;
const MASTER_SCALE: u16 = 0x0100;
const MAT_ENTRY: u16 = 0xAFFF;
const MAT_NAME: u16 = 0xA000;
const MAT_AMBIENT: u16 = 0xA010;
const MAT_DIFFUSE: u16 = 0xA020;
const MAT_SPECULAR: u16 = 0xA030;
const MAT_SHININESS: u16 = 0xA040;
const MAT_TRANSPARENCY: u16 = 0xA050;
const MAT_TWO_SIDE: u16 = 0xA081;
const MAT_ADDITIVE: u16 = 0xA083;
const MAT_WIRE: u16 = 0xA085;
const MAT_TEXMAP: u16 = 0xA200;
const MAT_SPECMAP: u16 = 0xA204;
const MAT_OPACMAP: u16 = 0xA210;
const MAT_BUMPMAP: u16 = 0xA230;
const MAT_MAPNAME: u16 = 0xA300;
const MAT_MAP_USCALE: u16 = 0xA354;
const MAT_MAP_VSCALE: u16 = 0xA356;
const MAT_MAP_UOFFSET: u16 = 0xA358;
const MAT_MAP_VOFFSET: u16 = 0xA35A;
const NAMED_OBJECT: u16 = 0x4000;
const N_TRI_OBJECT: u16 = 0x4100;
const POINT_ARRAY: u16 = 0x4110;
const FACE_ARRAY: u16 = 0x4120;
const MSH_MAT_GROUP: u16 = 0x4130;
const TEX_VERTS: u16 = 0x4140;
const MESH_MATRIX: u16 = 0x4160;

/// `Chunk`: an id and a length, then data or more chunks. `position` is where
/// the next read starts.
struct Chunk<'a> {
    view: ByteView<'a>,
    id: u16,
    size: usize,
    position: usize,
    end: usize,
}

impl<'a> Chunk<'a> {
    fn new(view: ByteView<'a>, offset: usize) -> Result<Self, Error> {
        let mut chunk = Self {
            view,
            id: 0,
            size: 0,
            position: offset,
            end: 0,
        };
        chunk.id = chunk.read_word()?;
        chunk.size = view.u32_le(chunk.position)? as usize;
        chunk.position += 4;
        chunk.end = offset.saturating_add(chunk.size);
        Ok(chunk)
    }

    fn end_of_chunk(&self) -> bool {
        self.position >= self.end
    }

    /// `readChunk()`: `None` at the end, or where there is no whole header.
    fn read_chunk(&mut self) -> Option<Self> {
        if self.end_of_chunk() {
            return None;
        }
        let next = Self::new(self.view, self.position).ok()?;
        self.position = self.position.saturating_add(next.size);
        Some(next)
    }

    /// Calls `f` with every subchunk: `while ( next ) { … readChunk() }`.
    fn each(&mut self, mut f: impl FnMut(Self) -> Result<(), Error>) -> Result<(), Error> {
        while let Some(next) = self.read_chunk() {
            if next.size == 0 {
                return Err(Error::parse(LOADER, "A chunk has no length"));
            }
            f(next)?;
        }
        Ok(())
    }

    /// A subchunk three reads without checking that there is one.
    fn required_chunk(&mut self) -> Result<Self, Error> {
        self.read_chunk()
            .ok_or_else(|| Error::parse(LOADER, format!("Chunk {:#x} is cut short", self.id)))
    }

    fn read_byte(&mut self) -> Result<u8, Error> {
        let value = self.view.u8(self.position)?;
        self.position += 1;
        Ok(value)
    }

    fn read_word(&mut self) -> Result<u16, Error> {
        let value = self.view.u16_le(self.position)?;
        self.position += 2;
        Ok(value)
    }

    /// `readFloat()`: 0 past the end of the file.
    fn read_float(&mut self) -> f32 {
        let Ok(value) = self.view.f32_le(self.position) else {
            return 0.0;
        };
        self.position += 4;
        value
    }

    fn read_floats(&mut self, count: usize) -> Vec<f32> {
        (0..count).map(|_| self.read_float()).collect()
    }

    /// `readString()`: up to a NUL.
    fn read_string(&mut self) -> Result<String, Error> {
        let mut out = String::new();
        loop {
            match self.read_byte()? {
                0 => return Ok(out),
                byte => out.push(char::from(byte)),
            }
        }
    }

    /// `readColor( chunk )`.
    fn read_color(&mut self) -> Result<Color, Error> {
        let mut chunk = self.required_chunk()?;
        let [r, g, b] = match chunk.id {
            COLOR_24 | LIN_COLOR_24 => {
                let rgb = [chunk.read_byte()?, chunk.read_byte()?, chunk.read_byte()?];
                rgb.map(|c| f64::from(c) / 255.0)
            }
            COLOR_F | LIN_COLOR_F => {
                [chunk.read_float(), chunk.read_float(), chunk.read_float()].map(f64::from)
            }
            _ => return Ok(Color::new(1.0, 1.0, 1.0)),
        };
        let mut color = Color::default();
        color.set_rgb(r, g, b, ColorSpace::Srgb);
        Ok(color)
    }

    /// `readPercentage( chunk )`.
    fn read_percentage(&mut self) -> Result<f64, Error> {
        let mut chunk = self.required_chunk()?;
        Ok(match chunk.id {
            INT_PERCENTAGE => f64::from(chunk.read_word()?.cast_signed()) / 100.0,
            FLOAT_PERCENTAGE => f64::from(chunk.read_float()),
            _ => 0.0,
        })
    }
}

/// `new TDSLoader()`.
#[derive(Debug, Clone, Default)]
pub struct TdsLoader {
    pub(super) settings: LoaderSettings,
}

/// One `parse()`: the materials read so far, by name.
struct Parser<'a> {
    manager: &'a LoadingManager,
    path: &'a Path,
    group: ObjectRef,
    materials: HashMap<String, MeshBasicNodeMaterial>,
}

impl TdsLoader {
    /// `new TDSLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously. Textures are relative to the
    /// loader's resource path, else to its path, else to the file.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        let url = path.as_ref();
        self.settings.load_with(url, |_, bytes| {
            let path = match self.settings.path.as_os_str().is_empty() {
                true => url.parent().unwrap_or(Path::new("")),
                false => &self.settings.path,
            };
            self.parse(&bytes, path)
        })
    }

    /// `loader.parse( arraybuffer, path )`: a [`Group`] of meshes. `path` is the
    /// directory of the textures when the loader has no resource path.
    pub fn parse(&self, buffer: &[u8], path: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        let path = match self.settings.resource_path.as_os_str().is_empty() {
            true => path.as_ref(),
            false => &self.settings.resource_path,
        };
        let mut parser = Parser {
            manager: &self.settings.manager,
            path,
            group: Group::new(),
            materials: HashMap::new(),
        };
        let mut chunk = Chunk::new(ByteView::new(buffer, LOADER), 0)?;
        if matches!(chunk.id, MLIBMAGIC | CMAGIC | M3DMAGIC) {
            chunk.each(|mut next| match next.id {
                MDATA => parser.read_mesh_data(&mut next),
                _ => Ok(()),
            })?;
        }
        Ok(parser.group)
    }
}

impl Parser<'_> {
    /// `readMeshData( chunk, path )`.
    fn read_mesh_data(&mut self, chunk: &mut Chunk) -> Result<(), Error> {
        chunk.each(|mut next| {
            match next.id {
                MASTER_SCALE => {
                    let scale = f64::from(next.read_float());
                    self.group.borrow_mut().scale.set(scale, scale, scale);
                }
                NAMED_OBJECT => self.read_named_object(&mut next)?,
                MAT_ENTRY => self.read_material_entry(&mut next)?,
                _ => {}
            }
            Ok(())
        })
    }

    /// `readNamedObject( chunk )`.
    fn read_named_object(&mut self, chunk: &mut Chunk) -> Result<(), Error> {
        let name = chunk.read_string()?;
        chunk.each(|mut next| {
            if next.id == N_TRI_OBJECT {
                let mesh = self.read_mesh(&mut next)?;
                mesh.borrow_mut().name.clone_from(&name);
                self.group.add(&mesh);
            }
            Ok(())
        })
    }

    /// `readMaterialEntry( chunk, path )`.
    fn read_material_entry(&mut self, chunk: &mut Chunk) -> Result<(), Error> {
        let mut material = MeshBasicNodeMaterial::phong(Color::new(1.0, 1.0, 1.0));
        let mut name = String::new();
        chunk.each(|mut next| {
            match next.id {
                MAT_NAME => name = next.read_string()?,
                MAT_WIRE => material.wireframe = true,
                MAT_TWO_SIDE => material.side = Side::Double,
                MAT_ADDITIVE => material.blending = Blending::Additive,
                MAT_DIFFUSE | MAT_AMBIENT => material.color = next.read_color()?,
                MAT_SPECULAR => material.specular = next.read_color()?,
                MAT_SHININESS => material.shininess = next.read_percentage()? * 100.0,
                MAT_TRANSPARENCY => {
                    material.opacity = 1.0 - next.read_percentage()?;
                    material.transparent = material.opacity < 1.0;
                }
                MAT_TEXMAP => material.map = self.read_map(&mut next)?,
                MAT_BUMPMAP => material.bump_map = self.read_map(&mut next)?,
                MAT_OPACMAP => material.alpha_map = self.read_map(&mut next)?,
                MAT_SPECMAP => material.specular_map = self.read_map(&mut next)?,
                _ => {}
            }
            Ok(())
        })?;
        if let Some(map) = &material.map {
            map.set_color_space(ColorSpace::Srgb);
            // in 3ds Max, a diffuse map replaces the diffuse color instead of
            // being multiplied by it
            material.color = Color::new(1.0, 1.0, 1.0);
        }
        self.materials.insert(name, material);
        Ok(())
    }

    /// `readMap( chunk, path )`: `None` when the map names no file.
    fn read_map(&self, chunk: &mut Chunk) -> Result<Option<Texture>, Error> {
        let mut texture: Option<Texture> = None;
        chunk.each(|mut next| {
            if next.id == MAT_MAPNAME {
                let url = self.path.join(next.read_string()?);
                texture = Some(self.manager.load_texture(&url)?);
                return Ok(());
            }
            if !matches!(
                next.id,
                MAT_MAP_UOFFSET | MAT_MAP_VOFFSET | MAT_MAP_USCALE | MAT_MAP_VSCALE
            ) {
                return Ok(());
            }
            let texture = texture
                .as_ref()
                .ok_or_else(|| Error::parse(LOADER, "A map is placed before it is named"))?;
            let (offset, repeat) = (texture.borrow().offset, texture.borrow().repeat);
            let value = f64::from(next.read_float());
            match next.id {
                MAT_MAP_UOFFSET => texture.set_offset(value, offset.y),
                MAT_MAP_VOFFSET => texture.set_offset(offset.x, value),
                MAT_MAP_USCALE => texture.set_repeat(value, repeat.y),
                _ => texture.set_repeat(repeat.x, value),
            }
            Ok(())
        })?;
        Ok(texture)
    }

    /// `readMesh( chunk )`.
    fn read_mesh(&self, chunk: &mut Chunk) -> Result<ObjectRef, Error> {
        let mut geometry = BufferGeometry::new();
        let mut materials = None;
        let mut matrix = None;
        chunk.each(|mut next| {
            match next.id {
                POINT_ARRAY => {
                    let count = usize::from(next.read_word()?) * 3;
                    let position = BufferAttribute::new(next.read_floats(count), 3);
                    geometry.set_attribute("position", position);
                }
                FACE_ARRAY => self.read_face_array(&mut next, &mut geometry, &mut materials)?,
                TEX_VERTS => {
                    let count = usize::from(next.read_word()?) * 2;
                    geometry.set_attribute("uv", BufferAttribute::new(next.read_floats(count), 2));
                }
                MESH_MATRIX => {
                    let read = read_matrix(&mut next);
                    let mut inverse = read;
                    inverse.invert();
                    geometry.apply_matrix4(&inverse);
                    matrix = Some(read);
                }
                _ => {}
            }
            Ok(())
        })?;

        let vertices = geometry.position().map(BufferAttribute::count);
        if let (Some(index), Some(vertices)) = (&geometry.index, vertices) {
            if (0..index.count()).any(|i| index.get_x(i) >= vertices) {
                return Err(Error::parse(LOADER, "A face has a vertex the mesh lacks"));
            }
        }
        geometry.compute_vertex_normals();
        // Three reads absent corners of a trailing non-indexed face as undefined.
        if geometry.index.is_none() {
            if let Some(normal) = geometry.get_attribute_mut("normal") {
                let count = normal.count();
                for i in count - count % 3..count {
                    normal.set_xyz(i, f64::NAN, f64::NAN, f64::NAN);
                }
            }
        }

        let geometry = Rc::new(geometry);
        let mut materials: Vec<_> = materials.unwrap_or_default();
        let mesh = if materials.len() > 1 {
            Mesh::with_materials(geometry, materials)
        } else {
            // A single one is not left in an array, for backwards compatibility.
            let material = materials.pop();
            let default = || MeshBasicNodeMaterial::phong(Color::new(1.0, 1.0, 1.0));
            Mesh::new(geometry, material.unwrap_or_else(default))
        };
        if let Some(matrix) = matrix {
            let object = &mut *mesh.borrow_mut();
            matrix.decompose(
                &mut object.position,
                &mut object.quaternion,
                &mut object.scale,
            );
            object.sync_rotation_from_quaternion();
        }
        Ok(mesh)
    }

    /// `readFaceArray( chunk, mesh )`. `materials` is `mesh.material` once a
    /// group has made it an array.
    fn read_face_array(
        &self,
        chunk: &mut Chunk,
        geometry: &mut BufferGeometry,
        materials: &mut Option<Vec<MeshBasicNodeMaterial>>,
    ) -> Result<(), Error> {
        let faces = chunk.read_word()?;
        let mut index = Vec::with_capacity(usize::from(faces) * 3);
        for _ in 0..faces {
            for _ in 0..3 {
                index.push(u32::from(chunk.read_word()?));
            }
            chunk.read_word()?; // visibility
        }
        geometry.set_index(&index);

        // The rest of the FACE_ARRAY chunk is subchunks
        let mut start = 0;
        let mut material_index = 0;
        while !chunk.end_of_chunk() {
            let mut next = chunk.required_chunk()?;
            if next.size == 0 {
                return Err(Error::parse(LOADER, "A chunk has no length"));
            }
            if next.id != MSH_MAT_GROUP {
                continue;
            }
            // `readMaterialGroup( subchunk )`, assuming successive indices
            let name = next.read_string()?;
            let faces = next.read_word()?;
            for _ in 0..faces {
                next.read_word()?;
            }
            let count = usize::from(faces) * 3;
            geometry.add_group(start, count, material_index);
            start += count;
            material_index += 1;
            // Three had unwrapped a previous face array's single material.
            let list = materials.get_or_insert_default();
            if material_index == 1 && list.len() == 1 {
                list.clear();
            }
            list.extend(self.materials.get(&name).cloned());
        }
        Ok(())
    }
}

/// `MESH_MATRIX`'s twelve floats, with y and z exchanged.
fn read_matrix(chunk: &mut Chunk) -> Matrix4 {
    let mut values = [0.0; 12];
    values.fill_with(|| f64::from(chunk.read_float()));
    let v = |i: usize| values[i];
    let mut matrix = Matrix4::identity();
    matrix.elements = [
        [v(0), v(6), v(3), v(9)],  // X Line
        [v(2), v(8), v(5), v(11)], // Y Line
        [v(1), v(7), v(4), v(10)], // Z Line
        [0.0, 0.0, 0.0, 1.0],      // W Line
    ]
    .as_flattened()
    .try_into()
    .expect("four lines of four");
    matrix.transpose();
    matrix
}
