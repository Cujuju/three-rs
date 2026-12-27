//! Port of `three.js/examples/jsm/materials/` — the materials an application
//! imports as `three/addons/materials/…`.

mod wood_node_material;

pub use wood_node_material::{
    get_wood_preset, Finish, WoodGenus, WoodNodeMaterial, WoodParameters,
};
