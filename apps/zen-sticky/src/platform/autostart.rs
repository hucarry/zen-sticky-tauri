use auto_launch::AutoLaunchBuilder;

pub fn is_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(exe_str) = exe.to_str() else {
        return false;
    };
    let Ok(launcher) = AutoLaunchBuilder::new()
        .set_app_name("Zen Sticky")
        .set_app_path(exe_str)
        .build()
    else {
        return false;
    };
    launcher.is_enabled().unwrap_or(false)
}

pub fn toggle() -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe.to_str().ok_or("无法解析可执行文件路径")?;
    let launcher = AutoLaunchBuilder::new()
        .set_app_name("Zen Sticky")
        .set_app_path(exe_str)
        .build()
        .map_err(|e| e.to_string())?;

    let currently = launcher.is_enabled().unwrap_or(false);
    if currently {
        launcher.disable().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        launcher.enable().map_err(|e| e.to_string())?;
        Ok(true)
    }
}
