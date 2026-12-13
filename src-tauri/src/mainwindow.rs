//! Nativy's own window fits the screen it opens on. It is 1120 x 740 by
//! default (`tauri.conf.json`, created hidden), which a small laptop's free
//! area (the screen less the taskbar, Dock or menu bar) can't hold: on a
//! 1366 x 768 Windows laptop the bottom went behind the taskbar, and on a
//! 1024-wide Mac it opened partly off the left edge. Shrunk only when needed,
//! never below its minimum size, then centred in the free area and shown.

use tauri::{Manager, PhysicalPosition, PhysicalSize};

/// Logical pixels kept free around a window that had to shrink.
const MARGIN: f64 = 16.0;

/// A rectangle in physical pixels: position and size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The inner size and position for a window of `outer` (frame included)
/// and `inner` size in the free `area`, or `None` when it already fits.
/// `min` is the smallest inner size; `margin` is kept around it.
pub fn fitted(outer: (u32, u32), inner: (u32, u32), area: Rect, min: (u32, u32), margin: u32) -> Option<(u32, u32, i32, i32)> {
    if outer.0 <= area.width && outer.1 <= area.height {
        return None;
    }
    let frame = (outer.0.saturating_sub(inner.0), outer.1.saturating_sub(inner.1));
    let room = |free: u32, frame: u32| free.saturating_sub(frame + 2 * margin);
    let width = inner.0.min(room(area.width, frame.0)).max(min.0);
    let height = inner.1.min(room(area.height, frame.1)).max(min.1);
    // Centred in the free area; a window larger than it starts at its corner.
    let place = |start: i32, free: u32, size: u32| start + (free.saturating_sub(size) / 2) as i32;
    Some((width, height, place(area.x, area.width, width + frame.0), place(area.y, area.height, height + frame.1)))
}

/// Fit the main window to its screen, then show it.
pub fn fit_and_show(app: &tauri::App) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    if let (Some(monitor), Ok(outer), Ok(inner)) = (monitor, window.outer_size(), window.inner_size()) {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let area = Rect { x: area.position.x, y: area.position.y, width: area.size.width, height: area.size.height };
        let min = app.config().app.windows.iter().find(|w| w.label == "main").map_or((0.0, 0.0), |w| (w.min_width.unwrap_or(0.0), w.min_height.unwrap_or(0.0)));
        let min = ((min.0 * scale).round() as u32, (min.1 * scale).round() as u32);
        let margin = (MARGIN * scale).round() as u32;
        if let Some((width, height, x, y)) = fitted((outer.width, outer.height), (inner.width, inner.height), area, min, margin) {
            let _ = window.set_size(PhysicalSize::new(width, height));
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
    let _ = window.show();
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 1366 x 768 laptop at 100%: a 48-pixel taskbar leaves 720.
    const LAPTOP: Rect = Rect { x: 0, y: 0, width: 1366, height: 720 };

    #[test]
    fn a_window_that_fits_stays_as_it_is() {
        let desk = Rect { x: 0, y: 0, width: 1920, height: 1032 };
        assert_eq!(fitted((1136, 779), (1120, 740), desk, (760, 520), 16), None);
    }

    #[test]
    fn a_window_taller_than_the_free_area_shrinks_and_is_centred() {
        // Windows: 8-pixel borders and a 31-pixel title bar around 1120 x 740.
        let (width, height, x, y) = fitted((1136, 779), (1120, 740), LAPTOP, (760, 520), 16).unwrap();
        assert_eq!((width, height), (1120, 720 - 39 - 32));
        assert_eq!(y, 16);
        assert_eq!(x, (1366 - 1136) / 2);
    }

    #[test]
    fn a_window_wider_than_the_free_area_shrinks_on_both_sides() {
        // The Mac runner: 1024 wide, 674 free below the menu bar from y 25.
        let mac = Rect { x: 0, y: 25, width: 1024, height: 674 };
        let (width, height, x, y) = fitted((1120, 772), (1120, 740), mac, (760, 520), 16).unwrap();
        assert_eq!((width, height), (1024 - 32, 674 - 32 - 32));
        assert_eq!((x, y), (16, 25 + 16));
    }

    #[test]
    fn never_below_the_minimum_and_never_before_the_free_area() {
        let tiny = Rect { x: -1280, y: 0, width: 700, height: 500 };
        let (width, height, x, y) = fitted((1136, 779), (1120, 740), tiny, (760, 520), 16).unwrap();
        assert_eq!((width, height), (760, 520));
        assert_eq!((x, y), (-1280, 0));
    }
}
