//! Which fields of [`MeshBasicNodeMaterial`] each [`MaterialKind`] reads —
//! one declaration, [`MaterialKind::table`], that three things consult:
//!
//! - [`setup()`](super::setup) picks the kind's fragment flow from it
//!   ([`KindTable::flow`]) and gates the fields only some kinds read on it
//!   (the Basic environment map, the Physical extensions);
//! - [`MeshBasicNodeMaterial::unsupported_fields`] is its
//!   [`loud`](KindTable::loud) list filtered by what is set, and
//!   [`warn_unsupported`] adds its [`draw`](KindTable::draw) rules, the ones
//!   only a draw can judge, under one warning registry;
//! - a no-GPU test builds every kind's program with each field set alone
//!   (over the fields it needs) and checks that the field shows in the
//!   program — binds its uniform or its own texture, or changes the WGSL —
//!   exactly when [`reads`](KindTable::reads) lists it, then sets every field
//!   at once and checks nothing undeclared shows.
//!
//! The table is an exhaustive `match`, so a new kind does not compile until it
//! says which flow it takes and what it reads. Before it, the flow was an
//! `if`/`else if` chain whose last arm caught any kind it did not name, and
//! the warnings restated the rules separately: Sprite, Points and Line2 were
//! warned that they ignore `envMap` and then sampled it (#253).
//!
//! What is not here: fields every kind treats alike — the flow-replacing
//! nodes (`fragment_node`, `vertex_node`, `output_node`, `position_node`,
//! `geometry_node`, `displacement_map` with its scale and bias, `mask_node`,
//! `mask_shadow_node`, `depth_node`, `mrt_node`, the context and lighting overrides), `fog`, and
//! the pipeline state (`side`, blending, depth, stencil, `wireframe`). A field
//! three's own class for a kind lacks is neither read nor loud: three ignores
//! it too (`docs/api.md` decision 7).

use super::MaterialKind;
use super::MeshBasicNodeMaterial;
use crate::materials::node_material::SetupContext;

/// A field of [`MeshBasicNodeMaterial`] that some kinds read and others do
/// not. Each variant is the field of the same name in `snake_case`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Field {
    Color,
    Opacity,
    Reflectivity,
    /// Read by no kind's flow, only by `refract_view`; the test checks no
    /// kind's program shows it.
    #[cfg_attr(not(test), allow(dead_code))]
    RefractionRatio,
    Combine,
    EnvMap,
    PmremEnv,
    EnvMapIntensity,
    EnvMapRotation,
    EnvNode,
    ColorNode,
    OpacityNode,
    AlphaTestNode,
    AlphaTest,
    AlphaHash,
    AlphaMap,
    EmissiveNode,
    Specular,
    Shininess,
    Emissive,
    EmissiveIntensity,
    FlatShading,
    Metalness,
    Roughness,
    Map,
    VertexColors,
    RoughnessMap,
    MetalnessMap,
    EmissiveMap,
    GradientMap,
    Matcap,
    AoMap,
    AoMapIntensity,
    LightMap,
    LightMapIntensity,
    LightMapNode,
    SpecularMap,
    BumpMap,
    BumpScale,
    Clearcoat,
    ClearcoatRoughness,
    ClearcoatMap,
    ClearcoatRoughnessMap,
    Sheen,
    SheenColor,
    SheenRoughness,
    SheenColorMap,
    SheenRoughnessMap,
    Retroreflectivity,
    Dispersion,
    DiffuseRoughness,
    DiffuseRoughnessMap,
    Ior,
    SpecularIntensity,
    SpecularIntensityMap,
    SpecularColor,
    SpecularNode,
    NormalMap,
    NormalMapType,
    NormalScale,
    SpecularColorMap,
    Anisotropy,
    AnisotropyRotation,
    AnisotropyMap,
    Iridescence,
    IridescenceIor,
    IridescenceThicknessMinimum,
    IridescenceThicknessMaximum,
    IridescenceThicknessMap,
    ClearcoatNormalMap,
    ClearcoatNormalScale,
    Transmission,
    TransmissionMap,
    Thickness,
    ThicknessMap,
    AttenuationDistance,
    AttenuationColor,
    NormalNode,
    ScaleNode,
    RotationNode,
    SizeNode,
    /// Read by no kind's flow: a Points `size` is the
    /// [`SpriteSize`](DrawRule::SpriteSize) rule's concern.
    #[cfg_attr(not(test), allow(dead_code))]
    Size,
    Rotation,
    Linewidth,
    Scale,
    DashSize,
    GapSize,
    DashOffset,
    OffsetNode,
    DashScaleNode,
    DashSizeNode,
    GapSizeNode,
    SizeAttenuation,
    WorldUnits,
    Dashed,
    BackdropNode,
    BackdropAlphaNode,
    MetalnessNode,
    RoughnessNode,
    ThicknessColorNode,
    ThicknessDistortionNode,
    ThicknessAmbientNode,
    ThicknessAttenuationNode,
    ThicknessPowerNode,
    ThicknessScaleNode,
    ClearcoatNode,
    ClearcoatRoughnessNode,
    RetroreflectivityNode,
    DispersionNode,
    IorNode,
    SpecularIntensityNode,
    SpecularColorNode,
    DiffuseRoughnessNode,
    ClearcoatNormalNode,
    SheenNode,
    SheenRoughnessNode,
    IridescenceNode,
    IridescenceIorNode,
    IridescenceThicknessNode,
    AnisotropyNode,
    TransmissionNode,
    ThicknessNode,
    AttenuationDistanceNode,
    AttenuationColorNode,
    ShininessNode,
    AoNode,
}

impl Field {
    /// Every field, in declaration order: what the test walks.
    #[cfg(test)]
    pub(crate) const ALL: [Field; 126] = {
        use Field::*;
        [
            Color,
            Opacity,
            Reflectivity,
            RefractionRatio,
            Combine,
            EnvMap,
            PmremEnv,
            EnvMapIntensity,
            EnvMapRotation,
            EnvNode,
            ColorNode,
            OpacityNode,
            AlphaTestNode,
            AlphaTest,
            AlphaHash,
            AlphaMap,
            EmissiveNode,
            Specular,
            Shininess,
            Emissive,
            EmissiveIntensity,
            FlatShading,
            Metalness,
            Roughness,
            Map,
            VertexColors,
            RoughnessMap,
            MetalnessMap,
            EmissiveMap,
            GradientMap,
            Matcap,
            AoMap,
            AoMapIntensity,
            LightMap,
            LightMapIntensity,
            LightMapNode,
            SpecularMap,
            BumpMap,
            BumpScale,
            Clearcoat,
            ClearcoatRoughness,
            ClearcoatMap,
            ClearcoatRoughnessMap,
            Sheen,
            SheenColor,
            SheenRoughness,
            SheenColorMap,
            SheenRoughnessMap,
            Retroreflectivity,
            Dispersion,
            DiffuseRoughness,
            DiffuseRoughnessMap,
            Ior,
            SpecularIntensity,
            SpecularIntensityMap,
            SpecularColor,
            SpecularNode,
            NormalMap,
            NormalMapType,
            NormalScale,
            SpecularColorMap,
            Anisotropy,
            AnisotropyRotation,
            AnisotropyMap,
            Iridescence,
            IridescenceIor,
            IridescenceThicknessMinimum,
            IridescenceThicknessMaximum,
            IridescenceThicknessMap,
            ClearcoatNormalMap,
            ClearcoatNormalScale,
            Transmission,
            TransmissionMap,
            Thickness,
            ThicknessMap,
            AttenuationDistance,
            AttenuationColor,
            NormalNode,
            ScaleNode,
            RotationNode,
            SizeNode,
            Size,
            Rotation,
            Linewidth,
            Scale,
            DashSize,
            GapSize,
            DashOffset,
            OffsetNode,
            DashScaleNode,
            DashSizeNode,
            GapSizeNode,
            SizeAttenuation,
            WorldUnits,
            Dashed,
            BackdropNode,
            BackdropAlphaNode,
            MetalnessNode,
            RoughnessNode,
            ThicknessColorNode,
            ThicknessDistortionNode,
            ThicknessAmbientNode,
            ThicknessAttenuationNode,
            ThicknessPowerNode,
            ThicknessScaleNode,
            ClearcoatNode,
            ClearcoatRoughnessNode,
            RetroreflectivityNode,
            DispersionNode,
            IorNode,
            SpecularIntensityNode,
            SpecularColorNode,
            DiffuseRoughnessNode,
            ClearcoatNormalNode,
            SheenNode,
            SheenRoughnessNode,
            IridescenceNode,
            IridescenceIorNode,
            IridescenceThicknessNode,
            AnisotropyNode,
            TransmissionNode,
            ThicknessNode,
            AttenuationDistanceNode,
            AttenuationColorNode,
            ShininessNode,
            AoNode,
        ]
    };

    /// three.js' name for the field, as the warnings print it.
    pub(crate) fn name(self) -> &'static str {
        use Field::*;
        match self {
            Color => "color",
            Opacity => "opacity",
            Reflectivity => "reflectivity",
            RefractionRatio => "refractionRatio",
            Combine => "combine",
            EnvMap => "envMap",
            PmremEnv => "envMap (PMREM)",
            EnvMapIntensity => "envMapIntensity",
            EnvMapRotation => "envMapRotation",
            EnvNode => "envNode",
            ColorNode => "colorNode",
            OpacityNode => "opacityNode",
            AlphaTestNode => "alphaTestNode",
            AlphaTest => "alphaTest",
            AlphaHash => "alphaHash",
            AlphaMap => "alphaMap",
            EmissiveNode => "emissiveNode",
            Specular => "specular",
            Shininess => "shininess",
            Emissive => "emissive",
            EmissiveIntensity => "emissiveIntensity",
            FlatShading => "flatShading",
            Metalness => "metalness",
            Roughness => "roughness",
            Map => "map",
            VertexColors => "vertexColors",
            RoughnessMap => "roughnessMap",
            MetalnessMap => "metalnessMap",
            EmissiveMap => "emissiveMap",
            GradientMap => "gradientMap",
            Matcap => "matcap",
            AoMap => "aoMap",
            AoMapIntensity => "aoMapIntensity",
            LightMap => "lightMap",
            LightMapIntensity => "lightMapIntensity",
            LightMapNode => "lightMapNode",
            SpecularMap => "specularMap",
            BumpMap => "bumpMap",
            BumpScale => "bumpScale",
            Clearcoat => "clearcoat",
            ClearcoatRoughness => "clearcoatRoughness",
            ClearcoatMap => "clearcoatMap",
            ClearcoatRoughnessMap => "clearcoatRoughnessMap",
            Sheen => "sheen",
            SheenColor => "sheenColor",
            SheenRoughness => "sheenRoughness",
            SheenColorMap => "sheenColorMap",
            SheenRoughnessMap => "sheenRoughnessMap",
            Retroreflectivity => "retroreflectivity",
            Dispersion => "dispersion",
            DiffuseRoughness => "diffuseRoughness",
            DiffuseRoughnessMap => "diffuseRoughnessMap",
            Ior => "ior",
            SpecularIntensity => "specularIntensity",
            SpecularIntensityMap => "specularIntensityMap",
            SpecularColor => "specularColor",
            SpecularNode => "specularNode",
            NormalMap => "normalMap",
            NormalMapType => "normalMapType",
            NormalScale => "normalScale",
            SpecularColorMap => "specularColorMap",
            Anisotropy => "anisotropy",
            AnisotropyRotation => "anisotropyRotation",
            AnisotropyMap => "anisotropyMap",
            Iridescence => "iridescence",
            IridescenceIor => "iridescenceIor",
            IridescenceThicknessMinimum => "iridescenceThicknessMinimum",
            IridescenceThicknessMaximum => "iridescenceThicknessMaximum",
            IridescenceThicknessMap => "iridescenceThicknessMap",
            ClearcoatNormalMap => "clearcoatNormalMap",
            ClearcoatNormalScale => "clearcoatNormalScale",
            Transmission => "transmission",
            TransmissionMap => "transmissionMap",
            Thickness => "thickness",
            ThicknessMap => "thicknessMap",
            AttenuationDistance => "attenuationDistance",
            AttenuationColor => "attenuationColor",
            NormalNode => "normalNode",
            ScaleNode => "scaleNode",
            RotationNode => "rotationNode",
            SizeNode => "sizeNode",
            Size => "size",
            Rotation => "rotation",
            Linewidth => "linewidth",
            Scale => "scale",
            DashSize => "dashSize",
            GapSize => "gapSize",
            DashOffset => "dashOffset",
            OffsetNode => "offsetNode",
            DashScaleNode => "dashScaleNode",
            DashSizeNode => "dashSizeNode",
            GapSizeNode => "gapSizeNode",
            SizeAttenuation => "sizeAttenuation",
            WorldUnits => "worldUnits",
            Dashed => "dashed",
            BackdropNode => "backdropNode",
            BackdropAlphaNode => "backdropAlphaNode",
            MetalnessNode => "metalnessNode",
            RoughnessNode => "roughnessNode",
            ThicknessColorNode => "thicknessColorNode",
            ThicknessDistortionNode => "thicknessDistortionNode",
            ThicknessAmbientNode => "thicknessAmbientNode",
            ThicknessAttenuationNode => "thicknessAttenuationNode",
            ThicknessPowerNode => "thicknessPowerNode",
            ThicknessScaleNode => "thicknessScaleNode",
            ClearcoatNode => "clearcoatNode",
            ClearcoatRoughnessNode => "clearcoatRoughnessNode",
            RetroreflectivityNode => "retroreflectivityNode",
            DispersionNode => "dispersionNode",
            IorNode => "iorNode",
            SpecularIntensityNode => "specularIntensityNode",
            SpecularColorNode => "specularColorNode",
            DiffuseRoughnessNode => "diffuseRoughnessNode",
            ClearcoatNormalNode => "clearcoatNormalNode",
            SheenNode => "sheenNode",
            SheenRoughnessNode => "sheenRoughnessNode",
            IridescenceNode => "iridescenceNode",
            IridescenceIorNode => "iridescenceIORNode",
            IridescenceThicknessNode => "iridescenceThicknessNode",
            AnisotropyNode => "anisotropyNode",
            TransmissionNode => "transmissionNode",
            ThicknessNode => "thicknessNode",
            AttenuationDistanceNode => "attenuationDistanceNode",
            AttenuationColorNode => "attenuationColorNode",
            ShininessNode => "shininessNode",
            AoNode => "aoNode",
        }
    }

    /// Whether `material` sets the field. Only an optional field — a map or
    /// a node — can be unset, so only one of those can be [`loud`](KindTable::loud);
    /// a value field always reads as set.
    pub(crate) fn is_set(self, material: &MeshBasicNodeMaterial) -> bool {
        use Field::*;
        let m = material;
        match self {
            EnvMap => m.env_map.is_some(),
            PmremEnv => m.pmrem_env.is_some(),
            EnvNode => m.env_node.is_some(),
            ColorNode => m.color_node.is_some(),
            OpacityNode => m.opacity_node.is_some(),
            AlphaTestNode => m.alpha_test_node.is_some(),
            AlphaMap => m.alpha_map.is_some(),
            EmissiveNode => m.emissive_node.is_some(),
            Map => m.map.is_some(),
            RoughnessMap => m.roughness_map.is_some(),
            MetalnessMap => m.metalness_map.is_some(),
            EmissiveMap => m.emissive_map.is_some(),
            GradientMap => m.gradient_map.is_some(),
            Matcap => m.matcap.is_some(),
            AoMap => m.ao_map.is_some(),
            LightMap => m.light_map.is_some(),
            LightMapNode => m.light_map_node.is_some(),
            SpecularMap => m.specular_map.is_some(),
            BumpMap => m.bump_map.is_some(),
            ClearcoatMap => m.clearcoat_map.is_some(),
            ClearcoatRoughnessMap => m.clearcoat_roughness_map.is_some(),
            SpecularNode => m.specular_node.is_some(),
            NormalMap => m.normal_map.is_some(),
            SheenColorMap => m.sheen_color_map.is_some(),
            SheenRoughnessMap => m.sheen_roughness_map.is_some(),
            DiffuseRoughnessMap => m.diffuse_roughness_map.is_some(),
            SpecularIntensityMap => m.specular_intensity_map.is_some(),
            SpecularColorMap => m.specular_color_map.is_some(),
            AnisotropyMap => m.anisotropy_map.is_some(),
            IridescenceThicknessMap => m.iridescence_thickness_map.is_some(),
            ClearcoatNormalMap => m.clearcoat_normal_map.is_some(),
            TransmissionMap => m.transmission_map.is_some(),
            ThicknessMap => m.thickness_map.is_some(),
            NormalNode => m.normal_node.is_some(),
            ScaleNode => m.scale_node.is_some(),
            RotationNode => m.rotation_node.is_some(),
            SizeNode => m.size_node.is_some(),
            OffsetNode => m.offset_node.is_some(),
            DashScaleNode => m.dash_scale_node.is_some(),
            DashSizeNode => m.dash_size_node.is_some(),
            GapSizeNode => m.gap_size_node.is_some(),
            BackdropNode => m.backdrop_node.is_some(),
            BackdropAlphaNode => m.backdrop_alpha_node.is_some(),
            MetalnessNode => m.metalness_node.is_some(),
            RoughnessNode => m.roughness_node.is_some(),
            ThicknessColorNode => m.thickness_color_node.is_some(),
            ThicknessDistortionNode => m.thickness_distortion_node.is_some(),
            ThicknessAmbientNode => m.thickness_ambient_node.is_some(),
            ThicknessAttenuationNode => m.thickness_attenuation_node.is_some(),
            ThicknessPowerNode => m.thickness_power_node.is_some(),
            ThicknessScaleNode => m.thickness_scale_node.is_some(),
            ClearcoatNode => m.clearcoat_node.is_some(),
            ClearcoatRoughnessNode => m.clearcoat_roughness_node.is_some(),
            RetroreflectivityNode => m.retroreflectivity_node.is_some(),
            DispersionNode => m.dispersion_node.is_some(),
            IorNode => m.ior_node.is_some(),
            SpecularIntensityNode => m.specular_intensity_node.is_some(),
            SpecularColorNode => m.specular_color_node.is_some(),
            DiffuseRoughnessNode => m.diffuse_roughness_node.is_some(),
            ClearcoatNormalNode => m.clearcoat_normal_node.is_some(),
            SheenNode => m.sheen_node.is_some(),
            SheenRoughnessNode => m.sheen_roughness_node.is_some(),
            IridescenceNode => m.iridescence_node.is_some(),
            IridescenceIorNode => m.iridescence_ior_node.is_some(),
            IridescenceThicknessNode => m.iridescence_thickness_node.is_some(),
            AnisotropyNode => m.anisotropy_node.is_some(),
            TransmissionNode => m.transmission_node.is_some(),
            ThicknessNode => m.thickness_node.is_some(),
            AttenuationDistanceNode => m.attenuation_distance_node.is_some(),
            AttenuationColorNode => m.attenuation_color_node.is_some(),
            ShininessNode => m.shininess_node.is_some(),
            AoNode => m.ao_node.is_some(),
            Color
            | Opacity
            | Reflectivity
            | RefractionRatio
            | EnvMapIntensity
            | EnvMapRotation
            | Combine
            | AlphaTest
            | AlphaHash
            | Specular
            | Shininess
            | Emissive
            | EmissiveIntensity
            | FlatShading
            | Metalness
            | Roughness
            | VertexColors
            | AoMapIntensity
            | LightMapIntensity
            | BumpScale
            | Clearcoat
            | ClearcoatRoughness
            | Sheen
            | SheenColor
            | SheenRoughness
            | Retroreflectivity
            | Dispersion
            | DiffuseRoughness
            | Ior
            | SpecularIntensity
            | SpecularColor
            | NormalMapType
            | NormalScale
            | Anisotropy
            | AnisotropyRotation
            | Iridescence
            | IridescenceIor
            | IridescenceThicknessMinimum
            | IridescenceThicknessMaximum
            | ClearcoatNormalScale
            | Transmission
            | Thickness
            | AttenuationDistance
            | AttenuationColor
            | Size
            | Rotation
            | Linewidth
            | Scale
            | DashSize
            | GapSize
            | DashOffset
            | SizeAttenuation
            | WorldUnits
            | Dashed => true,
        }
    }
}

/// Which fragment flow a kind takes when it has no `fragment_node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    /// No lighting model of the kind's own: `setupDiffuseColor()` and
    /// `setupLighting()`'s unlit arms — `BasicLightingModel` for Basic, the
    /// backdrop and `emissiveNode` tail for everyone.
    Unlit,
    /// `PhongLightingModel`; `specular` false is `new PhongLightingModel(
    /// false )`, Lambert's and Toon's.
    Phong {
        /// Whether the Blinn-Phong lobe and its material properties are in.
        specular: bool,
    },
    /// `PhysicalLightingModel`, Standard's and Physical's.
    Physical,
    /// `MeshNormalNodeMaterial.setupDiffuseColor()`: the packed view normal.
    Normal,
}

/// A rule only a draw can judge, because it depends on the scene or the
/// object as well as the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawRule {
    /// `PointsNodeMaterial.setupVertexSprite()` is ported for a `sizeNode`
    /// without size attenuation, which is what the ladder draws; on a
    /// `Sprite`, `sizeAttenuation` and a `size` without `sizeNode` are not.
    SpriteSize,
}

impl DrawRule {
    /// The fields this rule says `material` sets but the draw ignores.
    fn unsupported(
        self,
        material: &MeshBasicNodeMaterial,
        setup: &SetupContext,
    ) -> Vec<&'static str> {
        let mut fields = Vec::new();
        match self {
            DrawRule::SpriteSize => {
                if setup.sprite {
                    if material.size_attenuation {
                        fields.push("sizeAttenuation (PointsNodeMaterial on a Sprite)");
                    }
                    if material.size_node.is_none() {
                        fields.push("size without sizeNode (PointsNodeMaterial on a Sprite)");
                    }
                }
            }
        }
        fields
    }
}

/// One kind's row of the declaration: see [`MaterialKind::table`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct KindTable {
    /// The fragment flow [`setup()`](super::setup) builds.
    pub flow: Flow,
    /// The fields the kind's flow reads — binds as a uniform or texture, or
    /// lets change the program — as groups. A field set on a kind whose
    /// `reads` lacks it does not reach the shader.
    pub reads: &'static [&'static [Field]],
    /// Fields three's class for the kind reads and the port does not:
    /// [`unsupported_fields`](MeshBasicNodeMaterial::unsupported_fields) is
    /// this list filtered by what the material sets. Every one is optional
    /// ([`Field::is_set`]) and none is in `reads`.
    pub loud: &'static [Field],
    /// The rules only a draw can judge; [`warn_unsupported`] runs them.
    pub draw: &'static [DrawRule],
}

impl KindTable {
    /// Whether the kind's flow reads `field`.
    pub(crate) fn reads(&self, field: Field) -> bool {
        self.reads.iter().any(|group| group.contains(&field))
    }
}

use Field::*;

/// `setupDiffuseColor()`: every kind but Normal, whose override replaces it.
const DIFFUSE: &[Field] = &[
    Color,
    Opacity,
    ColorNode,
    OpacityNode,
    AlphaTestNode,
    AlphaTest,
    AlphaHash,
    AlphaMap,
    Map,
    VertexColors,
];
/// `setupAmbientOcclusion()`, which every flow runs. Only Basic's and the lit
/// flows' lighting then reads `AmbientOcclusion`: in the other flows the
/// assignment is dead code, and three r188 emits neither it nor the map.
const AO: &[Field] = &[AoMap, AoMapIntensity, AoNode];
/// `setupLightMap()`: Basic's `BasicLightMapNode` and the lit flows'
/// `IrradianceNode`.
const LIGHT_MAP: &[Field] = &[LightMap, LightMapIntensity, LightMapNode];
/// `setupNormal()`: the material normal the lit flows shade with.
const NORMAL: &[Field] = &[
    FlatShading,
    NormalNode,
    NormalMap,
    NormalMapType,
    NormalScale,
    BumpMap,
    BumpScale,
];
/// `BasicEnvironmentNode`, which Basic, Lambert and Phong wrap their `envMap`
/// in, blended by `combine` and `reflectivity` times the `specularMap`.
const BASIC_ENVIRONMENT: &[Field] = &[
    EnvMap,
    EnvMapRotation,
    Reflectivity,
    RefractionRatio,
    Combine,
    SpecularMap,
];
/// `setupLighting()`'s backdrop blend into `totalDiffuse`.
const BACKDROP: &[Field] = &[BackdropNode, BackdropAlphaNode];
/// An unlit flow's emissive: `emissiveNode` alone.
const UNLIT_EMISSIVE: &[Field] = &[EmissiveNode];
/// A lit flow's emissive: `emissiveNode ?? materialEmissive`, with the map
/// and the intensity.
const LIT_EMISSIVE: &[Field] = &[EmissiveNode, Emissive, EmissiveIntensity, EmissiveMap];
/// `MeshPhongNodeMaterial.setupVariants()`'s Blinn-Phong properties.
const PHONG_SPECULAR: &[Field] = &[
    Specular,
    Shininess,
    ShininessNode,
    SpecularNode,
    SpecularMap,
];
/// `MeshStandardNodeMaterial`: metalness, roughness and the PMREM
/// environment `PhysicalLightingModel` samples.
const STANDARD: &[Field] = &[
    PmremEnv,
    EnvMapIntensity,
    EnvMapRotation,
    EnvNode,
    Metalness,
    Roughness,
    MetalnessMap,
    RoughnessMap,
    MetalnessNode,
    RoughnessNode,
];
/// `MeshPhysicalNodeMaterial`'s `setupSpecular()` and `setupVariants()`:
/// the IOR-derived F0 and every extension layer.
const PHYSICAL: &[Field] = &[
    Ior,
    SpecularIntensity,
    SpecularIntensityMap,
    SpecularColor,
    SpecularColorMap,
    DiffuseRoughness,
    DiffuseRoughnessMap,
    Clearcoat,
    ClearcoatRoughness,
    ClearcoatMap,
    ClearcoatRoughnessMap,
    ClearcoatNode,
    ClearcoatRoughnessNode,
    ClearcoatNormalMap,
    ClearcoatNormalScale,
    Sheen,
    SheenColor,
    SheenRoughness,
    SheenColorMap,
    SheenRoughnessMap,
    Retroreflectivity,
    Dispersion,
    RetroreflectivityNode,
    DispersionNode,
    IorNode,
    SpecularIntensityNode,
    SpecularColorNode,
    DiffuseRoughnessNode,
    ClearcoatNormalNode,
    SheenNode,
    SheenRoughnessNode,
    IridescenceNode,
    IridescenceIorNode,
    IridescenceThicknessNode,
    AnisotropyNode,
    TransmissionNode,
    ThicknessNode,
    AttenuationDistanceNode,
    AttenuationColorNode,
    Iridescence,
    IridescenceIor,
    IridescenceThicknessMinimum,
    IridescenceThicknessMaximum,
    IridescenceThicknessMap,
    Anisotropy,
    AnisotropyRotation,
    AnisotropyMap,
    Transmission,
    TransmissionMap,
    Thickness,
    ThicknessMap,
    AttenuationDistance,
    AttenuationColor,
];

/// `MeshSSSNodeMaterial`'s scattering, which the port keeps on Physical.
const SSS: &[Field] = &[
    ThicknessColorNode,
    ThicknessDistortionNode,
    ThicknessAmbientNode,
    ThicknessAttenuationNode,
    ThicknessPowerNode,
    ThicknessScaleNode,
];

/// `LineDashedNodeMaterial` and dashed `Line2NodeMaterial` dash properties
/// and their node overrides.
const DASHED: &[Field] = &[
    Scale,
    DashSize,
    GapSize,
    DashOffset,
    OffsetNode,
    DashScaleNode,
    DashSizeNode,
    GapSizeNode,
];

impl MaterialKind {
    /// The kind's flow, the fields it reads, the fields it is loud about and
    /// its draw-time rules — the single source the flow dispatch,
    /// [`unsupported_fields`](MeshBasicNodeMaterial::unsupported_fields) and
    /// the renderer's warning all read (see the module docs).
    pub(crate) const fn table(self) -> KindTable {
        match self {
            MaterialKind::Basic => KindTable {
                flow: Flow::Unlit,
                // `MeshBasicNodeMaterial.setupEnvironment()`'s
                // `BasicEnvironmentNode` reflects along the geometry normal,
                // flat or not: `MeshBasicNodeMaterial.setupNormal()` is "not
                // affected by normal and bump maps", nor by `normalNode`.
                reads: &[
                    DIFFUSE,
                    AO,
                    LIGHT_MAP,
                    UNLIT_EMISSIVE,
                    BACKDROP,
                    BASIC_ENVIRONMENT,
                    &[FlatShading],
                ],
                loud: &[PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::Phong => KindTable {
                flow: Flow::Phong { specular: true },
                reads: &[
                    DIFFUSE,
                    AO,
                    LIGHT_MAP,
                    NORMAL,
                    LIT_EMISSIVE,
                    BACKDROP,
                    PHONG_SPECULAR,
                    BASIC_ENVIRONMENT,
                ],
                loud: &[PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::Lambert => KindTable {
                flow: Flow::Phong { specular: false },
                reads: &[
                    DIFFUSE,
                    AO,
                    LIGHT_MAP,
                    NORMAL,
                    LIT_EMISSIVE,
                    BACKDROP,
                    BASIC_ENVIRONMENT,
                ],
                loud: &[PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::Toon => KindTable {
                flow: Flow::Phong { specular: false },
                reads: &[
                    DIFFUSE,
                    AO,
                    LIGHT_MAP,
                    NORMAL,
                    LIT_EMISSIVE,
                    BACKDROP,
                    &[GradientMap],
                ],
                loud: &[EnvMap, PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::Matcap => KindTable {
                flow: Flow::Unlit,
                reads: &[DIFFUSE, NORMAL, UNLIT_EMISSIVE, BACKDROP, &[Matcap]],
                loud: &[EnvMap, PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::Standard => KindTable {
                flow: Flow::Physical,
                reads: &[
                    DIFFUSE,
                    AO,
                    LIGHT_MAP,
                    NORMAL,
                    LIT_EMISSIVE,
                    BACKDROP,
                    STANDARD,
                ],
                // A plain cube three would PMREM on the fly; the port takes
                // a PMREM through `pmrem_env` or `env_node` (or
                // `scene.environment`).
                loud: &[EnvMap],
                draw: &[],
            },
            MaterialKind::Physical => KindTable {
                flow: Flow::Physical,
                reads: &[
                    DIFFUSE,
                    AO,
                    LIGHT_MAP,
                    NORMAL,
                    LIT_EMISSIVE,
                    BACKDROP,
                    STANDARD,
                    PHYSICAL,
                    SSS,
                ],
                loud: &[EnvMap],
                draw: &[],
            },
            MaterialKind::Normal => KindTable {
                flow: Flow::Normal,
                // No `colorNode`, no vertex colours, no alpha test: only the
                // opacity reaches the packed normal's `w`.
                reads: &[&[Opacity, OpacityNode, AlphaMap], NORMAL],
                // No lighting step for a backdrop blend to sit in.
                loud: &[EnvMap, PmremEnv, EnvNode, BackdropNode],
                draw: &[],
            },
            MaterialKind::Sprite => KindTable {
                flow: Flow::Unlit,
                // `SpriteNodeMaterial.setupPositionView()`'s billboard.
                reads: &[
                    DIFFUSE,
                    UNLIT_EMISSIVE,
                    BACKDROP,
                    &[ScaleNode, RotationNode, Rotation, SizeAttenuation],
                ],
                loud: &[EnvMap, PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::Points => KindTable {
                flow: Flow::Unlit,
                // `PointsNodeMaterial.setupVertexSprite()` on a `Sprite`; on
                // a `Points` object three draws one-pixel points and reads
                // none of the three.
                reads: &[
                    DIFFUSE,
                    UNLIT_EMISSIVE,
                    BACKDROP,
                    &[ScaleNode, RotationNode, SizeNode],
                ],
                loud: &[EnvMap, PmremEnv, EnvNode],
                draw: &[DrawRule::SpriteSize],
            },
            MaterialKind::Line2 => KindTable {
                flow: Flow::Unlit,
                // `Line2NodeMaterial`'s screen-space quad, coverage and dashes.
                reads: &[
                    DIFFUSE,
                    UNLIT_EMISSIVE,
                    BACKDROP,
                    &[Linewidth, WorldUnits, Dashed],
                    DASHED,
                ],
                loud: &[EnvMap, PmremEnv, EnvNode],
                draw: &[],
            },
            MaterialKind::LineDashed => KindTable {
                flow: Flow::Unlit,
                // `LineDashedNodeMaterial.setupVariants()`.
                reads: &[DIFFUSE, UNLIT_EMISSIVE, BACKDROP, DASHED],
                loud: &[EnvMap, PmremEnv, EnvNode],
                draw: &[],
            },
        }
    }
}

/// The renderer's "loud" warning, said once per material and field on
/// stderr when the material's program is built: the kind's
/// [`unsupported_fields`](MeshBasicNodeMaterial::unsupported_fields) and its
/// [`draw`](KindTable::draw) rules judged against this draw. One registry for
/// both.
pub(crate) fn warn_unsupported(id: usize, material: &MeshBasicNodeMaterial, setup: &SetupContext) {
    thread_local! {
        static WARNED: std::cell::RefCell<std::collections::HashSet<(usize, &'static str)>> =
            std::cell::RefCell::new(std::collections::HashSet::new());
    }
    let table = material.kind.table();
    let mut fields = material.unsupported_fields();
    for rule in table.draw {
        fields.extend(rule.unsupported(material, setup));
    }
    let label = format!(
        "{:?}{}",
        material.kind,
        if material.name.is_empty() {
            String::new()
        } else {
            format!(" \"{}\"", material.name)
        }
    );
    WARNED.with(|warned| {
        let mut warned = warned.borrow_mut();
        for field in fields {
            if warned.insert((id, field)) {
                eprintln!(
                    "three-rs: material {id} ({label}): {field} is set but not supported, and is ignored",
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Field::{self, *};
    use super::MaterialKind;
    use crate::materials::environment::PmremHandle;
    use crate::materials::{setup, MeshBasicNodeMaterial, SetupContext};
    use crate::math::{Color as Rgb, Vector2};
    use crate::nodes::builder::BindingDesc;
    use crate::nodes::node::UniformSource as U;
    use crate::nodes::tsl::{float, texture};
    use crate::nodes::{NodeBuilder, NodeProgram};
    use crate::textures::{CubeTexture, Image, Texture};
    use std::collections::{BTreeSet, HashMap};

    const KINDS: [MaterialKind; 12] = [
        MaterialKind::Basic,
        MaterialKind::Phong,
        MaterialKind::Lambert,
        MaterialKind::Sprite,
        MaterialKind::Standard,
        MaterialKind::Physical,
        MaterialKind::Points,
        MaterialKind::Normal,
        MaterialKind::Line2,
        MaterialKind::LineDashed,
        MaterialKind::Toon,
        MaterialKind::Matcap,
    ];

    /// One distinct texture per field: a map field binds its own, a node
    /// field samples its own, so the program's bindings say which field it
    /// read.
    struct Markers {
        textures: HashMap<Field, Texture>,
        cubes: HashMap<Field, CubeTexture>,
        /// An `envMap` with `CubeRefractionMapping`.
        refraction: CubeTexture,
    }

    impl Markers {
        fn new() -> Self {
            let cube = || {
                CubeTexture::new(
                    (0..6)
                        .map(|_| Image::rgba8(1, 1, vec![255, 255, 255, 255]))
                        .collect(),
                )
            };
            let refraction = cube();
            refraction.set_mapping(crate::textures::Mapping::CubeRefraction);
            Markers {
                refraction,
                textures: Field::ALL
                    .iter()
                    .map(|&field| (field, Texture::new(4, 4, None)))
                    .collect(),
                cubes: [(EnvMap, cube()), (PmremEnv, cube())].into_iter().collect(),
            }
        }
        fn map(&self, field: Field) -> Option<Texture> {
            Some(self.textures[&field].clone())
        }
        fn node(&self, field: Field) -> Option<crate::nodes::NodeRef> {
            Some(texture(&self.textures[&field]))
        }
        fn id(&self, field: Field) -> usize {
            match self.cubes.get(&field) {
                Some(cube) => cube.id(),
                None => self.textures[&field].id(),
            }
        }
    }

    fn material(kind: MaterialKind) -> MeshBasicNodeMaterial {
        let white = Rgb::from_hex(0xffffff);
        match kind {
            MaterialKind::Basic => MeshBasicNodeMaterial::new(),
            MaterialKind::Phong => MeshBasicNodeMaterial::phong(white),
            MaterialKind::Lambert => MeshBasicNodeMaterial::lambert(white),
            MaterialKind::Toon => MeshBasicNodeMaterial::toon(white, None),
            MaterialKind::Matcap => MeshBasicNodeMaterial::matcap(white, None),
            MaterialKind::Sprite => MeshBasicNodeMaterial::sprite(),
            MaterialKind::Points => MeshBasicNodeMaterial::points(),
            MaterialKind::Standard => MeshBasicNodeMaterial::standard(white, 0.5, 0.5),
            MaterialKind::Physical => MeshBasicNodeMaterial::physical(white, 0.5, 0.5),
            MaterialKind::Normal => MeshBasicNodeMaterial::normal(),
            MaterialKind::Line2 => MeshBasicNodeMaterial::line2(white),
            MaterialKind::LineDashed => MeshBasicNodeMaterial::line_dashed(white),
        }
    }

    fn context(kind: MaterialKind) -> SetupContext {
        let geometry_attributes = match kind {
            MaterialKind::Line2 => {
                let mut geometry = crate::addons::lines::LineSegmentsGeometry::new();
                geometry.set_positions(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                geometry.set_colors(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
                let line = crate::addons::lines::LineSegments2::new(
                    &geometry,
                    MeshBasicNodeMaterial::line2(Rgb::from_hex(0xffffff)),
                );
                crate::addons::lines::LineSegments2::compute_line_distances(&line);
                let attrs = line.borrow().payload.geometry().unwrap().attribute_descs();
                attrs
            }
            MaterialKind::LineDashed => {
                let mut geometry = crate::core::BufferGeometry::new();
                geometry.set_from_points(&[
                    crate::math::Vector3::ZERO,
                    crate::math::Vector3::new(1.0, 0.0, 0.0),
                ]);
                let line = crate::objects::Line::new(
                    std::rc::Rc::new(geometry),
                    MeshBasicNodeMaterial::line_dashed(Rgb::from_hex(0xffffff)),
                );
                crate::objects::Line::compute_line_distances(&line);
                let attrs = line.borrow().payload.geometry().unwrap().attribute_descs();
                attrs
            }
            _ => Vec::new(),
        };
        SetupContext {
            lights: vec![crate::materials::phong::LightDesc {
                color_node: None,
                index: 0,
                projection: None,
                kind: crate::lights::LightKind::Directional,
                ies_map: None,
                shadow_map: None,
                probe_grid: None,
            }],
            sprite: matches!(kind, MaterialKind::Sprite | MaterialKind::Points),
            vertex_color_size: 3,
            geometry_attributes,
            viewport_opaque_mip: Some(crate::materials::transmission::OpaqueFrame {
                texture: Texture::new(4, 4, None),
            }),
            // The anisotropy frame is dead code unless an environment reads
            // the bent normal.
            environment: matches!(kind, MaterialKind::Physical).then(|| {
                crate::materials::environment::Environment::Node(
                    crate::materials::environment::EnvironmentNode::new(|uv, _| uv.xyz()),
                )
            }),
            ..SetupContext::default()
        }
    }

    /// The fields that have to be set for `field` to mean anything on
    /// `kind`: a scale with its map, a clearcoat layer's map with the layer
    /// on. Basic reads the material normal only along the env map's reflect
    /// vector, so its normal fields need the env map too.
    fn requires(kind: MaterialKind, field: Field) -> Vec<Field> {
        let mut fields = match field {
            Reflectivity | Combine => vec![EnvMap],
            EnvMapIntensity => vec![PmremEnv],
            EnvMapRotation
                if matches!(
                    kind,
                    MaterialKind::Basic | MaterialKind::Lambert | MaterialKind::Phong
                ) =>
            {
                vec![EnvMap]
            }
            EnvMapRotation => vec![PmremEnv],
            AoMapIntensity => vec![AoMap],
            LightMapIntensity => vec![LightMap],
            BumpScale => vec![BumpMap],
            NormalMapType | NormalScale => vec![NormalMap],
            ClearcoatRoughness
            | ClearcoatMap
            | ClearcoatRoughnessMap
            | ClearcoatRoughnessNode
            | ClearcoatNormalMap
            | ClearcoatNormalNode => vec![Clearcoat],
            ClearcoatNormalScale => vec![Clearcoat, ClearcoatNormalMap],
            SheenColor | SheenRoughness | SheenColorMap | SheenRoughnessMap
            | SheenRoughnessNode => vec![Sheen],
            DiffuseRoughnessMap => vec![DiffuseRoughness],
            AnisotropyRotation | AnisotropyMap => vec![Anisotropy],
            IridescenceIor
            | IridescenceThicknessMaximum
            | IridescenceThicknessMap
            | IridescenceIorNode
            | IridescenceThicknessNode => {
                vec![Iridescence]
            }
            // Read only to interpolate by the map.
            IridescenceThicknessMinimum => vec![Iridescence, IridescenceThicknessMap],
            TransmissionMap
            | Thickness
            | ThicknessMap
            | AttenuationDistance
            | AttenuationColor
            | Dispersion
            | DispersionNode
            | ThicknessNode
            | AttenuationDistanceNode
            | AttenuationColorNode => vec![Transmission],
            BackdropAlphaNode => vec![BackdropNode],
            ThicknessDistortionNode
            | ThicknessAmbientNode
            | ThicknessAttenuationNode
            | ThicknessPowerNode
            | ThicknessScaleNode => vec![ThicknessColorNode],
            _ => Vec::new(),
        };
        let environment_only = match kind {
            MaterialKind::Basic => matches!(field, SpecularMap | FlatShading),
            MaterialKind::Lambert => field == SpecularMap,
            _ => false,
        };
        if environment_only {
            fields.push(EnvMap);
        }
        if kind == MaterialKind::Line2
            && matches!(
                field,
                Scale
                    | DashSize
                    | GapSize
                    | DashOffset
                    | OffsetNode
                    | DashScaleNode
                    | DashSizeNode
                    | GapSizeNode
            )
        {
            fields.push(Dashed);
        }
        fields
    }

    fn set(m: &mut MeshBasicNodeMaterial, field: Field, t: &Markers) {
        let c = Rgb::from_hex(0x336699);
        match field {
            Color => m.color = c,
            Opacity => m.opacity = 0.5,
            Reflectivity => m.reflectivity = 0.5,
            EnvMapIntensity => m.env_map_intensity = 0.5,
            EnvMapRotation => m.env_map_rotation.x = 0.5,
            // Only a refraction map reads the ratio.
            RefractionRatio => {
                m.refraction_ratio = 0.5;
                m.env_map = Some(t.refraction.clone());
            }
            Combine => m.combine = crate::materials::Combine::Add,
            EnvMap => m.env_map = Some(t.cubes[&EnvMap].clone()),
            PmremEnv => {
                m.pmrem_env = Some(PmremHandle {
                    texture: t.cubes[&PmremEnv].clone(),
                    max_lod: float(8.0),
                })
            }
            EnvNode => {
                let node = t.node(field).expect("a node marker").xyz();
                m.env_node = Some(crate::materials::environment::EnvironmentNode::new(
                    move |_, _| node.clone(),
                ));
            }
            ColorNode => m.color_node = t.node(field),
            OpacityNode => m.opacity_node = t.node(field).map(|n| n.x()),
            AlphaTestNode => m.alpha_test_node = t.node(field).map(|n| n.x()),
            AlphaTest => m.alpha_test = 0.5,
            AlphaHash => m.alpha_hash = true,
            AlphaMap => m.alpha_map = t.map(field),
            EmissiveNode => m.emissive_node = t.node(field).map(|n| n.xyz()),
            Specular => m.specular = c,
            Shininess => m.shininess = 10.0,
            Emissive => m.emissive = c,
            EmissiveIntensity => m.emissive_intensity = 2.0,
            FlatShading => m.flat_shading = true,
            Metalness => m.metalness = 0.25,
            Roughness => m.roughness = 0.25,
            Map => m.map = t.map(field),
            VertexColors => m.vertex_colors = true,
            RoughnessMap => m.roughness_map = t.map(field),
            MetalnessMap => m.metalness_map = t.map(field),
            EmissiveMap => m.emissive_map = t.map(field),
            GradientMap => m.gradient_map = t.map(field),
            Matcap => m.matcap = t.map(field),
            AoMap => m.ao_map = t.map(field),
            AoMapIntensity => m.ao_map_intensity = 0.5,
            LightMap => m.light_map = t.map(field),
            LightMapIntensity => m.light_map_intensity = 0.5,
            LightMapNode => m.light_map_node = t.node(field).map(|n| n.xyz()),
            SpecularMap => m.specular_map = t.map(field),
            BumpMap => m.bump_map = t.map(field),
            BumpScale => m.bump_scale = 2.0,
            Clearcoat => m.clearcoat = 1.0,
            ClearcoatRoughness => m.clearcoat_roughness = 0.5,
            ClearcoatMap => m.clearcoat_map = t.map(field),
            ClearcoatRoughnessMap => m.clearcoat_roughness_map = t.map(field),
            Sheen => m.sheen = 1.0,
            SheenColor => m.sheen_color = c,
            SheenRoughness => m.sheen_roughness = 0.5,
            Retroreflectivity => m.retroreflectivity = 0.5,
            Dispersion => m.dispersion = 0.5,
            DiffuseRoughness => m.diffuse_roughness = 0.5,
            Ior => m.ior = 1.2,
            SpecularIntensity => m.specular_intensity = 0.5,
            SpecularColor => m.specular_color = c,
            SpecularNode => m.specular_node = t.node(field).map(|n| n.xyz()),
            NormalMap => m.normal_map = t.map(field),
            NormalMapType => m.normal_map_type = crate::materials::NormalMapType::ObjectSpace,
            NormalScale => m.normal_scale = Vector2::new(2.0, 2.0),
            SheenColorMap => m.sheen_color_map = t.map(field),
            SheenRoughnessMap => m.sheen_roughness_map = t.map(field),
            DiffuseRoughnessMap => m.diffuse_roughness_map = t.map(field),
            SpecularIntensityMap => m.specular_intensity_map = t.map(field),
            SpecularColorMap => m.specular_color_map = t.map(field),
            Anisotropy => m.anisotropy = 1.0,
            AnisotropyRotation => m.anisotropy_rotation = 1.0,
            AnisotropyMap => m.anisotropy_map = t.map(field),
            Iridescence => m.iridescence = 1.0,
            IridescenceIor => m.iridescence_ior = 1.5,
            IridescenceThicknessMinimum => m.iridescence_thickness_minimum = 200.0,
            IridescenceThicknessMaximum => m.iridescence_thickness_maximum = 300.0,
            IridescenceThicknessMap => m.iridescence_thickness_map = t.map(field),
            ClearcoatNormalMap => m.clearcoat_normal_map = t.map(field),
            ClearcoatNormalScale => m.clearcoat_normal_scale = Vector2::new(2.0, 2.0),
            Transmission => m.transmission = 1.0,
            TransmissionMap => m.transmission_map = t.map(field),
            Thickness => m.thickness = 1.0,
            ThicknessMap => m.thickness_map = t.map(field),
            AttenuationDistance => m.attenuation_distance = 2.0,
            AttenuationColor => m.attenuation_color = c,
            NormalNode => m.normal_node = t.node(field).map(|n| n.xyz()),
            ScaleNode => m.scale_node = t.node(field).map(|n| n.xy()),
            RotationNode => m.rotation_node = t.node(field).map(|n| n.x()),
            SizeNode => m.size_node = t.node(field).map(|n| n.x()),
            Size => m.size = 3.0,
            Rotation => m.rotation = 0.5,
            Linewidth => m.linewidth = 3.0,
            Scale => m.scale = 2.0,
            DashSize => m.dash_size = 2.0,
            GapSize => m.gap_size = 2.0,
            DashOffset => m.dash_offset = 1.5,
            OffsetNode => m.offset_node = t.node(field).map(|n| n.x()),
            DashScaleNode => m.dash_scale_node = t.node(field).map(|n| n.x()),
            DashSizeNode => m.dash_size_node = t.node(field).map(|n| n.x()),
            GapSizeNode => m.gap_size_node = t.node(field).map(|n| n.x()),
            SizeAttenuation => m.size_attenuation = !m.size_attenuation,
            WorldUnits => m.world_units = true,
            Dashed => m.dashed = true,
            BackdropNode => m.backdrop_node = t.node(field).map(|n| n.xyz()),
            BackdropAlphaNode => m.backdrop_alpha_node = t.node(field).map(|n| n.x()),
            MetalnessNode => m.metalness_node = t.node(field).map(|n| n.x()),
            RoughnessNode => m.roughness_node = t.node(field).map(|n| n.x()),
            ThicknessColorNode => m.thickness_color_node = t.node(field),
            ThicknessDistortionNode => m.thickness_distortion_node = t.node(field).map(|n| n.x()),
            ThicknessAmbientNode => m.thickness_ambient_node = t.node(field).map(|n| n.x()),
            ThicknessAttenuationNode => m.thickness_attenuation_node = t.node(field).map(|n| n.x()),
            ThicknessPowerNode => m.thickness_power_node = t.node(field).map(|n| n.x()),
            ThicknessScaleNode => m.thickness_scale_node = t.node(field).map(|n| n.x()),
            ClearcoatNode => m.clearcoat_node = t.node(field).map(|n| n.x()),
            ClearcoatRoughnessNode => {
                m.clearcoat_roughness_node = t.node(field).map(|n| n.x());
            }
            RetroreflectivityNode => m.retroreflectivity_node = t.node(field).map(|n| n.x()),
            DispersionNode => m.dispersion_node = t.node(field).map(|n| n.x()),
            IorNode => m.ior_node = t.node(field).map(|n| n.x()),
            SpecularIntensityNode => m.specular_intensity_node = t.node(field).map(|n| n.x()),
            SpecularColorNode => m.specular_color_node = t.node(field).map(|n| n.xyz()),
            DiffuseRoughnessNode => m.diffuse_roughness_node = t.node(field).map(|n| n.x()),
            ClearcoatNormalNode => m.clearcoat_normal_node = t.node(field).map(|n| n.xyz()),
            SheenNode => m.sheen_node = t.node(field).map(|n| n.xyz()),
            SheenRoughnessNode => m.sheen_roughness_node = t.node(field).map(|n| n.x()),
            IridescenceNode => m.iridescence_node = t.node(field).map(|n| n.x()),
            IridescenceIorNode => m.iridescence_ior_node = t.node(field).map(|n| n.x()),
            IridescenceThicknessNode => m.iridescence_thickness_node = t.node(field).map(|n| n.x()),
            AnisotropyNode => m.anisotropy_node = t.node(field).map(|n| n.xy()),
            TransmissionNode => m.transmission_node = t.node(field).map(|n| n.x()),
            ThicknessNode => m.thickness_node = t.node(field).map(|n| n.x()),
            AttenuationDistanceNode => m.attenuation_distance_node = t.node(field).map(|n| n.x()),
            AttenuationColorNode => m.attenuation_color_node = t.node(field).map(|n| n.xyz()),
            ShininessNode => m.shininess_node = t.node(field).map(|n| n.x()),
            AoNode => m.ao_node = t.node(field).map(|n| n.x()),
        }
    }

    /// How a field shows in a program.
    enum Probe {
        /// Its own marker texture is bound (a map, or a node sampling one).
        Texture,
        /// One of these uniforms is bound.
        Uniform(&'static [U]),
        /// A flag: the program differs from the one without it.
        Changes,
    }

    fn probe(field: Field) -> Probe {
        match field {
            Color => Probe::Uniform(&[U::MaterialColor]),
            Opacity => Probe::Uniform(&[U::MaterialOpacity]),
            Reflectivity => Probe::Uniform(&[U::MaterialReflectivity]),
            RefractionRatio => Probe::Uniform(&[U::MaterialRefractionRatio]),
            EnvMapIntensity => Probe::Uniform(&[U::MaterialEnvIntensity]),
            EnvMapRotation => Probe::Uniform(&[U::EnvRotationMatrix]),
            AlphaTest => Probe::Uniform(&[U::MaterialAlphaTest]),
            Specular => Probe::Uniform(&[U::MaterialSpecular]),
            Shininess => Probe::Uniform(&[U::MaterialShininess]),
            Emissive => Probe::Uniform(&[U::MaterialEmissive]),
            EmissiveIntensity => Probe::Uniform(&[U::MaterialEmissiveIntensity]),
            Metalness => Probe::Uniform(&[U::MaterialMetalness]),
            Roughness => Probe::Uniform(&[U::MaterialRoughness]),
            AoMapIntensity => Probe::Uniform(&[U::MaterialAoMapIntensity]),
            LightMapIntensity => Probe::Uniform(&[U::MaterialLightMapIntensity]),
            BumpScale => Probe::Uniform(&[U::MaterialBumpScale]),
            Clearcoat => Probe::Uniform(&[U::MaterialClearcoat]),
            ClearcoatRoughness => Probe::Uniform(&[U::MaterialClearcoatRoughness]),
            Sheen => Probe::Uniform(&[U::MaterialSheen]),
            SheenColor => Probe::Uniform(&[U::MaterialSheenColor]),
            SheenRoughness => Probe::Uniform(&[U::MaterialSheenRoughness]),
            Retroreflectivity => Probe::Uniform(&[U::MaterialRetroreflectivity]),
            Dispersion => Probe::Uniform(&[U::MaterialDispersion]),
            DiffuseRoughness => Probe::Uniform(&[U::MaterialDiffuseRoughness]),
            Ior => Probe::Uniform(&[U::MaterialIor]),
            SpecularIntensity => Probe::Uniform(&[U::MaterialSpecularIntensity]),
            SpecularColor => Probe::Uniform(&[U::MaterialSpecularColor]),
            NormalScale => Probe::Uniform(&[U::MaterialNormalScale]),
            Anisotropy | AnisotropyRotation => Probe::Uniform(&[U::MaterialAnisotropyVector]),
            Iridescence => Probe::Uniform(&[U::MaterialIridescence]),
            IridescenceIor => Probe::Uniform(&[U::MaterialIridescenceIor]),
            IridescenceThicknessMinimum => Probe::Uniform(&[U::MaterialIridescenceThicknessMin]),
            IridescenceThicknessMaximum => Probe::Uniform(&[U::MaterialIridescenceThicknessMax]),
            ClearcoatNormalScale => Probe::Uniform(&[U::MaterialClearcoatNormalScale]),
            Transmission => Probe::Uniform(&[U::MaterialTransmission]),
            Thickness => Probe::Uniform(&[U::MaterialThickness]),
            AttenuationDistance => Probe::Uniform(&[U::MaterialAttenuationDistance]),
            AttenuationColor => Probe::Uniform(&[U::MaterialAttenuationColor]),
            Size => Probe::Uniform(&[U::MaterialPointSize]),
            Rotation => Probe::Uniform(&[U::MaterialRotation]),
            Linewidth => Probe::Uniform(&[U::MaterialLineWidth]),
            Scale => Probe::Uniform(&[U::MaterialLineScale]),
            DashSize => Probe::Uniform(&[U::MaterialLineDashSize]),
            GapSize => Probe::Uniform(&[U::MaterialLineGapSize]),
            DashOffset => Probe::Uniform(&[U::MaterialLineDashOffset]),
            AlphaHash | Combine | FlatShading | NormalMapType | VertexColors | SizeAttenuation
            | WorldUnits | Dashed => Probe::Changes,
            _ => Probe::Texture,
        }
    }

    fn build(material: &MeshBasicNodeMaterial, kind: MaterialKind) -> NodeProgram {
        NodeBuilder::new().build(&setup(material, &context(kind), None))
    }

    fn binds_texture(program: &NodeProgram, id: usize) -> bool {
        program
            .groups
            .iter()
            .flatten()
            .any(|binding| match binding {
                BindingDesc::Texture { source, .. } => source.id() == id,
                _ => false,
            })
    }

    fn binds_uniform(program: &NodeProgram, sources: &[U]) -> bool {
        program
            .groups
            .iter()
            .flatten()
            .any(|binding| match binding {
                BindingDesc::Uniforms { members, .. } => members
                    .iter()
                    .any(|member| sources.contains(&member.source)),
                _ => false,
            })
    }

    /// Whether `program`, built from `with`, shows `field`; `without` is the
    /// same material with `field` left at its default.
    fn shows(
        field: Field,
        program: &NodeProgram,
        without: impl FnOnce() -> NodeProgram,
        t: &Markers,
    ) -> bool {
        match probe(field) {
            Probe::Texture => binds_texture(program, t.id(field)),
            Probe::Uniform(sources) => binds_uniform(program, sources),
            Probe::Changes => {
                let other = without();
                program.vertex_wgsl != other.vertex_wgsl
                    || program.fragment_wgsl != other.fragment_wgsl
            }
        }
    }

    /// The fields `kind` shows, each set alone over what it requires.
    fn shown_one_at_a_time(kind: MaterialKind, t: &Markers) -> BTreeSet<Field> {
        Field::ALL
            .into_iter()
            .filter(|&field| {
                let mut base = material(kind);
                for dep in requires(kind, field) {
                    set(&mut base, dep, t);
                }
                let mut with = base.clone();
                set(&mut with, field, t);
                shows(field, &build(&with, kind), || build(&base, kind), t)
            })
            .collect()
    }

    /// The fields `kind` shows with every field set at once.
    fn shown_all_at_once(kind: MaterialKind, t: &Markers) -> BTreeSet<Field> {
        let all_but = |skip: Option<Field>| {
            let mut material = material(kind);
            for field in Field::ALL.into_iter().filter(|&field| Some(field) != skip) {
                set(&mut material, field, t);
            }
            build(&material, kind)
        };
        let program = all_but(None);
        Field::ALL
            .into_iter()
            .filter(|&field| shows(field, &program, || all_but(Some(field)), t))
            .collect()
    }

    fn declared(kind: MaterialKind) -> BTreeSet<Field> {
        let table = kind.table();
        Field::ALL
            .into_iter()
            .filter(|&field| table.reads(field))
            .collect()
    }

    /// Every kind's program shows exactly the fields its table says it
    /// reads. Setting every field at once cannot show all of them — three's
    /// `??` lets `normalNode` hide `normalMap`, which hides `bumpMap`, and
    /// `colorNode` hide `map` — so each field is set alone, over the fields
    /// it needs ([`requires`]), and must show if and only if it is declared.
    /// Then everything is set at once, and nothing undeclared may show.
    #[test]
    fn every_kind_reads_what_its_table_declares() {
        let t = Markers::new();
        for kind in KINDS {
            let declared = declared(kind);
            let shown = shown_one_at_a_time(kind, &t);
            assert!(
                shown == declared,
                "{kind:?}: shown but not declared {:?}, declared but not shown {:?}",
                shown.difference(&declared).collect::<Vec<_>>(),
                declared.difference(&shown).collect::<Vec<_>>(),
            );
            let all = shown_all_at_once(kind, &t);
            assert!(
                all.is_subset(&declared),
                "{kind:?} with every field set shows undeclared {:?}",
                all.difference(&declared).collect::<Vec<_>>(),
            );
        }
    }

    /// A loud field is one the kind does not read and that a material can
    /// leave unset.
    #[test]
    fn loud_fields_are_optional_and_unread() {
        let t = Markers::new();
        for kind in KINDS {
            let table = kind.table();
            for &field in table.loud {
                assert!(!table.reads(field), "{kind:?} reads loud {field:?}");
                let mut material = material(kind);
                assert!(!field.is_set(&material), "{kind:?}: {field:?}");
                set(&mut material, field, &t);
                assert!(field.is_set(&material), "{kind:?}: {field:?}");
            }
        }
        assert!(Field::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// `unsupported_fields()` is the table's loud list: what #171's audit
    /// settled, unchanged by moving it into the table.
    #[test]
    fn unsupported_fields_follow_the_table() {
        let t = Markers::new();
        for kind in KINDS {
            let mut material = material(kind);
            assert!(material.unsupported_fields().is_empty(), "{kind:?}");
            for field in [EnvMap, PmremEnv, EnvNode, BackdropNode, SpecularMap] {
                set(&mut material, field, &t);
            }
            let expected: &[&str] = match kind {
                MaterialKind::Basic | MaterialKind::Lambert | MaterialKind::Phong => {
                    &["envMap (PMREM)", "envNode"]
                }
                MaterialKind::Standard | MaterialKind::Physical => &["envMap"],
                MaterialKind::Normal => &["envMap", "envMap (PMREM)", "envNode", "backdropNode"],
                _ => &["envMap", "envMap (PMREM)", "envNode"],
            };
            assert_eq!(material.unsupported_fields(), expected, "{kind:?}");
        }
    }

    /// The draw-time rule: a Points material's size on a `Sprite`.
    #[test]
    fn draw_rules_need_the_draw() {
        let unlit = SetupContext::default();
        let unsupported = |material: &MeshBasicNodeMaterial, setup: &SetupContext| {
            let table = material.kind.table();
            table
                .draw
                .iter()
                .flat_map(|rule| rule.unsupported(material, setup))
                .collect::<Vec<_>>()
        };

        let on_sprite = context(MaterialKind::Points);
        let mut points = material(MaterialKind::Points);
        assert_eq!(
            unsupported(&points, &on_sprite),
            [
                "sizeAttenuation (PointsNodeMaterial on a Sprite)",
                "size without sizeNode (PointsNodeMaterial on a Sprite)"
            ]
        );
        assert!(unsupported(&points, &unlit).is_empty());
        points.size_attenuation = false;
        points.size_node = Some(float(2.0));
        assert!(unsupported(&points, &on_sprite).is_empty());
    }
}
