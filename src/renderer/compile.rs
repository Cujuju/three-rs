//! `Renderer.compileAsync()` and `Renderer.compileComputeAsync()`: build what
//! a scene or a kernel needs before the frame that first shows it.
//!
//! Three queues the render items of a `render()` and then prepares each as its
//! draw would: the node updates, the geometry, the bindings, the pipeline. The
//! port runs the same `render_scene()`, whose pass stops short of recording.
//! As in three, what a node update renders (a shadow map, a pass, a
//! reflection) is really rendered.
//!
//! Synchronous, because wgpu has no asynchronous pipeline creation.

use std::collections::HashSet;

use super::render_list::{project_object, ProjectCamera, RenderList};
use super::IntoSceneCamera;
use super::{DispatchSize, Renderer, SceneCamera};
use crate::cameras::RenderCamera;
use crate::core::{ObjectRef, WeakObjectRef};
use crate::error::Error;
use crate::nodes::ComputeFlow;
use crate::objects::Scene;

/// What `render_scene()` does differently for a `compile()`.
pub(super) struct Compilation<'a> {
    /// `compileAsync( scene, … )`'s first argument, when it is an object that
    /// is going to be added to the scene.
    pub root: Option<&'a ObjectRef>,
    /// `onProgress`, with `loaded` and `total`.
    pub on_progress: &'a mut dyn FnMut(usize, usize),
}

/// The materials one `compile()` built, kept past the four-frame window of
/// `docs/api.md` decision 13 until the scene they were built for renders.
pub(super) struct Warm {
    root: WeakObjectRef,
    /// The keys of `node_builder_states`.
    pub materials: HashSet<usize>,
}

impl Renderer {
    /// `renderer.compileAsync( scene, camera )`: build the programs, pipelines,
    /// buffers and bindings `render()` would need for this scene and camera,
    /// at the current size, render target, MRT and tone mapping, so that the
    /// first frame does not stall on them.
    ///
    /// What the camera does not see is not built, as in three.js, and neither
    /// is what is in a `BundleGroup`. `on_before_render` hooks and node
    /// updates run, so shadow maps, passes and reflections are rendered; the
    /// scene itself is not drawn.
    ///
    /// What is built is kept until the scene is rendered or dropped, however
    /// many frames of something else come first. From then on the usual
    /// four-frame window applies (`docs/api.md` decision 13).
    ///
    /// Three returns a promise and yields between objects. wgpu has no
    /// asynchronous pipeline creation, so this blocks until all is built.
    pub fn compile<'a>(&mut self, scene: &Scene, camera: impl IntoSceneCamera<'a>) {
        self.compile_with_progress(scene, camera, |_, _| {});
    }

    /// [`compile`](Self::compile) with three's `onProgress`: called with
    /// `(loaded, total)` after each render item.
    pub fn compile_with_progress<'a>(
        &mut self,
        scene: &Scene,
        camera: impl IntoSceneCamera<'a>,
        mut on_progress: impl FnMut(usize, usize),
    ) {
        let compilation = Compilation {
            root: None,
            on_progress: &mut on_progress,
        };
        self.run_compile(scene, camera.into_scene_camera(), compilation);
    }

    /// `renderer.compileAsync( object, camera, targetScene, onProgress )`:
    /// [`compile`](Self::compile) for an object that is going to be added to
    /// `target_scene`, with that scene's lights, environment and fog. Nothing
    /// else of the scene is built but its background.
    pub fn compile_object<'a>(
        &mut self,
        object: &ObjectRef,
        camera: impl IntoSceneCamera<'a>,
        target_scene: &Scene,
        mut on_progress: impl FnMut(usize, usize),
    ) {
        let compilation = Compilation {
            root: Some(object),
            on_progress: &mut on_progress,
        };
        self.run_compile(target_scene, camera.into_scene_camera(), compilation);
    }

    /// `renderer.compileComputeAsync( computeNodes, onProgress )`: build each
    /// kernel's pipeline and bindings without dispatching it. A kernel's
    /// `on_init` is dispatched, once, as it would be before the kernel's first
    /// dispatch.
    pub fn compile_compute(
        &mut self,
        kernels: &[&ComputeFlow],
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<(), Error> {
        for (index, kernel) in kernels.iter().enumerate() {
            self.compute_dispatch(kernel, DispatchSize::Compile)?;
            on_progress(index + 1, kernels.len());
        }
        Ok(())
    }

    fn run_compile(
        &mut self,
        scene: &Scene,
        camera: SceneCamera<'_>,
        mut compilation: Compilation<'_>,
    ) {
        let root = compilation.root.unwrap_or(&scene.node).downgrade();
        let outer = self.compiling.replace(Warm {
            root,
            materials: HashSet::new(),
        });
        self.call_depth += 1;
        let (previous, opened) = self.node_frame.begin_compile();
        self.sweep_caches();

        self.with_fullscreen_pass(false, |renderer| {
            renderer.with_scene_camera(scene, camera, "compile", |renderer, camera| {
                // `if ( scene.matrixWorldAutoUpdate === true )
                // scene.updateMatrixWorld()`, for the object.
                if let Some(object) = compilation.root {
                    if object.borrow().matrix_world_auto_update {
                        object.update_world_matrix(true, true);
                    }
                }
                renderer.render_scene(scene, camera, Some(&mut compilation));
            });
        });

        self.node_frame.end_render(previous, opened);
        self.call_depth -= 1;
        let warm = std::mem::replace(&mut self.compiling, outer);
        self.warm.extend(warm);
    }

    /// `compileAsync()`'s render list: `root` alone, or the whole scene, and
    /// the lights of the scene. Three's has no bundles to compile either.
    pub(super) fn project_compilation(
        &self,
        scene: &Scene,
        root: Option<&ObjectRef>,
        camera: &dyn RenderCamera,
    ) -> RenderList {
        let mut render_list = RenderList::new();
        let mut project_camera = ProjectCamera::new(camera, self.clip_distances);
        if let Some(layers) = self.camera_layers {
            project_camera.layers = layers;
        }
        project_object(
            root.unwrap_or(&scene.node),
            &project_camera,
            0.0,
            &mut render_list,
            self.sort_objects,
        );
        render_list.bundles.clear();
        render_list.sort();

        if root.is_some() {
            scene.node.traverse_visible(&mut |node| {
                let object = node.borrow();
                // Three counts the lights of an object already in the scene
                // twice.
                let listed = render_list
                    .lights
                    .iter()
                    .any(|light| ObjectRef::ptr_eq(light, node));
                if object.light().is_some() && object.layers.test(&project_camera.layers) && !listed
                {
                    render_list.lights.push(node.clone());
                }
            });
        }
        render_list
    }

    /// The scene is being rendered: what was built for it is in use from here
    /// on, or was not needed.
    pub(super) fn release_warm(&mut self, scene: &Scene) {
        if self.warm.is_empty() {
            return;
        }
        self.warm.retain(|warm| {
            let Some(root) = warm.root.upgrade() else {
                return false;
            };
            let mut rendered = ObjectRef::ptr_eq(&root, &scene.node);
            root.traverse_ancestors(&mut |node| {
                rendered |= ObjectRef::ptr_eq(node, &scene.node);
            });
            !rendered
        });
    }

    /// Drops what was built for a scene or an object that is gone.
    pub(super) fn sweep_warm(&mut self) {
        self.warm.retain(|warm| warm.root.upgrade().is_some());
    }
}
