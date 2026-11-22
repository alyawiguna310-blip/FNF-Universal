//! The virtual viewport: where the fixed 1280 x 720 screen sits inside a window.
//!
//! A window of any size shows the virtual screen scaled uniformly (so sprites are
//! never stretched) and centred, with bars on the sides (pillarbox, for a wider
//! window) or above and below (letterbox, for a taller one):
//!
//! ```text
//! scale   = min(window_width / 1280, window_height / 720)
//! size    = (1280 * scale, 720 * scale)
//! offset  = ((window_width - size.x) / 2, (window_height - size.y) / 2)
//! ```
//!
//! A window with a zero or non-finite dimension has no viewport
//! ([`VirtualViewport::from_size`] returns `None`), which is how a minimised
//! window is represented. Callers must handle that case instead of getting NaN or
//! infinite coordinates.

use glam::Vec2;

use super::coordinates::{VIRTUAL_HEIGHT, VIRTUAL_WIDTH};

/// A rectangle of whole physical pixels, origin at the window's top-left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The placement of the virtual screen inside a physical window.
///
/// All positions are `f32` physical or virtual pixels with the origin at the
/// top-left and y growing down; see [`super::coordinates`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualViewport {
    window: Vec2,
    offset: Vec2,
    scale: f32,
}

impl VirtualViewport {
    /// The viewport for a window of `width` x `height` physical pixels, or `None`
    /// when either is zero.
    pub fn fit(width: u32, height: u32) -> Option<Self> {
        Self::from_size(width as f32, height as f32)
    }

    /// The viewport for a window of `width` x `height` physical pixels given as
    /// floats, or `None` when either is not finite or not positive, or when the
    /// resulting scale is not a positive finite number.
    pub fn from_size(width: f32, height: f32) -> Option<Self> {
        if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
            return None;
        }
        let scale = (width / VIRTUAL_WIDTH).min(height / VIRTUAL_HEIGHT);
        if !(scale.is_finite() && scale > 0.0) {
            return None;
        }
        let size = Vec2::new(VIRTUAL_WIDTH * scale, VIRTUAL_HEIGHT * scale);
        Some(Self {
            window: Vec2::new(width, height),
            offset: Vec2::new((width - size.x) * 0.5, (height - size.y) * 0.5),
            scale,
        })
    }

    /// Physical pixels per virtual pixel.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Physical position of the virtual screen's top-left corner.
    pub fn offset(&self) -> Vec2 {
        self.offset
    }

    /// Physical size of the virtual screen.
    pub fn size(&self) -> Vec2 {
        Vec2::new(VIRTUAL_WIDTH * self.scale, VIRTUAL_HEIGHT * self.scale)
    }

    /// Physical size of the window this viewport was fitted to.
    pub fn window_size(&self) -> Vec2 {
        self.window
    }

    /// Virtual screen position to physical window position.
    pub fn virtual_to_physical(&self, position: Vec2) -> Vec2 {
        self.offset + position * self.scale
    }

    /// Physical window position to virtual screen position. Positions in the bars
    /// map outside `0..=1280` / `0..=720`.
    pub fn physical_to_virtual(&self, position: Vec2) -> Vec2 {
        (position - self.offset) / self.scale
    }

    /// True when a virtual position lies on the virtual screen (edges included).
    pub fn contains_virtual(&self, position: Vec2) -> bool {
        position.x >= 0.0
            && position.x <= VIRTUAL_WIDTH
            && position.y >= 0.0
            && position.y <= VIRTUAL_HEIGHT
    }

    /// True when a physical position lies on the virtual screen rather than in a
    /// bar.
    pub fn contains_physical(&self, position: Vec2) -> bool {
        self.contains_virtual(self.physical_to_virtual(position))
    }

    /// The viewport as whole pixels for the GPU: the virtual screen's size rounded
    /// to pixels (at least 1) and centred in the window with integer division, so
    /// the rectangle always lies inside the window.
    ///
    /// Rounding makes it differ from the exact floating-point placement by at most
    /// one physical pixel, which is below what can be seen.
    pub fn pixel_rect(&self) -> PixelRect {
        let window_width = self.window.x.round().max(1.0) as u32;
        let window_height = self.window.y.round().max(1.0) as u32;
        let width = ((VIRTUAL_WIDTH * self.scale).round() as u32).clamp(1, window_width);
        let height = ((VIRTUAL_HEIGHT * self.scale).round() as u32).clamp(1, window_height);
        PixelRect {
            x: (window_width - width) / 2,
            y: (window_height - height) / 2,
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn a_1280_by_720_window_is_the_identity() {
        let viewport = VirtualViewport::fit(1280, 720).expect("viewport");
        assert_eq!(viewport.scale(), 1.0);
        assert_eq!(viewport.offset(), Vec2::ZERO);
        assert_eq!(viewport.size(), Vec2::new(1280.0, 720.0));
        assert_eq!(
            viewport.pixel_rect(),
            PixelRect {
                x: 0,
                y: 0,
                width: 1280,
                height: 720
            }
        );
        assert_eq!(
            viewport.virtual_to_physical(Vec2::new(100.0, 50.0)),
            Vec2::new(100.0, 50.0)
        );
    }

    #[test]
    fn a_1920_by_1080_window_scales_by_one_and_a_half_with_no_bars() {
        let viewport = VirtualViewport::fit(1920, 1080).expect("viewport");
        assert_eq!(viewport.scale(), 1.5);
        assert_eq!(viewport.offset(), Vec2::ZERO);
        assert_eq!(
            viewport.virtual_to_physical(Vec2::new(640.0, 360.0)),
            Vec2::new(960.0, 540.0),
            "the centre of the virtual screen is the centre of the window"
        );
        assert_eq!(
            viewport.pixel_rect(),
            PixelRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080
            }
        );
    }

    #[test]
    fn a_1366_by_768_window_is_height_limited_with_a_sliver_on_each_side() {
        let viewport = VirtualViewport::fit(1366, 768).expect("viewport");
        // 768 / 720 = 1.0666..., which is smaller than 1366 / 1280 = 1.0671875.
        assert!((viewport.scale() - 768.0 / 720.0).abs() < 1e-6);
        let size = viewport.size();
        assert!((size.x - 1365.3333).abs() < 1e-2 && (size.y - 768.0).abs() < 1e-3);
        assert!(viewport.offset().y.abs() < 1e-3, "no bar above or below");
        assert!(
            (viewport.offset().x - (1366.0 - size.x) * 0.5).abs() < 1e-3,
            "the leftover width is split evenly"
        );

        let rect = viewport.pixel_rect();
        assert_eq!(
            rect,
            PixelRect {
                x: 0,
                y: 0,
                width: 1365,
                height: 768
            }
        );
    }

    #[test]
    fn a_wider_window_is_pillarboxed() {
        let viewport = VirtualViewport::fit(2560, 1080).expect("viewport");
        assert_eq!(viewport.scale(), 1.5, "limited by the height");
        assert_eq!(viewport.size(), Vec2::new(1920.0, 1080.0));
        assert_eq!(viewport.offset(), Vec2::new(320.0, 0.0), "bars left and right");
        assert_eq!(
            viewport.pixel_rect(),
            PixelRect {
                x: 320,
                y: 0,
                width: 1920,
                height: 1080
            }
        );
        // Centre maps to centre; the bars are outside the virtual screen.
        assert!(near(
            viewport.virtual_to_physical(Vec2::new(640.0, 360.0)),
            Vec2::new(1280.0, 540.0)
        ));
        assert!(!viewport.contains_physical(Vec2::new(100.0, 500.0)));
        assert!(viewport.contains_physical(Vec2::new(1280.0, 540.0)));
    }

    #[test]
    fn a_taller_window_is_letterboxed() {
        let viewport = VirtualViewport::fit(1000, 1000).expect("viewport");
        assert_eq!(viewport.scale(), 0.78125, "limited by the width");
        assert_eq!(viewport.size(), Vec2::new(1000.0, 562.5));
        assert_eq!(viewport.offset(), Vec2::new(0.0, 218.75), "bars above and below");
        let rect = viewport.pixel_rect();
        assert_eq!((rect.x, rect.width), (0, 1000));
        assert_eq!(rect.height, 563, "562.5 rounds to a whole pixel");
        assert!(rect.y + rect.height <= 1000, "the rectangle stays inside the window");
        assert!(!viewport.contains_physical(Vec2::new(500.0, 100.0)));
        assert!(viewport.contains_physical(Vec2::new(500.0, 500.0)));
    }

    #[test]
    fn the_aspect_ratio_is_preserved_at_every_size() {
        for (width, height) in [(1280, 720), (1366, 768), (1920, 1080), (800, 600), (3000, 500), (500, 3000)] {
            let viewport = VirtualViewport::fit(width, height).expect("viewport");
            let size = viewport.size();
            assert!(
                (size.x / size.y - 16.0 / 9.0).abs() < 1e-4,
                "{width}x{height} gave {size}"
            );
            let window = viewport.window_size();
            assert!(size.x <= window.x + 1e-2 && size.y <= window.y + 1e-2);
        }
    }

    #[test]
    fn zero_sized_and_invalid_windows_have_no_viewport() {
        assert_eq!(VirtualViewport::fit(0, 720), None);
        assert_eq!(VirtualViewport::fit(1280, 0), None);
        assert_eq!(VirtualViewport::fit(0, 0), None);
        for (width, height) in [
            (f32::NAN, 720.0),
            (1280.0, f32::NAN),
            (f32::INFINITY, 720.0),
            (1280.0, f32::NEG_INFINITY),
            (-1.0, 720.0),
            (1280.0, -5.0),
            (0.0, 0.0),
            // So small that the scale underflows to zero.
            (1e-45, 1e-45),
        ] {
            assert_eq!(
                VirtualViewport::from_size(width, height),
                None,
                "{width} x {height}"
            );
        }
    }

    #[test]
    fn a_one_pixel_window_still_produces_finite_numbers_and_a_valid_rect() {
        let viewport = VirtualViewport::fit(1, 1).expect("viewport");
        assert!(viewport.scale().is_finite() && viewport.scale() > 0.0);
        let physical = viewport.virtual_to_physical(Vec2::new(1280.0, 720.0));
        assert!(physical.is_finite());
        let rect = viewport.pixel_rect();
        assert!(rect.width >= 1 && rect.height >= 1);
        assert!(rect.x + rect.width <= 1 && rect.y + rect.height <= 1);
    }

    #[test]
    fn screen_conversions_round_trip() {
        for (width, height) in [(1280, 720), (1366, 768), (1920, 1080), (2560, 1080), (1000, 1000)] {
            let viewport = VirtualViewport::fit(width, height).expect("viewport");
            for point in [
                Vec2::new(0.0, 0.0),
                Vec2::new(640.0, 360.0),
                Vec2::new(1280.0, 720.0),
                Vec2::new(27.0, 693.0),
                Vec2::new(-50.0, 900.0),
            ] {
                let back = viewport.physical_to_virtual(viewport.virtual_to_physical(point));
                assert!(near(back, point), "{width}x{height}: {point} came back as {back}");
            }
            let physical = Vec2::new(width as f32 * 0.25, height as f32 * 0.75);
            let back = viewport.virtual_to_physical(viewport.physical_to_virtual(physical));
            assert!(near(back, physical), "{width}x{height}: {physical} came back as {back}");
        }
    }

    #[test]
    fn containment_includes_the_edges_of_the_virtual_screen() {
        let viewport = VirtualViewport::fit(1920, 1080).expect("viewport");
        for point in [
            Vec2::new(0.0, 0.0),
            Vec2::new(1280.0, 720.0),
            Vec2::new(640.0, 360.0),
        ] {
            assert!(viewport.contains_virtual(point), "{point}");
        }
        for point in [
            Vec2::new(-0.01, 10.0),
            Vec2::new(1280.01, 10.0),
            Vec2::new(10.0, -0.01),
            Vec2::new(10.0, 720.01),
        ] {
            assert!(!viewport.contains_virtual(point), "{point}");
        }
    }

    #[test]
    fn the_pixel_rect_always_lies_inside_the_window() {
        for width in [1u32, 2, 3, 17, 640, 1279, 1280, 1281, 1366, 1919, 3840] {
            for height in [1u32, 2, 3, 9, 360, 719, 720, 721, 768, 1081, 2160] {
                let viewport = VirtualViewport::fit(width, height).expect("viewport");
                let rect = viewport.pixel_rect();
                assert!(rect.width >= 1 && rect.height >= 1, "{width}x{height}: {rect:?}");
                assert!(rect.x + rect.width <= width, "{width}x{height}: {rect:?}");
                assert!(rect.y + rect.height <= height, "{width}x{height}: {rect:?}");
            }
        }
    }
}
