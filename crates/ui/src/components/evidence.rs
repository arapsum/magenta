//! A paint-only relationship between two visible elements in this frame.
//! Anchors are written during prepaint. Never reuse coordinates on a later frame.
use gpui_kit::{
    App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled as _, canvas,
    component::ActiveTheme as _, fill, point, px, size,
};
use std::{cell::Cell, rc::Rc};

type PointCell = Rc<Cell<Option<Bounds<Pixels>>>>;

#[derive(Clone, Default)]
pub struct Connection {
    pub from: PointCell,
    pub to: PointCell,
    pub clip: PointCell,
}

impl Connection {
    pub fn paint(self, cx: &App) -> impl IntoElement {
        let color = cx.theme().magenta;
        let fill_color = cx.theme().background;
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let (Some(a), Some(b)) = (self.from.take(), self.to.take()) else {
                    return;
                };
                let start = point(a.right() + px(16.), a.center().y);
                let end = point(b.left() + px(3.), b.center().y);
                let clip = self.clip.take().unwrap_or(bounds);
                if !clip.contains(&start) || !bounds.contains(&end) || start.x + px(24.) > end.x {
                    return;
                }
                let mut path = PathBuilder::stroke(px(1.15));
                path.move_to(start);
                let mid = (start.x + end.x) * 0.5;
                path.cubic_bezier_to(end, point(mid, start.y), point(mid, end.y));
                if let Ok(path) = path.build() {
                    window.paint_path(path, color.opacity(0.83));
                }
                let mut dot = |center: gpui_kit::Point<Pixels>, radius: f32, ink: Hsla| {
                    let r = px(radius);
                    let mut q = fill(Bounds::new(center - point(r, r), size(r * 2., r * 2.)), ink);
                    q.corner_radii = r.into();
                    window.paint_quad(q);
                };
                dot(start, 5.5, color);
                dot(start, 3.8, fill_color);
                dot(end, 4.5, color);
            },
        )
        .absolute()
        .inset_0()
    }
}
