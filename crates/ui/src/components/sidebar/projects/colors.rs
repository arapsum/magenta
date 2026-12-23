use gpui_kit::{Hsla, rgb};

use super::{Path, ProjectColor, SidebarView};

pub(super) const PROJECT_COLORS: [ProjectColor; 6] = [
    ProjectColor::Blue,
    ProjectColor::Teal,
    ProjectColor::Green,
    ProjectColor::Amber,
    ProjectColor::Rose,
    ProjectColor::Violet,
];

pub(super) fn color_style(color: ProjectColor) -> (&'static str, Hsla) {
    let (label, value) = match color {
        ProjectColor::Blue => ("Blue", 0x60_8D_CA),
        ProjectColor::Teal => ("Teal", 0x44_8F_91),
        ProjectColor::Green => ("Green", 0x66_8D_54),
        ProjectColor::Amber => ("Amber", 0xAF_81_3B),
        ProjectColor::Rose => ("Rose", 0xBD_6C_87),
        ProjectColor::Violet => ("Violet", 0x94_77_BC),
    };
    (label, rgb(value).into())
}

impl SidebarView {
    pub(crate) fn project_color(&self, root: &Path) -> Option<Hsla> {
        self.project_preferences(root)?
            .color
            .map(|color| color_style(color).1)
    }
}
