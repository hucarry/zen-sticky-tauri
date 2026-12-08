use crate::commands::AppStateWrapper;
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{AppHandle, Runtime, State, WebviewWindow};

#[tauri::command]
pub fn close_window(window: WebviewWindow) {
    let _ = window.hide();
}

#[tauri::command]
pub fn exit_app(app: AppHandle, window: WebviewWindow, app_state: State<'_, AppStateWrapper>) {
    let _ = persist_window_geometry(&window, &app_state);
    app_state.persist_latest();
    app.exit(0);
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn start_dragging(window: WebviewWindow) {
    let _ = window.start_dragging();
}

/// 保存当前原生窗口的实际位置和尺寸。窗口移动/缩放事件由前端节流后调用，
/// 不进入内容撤销栈，但和便签数据一起原子落盘。
#[tauri::command(async)]
pub fn save_window_geometry(
    window: WebviewWindow,
    app_state: State<'_, AppStateWrapper>,
) -> Result<(), String> {
    let position = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    {
        let mut guard = app_state.state.lock().unwrap();
        guard.window_geometry = Some(normalized_geometry(position, size));
    }
    app_state.schedule_persist();
    Ok(())
}

pub(crate) fn persist_window_geometry<R: Runtime>(
    window: &WebviewWindow<R>,
    app_state: &AppStateWrapper,
) -> Result<(), String> {
    let position = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    {
        let mut guard = app_state.state.lock().unwrap();
        guard.window_geometry = Some(normalized_geometry(position, size));
    }
    app_state.persist_latest();
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct DockInfoPayload {
    pub side: String,
    pub is_near_edge: bool,
    pub screen_width: i32,
    pub screen_height: i32,
    pub window_x: i32,
    pub window_y: i32,
    pub window_width: u32,
    pub window_height: u32,
}

#[tauri::command]
pub fn get_window_dock_info(window: WebviewWindow) -> Result<DockInfoPayload, String> {
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No monitor found".to_string())?;

    let mon_size = monitor.size();
    let mon_pos = monitor.position();
    let win_pos = window.outer_position().map_err(|e| e.to_string())?;
    let win_size = window.outer_size().map_err(|e| e.to_string())?;
    let scale = monitor.scale_factor();

    // 贴边感应阈值 (65 逻辑像素)
    let threshold = (65.0 * scale) as i32;
    let right_edge = mon_pos.x + mon_size.width as i32;
    let win_right = win_pos.x + win_size.width as i32;

    let is_near_right = win_right >= (right_edge - threshold);
    let is_near_left = win_pos.x <= (mon_pos.x + threshold);

    let side = if is_near_right {
        "right".to_string()
    } else if is_near_left {
        "left".to_string()
    } else {
        "none".to_string()
    };

    Ok(DockInfoPayload {
        side,
        is_near_edge: is_near_right || is_near_left,
        screen_width: mon_size.width as i32,
        screen_height: mon_size.height as i32,
        window_x: win_pos.x,
        window_y: win_pos.y,
        window_width: win_size.width,
        window_height: win_size.height,
    })
}

/// 左侧贴边收起前的窗口物理宽度，0 表示本次运行还没记录过。
static EXPANDED_WIDTH_PX: AtomicU32 = AtomicU32::new(0);

/// 默认窗口宽度（逻辑像素），没有记录可用时的兜底。
const DEFAULT_WINDOW_WIDTH: f64 = 328.0;

fn looks_expanded(width_px: u32, tab_px: u32) -> bool {
    width_px > tab_px.saturating_mul(2)
}

fn width_to_restore(remembered_px: u32, tab_px: u32, scale: f64) -> u32 {
    if looks_expanded(remembered_px, tab_px) {
        remembered_px
    } else {
        ((DEFAULT_WINDOW_WIDTH * scale) as u32).max(tab_px.saturating_add(1))
    }
}

fn normalized_geometry(
    position: tauri::PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
) -> crate::models::Geometry {
    crate::models::Geometry {
        x: position.x,
        y: position.y,
        width: size.width.max(50),
        height: size.height.max(200),
    }
}

#[tauri::command]
pub fn set_window_dock_state(
    window: WebviewWindow,
    side: String,
    state: String,
    tab_width: Option<u32>,
) -> Result<(), String> {
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No monitor found".to_string())?;

    let mon_size = monitor.size();
    let mon_pos = monitor.position();
    let win_pos = window.outer_position().map_err(|e| e.to_string())?;
    let win_size = window.outer_size().map_err(|e| e.to_string())?;
    let scale = monitor.scale_factor();

    let tab_px = ((tab_width.unwrap_or(58) as f64) * scale) as i32;
    let tab_px_u32 = tab_px.max(1) as u32;

    if state == "collapsed" && looks_expanded(win_size.width, tab_px_u32) {
        EXPANDED_WIDTH_PX.store(win_size.width, Ordering::Relaxed);
    }
    let remembered = EXPANDED_WIDTH_PX.load(Ordering::Relaxed);

    if side == "right" {
        let right_edge = mon_pos.x + mon_size.width as i32;
        let target_x = if state == "collapsed" {
            right_edge - tab_px
        } else {
            let mut width = win_size.width;
            if !looks_expanded(width, tab_px_u32) {
                width = width_to_restore(remembered, tab_px_u32, scale);
                let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                    width,
                    height: win_size.height,
                }));
            }
            right_edge - width as i32
        };
        let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
            x: target_x,
            y: win_pos.y,
        }));
    } else if side == "left" {
        if state == "collapsed" {
            let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                x: mon_pos.x,
                y: win_pos.y,
            }));
            let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                width: tab_px as u32,
                height: win_size.height,
            }));
        } else {
            let full_width = width_to_restore(remembered, tab_px_u32, scale);
            let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                x: mon_pos.x,
                y: win_pos.y,
            }));
            let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                width: full_width,
                height: win_size.height,
            }));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanding_restores_the_width_the_user_had_before_collapsing() {
        let tab = 58;
        assert_eq!(width_to_restore(900, tab, 1.0), 900);
        assert_eq!(width_to_restore(0, tab, 1.0), 328);
        assert_eq!(width_to_restore(tab, tab, 1.0), 328);
        assert_eq!(width_to_restore(0, tab * 2, 2.0), 656);
    }

    #[test]
    fn a_collapsed_width_is_never_mistaken_for_an_expanded_one() {
        assert!(!looks_expanded(58, 58));
        assert!(!looks_expanded(0, 58));
        assert!(looks_expanded(328, 58));
        let tab = 58;
        assert!(looks_expanded(width_to_restore(0, tab, 1.0), tab));
    }

    #[test]
    fn window_geometry_respects_minimum_dimensions() {
        let geometry = normalized_geometry(
            tauri::PhysicalPosition::new(-12, 34),
            tauri::PhysicalSize::new(1, 2),
        );
        assert_eq!(geometry.x, -12);
        assert_eq!(geometry.y, 34);
        assert_eq!(geometry.width, 50);
        assert_eq!(geometry.height, 200);
    }
}
