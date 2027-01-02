//! Port of `three.js/src/loaders/ObjectLoader.js`: the JSON
//! `Object3D.toJSON()` and the three.js editor write.
//!
//! Ported:
//!
//! * geometries: `BufferGeometry` and `InstancedBufferGeometry` (through
//!   [`BufferGeometryLoader`]), `BoxGeometry`, `PlaneGeometry` and
//!   `SphereGeometry`;
//! * images: a file beside the JSON, or a `data:` URI;
//! * textures: `Texture`, with its transform, wrapping, filters, channel,
//!   colour space, anisotropy, `flipY` and `generateMipmaps`;
//! * materials: what [`MaterialLoader`] reads;
//! * objects: `Object3D`, `Group`, `Bone`, `Mesh`, `Line`, `LineSegments`,
//!   `Points`, `Sprite`, and the ambient, directional, point, spot and
//!   hemisphere lights with their targets and shadow settings.
//!
//! Anything else that would change what is drawn (a camera, a `Scene`, a
//! skinned, instanced or batched mesh, animations, a cube or data texture, a
//! material setting with no field here) is an [`Error::UnsupportedFormat`]
//! naming it, not a silent difference. A setting the port lacks passes when it
//! holds three's default, and so do the ones `WebGPURenderer` itself never
//! reads (`linecap`, `dithering`, …).
//!
//! Dropped without an error, because nothing here holds them: `uuid`s, a
//! geometry's, texture's or material's `name` and `userData`, and `static`.
//!
//! A material or texture two objects name is shared upstream. A [`Texture`]
//! is shared here too; a material is a value, so each object holds its own
//! copy and changing one leaves the other.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::Value;

use super::gltf_loader::decode_data_uri;
use super::json_fields::*;
use super::loader::{parse_json, LoaderSettings};
use super::texture_loader::decode_image;
use super::{BufferGeometryLoader, LoadingManager, MaterialLoader};
use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::error::Error;
use crate::geometries::{box_geometry, plane_geometry, sphere_geometry_full};
use crate::lights::{
    AmbientLight, DirectionalLight, HemisphereLight, LightObject, PointLight, ShadowCamera,
    SpotLight,
};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace, Euler, EulerOrder, Quaternion};
use crate::objects::{Bone, Group, Line, LineSegments, Mesh, Payload, Points, Sprite};
use crate::textures::{Image, MinFilter, Texture, TextureFilter, TextureType, Wrapping};

/// three.js' `ObjectLoader`.
#[derive(Debug, Clone, Default)]
pub struct ObjectLoader {
    pub(super) settings: LoaderSettings,
    /// `loader.setResourcePath( path )` — the directory image URLs are
    /// relative to. `None` is the directory of the file [`load`](Self::load)
    /// reads.
    pub resource_path: Option<PathBuf>,
}

type Geometries = HashMap<String, Rc<BufferGeometry>>;
type Textures = HashMap<String, Texture>;
type Materials = HashMap<String, MeshBasicNodeMaterial>;

/// The objects parsed so far by uuid, and each light still to be given the
/// target its JSON names: `bindLightTargets()` runs once the tree is whole.
#[derive(Default)]
struct Bindings {
    objects: HashMap<String, ObjectRef>,
    targets: Vec<(ObjectRef, String)>,
}

impl ObjectLoader {
    /// `new ObjectLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url, onLoad )` — synchronous, images included.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        let url = path.as_ref();
        self.settings.load_with(url, |path, bytes| {
            // `( this.path === '' ) ? LoaderUtils.extractUrlBase( url ) :
            // this.path`
            let directory = match self.settings.path.as_os_str().is_empty() {
                true => url.parent().unwrap_or(Path::new("")),
                false => &self.settings.path,
            };
            self.parse_document(&parse_json(path, &bytes)?, directory)
        })
    }

    fn parse_document(&self, json: &Value, directory: &Path) -> Result<ObjectRef, Error> {
        // `metadata === undefined || metadata.type === undefined ||
        // metadata.type.toLowerCase() === 'geometry'`: "Can't load"
        match json["metadata"]["type"].as_str() {
            Some(kind) if !kind.eq_ignore_ascii_case("geometry") => {}
            _ => {
                return Err(unsupported(
                    "ObjectLoader metadata.type",
                    &json["metadata"]["type"],
                ))
            }
        }

        self.parse_in(json, self.resource_path.as_deref().unwrap_or(directory))
    }

    /// `loader.parse( json )`. Relative image URLs resolve against
    /// [`resource_path`](Self::resource_path), or the working directory.
    pub fn parse(&self, json: &Value) -> Result<ObjectRef, Error> {
        self.parse_in(json, self.resource_path.as_deref().unwrap_or(Path::new("")))
    }

    fn parse_in(&self, json: &Value, resource_path: &Path) -> Result<ObjectRef, Error> {
        for key in ["animations", "shapes", "skeletons"] {
            if !list(json, key).is_empty() {
                return Err(unsupported("ObjectLoader section", &Value::from(key)));
            }
        }

        let geometries = parse_geometries(json)?;
        let images = parse_images(json, resource_path, &self.settings.manager)?;
        let textures = parse_textures(json, &images)?;
        let materials = parse_materials(json, &textures)?;

        let mut bindings = Bindings::default();
        let object = parse_object(&json["object"], &geometries, &materials, &mut bindings)?;

        // `bindLightTargets()`: a uuid outside the tree gets a new `Object3D`,
        // which is what the constructor left there.
        for (light, uuid) in bindings.targets {
            if let Some(target) = bindings.objects.get(&uuid) {
                if let Some(light) = light.borrow_mut().light_mut() {
                    light.target = Some(target.clone());
                }
            }
        }

        Ok(object)
    }
}

/// `parseConstant( value, type )`: a texture constant, which older files spell
/// by name.
fn texture_constant<T: Copy>(
    value: &Value,
    what: &'static str,
    table: &[(u64, &str, T)],
) -> Result<T, Error> {
    table
        .iter()
        .find(|(number, name, _)| value.as_u64() == Some(*number) || value.as_str() == Some(name))
        .map(|&(_, _, constant)| constant)
        .ok_or_else(|| unsupported(what, value))
}

fn uuid(json: &Value) -> String {
    json["uuid"].as_str().unwrap_or_default().to_string()
}

fn parse_geometries(json: &Value) -> Result<Geometries, Error> {
    let mut geometries = Geometries::new();
    for data in list(json, "geometries") {
        let or = |key, default| Ok::<_, Error>(number(data, key)?.unwrap_or(default));
        let segments = |key, default: f64| Ok::<_, Error>(or(key, default)? as usize);
        let geometry = match data["type"].as_str() {
            Some("BufferGeometry" | "InstancedBufferGeometry") => {
                BufferGeometryLoader::new().parse(data)?
            }
            Some("BoxGeometry") => box_geometry(
                or("width", 1.0)?,
                or("height", 1.0)?,
                or("depth", 1.0)?,
                segments("widthSegments", 1.0)?,
                segments("heightSegments", 1.0)?,
                segments("depthSegments", 1.0)?,
            ),
            Some("PlaneGeometry") => plane_geometry(
                or("width", 1.0)?,
                or("height", 1.0)?,
                segments("widthSegments", 1.0)?,
                segments("heightSegments", 1.0)?,
            ),
            Some("SphereGeometry") => sphere_geometry_full(
                or("radius", 1.0)?,
                segments("widthSegments", 32.0)?,
                segments("heightSegments", 16.0)?,
                or("phiStart", 0.0)?,
                or("phiLength", std::f64::consts::TAU)?,
                or("thetaStart", 0.0)?,
                or("thetaLength", std::f64::consts::PI)?,
            ),
            _ => return Err(unsupported("ObjectLoader geometry type", &data["type"])),
        };
        geometries.insert(uuid(data), Rc::new(geometry));
    }
    Ok(geometries)
}

fn parse_images(
    json: &Value,
    resource_path: &Path,
    manager: &LoadingManager,
) -> Result<HashMap<String, Image>, Error> {
    let mut images = HashMap::new();
    for image in list(json, "images") {
        // An array is a cube texture's six faces and an object is a data
        // texture's typed array.
        let Some(url) = image["url"].as_str() else {
            return Err(unsupported(
                "ObjectLoader image (only a single url is read)",
                &image["uuid"],
            ));
        };
        let decoded = if url.starts_with("data:") {
            decode_image(Path::new("<data URI>"), &decode_data_uri(url)?)?
        } else {
            // `new ImageLoader( manager )`
            let settings = LoaderSettings {
                manager: manager.clone(),
                ..Default::default()
            };
            settings.load_with(&resource_path.join(url), |path, bytes| {
                decode_image(path, &bytes)
            })?
        };
        images.insert(uuid(image), decoded);
    }
    Ok(images)
}

const MAPPING: [(u64, &str, ()); 1] = [(300, "UVMapping", ())];

const WRAPPING: [(u64, &str, Wrapping); 3] = [
    (1000, "RepeatWrapping", Wrapping::Repeat),
    (1001, "ClampToEdgeWrapping", Wrapping::ClampToEdge),
    (1002, "MirroredRepeatWrapping", Wrapping::MirroredRepeat),
];

const MIN_FILTER: [(u64, &str, MinFilter); 6] = [
    (1003, "NearestFilter", MinFilter::Nearest),
    (
        1004,
        "NearestMipmapNearestFilter",
        MinFilter::NearestMipmapNearest,
    ),
    (
        1005,
        "NearestMipmapLinearFilter",
        MinFilter::NearestMipmapLinear,
    ),
    (1006, "LinearFilter", MinFilter::Linear),
    (
        1007,
        "LinearMipmapNearestFilter",
        MinFilter::LinearMipmapNearest,
    ),
    (
        1008,
        "LinearMipmapLinearFilter",
        MinFilter::LinearMipmapLinear,
    ),
];

const MAG_FILTER: [(u64, &str, TextureFilter); 2] = [
    (1003, "NearestFilter", TextureFilter::Nearest),
    (1006, "LinearFilter", TextureFilter::Linear),
];

fn parse_textures(json: &Value, images: &HashMap<String, Image>) -> Result<Textures, Error> {
    let mut textures = Textures::new();
    for data in list(json, "textures") {
        let image = data["image"]
            .as_str()
            .and_then(|uuid| images.get(uuid))
            .ok_or_else(|| unsupported("ObjectLoader texture image", &data["image"]))?;

        // What an 8-bit RGBA image texture is, spelled out: anything else
        // would need its texels converted.
        const RGBA_FORMAT: u64 = 1023;
        const UNSIGNED_BYTE_TYPE: u64 = 1009;
        constant(data, "format", &[(RGBA_FORMAT, ())])?;
        constant(data, "type", &[(UNSIGNED_BYTE_TYPE, ())])?;
        if let Some(mapping) = get(data, "mapping") {
            texture_constant(mapping, "texture mapping", &MAPPING)?;
        }
        for key in ["internalFormat", "compareFunction"] {
            if let Some(value) = get(data, key) {
                return Err(unsupported(key, value));
            }
        }

        // One `Texture` per entry, over an image that several may share.
        let texture = Texture::new(image.width, image.height, Some(image.data.clone()));

        if let Some(channel) = number(data, "channel")? {
            texture.set_channel(channel as usize);
        }
        if let Some([x, y]) = array(data, "offset")? {
            texture.set_offset(x, y);
        }
        if let Some([x, y]) = array(data, "repeat")? {
            texture.set_repeat(x, y);
        }
        if let Some([x, y]) = array(data, "center")? {
            texture.set_center(x, y);
        }
        if let Some(rotation) = number(data, "rotation")? {
            texture.set_rotation(rotation);
        }
        if let Some(wrap) = get(data, "wrap") {
            texture.set_wrapping(
                texture_constant(&wrap[0], "texture wrap", &WRAPPING)?,
                texture_constant(&wrap[1], "texture wrap", &WRAPPING)?,
            );
        }
        if let Some(color_space) = get(data, "colorSpace") {
            texture.set_color_space(match color_space.as_str() {
                Some("") => ColorSpace::NoColorSpace,
                Some("srgb") => ColorSpace::Srgb,
                Some("srgb-linear") => ColorSpace::LinearSrgb,
                _ => return Err(unsupported("texture colorSpace", color_space)),
            });
        }
        if let Some(filter) = get(data, "minFilter") {
            texture.set_min_filter(texture_constant(filter, "texture minFilter", &MIN_FILTER)?);
        }
        if let Some(filter) = get(data, "magFilter") {
            texture.set_mag_filter(texture_constant(filter, "texture magFilter", &MAG_FILTER)?);
        }
        if let Some(anisotropy) = number(data, "anisotropy")? {
            texture.set_anisotropy(anisotropy as u16);
        }
        if let Some(flip_y) = boolean(data, "flipY")? {
            texture.set_flip_y(flip_y);
        }
        if let Some(generate) = boolean(data, "generateMipmaps")? {
            texture.set_generate_mipmaps(generate);
        }
        if boolean(data, "premultiplyAlpha")? == Some(true) {
            // the upload would have to multiply
            return Err(unsupported("premultiplyAlpha", &data["premultiplyAlpha"]));
        }

        textures.insert(uuid(data), texture);
    }
    Ok(textures)
}

fn parse_materials(json: &Value, textures: &Textures) -> Result<Materials, Error> {
    let mut materials = Materials::new();
    let mut loader = MaterialLoader::new();
    loader.set_textures(textures.clone());
    for data in list(json, "materials") {
        materials.insert(uuid(data), loader.parse(data)?);
    }
    Ok(materials)
}

fn get_geometry(data: &Value, geometries: &Geometries) -> Result<Rc<BufferGeometry>, Error> {
    let uuid = &data["geometry"];
    uuid.as_str()
        .and_then(|uuid| geometries.get(uuid))
        .cloned()
        .ok_or_else(|| unsupported("ObjectLoader geometry uuid", uuid))
}

fn get_material(uuid: &Value, materials: &Materials) -> Result<MeshBasicNodeMaterial, Error> {
    uuid.as_str()
        .and_then(|uuid| materials.get(uuid))
        .cloned()
        .ok_or_else(|| unsupported("ObjectLoader material uuid", uuid))
}

fn parse_object(
    data: &Value,
    geometries: &Geometries,
    materials: &Materials,
    bindings: &mut Bindings,
) -> Result<ObjectRef, Error> {
    let geometry = || get_geometry(data, geometries);
    let material = || get_material(&data["material"], materials);
    let light_color = || Ok::<_, Error>(color(data, "color")?.unwrap_or(Color::from_hex(0xffffff)));
    let intensity = || Ok::<_, Error>(number(data, "intensity")?.unwrap_or(1.0));

    let object = match data["type"].as_str() {
        Some("Mesh") => match &data["material"] {
            Value::Array(uuids) => Mesh::with_materials(
                geometry()?,
                uuids
                    .iter()
                    .map(|uuid| get_material(uuid, materials))
                    .collect::<Result<_, _>>()?,
            ),
            _ => Mesh::new(geometry()?, material()?),
        },
        Some("Line") => Line::new(geometry()?, material()?),
        Some("LineSegments") => LineSegments::new(geometry()?, material()?),
        Some("PointCloud" | "Points") => Points::new(geometry()?, material()?),
        Some("Sprite") => {
            let object = Sprite::new(material()?);
            if let Payload::Sprite(sprite) = &mut object.borrow_mut().payload {
                if let Some(center) = vector2(data, "center")? {
                    sprite.center = center;
                }
                if let Some(count) = number(data, "count")? {
                    sprite.count = count as usize;
                }
            }
            object
        }
        Some("Group") => Group::new(),
        Some("Bone") => Bone::new(),
        Some("AmbientLight") => AmbientLight::new(light_color()?, intensity()?),
        Some("DirectionalLight") => DirectionalLight::new(light_color()?, intensity()?),
        Some("PointLight") => PointLight::new(light_color()?, intensity()?, 0.0),
        Some("SpotLight") => SpotLight::new(light_color()?, intensity()?),
        Some("HemisphereLight") => HemisphereLight::new(
            light_color()?,
            color(data, "groundColor")?.unwrap_or(Color::from_hex(0xffffff)),
            intensity()?,
        ),
        // Upstream's `default:` builds an `Object3D` for any name it does not
        // know. The ones it does know and the port does not read are an error.
        Some("Object3D") | None => Object3D::new_node(),
        Some(_) => return Err(unsupported("ObjectLoader object type", &data["type"])),
    };

    for key in ["pivot", "map", "animations", "morphTargetInfluences"] {
        if let Some(value) = get(data, key).filter(|v| v.as_array().is_none_or(|a| !a.is_empty())) {
            return Err(unsupported(key, value));
        }
    }

    {
        let mut object = object.borrow_mut();
        let object = &mut *object;

        if let Some(name) = data["name"].as_str() {
            object.name = name.to_string();
        }

        if let Some(matrix) = array::<16>(data, "matrix")? {
            object.matrix.from_array(&matrix, 0);
            if let Some(auto_update) = boolean(data, "matrixAutoUpdate")? {
                object.matrix_auto_update = auto_update;
            }
            if object.matrix_auto_update {
                let mut quaternion = Quaternion::default();
                object
                    .matrix
                    .decompose(&mut object.position, &mut quaternion, &mut object.scale);
                object.set_rotation_from_quaternion(&quaternion);
            }
        } else {
            if let Some(position) = vector3(data, "position")? {
                object.position = position;
            }
            if let Some([x, y, z]) = array(data, "rotation")? {
                let order = match data["rotation"][3].as_str() {
                    None | Some("XYZ") => EulerOrder::XYZ,
                    Some("YXZ") => EulerOrder::YXZ,
                    Some("ZXY") => EulerOrder::ZXY,
                    Some("ZYX") => EulerOrder::ZYX,
                    Some("YZX") => EulerOrder::YZX,
                    Some("XZY") => EulerOrder::XZY,
                    Some(_) => return Err(unsupported("rotation order", &data["rotation"])),
                };
                object.rotation = Euler::new_with_order(x, y, z, order);
                object.quaternion.set_from_euler(&object.rotation);
            }
            if let Some(q) = array::<4>(data, "quaternion")? {
                let mut quaternion = Quaternion::default();
                quaternion.from_array(&q, 0);
                object.set_rotation_from_quaternion(&quaternion);
            }
            if let Some(scale) = vector3(data, "scale")? {
                object.scale = scale;
            }
        }

        if let Some(auto_update) = boolean(data, "matrixWorldAutoUpdate")? {
            object.matrix_world_auto_update = auto_update;
        }
        if let Some(up) = vector3(data, "up")? {
            object.up = up;
        }
        if let Some(cast_shadow) = boolean(data, "castShadow")? {
            object.cast_shadow = cast_shadow;
        }
        if let Some(receive_shadow) = boolean(data, "receiveShadow")? {
            object.receive_shadow = receive_shadow;
        }
        let cast_shadow = object.cast_shadow;
        if let Some(light) = object.light_mut() {
            light.cast_shadow = cast_shadow;
            parse_light(data, light)?;
        }
        if let Some(visible) = boolean(data, "visible")? {
            object.visible = visible;
        }
        if let Some(frustum_culled) = boolean(data, "frustumCulled")? {
            object.frustum_culled = frustum_culled;
        }
        if let Some(is_static) = boolean(data, "static")? {
            object.is_static = is_static;
        }
        if let Some(render_order) = number(data, "renderOrder")? {
            object.render_order = render_order;
        }
        if let Some(user_data) = data["userData"].as_object() {
            object.user_data = user_data.clone();
        }
        // The mask is a JS int32, so all 32 layers is -1.
        if let Some(mask) = get(data, "layers") {
            object.layers.mask = mask.as_i64().ok_or_else(|| unsupported("layers", mask))? as u32;
        }
    }

    if let Some(target) = data["target"].as_str() {
        bindings.targets.push((object.clone(), target.to_string()));
    }
    if let Some(uuid) = data["uuid"].as_str() {
        bindings.objects.insert(uuid.to_string(), object.clone());
    }

    for child in list(data, "children") {
        object.add(&parse_object(child, geometries, materials, bindings)?);
    }

    Ok(object)
}

/// The light constructors' arguments past `( color, intensity )`, and
/// `data.shadow`.
fn parse_light(data: &Value, light: &mut LightObject) -> Result<(), Error> {
    if let Some(distance) = number(data, "distance")? {
        light.distance = distance;
    }
    if let Some(decay) = number(data, "decay")? {
        light.decay = decay;
    }
    if let Some(angle) = number(data, "angle")? {
        light.angle = angle;
    }
    if let Some(penumbra) = number(data, "penumbra")? {
        light.penumbra = penumbra;
    }

    let (Some(json), Some(shadow)) = (get(data, "shadow"), light.shadow.as_deref_mut()) else {
        return Ok(());
    };
    if boolean(json, "autoUpdate")? == Some(false) {
        return Err(unsupported("shadow autoUpdate", &json["autoUpdate"]));
    }
    let map_types = [
        (1009, TextureType::UnsignedByte),
        (1015, TextureType::Float),
        (1016, TextureType::HalfFloat),
    ];
    if let Some(map_type) = constant(json, "mapType", &map_types)? {
        shadow.map_type = map_type;
    }
    if let Some(intensity) = number(json, "intensity")? {
        shadow.intensity = intensity;
    }
    if let Some(bias) = number(json, "bias")? {
        shadow.bias = bias;
    }
    if let Some(normal_bias) = number(json, "normalBias")? {
        shadow.normal_bias = normal_bias;
    }
    if let Some(radius) = number(json, "radius")? {
        shadow.radius = radius;
    }
    if let Some(blur_samples) = number(json, "blurSamples")? {
        shadow.blur_samples = blur_samples as usize;
    }
    if let Some(focus) = number(json, "focus")? {
        shadow.focus = focus;
    }
    if let Some(aspect) = number(json, "aspect")? {
        shadow.aspect = aspect;
    }
    if let Some(map_size) = vector2(json, "mapSize")? {
        shadow.map_size = map_size;
    }
    if let Some(json) = get(json, "camera") {
        // `parseObject( data.shadow.camera )` replaces the camera with one of
        // the JSON's type; `toJSON()` writes the type the light made.
        if let Some(near) = number(json, "near")? {
            shadow.camera.set_near(near);
        }
        if let Some(far) = number(json, "far")? {
            shadow.camera.set_far(far);
        }
        match (&mut shadow.camera, json["type"].as_str()) {
            (ShadowCamera::Perspective(camera), Some("PerspectiveCamera")) => {
                if let Some(fov) = number(json, "fov")? {
                    camera.fov = fov;
                }
                if let Some(zoom) = number(json, "zoom")? {
                    camera.zoom = zoom;
                }
            }
            (ShadowCamera::Orthographic(camera), Some("OrthographicCamera")) => {
                for (key, side) in [
                    ("left", &mut camera.left),
                    ("right", &mut camera.right),
                    ("top", &mut camera.top),
                    ("bottom", &mut camera.bottom),
                    ("zoom", &mut camera.zoom),
                ] {
                    if let Some(value) = number(json, key)? {
                        *side = value;
                    }
                }
            }
            _ => return Err(unsupported("shadow camera type", &json["type"])),
        }
        shadow.camera.update_projection_matrix();
    }
    Ok(())
}
