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
    let mut assets = OrderedMap::default();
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

const TEXTURED_SPHERE: &str = r#"#usda 1.0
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

#[test]
fn a_third_set_of_uvs_is_an_error() {
    let layer = TEXTURED_SPHERE.replace(
        "asset inputs:file",
        "float2 inputs:st.connect = </m/reader.outputs:result>\n        asset inputs:file",
    );
    let layer = layer.replace(
        "    def Shader \"image\"",
        "    def Shader \"reader\"\n    {\n        \
         uniform token info:id = \"UsdPrimvarReader_float2\"\n        \
         string inputs:varname = \"st2\"\n    }\n    def Shader \"image\"",
    );
    let error = parse(&layer).err().unwrap().to_string();
    assert!(error.contains("st2"), "{error}");
}

#[test]
fn textures_that_cannot_be_read_are_errors() {
    let error = UsdLoader::new().parse(TEXTURED_SPHERE.as_bytes(), "./");
    let error = error.err().unwrap().to_string();
    assert!(error.contains("there/is/none.png"), "{error}");
}
