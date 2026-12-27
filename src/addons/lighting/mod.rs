//! Port of `three.js/examples/jsm/lighting/`: the light probe grid and what
//! bakes one, and the lighting whose programs do not depend on the number of
//! lights.

mod dynamic_lighting;
mod light_data_node;
mod light_probe_grid;
mod light_probe_grid_bake;
mod light_probe_grid_voxel_baker;

pub use dynamic_lighting::{DynamicLighting, DynamicLightingOptions};
pub(crate) use light_data_node::{batch_color, batch_count};
#[doc(hidden)]
pub use light_data_node::{LightDataField, LightDataNode};
pub use light_probe_grid::LightProbeGrid;
#[doc(hidden)]
pub use light_probe_grid_bake::light_probe_grid_bake_materials;
pub use light_probe_grid_bake::LightProbeGridBakeOptions;
pub use light_probe_grid_voxel_baker::{
    BakeState, BakeStats, LightProbeGridVoxelBaker, LightProbeGridVoxelBakerOptions, VoxelBox,
    VoxelizeOptions,
};
