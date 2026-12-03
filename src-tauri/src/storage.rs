use crate::error::{AppError, AppResult};
use crate::pin::PinRecord;
use crate::projects::ProjectRecord;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub pin: Option<PinRecord>,
    #[serde(default)]
    pub projects_root: Option<String>,
    #[serde(default = "default_scan_depth")]
    pub scan_depth: u32,
    /// Legacy manual project list. Kept for backward-compatible deserialization.
    #[serde(default)]
    pub projects: Vec<ProjectRecord>,
}

fn default_scan_depth() -> u32 {
    1
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            pin: None,
            projects_root: None,
            scan_depth: 1,
            projects: Vec::new(),
        }
    }
}

pub fn data_dir() -> AppResult<PathBuf> {
    let base = dirs::data_dir().ok_or_else(|| AppError::from("Could not resolve app data directory"))?;
    let dir = base.join("dockgate");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn state_path() -> AppResult<PathBuf> {
    Ok(data_dir()?.join("state.json"))
}

pub fn load_state() -> AppResult<AppState> {
    let path = state_path()?;
    if !path.exists() {
        return Ok(AppState::default());
    }
    let raw = fs::read_to_string(&path)?;
    let mut state: AppState = serde_json::from_str(&raw)?;
    if state.scan_depth == 0 {
        state.scan_depth = 1;
    }
    Ok(state)
}

pub fn save_state(state: &AppState) -> AppResult<()> {
    let path = state_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(state)?)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn update_state<F, T>(mutator: F) -> AppResult<T>
where
    F: FnOnce(&mut AppState) -> AppResult<T>,
{
    let mut state = load_state()?;
    let result = mutator(&mut state)?;
    save_state(&state)?;
    Ok(result)
}

pub fn resolve_compose_file(project_dir: &Path) -> Option<PathBuf> {
    const CANDIDATES: &[&str] = &[
        "compose.yaml",
        "compose.yml",
        "docker-compose.yaml",
        "docker-compose.yml",
    ];

    for name in CANDIDATES {
        let candidate = project_dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
