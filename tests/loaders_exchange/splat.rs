use three_rs::loaders::SplatLoader;

use crate::check;
use crate::describe::geometry;

#[test]
fn splat_matches_three() {
    check("splat", |bytes, _, _| {
        Ok(geometry(&SplatLoader::new().parse(bytes)?))
    });
}
