//! Platform-free geometry: a rectangle in physical pixels and the fractions a snap uses.

/// A rectangle in physical pixels, in the same shape as Win32's `RECT`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub left: i32,
    /// Top edge.
    pub top: i32,
    /// Right edge.
    pub right: i32,
    /// Bottom edge.
    pub bottom: i32,
}

impl Rect {
    /// A rectangle from its edges.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// A rectangle from its origin and size.
    pub const fn from_origin_size(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self::new(x, y, x + width, y + height)
    }

    /// Its width, never below zero.
    pub const fn width(&self) -> i32 {
        let width = self.right - self.left;
        if width < 0 { 0 } else { width }
    }

    /// Its height, never below zero.
    pub const fn height(&self) -> i32 {
        let height = self.bottom - self.top;
        if height < 0 { 0 } else { height }
    }

    /// Whether it has no area.
    pub const fn is_empty(&self) -> bool {
        self.width() == 0 || self.height() == 0
    }

    /// Whether a point lies inside it, edges included.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// The rectangle shrunk by `by` pixels on every side.
    pub fn inset(&self, by: i32) -> Self {
        Self::new(
            self.left + by,
            self.top + by,
            self.right - by,
            self.bottom - by,
        )
    }

    /// The part of it between two fractions of its width and height, each 0 to 1.
    pub fn fraction(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        let (w, h) = (self.width() as f32, self.height() as f32);
        Self::new(
            self.left + (x0 * w).round() as i32,
            self.top + (y0 * h).round() as i32,
            self.left + (x1 * w).round() as i32,
            self.top + (y1 * h).round() as i32,
        )
    }

    /// The half on `side`.
    pub fn half(&self, side: Side) -> Self {
        match side {
            Side::Left => self.fraction(0.0, 0.0, 0.5, 1.0),
            Side::Right => self.fraction(0.5, 0.0, 1.0, 1.0),
            Side::Top => self.fraction(0.0, 0.0, 1.0, 0.5),
            Side::Bottom => self.fraction(0.0, 0.5, 1.0, 1.0),
        }
    }
}

/// One side of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The left half.
    Left,
    /// The right half.
    Right,
    /// The top half.
    Top,
    /// The bottom half.
    Bottom,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);

    #[test]
    fn halves_split_the_work_area() {
        assert_eq!(SCREEN.half(Side::Left), Rect::new(0, 0, 960, 1080));
        assert_eq!(SCREEN.half(Side::Right), Rect::new(960, 0, 1920, 1080));
        assert_eq!(SCREEN.half(Side::Top), Rect::new(0, 0, 1920, 540));
        assert_eq!(SCREEN.half(Side::Bottom), Rect::new(0, 540, 1920, 1080));
    }

    #[test]
    fn fractions_round_and_keep_the_origin() {
        let work = Rect::new(100, 50, 1100, 850);
        assert_eq!(work.fraction(0.0, 0.0, 0.5, 0.5), Rect::new(100, 50, 600, 450));
        assert_eq!(work.fraction(0.5, 0.0, 1.0, 1.0), Rect::new(600, 50, 1100, 850));
    }

    #[test]
    fn sizes_never_go_below_zero() {
        let inverted = Rect::new(10, 10, 0, 0);
        assert_eq!((inverted.width(), inverted.height()), (0, 0));
        assert!(inverted.is_empty());
    }

    #[test]
    fn contains_includes_the_top_left_edge() {
        assert!(SCREEN.contains(0, 0));
        assert!(SCREEN.contains(1919, 1079));
        assert!(!SCREEN.contains(1920, 1079));
        assert!(!SCREEN.contains(100, 1080));
    }
}
