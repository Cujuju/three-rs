use serde_json::Value;
use three_rs::loaders::{KmzLoader, Loader};

use crate::check;
use crate::collada::describe;
use crate::materials::Requests;

#[test]
fn kmz_matches_three() {
    check("kmz", |bytes, _, _| {
        let requests = Requests::default();
        let collada = KmzLoader::with_manager(requests.manager()).parse(bytes)?;
        Ok(describe(collada, &Value::Null, &requests))
    });
}
