use crate::error::{AppError, AppResult};
use crate::projects::{ProjectRecord, ProjectView};
use serde::Deserialize;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct ComposePsRow {
    #[serde(default, alias = "State")]
    state: Option<String>,
    #[serde(default, alias = "Status")]
    status: Option<String>,
}

fn docker_compose() -> Command {
    let mut cmd = Command::new("docker");
    cmd.arg("compose");
    cmd
}

fn run_compose(project: &ProjectRecord, args: &[&str]) -> AppResult<String> {
    let dir = project.directory();
    if !dir.is_dir() {
        return Err(AppError::from(format!(
            "Project folder is missing: {}",
            project.path
        )));
    }

    let output = docker_compose()
        .current_dir(&dir)
        .args(["-f", &project.compose_file])
        .args(args)
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::from("Docker is not installed or not on PATH")
            } else {
                AppError::from(format!("Failed to run docker compose: {e}"))
            }
        })?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !stdout.is_empty() {
            return Ok(stdout);
        }
        return Ok(stderr);
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if !stderr.is_empty() {
        stderr
    } else if !stdout.is_empty() {
        stdout
    } else {
        format!("docker compose exited with {}", output.status)
    };
    Err(AppError::from(detail))
}

pub fn is_running(project: &ProjectRecord) -> AppResult<bool> {
    let output = docker_compose()
        .current_dir(project.directory())
        .args(["-f", &project.compose_file, "ps", "--format", "json"])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::from("Docker is not installed or not on PATH")
            } else {
                AppError::from(format!("Failed to query docker compose: {e}"))
            }
        })?;

    if !output.status.success() {
        // Project may be unknown / never started — treat as stopped.
        return Ok(false);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_running_from_ps(&stdout))
}

fn parse_running_from_ps(stdout: &str) -> bool {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return false;
    }

    // Newer Docker Compose emits one JSON object per line.
    // Older versions may emit a JSON array.
    if trimmed.starts_with('[') {
        if let Ok(rows) = serde_json::from_str::<Vec<ComposePsRow>>(trimmed) {
            return rows.iter().any(row_is_running);
        }
    }

    for line in trimmed.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(row) = serde_json::from_str::<ComposePsRow>(line) {
            if row_is_running(&row) {
                return true;
            }
        }
    }

    false
}

fn row_is_running(row: &ComposePsRow) -> bool {
    let value = row
        .state
        .as_deref()
        .or(row.status.as_deref())
        .unwrap_or("")
        .to_ascii_lowercase();

    value.contains("running") || value == "up" || value.starts_with("up ")
}

pub fn start_project(project: &ProjectRecord) -> AppResult<()> {
    run_compose(project, &["up", "-d"])?;
    Ok(())
}

pub fn stop_project(project: &ProjectRecord) -> AppResult<()> {
    // Intentionally no -v: volumes are preserved.
    run_compose(project, &["down"])?;
    Ok(())
}

pub fn project_view(project: ProjectRecord) -> ProjectView {
    let running = is_running(&project).unwrap_or(false);
    ProjectView {
        id: project.id,
        name: project.name,
        path: project.path,
        compose_file: project.compose_file,
        running,
        status_label: if running { "Running".into() } else { "Stopped".into() },
        busy: false,
    }
}

pub fn docker_available() -> bool {
    Command::new("docker")
        .args(["compose", "version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_line_delimited_running_state() {
        let stdout = r#"{"State":"running","Name":"web"}
{"State":"exited","Name":"worker"}"#;
        assert!(parse_running_from_ps(stdout));
    }

    #[test]
    fn parses_array_payload() {
        let stdout = r#"[{"state":"exited"},{"state":"running"}]"#;
        assert!(parse_running_from_ps(stdout));
    }

    #[test]
    fn empty_means_stopped() {
        assert!(!parse_running_from_ps(""));
        assert!(!parse_running_from_ps("[]"));
    }
}
