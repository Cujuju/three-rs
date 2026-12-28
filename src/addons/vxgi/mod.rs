//! Port of `three.js/examples/jsm/lighting/vxgi/` (r188): global illumination
//! by voxel cone tracing, after [Crassin et al.
//! 2011](https://research.nvidia.com/publication/2011-09_interactive-indirect-illumination-using-voxel-cone-tracing).
//!
//! - `scene_collector` is `VXGISceneCollector.js`: the scene's triangles as a
//!   flat buffer, and the insides of its closed meshes, both on the CPU.
//! - `volume` is `VXGIVolume.js`: the voxel grid and the compute kernels that
//!   fill, light and prefilter it.
//! - `node` is `VXGINode.js`: the full-screen pass that gathers cones at
//!   every pixel, behind [`vxgi()`].
//! - `cone_tracer` is `VXGIConeTracer.js`: the cone march through the grid.

mod cone_tracer;
mod node;
mod scene_collector;
mod volume;

pub use node::{vxgi, VxgiNode};
pub use volume::VxgiVolume;
