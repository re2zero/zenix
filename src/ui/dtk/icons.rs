//! Lucide icons, bundled by gpui-kit's asset crate and drawn in the theme's sizes.
//!
//! The names are the asset crate's own ([`IconName`]); the element adds the
//! two things the shell asks of an icon: a step on the theme's icon scale and
//! a color (the body ink when none is given).

use gpui::{App, Hsla, IntoElement, Radians, RenderOnce, Window, prelude::*};

use super::theme::{ActiveTheme, IconSize};

pub use gpui_kit::assets::IconName;

/// A bundled icon at a theme size.
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: IconSize,
    color: Option<Hsla>,
    rotation: Option<Radians>,
}

impl Icon {
    /// A bundled icon at the medium size.
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: IconSize::Md,
            color: None,
            rotation: None,
        }
    }

    /// Its box size.
    pub fn size(mut self, size: IconSize) -> Self {
        self.size = size;
        self
    }

    /// Defaults to `colors.fg`.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Turns it by `angle` about its center.
    pub fn rotate(mut self, angle: impl Into<Radians>) -> Self {
        self.rotation = Some(angle.into());
        self
    }
}

impl From<IconName> for Icon {
    fn from(name: IconName) -> Self {
        Icon::new(name)
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = cx.theme().icon_size(self.size).to_pixels(window.rem_size());
        let color = self.color.unwrap_or(cx.theme().colors.fg);
        gpui_kit::component::Icon::new(self.name)
            .w(side)
            .h(side)
            .text_color(color)
            .when_some(self.rotation, |icon, angle| icon.rotate(angle))
    }
}
