#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod app;
mod debounce;
mod handlers;
mod platform;
mod vm;

fn main() {
    let startup_begin = std::time::Instant::now();
    let Some(_single_guard) = platform::single::acquire_or_focus_existing() else {
        return;
    };
    app::run(startup_begin);
}
