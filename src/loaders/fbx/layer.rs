//! The `LayerElement…` nodes of a geometry: values, and how they map to its
//! corners.

use std::borrow::Cow;

use super::tree::{error, Node};
use super::unsupported;
use crate::error::Error;
use crate::math::srgb_to_linear;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mapping {
    ByPolygonVertex,
    ByPolygon,
    ByVertex,
    AllSame,
}

/// A corner of a polygon, in the three ways a layer can count it.
#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub polygon_vertex: usize,
    pub polygon: usize,
    pub vertex: f64,
}

/// `infoObject`.
pub(super) struct Layer<'a> {
    data_size: usize,
    buffer: Cow<'a, [f64]>,
    indices: Cow<'a, [f64]>,
    mapping: Mapping,
    index_to_direct: bool,
}

/// `array[ index ]`: undefined for what is not an index into it.
pub(super) fn at(array: &[f64], index: f64) -> Option<f64> {
    let whole = index >= 0.0 && index.fract() == 0.0;
    whole.then(|| array.get(index as usize).copied())?
}

/// `dataArray`, which three shares between all layers: a corner without data
/// reads whatever the last one left.
#[derive(Default)]
pub(super) struct Shared([Option<f64>; 4]);

impl Shared {
    /// `getData( polygonVertexIndex, polygonIndex, vertexIndex, layer )`.
    pub fn read(&mut self, corner: Corner, layer: &Layer) -> [Option<f64>; 4] {
        let mut index = match layer.mapping {
            Mapping::ByPolygonVertex => Some(corner.polygon_vertex as f64),
            Mapping::ByPolygon => Some(corner.polygon as f64),
            Mapping::ByVertex => Some(corner.vertex),
            Mapping::AllSame => layer.indices.first().copied(),
        };
        if layer.index_to_direct {
            index = index.and_then(|index| at(&layer.indices, index));
        }
        if let Some(index) = index.filter(|index| !index.is_nan()) {
            let from = index * layer.data_size as f64;
            for (i, value) in self.0.iter_mut().take(layer.data_size).enumerate() {
                *value = at(&layer.buffer, from + i as f64);
            }
        }
        self.0
    }
}

impl<'a> Layer<'a> {
    fn new(
        node: &'a Node,
        data_size: usize,
        buffer: &'a [f64],
        index_keys: &[&str],
    ) -> Result<Self, Error> {
        let index_to_direct = node.text("ReferenceInformationType") == Some("IndexToDirect");
        let mapping = match node.text("MappingInformationType") {
            Some("ByPolygonVertex") => Mapping::ByPolygonVertex,
            Some("ByPolygon") => Mapping::ByPolygon,
            Some("ByVertice") => Mapping::ByVertex,
            // The one index is in the index array, which only these have.
            Some("AllSame") if index_to_direct => Mapping::AllSame,
            other => {
                let other = other.unwrap_or("undefined");
                return Err(unsupported(format!("a layer mapped {other}")));
            }
        };
        let mut indices: &[f64] = &[];
        if index_to_direct {
            if let Some(key) = index_keys.iter().find(|key| node.has(key)) {
                indices = node.numbers(key)?;
            }
        }
        Ok(Self {
            data_size,
            buffer: buffer.into(),
            indices: indices.into(),
            mapping,
            index_to_direct,
        })
    }

    /// `parseNormals( NormalNode )`.
    pub fn normals(node: &'a Node) -> Result<Self, Error> {
        let buffer = node.numbers("Normals")?;
        Self::new(node, 3, buffer, &["NormalIndex", "NormalsIndex"])
    }

    /// `parseUVs( UVNode )`.
    pub fn uvs(node: &'a Node) -> Result<Self, Error> {
        let layer = Self::new(node, 2, node.numbers("UV")?, &["UVIndex"])?;
        layer.with_index(node, "UVIndex")
    }

    /// `parseVertexColors( ColorNode )`.
    pub fn colors(node: &'a Node) -> Result<Self, Error> {
        let layer = Self::new(node, 4, node.numbers("Colors")?, &["ColorIndex"])?;
        let mut layer = layer.with_index(node, "ColorIndex")?;
        for color in layer.buffer.to_mut().chunks_mut(layer.data_size) {
            for channel in color.iter_mut().take(3) {
                *channel = srgb_to_linear(*channel);
            }
        }
        Ok(layer)
    }

    /// These layers cannot do without the index they refer to.
    fn with_index(self, node: &Node, key: &str) -> Result<Self, Error> {
        if self.index_to_direct && !node.has(key) {
            return Err(error(format!("{key} is missing")));
        }
        Ok(self)
    }

    /// `parseMaterialIndices( MaterialNode )`.
    pub fn materials(node: &'a Node) -> Result<Self, Error> {
        if matches!(
            node.text("MappingInformationType"),
            Some("NoMappingInformation" | "AllSame")
        ) {
            return Ok(Self {
                data_size: 1,
                buffer: vec![0.0].into(),
                indices: vec![0.0].into(),
                mapping: Mapping::AllSame,
                index_to_direct: false,
            });
        }
        let buffer = node.numbers("Materials")?;
        // The materials are indices already, so the index is the identity.
        let indices: Vec<f64> = (0..buffer.len()).map(|i| i as f64).collect();
        Ok(Self {
            indices: indices.into(),
            ..Self::new(node, 1, buffer, &[])?
        })
    }

    pub fn is_all_same(&self) -> bool {
        self.mapping == Mapping::AllSame
    }
}
