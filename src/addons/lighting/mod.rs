//! Port of `three.js/examples/jsm/lighting/`: the light probe grid and what
//! bakes one, and the light mapper.

mod light_mapper;
mod light_probe_grid;
mod light_probe_grid_bake;
mod light_probe_grid_voxel_baker;

#[doc(hidden)]
pub use light_mapper::{compute_charts, LightMapperMaterials};
pub use light_mapper::{LightMapper, LightMapperOptions};
pub use light_probe_grid::LightProbeGrid;
#[doc(hidden)]
pub use light_probe_grid_bake::light_probe_grid_bake_materials;
pub use light_probe_grid_bake::LightProbeGridBakeOptions;
pub use light_probe_grid_voxel_baker::{
    BakeState, BakeStats, LightProbeGridVoxelBaker, LightProbeGridVoxelBakerOptions, VoxelBox,
    VoxelizeOptions,
};
