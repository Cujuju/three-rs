use super::*;

fn parse(layer: &str) -> Result<Usd, Error> {
    UsdLoader::new().parse(layer.as_bytes(), "")
}

fn nested(depth: usize) -> String {
    let open = "def Xform \"a\"\n{\n".repeat(depth);
    format!("#usda 1.0\n{open}{}", "}\n".repeat(depth))
}

#[test]
fn deep_prims_are_errors() {
    let usd = parse(&nested(MAX_NESTING)).unwrap();
    let mut objects = 0;
    usd.scene.traverse(&mut |_| objects += 1);
    assert_eq!(objects, MAX_NESTING + 1);
    assert!(parse(&nested(10 * MAX_NESTING)).is_err());
}

#[test]
fn layers_that_refer_to_themselves_are_errors() {
    let layer = b"#usda 1.0\ndef Xform \"a\" (\n    prepend references = @./a.usda@\n)\n{\n}\n";
    let loader = UsdLoader::new();
    let layer = parse_layer(layer).unwrap();
    let mut assets = JsObject::default();
    assets.set("a.usda", Asset::Layer(parse_layer(b"#usda 1.0\n").unwrap()));
    let usd = Composer::new(&loader, &layer, &assets, "").compose();
    assert_eq!(usd.unwrap().scene.children().len(), 1);

    let itself = b"#usda 1.0\ndef Xform \"a\" (\n    prepend references = @./a.usda@\n)\n{\n}\n";
    assets.set("a.usda", Asset::Layer(parse_layer(itself).unwrap()));
    let usd = Composer::new(&loader, &layer, &assets, "").compose();
    assert!(usd
        .err()
        .unwrap()
        .to_string()
        .contains("cyclic layer reference"));
}

#[test]
fn textures_that_cannot_be_read_are_left_off() {
    let layer = r#"#usda 1.0
def Sphere "ball"
{
    rel material:binding = </m>
}
def Material "m"
{
    def Shader "surface"
    {
        uniform token info:id = "UsdPreviewSurface"
        color3f inputs:diffuseColor.connect = </m/image.outputs:rgb>
        float inputs:roughness = 0.25
    }
    def Shader "image"
    {
        uniform token info:id = "UsdUVTexture"
        asset inputs:file = @there/is/none.png@
    }
}
"#;
    let usd = UsdLoader::new().parse(layer.as_bytes(), "./").unwrap();
    let ball = usd.scene.children().remove(0);
    let ball = ball.borrow();
    let material = ball.mesh().and_then(|mesh| mesh.material.as_ref());
    let material = material.expect("the ball has a material");
    assert!(material.map.is_none());
    assert_eq!(material.roughness, 0.25);
}
