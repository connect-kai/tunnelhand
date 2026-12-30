//! Lucide's icons (ISC licence, `icons/LICENSE`), and the app's own marks: a tunnel mouth seen from
//! the front.

use nsh_core::{element::ImageSrc, prelude::*};

macro_rules! icons {
    ($($name:ident = $file:literal,)*) => {
        $(pub const $name: &str = include_str!(concat!("icons/", $file, ".svg"));)*
    };
}

icons! {
    ADD = "plus",
    ALERT = "triangle-alert",
    APP = "app",
    BACK = "chevron-left",
    CHECK = "check",
    COPY = "copy",
    DOING = "loader-circle",
    FOLDER = "folder-open",
    GLOBE = "globe",
    KEY = "key-round",
    LOCK = "lock",
    MORE = "ellipsis-vertical",
    NO = "circle-x",
    OPEN = "chevron-right",
    OUT = "external-link",
    REFRESH = "refresh-cw",
    REMOVE = "x",
    SETTINGS = "settings",
    TRASH = "trash-2",
    TUNE = "sliders-horizontal",
    WAITING = "circle-dashed",
    YES = "circle-check",
}

/// The menu bar item, 18 points square. Filled, tunnels are on; hollow, none is. macOS draws it in
/// the menu bar's own colour, so each state has a shape of its own.
pub mod tray {
    icons! {
        FAILED = "tray-failed",
        OFF = "tray-off",
        ON = "tray-on",
        WORKING = "tray-working",
    }
}

/// In the text colour it is given.
pub fn icon(markup: &str, side: f32) -> Svg {
    svg(ImageSrc::svg_markup(markup))
        .size(px(side))
        .flex_shrink_0()
}
