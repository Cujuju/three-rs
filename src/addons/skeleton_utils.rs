//! Port of `three.js/examples/jsm/utils/SkeletonUtils.js`: copying a pose or a
//! clip from one skeleton to another, and cloning a tree that holds skinned
//! meshes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::animation::{
    AnimationBlendMode, AnimationClip, AnimationMixer, KeyframeTrack, SceneResolver,
};
use crate::core::{Object3D, ObjectRef};
use crate::math::{Matrix4, Quaternion, Vector3};
use crate::objects::{Skeleton, SkinnedMesh};
use crate::Error;

/// How far the last `mixer.update()` of [`retarget_clip`] stops short, so the
/// final frame does not reach the clip's duration and wrap to its start.
const LAST_FRAME_MARGIN: f64 = 0.000_000_1;

/// Maps a target bone to the name of its source bone; `None` leaves it alone.
pub type BoneNameFn = Box<dyn Fn(&ObjectRef) -> Option<String>>;

/// The `options` of [`retarget`] and [`retarget_clip`].
pub struct RetargetOptions {
    /// Target bone name to source bone name.
    pub names: HashMap<String, String>,
    /// Maps bone names in place of [`names`](Self::names).
    pub get_bone_name: Option<BoneNameFn>,
    /// The name of the source's hip bone.
    pub hip: String,
    /// Scales the hip's position per axis.
    pub hip_influence: Vector3,
    /// Added to the hip's position, times [`scale`](Self::scale).
    pub hip_position: Option<Vector3>,
    /// Scales the hip's position.
    pub scale: f64,
    /// Offsets by target bone name, applied after the source rotation. Ignored
    /// when the target is a bare skeleton.
    pub local_offsets: HashMap<String, Matrix4>,
    /// Pose the target as if its world matrix were the identity.
    pub preserve_bone_matrix: bool,
    /// Keep every bone's position but the hip's.
    pub preserve_bone_positions: bool,
    /// Take source bones in world space rather than the target's space.
    pub use_target_matrix: bool,
    /// [`retarget_clip`]: make the hip track relative to its first frame.
    pub use_first_frame_position: bool,
    /// [`retarget_clip`]: frames per second, by default those of the clip's
    /// longest track.
    pub fps: Option<f64>,
    /// [`retarget_clip`]: the start and end times to keep, in seconds.
    pub trim: Option<[f64; 2]>,
}

impl Default for RetargetOptions {
    fn default() -> Self {
        Self {
            names: HashMap::new(),
            get_bone_name: None,
            hip: "hip".to_string(),
            hip_influence: Vector3::new(1.0, 1.0, 1.0),
            hip_position: None,
            scale: 1.0,
            local_offsets: HashMap::new(),
            preserve_bone_matrix: true,
            preserve_bone_positions: true,
            use_target_matrix: false,
            use_first_frame_position: false,
            fps: None,
            trim: None,
        }
    }
}

impl RetargetOptions {
    /// `getBoneName( bone, options )`.
    fn bone_name(&self, bone: &ObjectRef) -> Option<String> {
        match &self.get_bone_name {
            Some(get_bone_name) => get_bone_name(bone),
            None => self.names.get(&bone.borrow().name).cloned(),
        }
    }
}

/// The `Object3D|Skeleton` either side of a retarget can be.
#[derive(Clone)]
pub enum RetargetSkeleton {
    /// A `SkinnedMesh` node.
    Object(ObjectRef),
    /// A skeleton with no mesh.
    Skeleton(Rc<RefCell<Skeleton>>),
}

impl From<&ObjectRef> for RetargetSkeleton {
    fn from(object: &ObjectRef) -> Self {
        Self::Object(object.clone())
    }
}

impl From<&Rc<RefCell<Skeleton>>> for RetargetSkeleton {
    fn from(skeleton: &Rc<RefCell<Skeleton>>) -> Self {
        Self::Skeleton(skeleton.clone())
    }
}

impl RetargetSkeleton {
    fn skeleton(&self) -> Result<Rc<RefCell<Skeleton>>, Error> {
        match self {
            Self::Object(object) => skeleton_of(object),
            Self::Skeleton(skeleton) => Ok(skeleton.clone()),
        }
    }
}

/// `object.skeleton`.
fn skeleton_of(object: &ObjectRef) -> Result<Rc<RefCell<Skeleton>>, Error> {
    let object = object.borrow();
    object
        .skinned_mesh()
        .and_then(|skin| skin.skeleton.clone())
        .ok_or_else(|| Error::MissingSkeleton {
            object: object.name.clone(),
        })
}

/// `getBoneByName( name, bones )`; an unmapped bone matches nothing.
fn find_bone<'a>(name: Option<&str>, bones: &'a [ObjectRef]) -> Option<&'a ObjectRef> {
    let name = name?;
    bones.iter().find(|bone| bone.borrow().name == name)
}

/// `retarget( target, source, options )` — puts `target`'s bones in the pose
/// of the `source` bones their names map to.
///
/// Fails with [`Error::MissingSkeleton`] when either side is an object that is
/// not a `SkinnedMesh` with a skeleton.
pub fn retarget(
    target: impl Into<RetargetSkeleton>,
    source: impl Into<RetargetSkeleton>,
    options: &RetargetOptions,
) -> Result<(), Error> {
    let target = target.into();
    let source_bones = source.into().skeleton()?.borrow().bones.clone();
    let skeleton = target.skeleton()?;
    let bones = skeleton.borrow().bones.clone();

    let object = match &target {
        RetargetSkeleton::Object(object) => Some(object),
        RetargetSkeleton::Skeleton(_) => None,
    };
    // Resetting the bones and the target's own matrix needs an object.
    let preserved = object.filter(|_| options.preserve_bone_matrix);
    let to_target = object.filter(|_| !options.use_target_matrix);

    if object.is_some() {
        skeleton.borrow_mut().pose();
    }

    let bone_positions: Vec<Vector3> = bones.iter().map(|bone| bone.borrow().position).collect();

    if let Some(object) = preserved {
        object.update_matrix_world(false);
        object.borrow_mut().matrix_world = Matrix4::identity();
        for child in object.children() {
            child.update_matrix_world(true);
        }
    }

    for bone in &bones {
        let name = options.bone_name(bone);
        let mut global = bone.borrow().matrix_world;

        if let Some(bone_to) = find_bone(name.as_deref(), &source_bones) {
            bone_to.update_matrix_world(false);
            let mut relative = bone_to.borrow().matrix_world;
            if let Some(object) = to_target {
                let mut inverse = object.borrow().matrix_world;
                inverse.invert();
                relative.multiply_matrices(&inverse, &bone_to.borrow().matrix_world);
            }

            global = rotation_and_position(
                &relative,
                object.and_then(|_| options.local_offsets.get(&bone.borrow().name)),
            );
        }

        if name.as_deref() == Some(options.hip.as_str()) {
            let offset = options.hip_position.unwrap_or(Vector3::ZERO);
            let (influence, scale) = (options.hip_influence, options.scale);
            let e = &mut global.elements;
            e[12] = e[12] * (scale * influence.x) + offset.x * scale;
            e[13] = e[13] * (scale * influence.y) + offset.y * scale;
            e[14] = e[14] * (scale * influence.z) + offset.z * scale;
        }

        set_bone_world(bone, &global);
        bone.update_matrix_world(false);
    }

    if options.preserve_bone_positions {
        for (bone, position) in bones.iter().zip(bone_positions) {
            let name = options.bone_name(bone).filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| bone.borrow().name.clone());
            if name != options.hip {
                bone.borrow_mut().position = position;
            }
        }
    }

    if let Some(object) = preserved {
        object.update_matrix_world(true);
    }

    Ok(())
}

/// `relative` without its scale, its rotation followed by `offset`.
fn rotation_and_position(relative: &Matrix4, offset: Option<&Matrix4>) -> Matrix4 {
    let mut unscaled = *relative;
    let mut scale = Vector3::ZERO;
    scale.set_from_matrix_scale(relative);
    unscaled.scale(&Vector3::new(1.0 / scale.x, 1.0 / scale.y, 1.0 / scale.z));

    let mut quaternion = Quaternion::default();
    quaternion.set_from_rotation_matrix(&unscaled);
    let mut matrix = Matrix4::identity();
    matrix.make_rotation_from_quaternion(&quaternion);
    if let Some(offset) = offset {
        matrix.multiply(offset);
    }
    matrix.copy_position(&unscaled);
    matrix
}

/// Sets the bone's local matrix and transform so its world matrix is `global`.
fn set_bone_world(bone: &ObjectRef, global: &Matrix4) {
    let mut matrix = *global;
    if let Some(parent) = bone.parent() {
        let mut inverse = parent.borrow().matrix_world;
        inverse.invert();
        matrix.multiply_matrices(&inverse, global);
    }

    let mut object = bone.borrow_mut();
    let (mut position, mut quaternion, mut scale) =
        (object.position, object.quaternion, object.scale);
    matrix.decompose(&mut position, &mut quaternion, &mut scale);
    object.matrix = matrix;
    object.position = position;
    object.scale = scale;
    object.set_rotation_from_quaternion(&quaternion);
}

/// The samples [`retarget_clip`] takes of one target bone.
struct BoneSamples {
    /// The target bone.
    bone: ObjectRef,
    /// Positions, for the hip only.
    positions: Option<Vec<f64>>,
    /// Quaternions.
    quaternions: Vec<f64>,
}

/// Appends `values` as a `Float32Array` stores them.
fn push_f32(out: &mut Vec<f64>, values: &[f64]) {
    out.extend(values.iter().map(|&value| f64::from(value as f32)));
}

/// `retargetClip( target, source, clip, options )` — plays `clip` on `source`,
/// retargets every frame and returns the target's motion as a clip of
/// `.bones[ name ]` tracks, to be played with `target` as the mixer's root.
///
/// Leaves `target` in the last sampled pose and `source` in its own, as
/// three.js does. Fails with [`Error::MissingSkeleton`] like [`retarget`].
pub fn retarget_clip(
    target: &ObjectRef,
    source: impl Into<RetargetSkeleton>,
    clip: &AnimationClip,
    options: &RetargetOptions,
) -> Result<AnimationClip, Error> {
    let source = source.into();
    let source_skeleton = source.skeleton()?;
    let source_bones = source_skeleton.borrow().bones.clone();
    let bones = skeleton_of(target)?.borrow().bones.clone();

    let fps = options.fps.unwrap_or_else(|| {
        let most_frames = clip.tracks.iter().map(|track| track.times.len()).max();
        most_frames.unwrap_or(0) as f64 / clip.duration
    });
    let num_frames = js_round(clip.duration * (fps / 1000.0) * 1000.0);
    // three.js divides by zero for a single frame.
    let delta = clip.duration / (num_frames - 1.0).max(1.0);

    // `getHelperFromSkeleton( source )` stands an object in for a skeleton.
    let root = match &source {
        RetargetSkeleton::Object(object) => object.clone(),
        RetargetSkeleton::Skeleton(_) => Object3D::new_node(),
    };
    let resolver = SceneResolver::new(root.clone()).with_skeleton(source_skeleton);
    let mut mixer = AnimationMixer::new(Box::new(resolver));
    let action = mixer.clip_action(clip, None, None);
    mixer.play(action);

    let (from, frames) = match options.trim {
        Some([from, to]) => {
            let start = js_round(from * fps);
            (from, js_round(to * fps).min(num_frames) - start)
        }
        None => (0.0, num_frames),
    };
    let frames = frames.max(0.0) as usize;
    mixer.update(from);
    root.update_matrix_world(false);

    let mut times = Vec::with_capacity(frames);
    let mut samples: Vec<Option<BoneSamples>> = bones.iter().map(|_| None).collect();
    let mut first_position = None;

    for frame in 0..frames {
        push_f32(&mut times, &[frame as f64 * delta]);
        retarget(target, source.clone(), options)?;

        for (bone, sample) in bones.iter().zip(&mut samples) {
            let name = options.bone_name(bone).filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| bone.borrow().name.clone());
            if find_bone(Some(&name), &source_bones).is_none() {
                continue;
            }
            let sample = sample.get_or_insert_with(|| BoneSamples {
                bone: bone.clone(),
                positions: None,
                quaternions: Vec::with_capacity(frames * 4),
            });

            let mut object = bone.borrow_mut();
            if name == options.hip {
                if options.use_first_frame_position {
                    let first = *first_position.get_or_insert(object.position);
                    object.position.sub(&first);
                }
                let positions = sample.positions.get_or_insert_with(Vec::new);
                push_f32(positions, &object.position.to_array());
            }
            push_f32(&mut sample.quaternions, &object.quaternion.to_array());
        }

        let last_update = frame + 2 == frames;
        mixer.update(if last_update {
            delta - LAST_FRAME_MARGIN
        } else {
            delta
        });
        root.update_matrix_world(false);
    }

    // Puts the animated source bones back where they were.
    mixer.uncache_action(clip, None);

    let mut tracks = Vec::new();
    for sample in samples.into_iter().flatten() {
        let path = format!(".bones[{}]", sample.bone.borrow().name);
        if let Some(positions) = sample.positions {
            let name = format!("{path}.position");
            tracks.push(KeyframeTrack::vector(
                &name,
                times.clone(),
                positions,
                None,
            )?);
        }
        let name = format!("{path}.quaternion");
        tracks.push(KeyframeTrack::quaternion(
            &name,
            times.clone(),
            sample.quaternions,
            None,
        )?);
    }

    Ok(AnimationClip::new(
        &clip.name,
        -1.0,
        tracks,
        AnimationBlendMode::Normal,
    ))
}

/// `Math.round`, which rounds halves up.
fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `clone( source )` — clones `source` and its descendants, giving every
/// cloned `SkinnedMesh` a skeleton of the cloned bones.
///
/// Geometries are shared. Materials are copies, because a mesh owns its
/// material here, and so are morph target influences. A bone outside `source`
/// stays shared with the original, and a light whose `target` is one of its
/// children aims at that child's clone; three.js breaks both links.
pub fn clone(source: &ObjectRef) -> ObjectRef {
    let mut pairs = Vec::new();
    let cloned = clone_subtree(source, &mut pairs);
    let lookup = pairs
        .iter()
        .map(|(source, cloned)| (source.borrow().id, cloned.clone()))
        .collect();
    rebind_cloned_skins(&pairs, &lookup);
    cloned
}

/// `source.clone()` and its children's, recording each `(source, clone)`.
/// Skeletons are still the originals; see [`rebind_cloned_skins`].
pub(crate) fn clone_subtree(
    source: &ObjectRef,
    pairs: &mut Vec<(ObjectRef, ObjectRef)>,
) -> ObjectRef {
    let mut object = source.borrow().clone();
    if let Some(skin) = object.skinned_mesh_mut() {
        let influences = skin.morph_target_influences.borrow().clone();
        skin.morph_target_influences = Rc::new(RefCell::new(influences));
    }
    let cloned = object.into_node();
    pairs.push((source.clone(), cloned.clone()));

    let target = source
        .borrow()
        .light()
        .and_then(|light| light.target.clone());
    for child in source.children() {
        let cloned_child = clone_subtree(&child, pairs);
        let is_target = target
            .as_ref()
            .is_some_and(|target| ObjectRef::ptr_eq(target, &child));
        if is_target {
            if let Some(light) = cloned.borrow_mut().light_mut() {
                light.target = Some(cloned_child.clone());
            }
        }
        cloned.add(&cloned_child);
    }
    cloned
}

/// `SkeletonUtils.clone`'s skin-rebinding pass over all nodes cloned for one
/// scene.
///
/// **Divergence from three.js 5f610f5** (see `docs/nodes.md` §8): three calls
/// `SkeletonUtils.clone( node )` per root, so a bone outside that root resolves
/// to `undefined` in `cloneLookup` and `Skeleton.update()` falls back to the
/// identity matrix. Here `GLTFLoader` shares one `clone_lookup` across all roots cloned
/// for the same scene, so sibling `[mesh, armature]` roots bind to that
/// scene's own cloned bones — and any bone not cloned in that scene falls back
/// to the original bone (`Skeleton::bones` is non-null `Vec<ObjectRef>`).
pub(crate) fn rebind_cloned_skins(
    pairs: &[(ObjectRef, ObjectRef)],
    clone_lookup: &HashMap<u32, ObjectRef>,
) {
    for (source_node, cloned_node) in pairs {
        let skin_info = source_node.borrow().skinned_mesh().and_then(|skin| {
            let skeleton = skin.skeleton.as_ref()?.clone();
            Some((skeleton, skin.bind_matrix))
        });
        let Some((source_skeleton, bind_matrix)) = skin_info else {
            continue;
        };
        let (bones, bone_inverses) = {
            let skeleton = source_skeleton.borrow();
            let bones = skeleton
                .bones
                .iter()
                .map(|bone| {
                    clone_lookup
                        .get(&bone.borrow().id)
                        .cloned()
                        .unwrap_or_else(|| bone.clone())
                })
                .collect();
            (bones, skeleton.bone_inverses.clone())
        };
        let new_skeleton = Rc::new(RefCell::new(Skeleton::new(bones, Some(bone_inverses))));
        SkinnedMesh::bind(cloned_node, new_skeleton, Some(bind_matrix));
    }
}
