use crate::MainWindow;
use slint::winit_030::winit::window::ResizeDirection;
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};
use zen_core::models::Geometry;

pub fn start_drag(win: &MainWindow) {
    let _ = win.window().with_winit_window(|w| {
        let _ = w.drag_window();
    });
}

pub fn start_resize(win: &MainWindow, edge: &str) {
    let dir = match edge {
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "nw" => ResizeDirection::NorthWest,
        "ne" => ResizeDirection::NorthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => ResizeDirection::SouthEast,
    };
    let _ = win.window().with_winit_window(|w| {
        let _ = w.drag_resize_window(dir);
    });
}

pub fn set_minimized(win: &MainWindow, minimized: bool) {
    let _ = win.window().with_winit_window(|w| {
        w.set_minimized(minimized);
    });
}

pub fn show_and_focus(win: &MainWindow) {
    let _ = win.show();
    let _ = win.window().with_winit_window(|w| {
        w.set_minimized(false);
        w.set_visible(true);
        w.focus_window();
    });
}

pub fn hide_window(win: &MainWindow) {
    let _ = win.hide();
}

pub fn is_window_visible(win: &MainWindow) -> bool {
    win.window()
        .with_winit_window(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false)
}

pub fn toggle_visibility(win: &MainWindow) {
    if is_window_visible(win) {
        hide_window(win);
    } else {
        show_and_focus(win);
    }
}

pub fn read_geometry(win: &MainWindow) -> Option<Geometry> {
    win.window()
        .with_winit_window(|w| {
            let pos = w.outer_position().ok()?;
            let size = w.outer_size();
            Some(normalized_geometry(pos.x, pos.y, size.width, size.height))
        })
        .flatten()
}

pub fn restore_geometry(win: &MainWindow, geom: Geometry) {
    win.window()
        .set_size(PhysicalSize::new(geom.width.max(50), geom.height.max(200)));
    win.window()
        .set_position(PhysicalPosition::new(geom.x, geom.y));
}

pub fn reset_window_centered(win: &MainWindow) {
    let _ = win.window().with_winit_window(|w| {
        let scale = w.scale_factor();
        let target_w = (328.0 * scale) as u32;
        let target_h = (440.0 * scale) as u32;
        let _ = w.request_inner_size(slint::winit_030::winit::dpi::PhysicalSize::new(
            target_w, target_h,
        ));
        if let Some(mon) = w.current_monitor() {
            let ms = mon.size();
            let mp = mon.position();
            let x = mp.x + (ms.width as i32 - target_w as i32) / 2;
            let y = mp.y + (ms.height as i32 - target_h as i32) / 2;
            w.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(x, y));
        }
    });
    show_and_focus(win);
}

pub fn normalized_geometry(x: i32, y: i32, width: u32, height: u32) -> Geometry {
    Geometry {
        x,
        y,
        width: width.max(50),
        height: height.max(200),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_geometry_respects_minimum_dimensions() {
        let geometry = normalized_geometry(-12, 34, 1, 2);
        assert_eq!(geometry.x, -12);
        assert_eq!(geometry.y, 34);
        assert_eq!(geometry.width, 50);
        assert_eq!(geometry.height, 200);
    }
}
