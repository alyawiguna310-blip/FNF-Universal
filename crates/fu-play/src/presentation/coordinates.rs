//! Coordinate systems and the constants that tie them together.
//!
//! Four spaces are in play. Every conversion in this module and its siblings goes
//! between exactly these:
//!
//! * **Physical**: window pixels. Origin at the window's top-left corner, x grows
//!   right, y grows **down**. Unit: one device pixel.
//! * **Virtual screen**: a fixed 1280 x 720 canvas that is scaled uniformly into
//!   the window ([`crate::presentation::VirtualViewport`]). Origin at its top-left
//!   corner, x right, y **down**. Unit: one virtual pixel. Everything the player
//!   reads (HUD, strumline) is laid out here, so it looks the same at every window
//!   size.
//! * **World**: the playfield's own space. Origin at the world's zero point, x
//!   right, y **up**. Unit: one world unit, which is [`PIXELS_PER_UNIT`] virtual
//!   pixels at zoom 1. Stage layers and characters live here and are seen through
//!   the [`crate::presentation::WorldCamera`].
//! * **HUD world**: the world space of the fixed HUD camera, which sits at the
//!   origin at zoom 1. It is the space the existing HUD nodes are positioned in,
//!   and [`virtual_to_hud_world`] is its exact mapping from the virtual screen.
//!   Nothing about it depends on the world camera.
//!
//! Floating point: all values are `f32`. Conversions are exact for the values the
//! tests use and accurate to a few ulps otherwise; callers that need integer
//! pixels (the GPU viewport) go through
//! [`crate::presentation::VirtualViewport::pixel_rect`].

use glam::Vec2;

/// Width of the virtual screen, in virtual pixels.
pub const VIRTUAL_WIDTH: f32 = 1280.0;
/// Height of the virtual screen, in virtual pixels.
pub const VIRTUAL_HEIGHT: f32 = 720.0;
/// Aspect ratio of the virtual screen (16:9).
pub const VIRTUAL_ASPECT: f32 = VIRTUAL_WIDTH / VIRTUAL_HEIGHT;
/// Virtual pixels per world unit at zoom 1.
pub const PIXELS_PER_UNIT: f32 = 60.0;
/// World units visible vertically at zoom 1 (the virtual height in world units).
pub const VISIBLE_HEIGHT_UNITS: f32 = VIRTUAL_HEIGHT / PIXELS_PER_UNIT;

/// The centre of the virtual screen.
pub fn virtual_centre() -> Vec2 {
    Vec2::new(VIRTUAL_WIDTH * 0.5, VIRTUAL_HEIGHT * 0.5)
}

/// Virtual screen position to HUD world position.
///
/// The HUD camera is fixed, so this has no camera parameter: a HUD element placed
/// by this function does not move when the world camera moves or zooms.
pub fn virtual_to_hud_world(position: Vec2) -> Vec2 {
    Vec2::new(
        (position.x - VIRTUAL_WIDTH * 0.5) / PIXELS_PER_UNIT,
        (VIRTUAL_HEIGHT * 0.5 - position.y) / PIXELS_PER_UNIT,
    )
}

/// HUD world position to virtual screen position. The inverse of
/// [`virtual_to_hud_world`].
pub fn hud_world_to_virtual(position: Vec2) -> Vec2 {
    Vec2::new(
        position.x * PIXELS_PER_UNIT + VIRTUAL_WIDTH * 0.5,
        VIRTUAL_HEIGHT * 0.5 - position.y * PIXELS_PER_UNIT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_describe_a_16_by_9_screen_of_12_world_units() {
        assert_eq!(VIRTUAL_ASPECT, 16.0 / 9.0);
        assert_eq!(VISIBLE_HEIGHT_UNITS, 12.0);
        assert_eq!(virtual_centre(), Vec2::new(640.0, 360.0));
    }

    #[test]
    fn hud_world_uses_the_screen_centre_as_its_origin_with_y_up() {
        assert_eq!(virtual_to_hud_world(Vec2::new(640.0, 360.0)), Vec2::ZERO);
        // The top-left corner of the screen: left and up.
        assert_eq!(
            virtual_to_hud_world(Vec2::ZERO),
            Vec2::new(-640.0 / 60.0, 6.0)
        );
        // The bottom-right corner: right and down.
        assert_eq!(
            virtual_to_hud_world(Vec2::new(1280.0, 720.0)),
            Vec2::new(640.0 / 60.0, -6.0)
        );
    }

    #[test]
    fn hud_world_conversion_round_trips() {
        for point in [
            Vec2::new(0.0, 0.0),
            Vec2::new(27.0, 40.0),
            Vec2::new(640.0, 360.0),
            Vec2::new(1280.0, 720.0),
            Vec2::new(-30.0, 800.0),
        ] {
            let back = hud_world_to_virtual(virtual_to_hud_world(point));
            assert!((back - point).length() < 1e-3, "{point} came back as {back}");
        }
    }
}
