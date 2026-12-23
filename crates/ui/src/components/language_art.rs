use gpui_kit::StyledImage as _;
use std::sync::{Arc, OnceLock};

use gpui_kit::{
    AnyElement, App, DevicePixels, IntoElement, ObjectFit, RenderImage, Styled as _, SvgSize, img,
    px, size,
};

/// A monochrome icon mask loses the lettering on a solid background. Cache
/// small color rasters for these four bundled marks, independent of tree size.
pub(super) fn language_art(path: &str, cx: &App) -> Option<AnyElement> {
    static JS: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static TS: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static REACT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static NODE: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let cache = match path {
        "icons/language-javascript.svg" => &JS,
        "icons/language-typescript.svg" => &TS,
        "icons/language-react.svg" => &REACT,
        "icons/language-nodejs.svg" => &NODE,
        _ => return None,
    };
    let image = if let Some(image) = cache.get() {
        image
    } else {
        let bytes = cx.asset_source().load(path).ok()??;
        let renderer = cx.svg_renderer();
        let svg = renderer.parse_svg(&bytes).ok()?;
        let bounds = size(DevicePixels(32), DevicePixels(32));
        let image = renderer.render_parsed(&svg, SvgSize::Size(bounds)).ok()?;
        cache.get_or_init(|| image)
    };
    Some(
        img(image.clone())
            .object_fit(ObjectFit::Contain)
            .size(px(15.))
            .flex_none()
            .into_any_element(),
    )
}
