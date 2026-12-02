//! The DTK skin: the component vocabulary the shell draws with.
//!
//! The re-shell replaced the retired component library's pieces with this
//! module — same names, so a call site reads as it did, but every shape and
//! color now comes from DTK: [`theme`] derives the semantic palette from
//! `cx.dtk_palette()` and the size mode, [`forms`] rides gpui-base's editing
//! engine behind DTK's `line_edit`, and the shell pieces wear DTK's control
//! heights and frame radius. Nothing here installs a face of its own; the
//! shell inherits the DTK font config.
//!
//! The modules mirror the old library's paths one to one so the mapping is
//! visible in a diff: `buttons`, `forms`, `layout`, `primitives`, `theme`,
//! `typography`, `shell`, `feedback`, `navigation`, `settings`.

pub mod buttons;
pub mod feedback;
pub mod forms;
pub mod icons;
pub mod layout;
pub mod navigation;
pub mod primitives;
pub mod settings;
pub mod shell;
pub mod theme;
pub mod typography;

/// Initializes what the skin needs beyond the DTK theme: the focus scope's
/// Tab bindings. Called once, after `gpui_kit::init`.
pub fn init(cx: &mut gpui::App) {
    primitives::bind_keys(cx);
}
