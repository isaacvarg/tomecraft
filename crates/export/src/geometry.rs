//! Rectangles and PDF transformation matrices.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        Rect { x: x0, y: y0, w: (x1 - x0).max(0.0), h: (y1 - y0).max(0.0) }
    }
}

/// A PDF matrix `[a b c d e f]`: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix(pub [f32; 6]);

impl Matrix {
    pub fn translate(x: f32, y: f32) -> Self {
        Matrix([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn scale(s: f32) -> Self {
        Matrix([s, 0.0, 0.0, s, 0.0, 0.0])
    }

    /// This transformation followed by `next`.
    pub fn then(self, next: Matrix) -> Matrix {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = next.0;
        Matrix([
            a * a2 + b * c2,
            a * b2 + b * d2,
            c * a2 + d * c2,
            c * b2 + d * d2,
            e * a2 + f * c2 + e2,
            e * b2 + f * d2 + f2,
        ])
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn apply(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s: Vec<String> = self.0.iter().map(|v| num(*v)).collect();
        f.write_str(&s.join(" "))
    }
}

/// A number as PDF content-stream text: at most 4 decimals, no trailing zeros.
pub fn num(v: f32) -> String {
    let v = if v.abs() < 0.00005 { 0.0 } else { v };
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn then_applies_left_to_right() {
        let m = Matrix::translate(10.0, 0.0).then(Matrix::scale(2.0));
        assert_eq!(m.apply((1.0, 1.0)), (22.0, 2.0));
        let m = Matrix::scale(2.0).then(Matrix::translate(10.0, 0.0));
        assert_eq!(m.apply((1.0, 1.0)), (12.0, 2.0));
    }

    #[test]
    fn numbers_are_compact() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(-0.00001), "0");
        assert_eq!(num(12.34567), "12.3457");
    }

    #[test]
    fn intersect_clips_to_the_overlap() {
        let a = Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        let b = Rect { x: 5.0, y: -5.0, w: 10.0, h: 10.0 };
        assert_eq!(a.intersect(&b), Rect { x: 5.0, y: 0.0, w: 5.0, h: 5.0 });
    }
}
