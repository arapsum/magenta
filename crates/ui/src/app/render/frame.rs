use super::*;
use gpui_kit::Pixels;

pub(super) const RAIL: Pixels = px(54.);

impl MainView {
    pub(in crate::app) fn rail_width(viewport: Pixels) -> Pixels {
        if viewport >= px(720.) { RAIL } else { px(0.) }
    }
}
