use chrono::Local;
use std::path::PathBuf;

pub fn pick_export_path() -> Option<PathBuf> {
    let default_name = format!("zen_sticky_backup_{}.json", Local::now().format("%Y-%m-%d"));
    rfd::FileDialog::new()
        .add_filter("JSON 备份文件", &["json"])
        .set_file_name(&default_name)
        .save_file()
}

pub fn pick_import_path() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("JSON 备份文件", &["json"])
        .pick_file()
}
