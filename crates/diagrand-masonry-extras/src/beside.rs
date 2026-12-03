//! A panel hung beside something, and kept inside the room there is.
//!
//! A widget is not told how large its window is, so whatever wants to put
//! a panel beside a control cannot tell whether it would run off the
//! bottom. This widget is given all the room there is (a layer over the
//! whole window), lays its one child out at the size it wants, and puts it
//! to the left of a rectangle, its top level with the rectangle's, moved
//! up, or to the right, as far as it must to stay inside.

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef, RegisterCtx,
    Widget, WidgetMut, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::layout::{LenDef, LenReq, Length, SizeDef};

/// How far from the rectangle the child is put, and from the edges of the
/// room, in pixels.
const GAP: f64 = 8.0;

/// Puts its child beside a rectangle, inside its own bounds.
pub struct Beside {
    child: WidgetPod<dyn Widget>,
    /// What the child is put beside, in this widget's coordinates.
    anchor: Rect,
    /// Whether it goes to the right of it, where there is room, and not
    /// the left.
    right: bool,
}

impl Beside {
    pub fn new(child: NewWidget<impl Widget + ?Sized>, anchor: Rect) -> Self {
        Self {
            child: child.erased().to_pod(),
            anchor,
            right: false,
        }
    }

    /// Puts the child to the right of the rectangle where there is room,
    /// as a menu at the pointer goes.
    pub fn to_the_right(mut self) -> Self {
        self.right = true;
        self
    }

    pub fn set_right(this: &mut WidgetMut<'_, Self>, right: bool) {
        this.widget.right = right;
        this.ctx.request_layout();
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    pub fn set_anchor(this: &mut WidgetMut<'_, Self>, anchor: Rect) {
        this.widget.anchor = anchor;
        this.ctx.request_layout();
    }

    /// Where a child of a size goes in a room of a size.
    fn place(&self, child: Size, room: Size) -> Point {
        let left = self.anchor.x0 - GAP - child.width;
        let right = self.anchor.x1 + GAP;
        let fits_right = right + child.width <= room.width - GAP;
        let x = if self.right && fits_right {
            right
        } else if left >= GAP {
            left
        } else {
            // No room on the side it would go: the other, as far in as it
            // fits.
            right.min(room.width - GAP - child.width)
        };
        let y = self.anchor.y0.min(room.height - GAP - child.height);
        Point::new(x.max(GAP.min(room.width)), y.max(GAP.min(room.height)))
    }
}

impl Widget for Beside {
    type Action = ();

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        // All the room there is.
        match len_req {
            LenReq::FitContent(space) => space,
            _ => Length::const_px(0.0),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let wanted = SizeDef::new(LenDef::MaxContent, LenDef::MaxContent);
        let child = ctx.compute_size(&mut self.child, wanted, size.into());
        ctx.run_layout(&mut self.child, child);
        let at = self.place(child, size);
        ctx.place_child(&mut self.child, at);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

#[cfg(test)]
mod tests {
    use masonry::widgets::Label;

    use super::*;

    #[test]
    fn a_child_goes_to_the_left_of_its_anchor_and_stays_inside() {
        let beside = |anchor: Rect| Beside {
            child: NewWidget::new(Label::new("")).erased().to_pod(),
            anchor,
            right: false,
        };
        let room = Size::new(800.0, 600.0);
        let panel = Size::new(200.0, 300.0);
        // Room to the left, level with the anchor's top.
        let at = beside(Rect::new(600.0, 100.0, 640.0, 120.0)).place(panel, room);
        assert_eq!(at, Point::new(392.0, 100.0));
        // Low down, it is moved up to keep inside.
        let at = beside(Rect::new(600.0, 500.0, 640.0, 520.0)).place(panel, room);
        assert_eq!(at, Point::new(392.0, 292.0));
        // No room to the left: to the right.
        let at = beside(Rect::new(50.0, 100.0, 90.0, 120.0)).place(panel, room);
        assert_eq!(at, Point::new(98.0, 100.0));
        // Asked for the right, it goes there; with no room there, left.
        let pointer = |x: f64| {
            let mut it = beside(Rect::new(x, 100.0, x, 100.0));
            it.right = true;
            it.place(panel, room)
        };
        assert_eq!(pointer(300.0), Point::new(308.0, 100.0));
        assert_eq!(pointer(700.0), Point::new(492.0, 100.0));
    }
}
