//! What happens to numbers closer to zero than the smallest one with all of its digits.

use crate::Scalar;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Denormal {
    /// What the device likes best.
    #[default]
    Any,
    Preserve,
    /// Arithmetic takes them for zero and gives zero in their place. The sign stays.
    Flush,
}

/// The choice for each size of numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Denormals {
    pub f16: Denormal,
    pub f32: Denormal,
    pub f64: Denormal,
}

impl Denormals {
    pub fn of(&self, s: Scalar) -> Denormal {
        match s {
            Scalar::F16 => self.f16,
            Scalar::F32 => self.f32,
            Scalar::F64 => self.f64,
            _ => Denormal::Any,
        }
    }
    /// The sizes in bits for which something is chosen.
    pub fn chosen(&self) -> impl Iterator<Item = (u32, Denormal)> {
        let all = [(16, self.f16), (32, self.f32), (64, self.f64)];
        all.into_iter().filter(|(_, d)| *d != Denormal::Any)
    }
}
