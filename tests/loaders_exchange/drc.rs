use three_rs::loaders::DracoLoader;

use crate::check;
use crate::describe::geometry;

#[test]
fn drc_matches_three() {
    check("drc", |bytes, _, _| {
        Ok(geometry(&DracoLoader::new().parse(bytes)?))
    });
}
