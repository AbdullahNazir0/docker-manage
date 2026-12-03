mod docker;
mod error;
mod pin;
mod projects;
mod scan;
mod storage;

use error::AppResult;
use pin::{hash_pin, validate_pin, verify_pin, PinRecord};
use projects::{ProjectView, ScanSettings};
use serde::Serialize;
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use storage::{load_state, update_state};
use tauri::{Manager, State};

struct Session {
    unlocked: AtomicBool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            unlocked: AtomicBool::new(false),
        }
    }
}

impl Session {
    fn is_unlocked(&self) -> bool {
        self.unlocked.load(AtomicOrdering::SeqCst)
    }

    fn set_unlocked(&self, value: bool) {
        self.unlocked.store(value, AtomicOrdering::SeqCst);
    }
}

fn require_unlocked(session: &Session) -> AppResult<()> {
    if !session.is_unlocked() {
        return Err(error::AppError::from("App is locked. Unlock with your PIN first."));
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthStatus {
    pin_set: bool,
    unlocked: bool,
    docker_available: bool,
    projects_configured: bool,
    onboarding_step: String,
}

fn onboarding_step(pin_set: bool, unlocked: bool, projects_configured: bool) -> String {
    if !pin_set {
        return "create_pin".into();
    }
    if !unlocked {
        return "unlock".into();
    }
    if !projects_configured {
        return "projects_folder".into();
    }
    "ready".into()
}

fn sort_project_views(mut views: Vec<ProjectView>) -> Vec<ProjectView> {
    views.sort_by(|a, b| match (a.running, b.running) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => a
            .name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.path.cmp(&b.path)),
    });
    views
}

#[tauri::command]
fn get_auth_status(session: State<'_, Session>) -> AppResult<AuthStatus> {
    let state = load_state()?;
    let pin_set = state.pin.is_some();
    let unlocked = session.is_unlocked();
    let projects_configured = state
        .projects_root
        .as_ref()
        .map(|p| !p.is_empty())
        .unwrap_or(false);

    Ok(AuthStatus {
        pin_set,
        unlocked,
        docker_available: docker::docker_available(),
        projects_configured,
        onboarding_step: onboarding_step(pin_set, unlocked, projects_configured),
    })
}

#[tauri::command]
fn setup_pin(pin: String, confirm: String, session: State<'_, Session>) -> AppResult<AuthStatus> {
    if pin != confirm {
        return Err(error::AppError::from("PINs do not match"));
    }
    validate_pin(&pin)?;

    update_state(|state| {
        if state.pin.is_some() {
            return Err(error::AppError::from("PIN is already set. Unlock instead."));
        }
        let now = pin::now_iso();
        state.pin = Some(PinRecord {
            hash: hash_pin(&pin)?,
            created_at: now.clone(),
            updated_at: now,
        });
        Ok(())
    })?;

    session.set_unlocked(true);
    get_auth_status(session)
}

#[tauri::command]
fn unlock(pin: String, session: State<'_, Session>) -> AppResult<AuthStatus> {
    let state = load_state()?;
    let record = state
        .pin
        .as_ref()
        .ok_or_else(|| error::AppError::from("No PIN has been set yet"))?;

    if !verify_pin(&pin, &record.hash)? {
        return Err(error::AppError::from("Incorrect PIN"));
    }

    session.set_unlocked(true);
    get_auth_status(session)
}

#[tauri::command]
fn lock(session: State<'_, Session>) -> AppResult<AuthStatus> {
    session.set_unlocked(false);
    get_auth_status(session)
}

#[tauri::command]
fn change_pin(
    current_pin: String,
    new_pin: String,
    confirm: String,
    session: State<'_, Session>,
) -> AppResult<()> {
    require_unlocked(&session)?;
    if new_pin != confirm {
        return Err(error::AppError::from("New PINs do not match"));
    }
    validate_pin(&new_pin)?;

    update_state(|state| {
        let record = state
            .pin
            .as_ref()
            .ok_or_else(|| error::AppError::from("No PIN has been set yet"))?;

        if !verify_pin(&current_pin, &record.hash)? {
            return Err(error::AppError::from("Current PIN is incorrect"));
        }

        let now = pin::now_iso();
        let created_at = record.created_at.clone();
        state.pin = Some(PinRecord {
            hash: hash_pin(&new_pin)?,
            created_at,
            updated_at: now,
        });
        Ok(())
    })
}

#[tauri::command]
fn get_scan_settings(session: State<'_, Session>) -> AppResult<ScanSettings> {
    require_unlocked(&session)?;
    projects::get_scan_settings()
}

#[tauri::command]
fn set_scan_settings(
    projects_root: String,
    scan_depth: u32,
    session: State<'_, Session>,
) -> AppResult<ScanSettings> {
    require_unlocked(&session)?;
    projects::set_scan_settings(projects_root, scan_depth)
}

#[tauri::command]
fn list_projects(session: State<'_, Session>) -> AppResult<Vec<ProjectView>> {
    require_unlocked(&session)?;
    let records = projects::list_scanned_records()?;
    let views = records.into_iter().map(docker::project_view).collect();
    Ok(sort_project_views(views))
}

#[tauri::command]
fn start_project(id: String, session: State<'_, Session>) -> AppResult<ProjectView> {
    require_unlocked(&session)?;
    let record = projects::find_project(&id)?;
    docker::start_project(&record)?;
    Ok(docker::project_view(record))
}

#[tauri::command]
fn stop_project(id: String, session: State<'_, Session>) -> AppResult<ProjectView> {
    require_unlocked(&session)?;
    let record = projects::find_project(&id)?;
    docker::stop_project(&record)?;
    Ok(docker::project_view(record))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Session::default())
        .invoke_handler(tauri::generate_handler![
            get_auth_status,
            setup_pin,
            unlock,
            lock,
            change_pin,
            get_scan_settings,
            set_scan_settings,
            list_projects,
            start_project,
            stop_project,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Dockgate");
                // Prefer a mid-size PNG for reliable Linux taskbar/window icons.
                let icon_bytes = include_bytes!("../icons/128x128.png");
                if let Ok(icon) = tauri::image::Image::from_bytes(icon_bytes) {
                    let _ = window.set_icon(icon);
                } else if let Ok(icon) =
                    tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
                {
                    let _ = window.set_icon(icon);
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Dockgate");
}
