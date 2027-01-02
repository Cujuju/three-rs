use serde_json::json;
use three_rs::loaders::PdbLoader;

use crate::describe::{geometry, numbers};
use crate::{check, text};

#[test]
fn pdb_matches_three() {
    check("pdb", |bytes, _, _| {
        let pdb = PdbLoader::new().parse(text(bytes))?;
        let atoms = pdb.atoms.iter().map(|atom| {
            json!({
                "position": numbers(&atom.position),
                "color": atom.color,
                "element": atom.element,
            })
        });
        Ok(json!({
            "geometryAtoms": geometry(&pdb.geometry_atoms),
            "geometryBonds": geometry(&pdb.geometry_bonds),
            "atoms": atoms.collect::<Vec<_>>(),
        }))
    });
}
