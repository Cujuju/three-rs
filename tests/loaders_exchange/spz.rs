use three_rs::loaders::SpzLoader;

use crate::check;
use crate::describe::geometry;

#[test]
fn spz_matches_three() {
    check("spz", |bytes, _, _| {
        Ok(geometry(&SpzLoader::new().parse(bytes)?))
    });
}
