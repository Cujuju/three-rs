use three_rs::loaders::KsplatLoader;

use crate::check;
use crate::describe::geometry;

#[test]
fn ksplat_matches_three() {
    check("ksplat", |bytes, _, _| {
        Ok(geometry(&KsplatLoader::new().parse(bytes)?))
    });
}
