//! Port of `three.js/examples/jsm/objects/Impostor.js` — a card drawing the
//! views of an [`ImpostorAtlas`]. It turns about its y axis toward the camera
//! and tilts with the elevation of the view, alone or as a level of a
//! [`Lod`](crate::objects::Lod).
//!
//! ```no_run
//! # use three_rs::addons::{objects::Impostor, utils::ImpostorAtlas};
//! # use three_rs::objects::Lod;
//! # fn f(tree: &three_rs::core::ObjectRef) {
//! let atlas = ImpostorAtlas::new(tree);
//!
//! let lod = Lod::new();
//! Lod::add_level(&lod, tree, 0.0, 0.0);
//! Lod::add_level(&lod, &Impostor::new(&atlas), 150.0, 0.0);
//! # }
//! ```
//!
//! # Divergences
//!
//! * **`Impostor.material`** is upstream's getter for `atlas.material`, so a
//!   change of that reaches every impostor. The port's meshes hold their
//!   material by value: an impostor has the atlas's as it is when the impostor
//!   is made, so change it before. The renderer still builds it once for all
//!   of them.
//! * **`onBeforeRender`** bakes the atlas upstream. The port's hooks cannot
//!   render, so the position node of the card does it, at the same moment; see
//!   [`ImpostorAtlas`].
//! * **`clone()`** is the clone of any mesh, which shares the geometry and
//!   with it the atlas.

use crate::addons::utils::ImpostorAtlas;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::objects::Mesh;

// The corners of the card, two triangles: x from -1 to 1, y from 0 to 1. The
// position node of the atlas places them.
const CARD_X: [f32; 6] = [-1.0, 1.0, 1.0, -1.0, 1.0, -1.0];
const CARD_Y: [f32; 6] = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0];

/// `new Impostor( atlas )`: a card that draws the views of an [`ImpostorAtlas`].
pub struct Impostor;

impl Impostor {
    /// The mesh, with the material of `atlas`. Many impostors can draw the
    /// same atlas.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`, as `Mesh::new` does.
    pub fn new(atlas: &ImpostorAtlas) -> ObjectRef {
        let material = atlas.material();
        let mut shared = material.clone();
        shared.id = material.id.share();
        drop(material);

        let node = Mesh::new(atlas.card_geometry(card_geometry), shared);
        node.borrow_mut().object_type = "Impostor";
        node
    }
}

/// `getCardGeometry( atlas )`, less the bounding sphere, which the atlas adds:
/// two triangles, positioned by the position node of the atlas.
fn card_geometry() -> BufferGeometry {
    let corners = || CARD_X.into_iter().zip(CARD_Y);

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute(
        "position",
        BufferAttribute::new(corners().flat_map(|(x, y)| [x, y, 0.0]).collect(), 3),
    );
    geometry.set_attribute(
        "normal",
        BufferAttribute::new(corners().flat_map(|_| [0.0, 0.0, 1.0]).collect(), 3),
    );
    geometry.set_attribute(
        "uv",
        BufferAttribute::new(corners().flat_map(|(x, y)| [x * 0.5 + 0.5, y]).collect(), 2),
    );
    geometry
}
