//! Port of `three.js/examples/jsm/libs/` — the third-party code three.js
//! vendors for its addons, where a ported addon needs it.

mod potpack;

pub use potpack::{potpack, PotpackBox, PotpackResult};
