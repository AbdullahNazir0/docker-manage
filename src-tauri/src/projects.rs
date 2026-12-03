use crate::error::{AppError, AppResult};
use crate::storage::{self, resolve_compose_file};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    pub compose_file: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub id: String,
    pub name: String,
    pub path: String,
    pub compose_file: String,
    pub running: bool,
    pub status_label: String,
    pub busy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSettings {
    pub projects_root: Option<String>,
    pub scan_depth: u32,
}

impl Default for ScanSettings {
    fn default() -> Self {
        Self {
            projects_root: None,
            scan_depth: 1,
        }
    }
}

fn stable_id_for_path(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.display().to_string().hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

impl ProjectRecord {
    pub fn from_directory(dir: &Path, custom_name: Option<String>) -> AppResult<Self> {
        let canonical = dir
            .canonicalize()
            .map_err(|_| AppError::from("Project folder does not exist or is not readable"))?;

        if !canonical.is_dir() {
            return Err(AppError::from("Selected path is not a directory"));
        }

        let compose = resolve_compose_file(&canonical).ok_or_else(|| {
            AppError::from(
                "No compose file found. Expected compose.yaml, compose.yml, docker-compose.yaml, or docker-compose.yml",
            )
        })?;

        let name = custom_name.unwrap_or_else(|| {
            canonical
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .to_string()
        });

        Ok(Self {
            id: stable_id_for_path(&canonical),
            name,
            path: canonical.display().to_string(),
            compose_file: compose
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("compose.yaml")
                .to_string(),
            created_at: crate::pin::now_iso(),
        })
    }

    pub fn directory(&self) -> PathBuf {
        PathBuf::from(&self.path)
    }
}

pub fn get_scan_settings() -> AppResult<ScanSettings> {
    let state = storage::load_state()?;
    Ok(ScanSettings {
        projects_root: state.projects_root,
        scan_depth: state.scan_depth.max(1),
    })
}

pub fn set_scan_settings(projects_root: String, scan_depth: u32) -> AppResult<ScanSettings> {
    if scan_depth == 0 || scan_depth > 6 {
        return Err(AppError::from("Scan depth must be between 1 and 6"));
    }

    let canonical = Path::new(&projects_root)
        .canonicalize()
        .map_err(|_| AppError::from("Projects folder does not exist or is not readable"))?;
    if !canonical.is_dir() {
        return Err(AppError::from("Projects path is not a directory"));
    }

    let settings = ScanSettings {
        projects_root: Some(canonical.display().to_string()),
        scan_depth,
    };

    storage::update_state(|state| {
        state.projects_root = settings.projects_root.clone();
        state.scan_depth = settings.scan_depth;
        // Scanned projects are ephemeral; clear any legacy manual list.
        state.projects.clear();
        Ok(())
    })?;

    Ok(settings)
}

pub fn list_scanned_records() -> AppResult<Vec<ProjectRecord>> {
    let settings = get_scan_settings()?;
    let Some(root) = settings.projects_root.as_ref() else {
        return Ok(Vec::new());
    };
    crate::scan::scan_projects(Path::new(root), settings.scan_depth)
}

pub fn find_project(id: &str) -> AppResult<ProjectRecord> {
    list_scanned_records()?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| AppError::from("Project not found. Refresh and try again."))
}
