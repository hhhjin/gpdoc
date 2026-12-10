use gpui::{App, Pixels, Point, ShapedLine, Window};

pub(super) fn is_macos(_cx: &App) -> bool {
    #[cfg(target_family = "wasm")]
    {
        _cx.platform_info().is_mac()
    }
    #[cfg(not(target_family = "wasm"))]
    {
        cfg!(target_os = "macos")
    }
}

/// Paint a shaped line at the given origin with the native or browser backend.
pub fn paint_label(
    line: &ShapedLine,
    origin: Point<Pixels>,
    height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = line.paint(origin, height, gpui::TextAlign::Left, None, window, cx);
}
