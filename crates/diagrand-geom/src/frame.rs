//! Where a graphic sits on the canvas: its bounds, turned and mirrored.

use diagrand_model::{Graphic, Point, Rect};
use kurbo::Affine;

/// The placement of a graphic: its frame before rotation, and what is then
/// done to it.
///
/// An outline is made in the upright frame and carried onto the canvas by
/// [`Frame::to_canvas`]: mirrored first, then turned about the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub bounds: Rect,
    /// Degrees, clockwise as seen on screen.
    pub rotation: f64,
    pub flipped_horizontally: bool,
    pub flipped_vertically: bool,
}

impl Frame {
    /// The frame of a graphic, or `None` for one with no extent: an empty
    /// group, or a line with no points.
    pub fn of(graphic: &Graphic) -> Option<Self> {
        Some(Self {
            bounds: graphic.bounds()?,
            rotation: graphic.rotation,
            flipped_horizontally: graphic.flipped_horizontally,
            flipped_vertically: graphic.flipped_vertically,
        })
    }

    /// An upright frame.
    pub fn upright(bounds: Rect) -> Self {
        Self {
            bounds,
            rotation: 0.0,
            flipped_horizontally: false,
            flipped_vertically: false,
        }
    }

    /// Whether the frame is neither turned nor mirrored.
    pub fn is_upright(&self) -> bool {
        self.rotation == 0.0 && !self.flipped_horizontally && !self.flipped_vertically
    }

    /// Carries a point of the upright frame to where it is on the canvas.
    pub fn to_canvas(&self) -> Affine {
        if self.is_upright() {
            return Affine::IDENTITY;
        }
        let center = self.bounds.center();
        let flip = Affine::scale_non_uniform(
            if self.flipped_horizontally { -1.0 } else { 1.0 },
            if self.flipped_vertically { -1.0 } else { 1.0 },
        );
        // With y growing downward a positive angle already turns clockwise.
        Affine::translate(center.to_vec2())
            * Affine::rotate(self.rotation.to_radians())
            * flip
            * Affine::translate(-center.to_vec2())
    }

    /// The upright rectangle that holds the frame after it has been turned.
    pub fn extent(&self) -> Rect {
        if self.is_upright() {
            return self.bounds;
        }
        let transform = self.to_canvas();
        let b = &self.bounds;
        let corners = [
            Point::new(b.x, b.y),
            Point::new(b.max_x(), b.y),
            Point::new(b.max_x(), b.max_y()),
            Point::new(b.x, b.max_y()),
        ];
        Rect::around(corners.map(|corner| transform * corner)).unwrap_or(self.bounds)
    }
}

/// Where a magnet is on the canvas, as the file states it.
///
/// The file gives a magnet as a pair counted from the centre, the frame's
/// whole width and height each being 1: `{0, 0}` is the centre, `{0, 0.5}`
/// the middle of the bottom edge and `{0.5, -0.5}` the top right corner.
/// Magnets turn and mirror with their graphic. Values beyond a half are
/// allowed, and are what most documents have (`{0, 1}` for the bottom):
/// they put this point outside the frame, and a line does not go out
/// there, but to where the way to it crosses the outline.
/// [`crate::magnet_place`] is where a line meets a magnet, and is what
/// nearly everything wants.
///
/// Until 4 December 2026 this took the frame to be at 1, and nothing had
/// shown otherwise, every magnet seen being on the frame or beyond, where
/// it is met at the same place either way. The owner then put a magnet
/// inside a rectangle in OmniGraffle and drew a line to it
/// (`corpus/probes/byhand3.graffle`): its end is stored where this now
/// puts it.
pub fn magnet_point(frame: &Frame, magnet: Point) -> Point {
    let center = frame.bounds.center();
    let upright = Point::new(
        center.x + magnet.x * frame.bounds.width,
        center.y + magnet.y * frame.bounds.height,
    );
    frame.to_canvas() * upright
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (a - b).hypot() < 1e-9
    }

    #[test]
    fn an_upright_frame_leaves_points_alone() {
        let frame = Frame::upright(Rect::new(10.0, 20.0, 100.0, 50.0));
        assert_eq!(frame.to_canvas(), Affine::IDENTITY);
        assert_eq!(frame.extent(), frame.bounds);
    }

    #[test]
    fn rotation_is_clockwise_about_the_centre() {
        let frame = Frame {
            rotation: 90.0,
            ..Frame::upright(Rect::new(0.0, 0.0, 100.0, 50.0))
        };
        // The middle of the left edge goes to the top.
        let moved = frame.to_canvas() * Point::new(0.0, 25.0);
        assert!(close(moved, Point::new(50.0, -25.0)), "{moved:?}");
        // The centre stays put.
        assert!(close(
            frame.to_canvas() * Point::new(50.0, 25.0),
            Point::new(50.0, 25.0)
        ));
        let extent = frame.extent();
        assert!((extent.width - 50.0).abs() < 1e-9 && (extent.height - 100.0).abs() < 1e-9);
    }

    #[test]
    fn mirroring_happens_before_turning() {
        let frame = Frame {
            rotation: 90.0,
            flipped_horizontally: true,
            ..Frame::upright(Rect::new(0.0, 0.0, 100.0, 50.0))
        };
        // The left edge is mirrored to the right, then turned to the bottom.
        let moved = frame.to_canvas() * Point::new(0.0, 25.0);
        assert!(close(moved, Point::new(50.0, 75.0)), "{moved:?}");
    }

    #[test]
    fn magnets_are_measured_from_the_centre() {
        let frame = Frame::upright(Rect::new(100.0, 100.0, 80.0, 40.0));
        assert_eq!(
            magnet_point(&frame, Point::new(0.0, 0.5)),
            Point::new(140.0, 140.0)
        );
        assert_eq!(
            magnet_point(&frame, Point::new(-0.5, 0.0)),
            Point::new(100.0, 120.0)
        );
        let turned = Frame {
            rotation: 90.0,
            ..frame
        };
        // A magnet on the left edge of a shape turned a quarter lies at the top.
        let top = magnet_point(&turned, Point::new(-0.5, 0.0));
        assert!(close(top, Point::new(140.0, 80.0)), "{top:?}");
    }
}
