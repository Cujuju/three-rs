//! `NURBSCurve.getPoint()` and the part of `NURBSUtils` it needs.

use crate::math::{Vector3, Vector4};

/// `new NURBSCurve( degree, knots, controlPoints, startKnot, endKnot )`.
pub(super) struct NurbsCurve<'a> {
    pub degree: usize,
    pub knots: &'a [f64],
    pub control_points: Vec<Vector4>,
    /// The first and last knot drawn; `None` for the ends of `knots`.
    pub range: Option<(usize, usize)>,
}

impl NurbsCurve<'_> {
    /// A knot past either end is undefined in three.
    fn knot(&self, index: usize) -> f64 {
        self.knots.get(index).copied().unwrap_or(f64::NAN)
    }

    /// `findSpan( p, u, U )`.
    fn find_span(&self, u: f64) -> usize {
        let last = self.knots.len() - self.degree - 1;
        if u >= self.knot(last) {
            return last - 1;
        }
        if u <= self.knot(self.degree) {
            return self.degree;
        }
        let (mut low, mut high) = (self.degree, last);
        let mut mid = usize::midpoint(low, high);
        while u < self.knot(mid) || u >= self.knot(mid + 1) {
            if u < self.knot(mid) {
                high = mid;
            } else {
                low = mid;
            }
            let next = usize::midpoint(low, high);
            // Only knots out of order get here, where three never returns.
            if next == mid {
                break;
            }
            mid = next;
        }
        mid
    }

    /// `calcBasisFunctions( span, u, p, U )`.
    fn basis_functions(&self, span: usize, u: f64) -> Vec<f64> {
        let mut basis = vec![0.0; self.degree + 1];
        basis[0] = 1.0;
        for j in 1..=self.degree {
            let mut saved = 0.0;
            for (r, value) in basis.iter_mut().take(j).enumerate() {
                let right = self.knot(span + r + 1) - u;
                let left = u - self.knot((span + 1 + r).wrapping_sub(j));
                let temp = *value / (right + left);
                *value = saved + right * temp;
                saved = left * temp;
            }
            basis[j] = saved;
        }
        basis
    }

    /// `getPoint( t )`: `None` where a control point is missing.
    fn point(&self, t: f64) -> Option<Vector3> {
        let (start, end) = self.range.unwrap_or((0, self.knots.len() - 1));
        let (start, end) = (self.knot(start), self.knot(end));
        let u = start + t * (end - start);
        let span = self.find_span(u);
        let mut sum = Vector4::new(0.0, 0.0, 0.0, 0.0);
        for (j, basis) in self.basis_functions(span, u).into_iter().enumerate() {
            let index = (span + j).checked_sub(self.degree)?;
            let point = self.control_points.get(index)?;
            let weight = point.w * basis;
            sum.x += point.x * weight;
            sum.y += point.y * weight;
            sum.z += point.z * weight;
            sum.w += weight;
        }
        if sum.w != 1.0 {
            sum.divide_scalar(sum.w);
        }
        Some(Vector3::new(sum.x, sum.y, sum.z))
    }

    /// `getPoints( divisions )`; `None` where three throws.
    pub fn points(&self, divisions: usize) -> Option<Vec<Vector3>> {
        // A span needs a knot on each side of `degree` others.
        if self.knots.len() < self.degree + 2 || divisions == 0 {
            return None;
        }
        (0..=divisions)
            .map(|i| self.point(i as f64 / divisions as f64))
            .collect()
    }
}
