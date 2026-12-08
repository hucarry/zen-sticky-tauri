use crate::{Bridge, MainWindow};
use slint::winit_030::winit::dpi::{PhysicalPosition, PhysicalSize};
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use zen_core::Store;

static EXPANDED_WIDTH_PX: AtomicU32 = AtomicU32::new(0);
const DEFAULT_WINDOW_WIDTH: f64 = 328.0;

pub fn looks_expanded(width_px: u32, tab_px: u32) -> bool {
    width_px > tab_px.saturating_mul(2)
}

pub fn width_to_restore(remembered_px: u32, tab_px: u32, scale: f64) -> u32 {
    if looks_expanded(remembered_px, tab_px) {
        remembered_px
    } else {
        ((DEFAULT_WINDOW_WIDTH * scale) as u32).max(tab_px.saturating_add(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    None,
    Left,
    Right,
}

impl DockSide {
    pub fn as_str(self) -> &'static str {
        match self {
            DockSide::None => "none",
            DockSide::Left => "left",
            DockSide::Right => "right",
        }
    }

    pub fn from_str_val(s: &str) -> Self {
        match s {
            "left" => DockSide::Left,
            "right" => DockSide::Right,
            _ => DockSide::None,
        }
    }
}

pub fn detect_dock_side(win: &MainWindow) -> DockSide {
    win.window()
        .with_winit_window(|w| {
            let mon = w.current_monitor()?;
            let mon_size = mon.size();
            let mon_pos = mon.position();
            let win_pos = w.outer_position().ok()?;
            let win_size = w.outer_size();
            let scale = mon.scale_factor();

            let threshold = (65.0 * scale) as i32;
            let right_edge = mon_pos.x + mon_size.width as i32;
            let win_right = win_pos.x + win_size.width as i32;

            if win_right >= (right_edge - threshold) {
                Some(DockSide::Right)
            } else if win_pos.x <= (mon_pos.x + threshold) {
                Some(DockSide::Left)
            } else {
                Some(DockSide::None)
            }
        })
        .flatten()
        .unwrap_or(DockSide::None)
}

pub fn apply_dock_state(win: &MainWindow, side: DockSide, collapsed: bool) {
    let _ = win.window().with_winit_window(|w| {
        let Some(mon) = w.current_monitor() else {
            return;
        };
        let mon_size = mon.size();
        let mon_pos = mon.position();
        let Ok(win_pos) = w.outer_position() else {
            return;
        };
        let win_size = w.outer_size();
        let scale = mon.scale_factor();

        let tab_px = (58.0 * scale) as i32;
        let tab_px_u32 = tab_px.max(1) as u32;

        if collapsed && looks_expanded(win_size.width, tab_px_u32) {
            EXPANDED_WIDTH_PX.store(win_size.width, Ordering::Relaxed);
        }
        let remembered = EXPANDED_WIDTH_PX.load(Ordering::Relaxed);

        match side {
            DockSide::Right => {
                let right_edge = mon_pos.x + mon_size.width as i32;
                let target_x = if collapsed {
                    right_edge - tab_px
                } else {
                    let mut width = win_size.width;
                    if !looks_expanded(width, tab_px_u32) {
                        width = width_to_restore(remembered, tab_px_u32, scale);
                        let _ = w.request_inner_size(PhysicalSize::new(width, win_size.height));
                    }
                    right_edge - width as i32
                };
                w.set_outer_position(PhysicalPosition::new(target_x, win_pos.y));
            }
            DockSide::Left => {
                if collapsed {
                    w.set_outer_position(PhysicalPosition::new(mon_pos.x, win_pos.y));
                    let _ = w.request_inner_size(PhysicalSize::new(tab_px_u32, win_size.height));
                } else {
                    let full_width = width_to_restore(remembered, tab_px_u32, scale);
                    w.set_outer_position(PhysicalPosition::new(mon_pos.x, win_pos.y));
                    let _ = w.request_inner_size(PhysicalSize::new(full_width, win_size.height));
                }
            }
            DockSide::None => {}
        }
    });
}

/// UI 线程上的贴边停靠状态机，负责延时收起与鼠标进出展开。
pub struct DockController {
    collapse_gen: Rc<RefCell<u64>>,
    check_gen: Rc<RefCell<u64>>,
}

impl DockController {
    pub fn new() -> Self {
        Self {
            collapse_gen: Rc::new(RefCell::new(0)),
            check_gen: Rc::new(RefCell::new(0)),
        }
    }

    pub fn cancel_collapse(&self) {
        let mut g = self.collapse_gen.borrow_mut();
        *g = g.wrapping_add(1);
    }

    pub fn schedule_collapse(
        &self,
        win: &MainWindow,
        store: &std::sync::Arc<Store>,
        delay_ms: u64,
    ) {
        let next_gen = {
            let mut g = self.collapse_gen.borrow_mut();
            *g = g.wrapping_add(1);
            *g
        };
        let gen_ref = Rc::clone(&self.collapse_gen);
        let weak = win.as_weak();
        let store_ref = std::sync::Arc::clone(store);

        slint::Timer::single_shot(Duration::from_millis(delay_ms), move || {
            if *gen_ref.borrow() != next_gen {
                return;
            }
            let Some(w) = weak.upgrade() else {
                return;
            };
            let enabled = store_ref.read(|s| s.settings.auto_hide_enabled);
            if !enabled {
                return;
            }
            let bridge = w.global::<Bridge>();
            let side = DockSide::from_str_val(&bridge.get_dock_side());
            if side == DockSide::None {
                return;
            }
            if bridge.get_show_new_cat_drawer()
                || bridge.get_show_more_menu()
                || bridge.get_show_time_picker()
                || bridge.get_show_edit_tab_drawer()
            {
                return;
            }
            bridge.set_is_collapsed(true);
            apply_dock_state(&w, side, true);
        });
    }

    pub fn schedule_dock_check(
        &self,
        win: &MainWindow,
        store: &std::sync::Arc<Store>,
        delay_ms: u64,
    ) {
        let next_gen = {
            let mut g = self.check_gen.borrow_mut();
            *g = g.wrapping_add(1);
            *g
        };
        let gen_ref = Rc::clone(&self.check_gen);
        let collapse_gen = Rc::clone(&self.collapse_gen);
        let weak = win.as_weak();
        let store_ref = std::sync::Arc::clone(store);

        slint::Timer::single_shot(Duration::from_millis(delay_ms), move || {
            if *gen_ref.borrow() != next_gen {
                return;
            }
            let Some(w) = weak.upgrade() else {
                return;
            };
            let enabled = store_ref.read(|s| s.settings.auto_hide_enabled);
            if !enabled {
                return;
            }
            let side = detect_dock_side(&w);
            let bridge = w.global::<Bridge>();
            bridge.set_dock_side(side.as_str().into());
            if side != DockSide::None {
                let c_next = {
                    let mut g = collapse_gen.borrow_mut();
                    *g = g.wrapping_add(1);
                    *g
                };
                let c_ref = Rc::clone(&collapse_gen);
                let weak2 = w.as_weak();
                let store2 = std::sync::Arc::clone(&store_ref);
                slint::Timer::single_shot(Duration::from_millis(1000), move || {
                    if *c_ref.borrow() != c_next {
                        return;
                    }
                    let Some(w2) = weak2.upgrade() else { return };
                    if !store2.read(|s| s.settings.auto_hide_enabled) {
                        return;
                    }
                    let b = w2.global::<Bridge>();
                    let cur_side = DockSide::from_str_val(&b.get_dock_side());
                    if cur_side != DockSide::None {
                        b.set_is_collapsed(true);
                        apply_dock_state(&w2, cur_side, true);
                    }
                });
            } else {
                bridge.set_is_collapsed(false);
            }
        });
    }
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
}
