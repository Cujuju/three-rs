//! `BufferAttribute.usage` and `BufferAttribute.gpuType`.

/// The nine `*Usage` constants of three.js' `constants.js`.
///
/// `DynamicDraw` is the only one the renderer reads, as in three.js'
/// `WebGPURenderer`: such an attribute or index is uploaded again on every
/// render, with or without `needsUpdate`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Usage {
    /// `StaticDrawUsage`.
    #[default]
    StaticDraw,
    /// `DynamicDrawUsage`.
    DynamicDraw,
    /// `StreamDrawUsage`.
    StreamDraw,
    /// `StaticReadUsage`.
    StaticRead,
    /// `DynamicReadUsage`.
    DynamicRead,
    /// `StreamReadUsage`.
    StreamRead,
    /// `StaticCopyUsage`.
    StaticCopy,
    /// `DynamicCopyUsage`.
    DynamicCopy,
    /// `StreamCopyUsage`.
    StreamCopy,
}

impl Usage {
    /// The usage with this value in `constants.js`, as JSON stores it.
    pub fn from_number(value: u32) -> Option<Self> {
        Some(match value {
            35040 => Self::StreamDraw,
            35041 => Self::StreamRead,
            35042 => Self::StreamCopy,
            35044 => Self::StaticDraw,
            35045 => Self::StaticRead,
            35046 => Self::StaticCopy,
            35048 => Self::DynamicDraw,
            35049 => Self::DynamicRead,
            35050 => Self::DynamicCopy,
            _ => return None,
        })
    }
}

/// `BufferAttribute.gpuType`. three.js reads it only in its WebGL backend, for
/// integer attributes, so the renderer here does not read it either.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GpuType {
    /// `FloatType`.
    #[default]
    Float,
    /// `IntType`.
    Int,
}

impl GpuType {
    /// The type with this value in `constants.js`, as JSON stores it.
    pub fn from_number(value: u32) -> Option<Self> {
        match value {
            1013 => Some(Self::Int),
            1015 => Some(Self::Float),
            _ => None,
        }
    }
}
