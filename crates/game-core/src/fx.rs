//! Fixed-point numbers (PLAN.md §3.2).
//!
//! The GBA has no floating-point hardware, and floats can also round slightly
//! differently between platforms. So positions and speeds are stored as
//! integers counting 1/256ths of a pixel ("24.8 format": 24 integer bits, 8
//! fraction bits, in an `i32`).
//!
//! Example: `Fx::from_raw(320)` is 320/256 = 1.25 pixels.

use core::fmt;
use core::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// A 24.8 fixed-point number. All arithmetic saturates instead of
/// overflowing, so it never panics (§3.11).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Fx(i32);

impl Fx {
    /// Number of fraction bits.
    pub const FRAC_BITS: u32 = 8;
    /// 0.0
    pub const ZERO: Fx = Fx(0);
    /// 1.0
    pub const ONE: Fx = Fx(1 << Self::FRAC_BITS);

    /// From a whole number (e.g. pixels).
    pub const fn from_int(i: i32) -> Fx {
        Fx(i.saturating_mul(1 << Self::FRAC_BITS))
    }

    /// From the raw representation (units of 1/256).
    pub const fn from_raw(raw: i32) -> Fx {
        Fx(raw)
    }

    /// The raw representation (units of 1/256).
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// Largest whole number ≤ self. An arithmetic right shift rounds towards
    /// minus infinity, so this is correct for negative values too.
    pub const fn floor(self) -> i32 {
        self.0 >> Self::FRAC_BITS
    }

    /// The fractional part in 1/256ths (always 0..=255).
    pub const fn frac(self) -> i32 {
        self.0 & ((1 << Self::FRAC_BITS) - 1)
    }

    /// Multiply by a whole number.
    pub const fn mul_int(self, n: i32) -> Fx {
        Fx(self.0.saturating_mul(n))
    }

    /// Multiply two fixed-point values. Uses a 64-bit intermediate so the
    /// product can't overflow before shifting back down.
    pub const fn mul(self, other: Fx) -> Fx {
        let wide = (self.0 as i64 * other.0 as i64) >> Self::FRAC_BITS;
        Fx(clamp_i64(wide))
    }

    /// Absolute value (saturating at `i32::MAX`).
    pub const fn abs(self) -> Fx {
        Fx(self.0.saturating_abs())
    }
}

const fn clamp_i64(v: i64) -> i32 {
    if v > i32::MAX as i64 {
        i32::MAX
    } else if v < i32::MIN as i64 {
        i32::MIN
    } else {
        v as i32
    }
}

// Operator overloading: these `impl`s let us write `a + b` for `Fx` values.
impl Add for Fx {
    type Output = Fx;
    fn add(self, rhs: Fx) -> Fx {
        Fx(self.0.saturating_add(rhs.0))
    }
}

impl Sub for Fx {
    type Output = Fx;
    fn sub(self, rhs: Fx) -> Fx {
        Fx(self.0.saturating_sub(rhs.0))
    }
}

impl Neg for Fx {
    type Output = Fx;
    fn neg(self) -> Fx {
        Fx(self.0.saturating_neg())
    }
}

impl AddAssign for Fx {
    fn add_assign(&mut self, rhs: Fx) {
        *self = *self + rhs;
    }
}

impl SubAssign for Fx {
    fn sub_assign(&mut self, rhs: Fx) {
        *self = *self - rhs;
    }
}

/// Prints as a decimal with 3 places, e.g. `1.250`, using only integer maths.
impl fmt::Display for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let a = self.abs();
        // frac * 1000 / 256, rounded, done with a shift instead of a divide.
        let thousandths = (a.frac() * 1000 + 128) >> Self::FRAC_BITS;
        write!(f, "{sign}{}.{thousandths:03}", a.floor())
    }
}

impl fmt::Debug for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fx({self} raw={})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::format;

    #[test]
    fn int_round_trip_and_floor() {
        assert_eq!(Fx::from_int(5).floor(), 5);
        assert_eq!(Fx::from_raw(5 * 256 + 255).floor(), 5);
        // Floor rounds down, also for negatives: -0.5 -> -1.
        assert_eq!(Fx::from_raw(-128).floor(), -1);
        assert_eq!(Fx::from_raw(-128).frac(), 128);
    }

    #[test]
    fn arithmetic() {
        let a = Fx::from_raw(320); // 1.25
        let b = Fx::from_int(2);
        assert_eq!((a + b).raw(), 320 + 512);
        assert_eq!((a - b).raw(), 320 - 512);
        assert_eq!(a.mul(b).raw(), 640);
        assert_eq!(a.mul_int(3).raw(), 960);
        assert_eq!((-a).raw(), -320);
    }

    #[test]
    fn saturates_instead_of_overflowing() {
        let big = Fx::from_raw(i32::MAX);
        assert_eq!((big + Fx::ONE).raw(), i32::MAX);
        assert_eq!(big.mul(big).raw(), i32::MAX);
        assert_eq!(Fx::from_raw(i32::MIN).abs().raw(), i32::MAX);
    }

    #[test]
    fn display() {
        assert_eq!(format!("{}", Fx::from_raw(320)), "1.250");
        assert_eq!(format!("{}", Fx::from_raw(-128)), "-0.500");
        assert_eq!(format!("{}", Fx::ZERO), "0.000");
    }
}
