use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// 跨版本保留的 UI 偏好设置（原存在 webview 的 localStorage 中）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSettings {
    #[serde(default = "default_true")]
    pub auto_hide_enabled: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            auto_hide_enabled: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::models::AppState;

    #[test]
    fn old_state_without_settings_defaults_auto_hide_to_true() {
        let json = r#"{"schema_version":3,"categories":[],"active_index":0,"is_pinned":false}"#;
        let state: AppState = serde_json::from_str(json).unwrap();
        assert!(state.settings.auto_hide_enabled);
    }

    #[test]
    fn settings_roundtrip_through_json() {
        let mut state = AppState::default();
        state.settings.auto_hide_enabled = false;
        let json = serde_json::to_string(&state).unwrap();
        let back: AppState = serde_json::from_str(&json).unwrap();
        assert!(!back.settings.auto_hide_enabled);
    }
}
