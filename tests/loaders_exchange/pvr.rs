use three_rs::loaders::PvrLoader;

use crate::check;
use crate::compressed::compressed;

#[test]
fn pvr_matches_three() {
    check("pvr", |bytes, _, _| {
        Ok(compressed(&PvrLoader::new().parse(bytes, true)?))
    });
}
