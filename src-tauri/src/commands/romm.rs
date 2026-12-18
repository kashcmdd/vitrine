//! Thin Tauri adapters for the RomM read-only remote library provider.
//!
//! No branching logic lives here: each command calls one `RommService` method
//! and converts its typed error to the string Tauri serialises.

use tauri::State;
use vitrine_core::romm::{
    RommConfigInput, RommConnectionInput, RommConnectionTest, RommError, RommLibrarySnapshot,
    RommService, RommStatus,
};

use crate::state::AppState;

fn error_message(error: RommError) -> String {
    error.to_string()
}

#[tauri::command]
pub async fn romm_status(state: State<'_, AppState>) -> Result<RommStatus, String> {
    RommService::new(&state.db, &state.secrets)
        .status()
        .await
        .map_err(error_message)
}

#[tauri::command]
pub async fn romm_save_config(
    state: State<'_, AppState>,
    input: RommConfigInput,
) -> Result<RommStatus, String> {
    RommService::new(&state.db, &state.secrets)
        .save_config(input)
        .await
        .map_err(error_message)
}

#[tauri::command]
pub async fn romm_disconnect(state: State<'_, AppState>) -> Result<RommStatus, String> {
    RommService::new(&state.db, &state.secrets)
        .disconnect()
        .await
        .map_err(error_message)
}

#[tauri::command]
pub async fn romm_test_connection(
    state: State<'_, AppState>,
    input: RommConnectionInput,
) -> Result<RommConnectionTest, String> {
    RommService::new(&state.db, &state.secrets)
        .test_connection(input)
        .await
        .map_err(error_message)
}

#[tauri::command]
pub async fn romm_sync_library(state: State<'_, AppState>) -> Result<RommLibrarySnapshot, String> {
    RommService::new(&state.db, &state.secrets)
        .sync_library()
        .await
        .map_err(error_message)
}

#[tauri::command]
pub async fn romm_cached_library(
    state: State<'_, AppState>,
) -> Result<Option<RommLibrarySnapshot>, String> {
    RommService::new(&state.db, &state.secrets)
        .cached_library()
        .await
        .map_err(error_message)
}
