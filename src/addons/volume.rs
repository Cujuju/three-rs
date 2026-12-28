//! Port of `three.js/examples/jsm/misc/Volume.js` — a 3D scalar field, as
//! [`NrrdLoader`](crate::loaders::NrrdLoader) returns it.
//!
//! Not ported: `extractSlice()`, `sliceList` and `repaintAllSlices()`, which
//! need `VolumeSlice`.

use crate::error::Error;
use crate::math::{Matrix4, Vector3};

/// The typed array behind `volume.data`.
#[derive(Debug, Clone, PartialEq)]
pub enum VolumeData {
    /// `Uint8Array`
    U8(Vec<u8>),
    /// `Int8Array`
    I8(Vec<i8>),
    /// `Uint16Array`
    U16(Vec<u16>),
    /// `Int16Array`
    I16(Vec<i16>),
    /// `Uint32Array`
    U32(Vec<u32>),
    /// `Int32Array`
    I32(Vec<i32>),
    /// `Float32Array`
    F32(Vec<f32>),
    /// `Float64Array`
    F64(Vec<f64>),
}

/// Runs `$body` with `$array` bound to the `Vec` of whichever variant.
macro_rules! each_array {
    ($data:expr, $array:ident => $body:expr) => {
        match $data {
            VolumeData::U8($array) => $body,
            VolumeData::I8($array) => $body,
            VolumeData::U16($array) => $body,
            VolumeData::I16($array) => $body,
            VolumeData::U32($array) => $body,
            VolumeData::I32($array) => $body,
            VolumeData::F32($array) => $body,
            VolumeData::F64($array) => $body,
        }
    };
}

/// Convert each typed array element to the Number seen by the loader.
fn number(value: impl Into<f64>) -> f64 {
    value.into()
}

/// ECMAScript's `ToInt32`, whose low bits are every integer array's store.
fn to_int32(value: f64) -> i32 {
    const MODULUS: f64 = 4_294_967_296.0;
    if value.is_finite() {
        value.trunc().rem_euclid(MODULUS) as u32 as i32
    } else {
        0
    }
}

impl VolumeData {
    /// `data.length`.
    pub fn len(&self) -> usize {
        each_array!(self, array => array.len())
    }

    /// Whether there are no voxels.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `data[ index ]`, `None` where that is `undefined`.
    pub fn get(&self, index: usize) -> Option<f64> {
        each_array!(self, array => array.get(index).copied().map(number))
    }

    /// `data[ index ] = value`, converted and dropped out of range as a typed
    /// array does.
    pub fn set(&mut self, index: usize, value: f64) {
        macro_rules! store {
            ($array:expr, $value:expr) => {
                if let Some(slot) = $array.get_mut(index) {
                    *slot = $value;
                }
            };
        }
        match self {
            Self::U8(array) => store!(array, to_int32(value) as u8),
            Self::I8(array) => store!(array, to_int32(value) as i8),
            Self::U16(array) => store!(array, to_int32(value) as u16),
            Self::I16(array) => store!(array, to_int32(value) as i16),
            Self::U32(array) => store!(array, to_int32(value) as u32),
            Self::I32(array) => store!(array, to_int32(value)),
            Self::F32(array) => store!(array, value as f32),
            Self::F64(array) => store!(array, value),
        }
    }
}

/// One of the axes `axisOrder` and the slicing methods name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeAxis {
    /// `'x'`
    X,
    /// `'y'`
    Y,
    /// `'z'`
    Z,
}

/// `new Volume()`.
#[derive(Debug, Clone)]
pub struct Volume {
    /// `volume.xLength`.
    pub x_length: usize,
    /// `volume.yLength`.
    pub y_length: usize,
    /// `volume.zLength`.
    pub z_length: usize,
    /// `volume.axisOrder`.
    pub axis_order: [VolumeAxis; 3],
    /// `volume.data`, x fastest.
    pub data: VolumeData,
    /// `volume.spacing`: a voxel's size along each axis.
    pub spacing: [f64; 3],
    /// `volume.offset`.
    pub offset: [f64; 3],
    /// `volume.matrix`: IJK to RAS.
    pub matrix: Matrix4,
    /// `volume.inverseMatrix`.
    pub inverse_matrix: Matrix4,
    /// `volume.lowerThreshold`: voxels below it are not drawn.
    pub lower_threshold: f64,
    /// `volume.upperThreshold`: voxels above it are not drawn.
    pub upper_threshold: f64,
    /// `volume.windowLow`: the value drawn black.
    pub window_low: f64,
    /// `volume.windowHigh`: the value drawn white.
    pub window_high: f64,
    /// `volume.segmentation`.
    pub segmentation: bool,
    /// `volume.RASDimensions`.
    pub ras_dimensions: [f64; 3],
    /// `volume.min`, set by [`compute_min_max`](Self::compute_min_max).
    pub min: f64,
    /// `volume.max`, set by [`compute_min_max`](Self::compute_min_max).
    pub max: f64,
}

/// `extractPerpendicularPlane()`'s return value.
#[derive(Debug, Clone)]
pub struct VolumePlane {
    /// `iLength`: the plane's width in voxels.
    pub i_length: usize,
    /// `jLength`: the plane's height in voxels.
    pub j_length: usize,
    /// `matrix`: places the plane in RAS space.
    pub matrix: Matrix4,
    /// `planeWidth`, in RAS units.
    pub plane_width: f64,
    /// `planeHeight`, in RAS units.
    pub plane_height: f64,
    /// Per volume axis: what its index follows and whether it is reversed.
    access: [(Follows, bool); 3],
    lengths: [usize; 3],
}

/// What supplies the index along one volume axis.
#[derive(Debug, Clone, Copy)]
enum Follows {
    I,
    J,
    Slice(f64),
}

impl VolumePlane {
    /// `sliceAccess( i, j )`: the signed offset, which can lie outside the volume.
    pub fn slice_access(&self, i: usize, j: usize) -> f64 {
        let index = [0, 1, 2].map(|axis| {
            let (follows, reversed) = self.access[axis];
            let at = match follows {
                Follows::I => i as f64,
                Follows::J => j as f64,
                Follows::Slice(index) => index,
            };
            if reversed {
                self.lengths[axis] as f64 - 1.0 - at
            } else {
                at
            }
        });
        let [x, y, _] = self.lengths.map(|length| length as f64);
        index[2] * x * y + index[1] * x + index[0]
    }
}

impl Volume {
    /// `new Volume( xLength, yLength, zLength, type, arrayBuffer )`.
    pub fn new(
        x_length: usize,
        y_length: usize,
        z_length: usize,
        data: VolumeData,
    ) -> Result<Self, Error> {
        let voxels = x_length
            .checked_mul(y_length)
            .and_then(|n| n.checked_mul(z_length));
        if voxels != Some(data.len()) {
            return Err(Error::model(
                "Volume",
                "lengths are not matching arrayBuffer size.",
            ));
        }
        Ok(Self::unchecked([x_length, y_length, z_length], data))
    }

    /// `new Volume()` with its fields assigned after, as `NRRDLoader` does:
    /// the data may be longer or shorter than the dimensions say.
    pub(crate) fn unchecked([x_length, y_length, z_length]: [usize; 3], data: VolumeData) -> Self {
        Self {
            x_length,
            y_length,
            z_length,
            axis_order: [VolumeAxis::X, VolumeAxis::Y, VolumeAxis::Z],
            data,
            spacing: [1.0; 3],
            offset: [0.0; 3],
            matrix: Matrix4::default(),
            inverse_matrix: Matrix4::default(),
            lower_threshold: f64::NEG_INFINITY,
            upper_threshold: f64::INFINITY,
            window_low: f64::NEG_INFINITY,
            window_high: f64::INFINITY,
            segmentation: false,
            ras_dimensions: [f64::NAN; 3],
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        }
    }

    /// `volume.getData( i, j, k )`.
    pub fn get_data(&self, i: usize, j: usize, k: usize) -> Option<f64> {
        self.data.get(self.access(i, j, k))
    }

    /// `volume.access( i, j, k )`.
    pub fn access(&self, i: usize, j: usize, k: usize) -> usize {
        k * self.x_length * self.y_length + j * self.x_length + i
    }

    /// `volume.reverseAccess( index )`.
    pub fn reverse_access(&self, index: usize) -> [usize; 3] {
        let plane = self.x_length * self.y_length;
        let in_plane = index % plane;
        [
            in_plane % self.x_length,
            in_plane / self.x_length,
            index / plane,
        ]
    }

    /// `volume.map( functionToMap )`: called with each value and its index.
    pub fn map(&mut self, mut function: impl FnMut(f64, usize) -> f64) -> &mut Self {
        for index in 0..self.data.len() {
            if let Some(value) = self.data.get(index) {
                self.data.set(index, function(value, index));
            }
        }
        self
    }

    /// `volume.computeMinMax()`: the range of the values that are not NaN.
    pub fn compute_min_max(&mut self) -> [f64; 2] {
        let (min, max) = each_array!(&self.data, array => {
            array.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), &v| {
                let value = number(v);
                (min.min(value), max.max(value))
            })
        });
        (self.min, self.max) = (min, max);
        [min, max]
    }

    /// `volume.extractPerpendicularPlane( axis, RASIndex )`: the slice of the
    /// volume perpendicular to `axis`. Fails where three throws because the
    /// volume's axes line up with none of RAS space's.
    pub fn extract_perpendicular_plane(
        &self,
        axis: VolumeAxis,
        ras_index: f64,
    ) -> Result<VolumePlane, Error> {
        use std::f64::consts::FRAC_PI_2;

        let spacing = |axis: VolumeAxis| {
            let index = self.axis_order.iter().position(|&a| a == axis);
            index.map_or(f64::NAN, |i| self.spacing[i])
        };
        let position = |dimension: usize| ras_index - (self.ras_dimensions[dimension] - 1.0) / 2.0;

        let mut matrix = Matrix4::default();
        let (mut normal, mut first, mut second, first_axis, second_axis, at) = match axis {
            VolumeAxis::X => {
                matrix.make_rotation_y(FRAC_PI_2);
                (
                    Vector3::new(1.0, 0.0, 0.0),
                    Vector3::new(0.0, 0.0, -1.0),
                    Vector3::new(0.0, -1.0, 0.0),
                    VolumeAxis::Z,
                    VolumeAxis::Y,
                    Vector3::new(position(0), 0.0, 0.0),
                )
            }
            VolumeAxis::Y => {
                matrix.make_rotation_x(-FRAC_PI_2);
                (
                    Vector3::new(0.0, 1.0, 0.0),
                    Vector3::new(1.0, 0.0, 0.0),
                    Vector3::new(0.0, 0.0, 1.0),
                    VolumeAxis::X,
                    VolumeAxis::Z,
                    Vector3::new(0.0, position(1), 0.0),
                )
            }
            VolumeAxis::Z => (
                Vector3::new(0.0, 0.0, 1.0),
                Vector3::new(1.0, 0.0, 0.0),
                Vector3::new(0.0, -1.0, 0.0),
                VolumeAxis::X,
                VolumeAxis::Y,
                Vector3::new(0.0, 0.0, position(2)),
            ),
        };
        matrix.set_position(at.x, at.y, at.z);
        let mut ijk_index = normal;
        ijk_index.multiply_scalar(ras_index);

        if !self.segmentation {
            for direction in [&mut first, &mut second, &mut normal] {
                direction.apply_matrix4(&self.inverse_matrix).normalize();
            }
        }

        let lengths = [self.x_length, self.y_length, self.z_length];
        let [x, y, z] = lengths.map(|length| length as f64);
        let dimensions = Vector3::new(x, y, z);
        let i_length = first.dot(&dimensions).abs().floor();
        let j_length = second.dot(&dimensions).abs().floor();

        // `Math.round`
        let along = ijk_index.apply_matrix4(&self.inverse_matrix).dot(&normal);
        let slice = (along + 0.5).floor().abs();

        let directions = [
            (first, Follows::I),
            (second, Follows::J),
            (normal, Follows::Slice(slice)),
        ];
        let mut access = [(Follows::I, false); 3];
        for (i, access) in access.iter_mut().enumerate() {
            // How closely a direction must follow the axis.
            const ALIGNED: f64 = 0.9;
            let component = |v: &Vector3| [v.x, v.y, v.z][i];
            let (direction, follows) = directions
                .iter()
                .find(|(direction, _)| component(direction).abs() > ALIGNED)
                .ok_or_else(|| Error::model("Volume", "The volume is not aligned with its axes"))?;
            *access = (*follows, component(direction) <= 0.0);
        }

        Ok(VolumePlane {
            i_length: i_length as usize,
            j_length: j_length as usize,
            matrix,
            plane_width: (i_length * spacing(first_axis)).abs(),
            plane_height: (j_length * spacing(second_axis)).abs(),
            access,
            lengths,
        })
    }
}
