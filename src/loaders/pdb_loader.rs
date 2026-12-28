//! Port of `three.js/examples/jsm/loaders/PDBLoader.js` — Protein Data Bank
//! molecules: a point per atom, coloured by element, and a line per bond.
//!
//! `load()` is synchronous. An atom of an unknown element, and a bond to an atom
//! the file does not declare, throw a `TypeError` in three; here each is an
//! [`Error::Model`]. Columns are counted in characters.

use super::loader::{decode_text, LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::math::{Color, ColorSpace};

use super::js_text::{is_js_whitespace, parse_float, parse_int};

const LOADER: &str = "PDBLoader";
/// The first column of each of a `CONECT` record's bonded atoms, 5 wide.
const BOND_COLUMNS: [usize; 4] = [11, 16, 21, 26];
const SERIAL_WIDTH: usize = 5;

/// One entry of `json.atoms`.
#[derive(Debug, Clone, PartialEq)]
pub struct PdbAtom {
    /// The atom's coordinates.
    pub position: [f64; 3],
    /// The element's CPK colour, sRGB bytes.
    pub color: [u8; 3],
    /// The element symbol, capitalised.
    pub element: String,
}

/// `PDBLoader.parse()`'s return value.
pub struct Pdb {
    /// `position` and `color`, one vertex per atom.
    pub geometry_atoms: BufferGeometry,
    /// `position`, two vertices per bond.
    pub geometry_bonds: BufferGeometry,
    /// `json.atoms`, in file order.
    pub atoms: Vec<PdbAtom>,
}

/// `new PDBLoader()`.
#[derive(Debug, Clone, Default)]
pub struct PdbLoader;

/// `line.slice( start, end )`.
fn columns(line: &str, start: usize, end: usize) -> &str {
    let at = |column: usize| {
        line.char_indices()
            .nth(column)
            .map_or(line.len(), |(byte, _)| byte)
    };
    &line[at(start)..at(end)]
}

fn parse_atom(line: &str) -> Result<PdbAtom, Error> {
    let element = |start, end| {
        columns(line, start, end)
            .trim_matches(is_js_whitespace)
            .to_lowercase()
    };
    let mut e = element(76, 78);
    if e.is_empty() {
        e = element(12, 14);
    }
    let &(_, color) = CPK
        .iter()
        .find(|(symbol, _)| *symbol == e)
        .ok_or_else(|| Error::model(LOADER, format!("Unknown element \"{e}\"")))?;
    Ok(PdbAtom {
        position: [
            parse_float(columns(line, 30, 37)),
            parse_float(columns(line, 38, 45)),
            parse_float(columns(line, 46, 53)),
        ],
        color,
        // `CPK`'s keys are ASCII.
        element: e[..1].to_uppercase() + &e[1..],
    })
}

impl ConfigureLoader for PdbLoader {
    type Output = Pdb;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Pdb, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| {
            self.parse(&decode_text(bytes))
        })
    }
}

impl PdbLoader {
    /// `new PDBLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Pdb, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> Result<Pdb, Error> {
        let mut atoms = Vec::new();
        // `_atomMap`, by serial number; the last atom to use one wins. A NaN
        // serial is a key like any other in JavaScript, hence the bits.
        let mut atom_map: HashMap<u64, usize> = HashMap::new();
        let mut bonds: Vec<[f64; 2]> = Vec::new();
        let mut bonded = HashSet::new();

        for line in text.split('\n') {
            if columns(line, 0, 4) == "ATOM" || columns(line, 0, 6) == "HETATM" {
                let serial = parse_int(columns(line, 6, 11));
                atom_map.insert(serial.to_bits(), atoms.len());
                atoms.push(parse_atom(line)?);
            } else if columns(line, 0, 6) == "CONECT" {
                let start = parse_int(columns(line, 6, 11));
                for column in BOND_COLUMNS {
                    let end = parse_int(columns(line, column, column + SERIAL_WIDTH));
                    if end == 0.0 || end.is_nan() {
                        continue;
                    }
                    // Almost all PDBs have just normal bonds appearing
                    // multiple times instead of being double/triple bonds
                    let key = (start.min(end).to_bits(), start.max(end).to_bits());
                    if bonded.insert(key) {
                        bonds.push([start, end]);
                    }
                }
            }
        }

        // atoms
        let mut vertices_atoms = Vec::with_capacity(atoms.len() * 3);
        let mut colors_atoms = Vec::with_capacity(atoms.len() * 3);
        for atom in &atoms {
            vertices_atoms.extend(atom.position.map(|v| v as f32));
            let [r, g, b] = atom.color.map(|c| f64::from(c) / 255.0);
            let mut c = Color::default();
            c.set_rgb(r, g, b, ColorSpace::Srgb);
            colors_atoms.extend([c.r, c.g, c.b].map(|v| v as f32));
        }

        // bonds
        let mut vertices_bonds = Vec::with_capacity(bonds.len() * 6);
        for serial in bonds.into_iter().flatten() {
            let &atom = atom_map.get(&serial.to_bits()).ok_or_else(|| {
                Error::model(LOADER, format!("A bond refers to missing atom {serial}"))
            })?;
            vertices_bonds.extend(atoms[atom].position.map(|v| v as f32));
        }

        // build geometry
        let mut geometry_atoms = BufferGeometry::new();
        geometry_atoms.set_attribute("position", BufferAttribute::new(vertices_atoms, 3));
        geometry_atoms.set_attribute("color", BufferAttribute::new(colors_atoms, 3));
        let mut geometry_bonds = BufferGeometry::new();
        geometry_bonds.set_attribute("position", BufferAttribute::new(vertices_bonds, 3));

        Ok(Pdb {
            geometry_atoms,
            geometry_bonds,
            atoms,
        })
    }
}

/// `CPK`: the conventional element colours.
#[rustfmt::skip]
const CPK: [(&str, [u8; 3]); 118] = [
    ("h", [255, 255, 255]),
    ("he", [217, 255, 255]),
    ("li", [204, 128, 255]),
    ("be", [194, 255, 0]),
    ("b", [255, 181, 181]),
    ("c", [144, 144, 144]),
    ("n", [48, 80, 248]),
    ("o", [255, 13, 13]),
    ("f", [144, 224, 80]),
    ("ne", [179, 227, 245]),
    ("na", [171, 92, 242]),
    ("mg", [138, 255, 0]),
    ("al", [191, 166, 166]),
    ("si", [240, 200, 160]),
    ("p", [255, 128, 0]),
    ("s", [255, 255, 48]),
    ("cl", [31, 240, 31]),
    ("ar", [128, 209, 227]),
    ("k", [143, 64, 212]),
    ("ca", [61, 255, 0]),
    ("sc", [230, 230, 230]),
    ("ti", [191, 194, 199]),
    ("v", [166, 166, 171]),
    ("cr", [138, 153, 199]),
    ("mn", [156, 122, 199]),
    ("fe", [224, 102, 51]),
    ("co", [240, 144, 160]),
    ("ni", [80, 208, 80]),
    ("cu", [200, 128, 51]),
    ("zn", [125, 128, 176]),
    ("ga", [194, 143, 143]),
    ("ge", [102, 143, 143]),
    ("as", [189, 128, 227]),
    ("se", [255, 161, 0]),
    ("br", [166, 41, 41]),
    ("kr", [92, 184, 209]),
    ("rb", [112, 46, 176]),
    ("sr", [0, 255, 0]),
    ("y", [148, 255, 255]),
    ("zr", [148, 224, 224]),
    ("nb", [115, 194, 201]),
    ("mo", [84, 181, 181]),
    ("tc", [59, 158, 158]),
    ("ru", [36, 143, 143]),
    ("rh", [10, 125, 140]),
    ("pd", [0, 105, 133]),
    ("ag", [192, 192, 192]),
    ("cd", [255, 217, 143]),
    ("in", [166, 117, 115]),
    ("sn", [102, 128, 128]),
    ("sb", [158, 99, 181]),
    ("te", [212, 122, 0]),
    ("i", [148, 0, 148]),
    ("xe", [66, 158, 176]),
    ("cs", [87, 23, 143]),
    ("ba", [0, 201, 0]),
    ("la", [112, 212, 255]),
    ("ce", [255, 255, 199]),
    ("pr", [217, 255, 199]),
    ("nd", [199, 255, 199]),
    ("pm", [163, 255, 199]),
    ("sm", [143, 255, 199]),
    ("eu", [97, 255, 199]),
    ("gd", [69, 255, 199]),
    ("tb", [48, 255, 199]),
    ("dy", [31, 255, 199]),
    ("ho", [0, 255, 156]),
    ("er", [0, 230, 117]),
    ("tm", [0, 212, 82]),
    ("yb", [0, 191, 56]),
    ("lu", [0, 171, 36]),
    ("hf", [77, 194, 255]),
    ("ta", [77, 166, 255]),
    ("w", [33, 148, 214]),
    ("re", [38, 125, 171]),
    ("os", [38, 102, 150]),
    ("ir", [23, 84, 135]),
    ("pt", [208, 208, 224]),
    ("au", [255, 209, 35]),
    ("hg", [184, 184, 208]),
    ("tl", [166, 84, 77]),
    ("pb", [87, 89, 97]),
    ("bi", [158, 79, 181]),
    ("po", [171, 92, 0]),
    ("at", [117, 79, 69]),
    ("rn", [66, 130, 150]),
    ("fr", [66, 0, 102]),
    ("ra", [0, 125, 0]),
    ("ac", [112, 171, 250]),
    ("th", [0, 186, 255]),
    ("pa", [0, 161, 255]),
    ("u", [0, 143, 255]),
    ("np", [0, 128, 255]),
    ("pu", [0, 107, 255]),
    ("am", [84, 92, 242]),
    ("cm", [120, 92, 227]),
    ("bk", [138, 79, 227]),
    ("cf", [161, 54, 212]),
    ("es", [179, 31, 212]),
    ("fm", [179, 31, 186]),
    ("md", [179, 13, 166]),
    ("no", [189, 13, 135]),
    ("lr", [199, 0, 102]),
    ("rf", [204, 0, 89]),
    ("db", [209, 0, 79]),
    ("sg", [217, 0, 69]),
    ("bh", [224, 0, 56]),
    ("hs", [230, 0, 46]),
    ("mt", [235, 0, 38]),
    ("ds", [235, 0, 38]),
    ("rg", [235, 0, 38]),
    ("cn", [235, 0, 38]),
    ("uut", [235, 0, 38]),
    ("uuq", [235, 0, 38]),
    ("uup", [235, 0, 38]),
    ("uuh", [235, 0, 38]),
    ("uus", [235, 0, 38]),
    ("uuo", [235, 0, 38]),
];
