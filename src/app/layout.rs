//! Screen-size dependent layout numbers, so the tool stays balanced from a
//! small laptop panel up to a 4K monitor.
//!
//! All values are in egui points. `monitor` is the monitor size in points as
//! reported by the OS *after* its own DPI scaling (a 4K screen at 100 % scaling
//! is 3840x2160 points; at 200 % it is 1920x1080 points and needs no extra zoom).

use egui::Vec2;

/// UI zoom that keeps text and controls a comfortable physical size.
pub fn auto_zoom(monitor: Vec2) -> f32 {
    let h = monitor.y.min(monitor.x * 0.75); // ignore ultra-wide inflating the height rule
    match h {
        h if h < 800.0 => 0.9,
        h if h < 1200.0 => 1.0,
        h if h < 1600.0 => 1.15,
        h if h < 2000.0 => 1.3,
        _ => 1.5,
    }
}

/// First-run window size: about 72 % of the monitor, within sane bounds.
pub fn default_window_size(monitor: Vec2, zoom: f32) -> Vec2 {
    let usable = monitor / zoom;
    Vec2::new(
        (usable.x * 0.72).clamp(1000.0, 1700.0),
        (usable.y * 0.78).clamp(680.0, 1000.0),
    )
}

/// Inspector (right panel) width and the width of its content column.
pub fn inspector_widths(window_width: f32) -> (f32, f32) {
    let total = (window_width * 0.2).clamp(240.0, 340.0);
    (total, total - 30.0)
}

/// Card size that gives the grid about eight columns in the free width.
pub fn default_card_size(window_width: f32) -> f32 {
    let grid = (window_width - 56.0 - inspector_widths(window_width).0 - 32.0).max(300.0);
    ((grid / 8.0) - 5.0).clamp(100.0, 180.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_with_monitor_height() {
        assert_eq!(auto_zoom(Vec2::new(1366.0, 768.0)), 0.9);
        assert_eq!(auto_zoom(Vec2::new(1920.0, 1080.0)), 1.0);
        assert_eq!(auto_zoom(Vec2::new(2560.0, 1440.0)), 1.15);
        assert_eq!(auto_zoom(Vec2::new(3840.0, 2160.0)), 1.5);
    }

    #[test]
    fn panels_scale_but_stay_bounded() {
        for w in [960.0, 1185.0, 1920.0, 3840.0] {
            let (total, content) = inspector_widths(w);
            assert!((240.0..=340.0).contains(&total));
            assert!(content < total);
            assert!((100.0..=180.0).contains(&default_card_size(w)));
        }
    }
}
