//! 设置相关命令。

use tauri::{AppHandle, Emitter, State};

use crate::domain::settings::Settings;
use crate::events;
use crate::service::tray;
use crate::state::SharedState;

#[tauri::command]
pub fn get_settings(state: State<'_, SharedState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, SharedState>,
    settings: Settings,
) -> Settings {
    let saved = state.replace_settings(settings);

    // 设置改动可能影响"是否活跃"、也可能换了统计口径，先重算展示值再刷托盘。
    let refreshed = state.refresh_live_status(crate::domain::time::now_ms());
    tray::refresh_labels(&app, saved.language, saved.stats_mode, refreshed.today_active_ms);
    let _ = app.emit(events::SETTINGS_CHANGED, &saved);
    let _ = app.emit(events::LIVE_STATUS, &refreshed);

    saved
}
