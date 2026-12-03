use crate::error::{AppError, AppResult};
use crate::projects::ProjectRecord;
use crate::storage::resolve_compose_file;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".vscode",
];

pub fn scan_projects(root: &Path, depth: u32) -> AppResult<Vec<ProjectRecord>> {
    if depth == 0 {
        return Err(AppError::from("Scan depth must be at least 1"));
    }

    let canonical = root
        .canonicalize()
        .map_err(|_| AppError::from("Projects folder does not exist or is not readable"))?;

    if !canonical.is_dir() {
        return Err(AppError::from("Projects path is not a directory"));
    }

    let mut found: Vec<PathBuf> = Vec::new();
    walk(&canonical, 0, depth, &mut found)?;

    let mut records = Vec::with_capacity(found.len());
    let mut seen = HashSet::new();

    for dir in found {
        let record = ProjectRecord::from_directory(&dir, None)?;
        if seen.insert(record.path.clone()) {
            records.push(record);
        }
    }

    records.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(records)
}

fn walk(dir: &Path, current_depth: u32, max_depth: u32, out: &mut Vec<PathBuf>) -> AppResult<()> {
    // Keep every compose project we find, including parents with nested compose projects.
    if resolve_compose_file(dir).is_some() {
        out.push(dir.to_path_buf());
    }

    if current_depth >= max_depth {
        return Ok(());
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(()),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        walk(&path, current_depth + 1, max_depth, out)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("dockgate-scan-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn depth_one_finds_direct_children_only() {
        let root = temp_root();
        let a = root.join("alpha");
        let nested = root.join("parent").join("beta");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&nested).unwrap();
        fs::write(a.join("compose.yaml"), "services: {}\n").unwrap();
        fs::write(nested.join("compose.yaml"), "services: {}\n").unwrap();

        let found = scan_projects(&root, 1).unwrap();
        let names: Vec<_> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["alpha"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn depth_two_includes_nested() {
        let root = temp_root();
        let nested = root.join("parent").join("beta");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("docker-compose.yml"), "services: {}\n").unwrap();

        let found = scan_projects(&root, 2).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "beta");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn keeps_parent_and_nested_compose_projects() {
        let root = temp_root();
        let child = root.join("api");
        fs::create_dir_all(&child).unwrap();
        fs::write(root.join("compose.yaml"), "services: {}\n").unwrap();
        fs::write(child.join("compose.yaml"), "services: {}\n").unwrap();

        let found = scan_projects(&root, 1).unwrap();
        let mut names: Vec<_> = found.iter().map(|p| p.name.clone()).collect();
        names.sort();
        assert_eq!(names.len(), 2);
        assert!(names.iter().any(|n| n == "api"));
        assert!(names.iter().any(|n| n == root.file_name().unwrap().to_string_lossy().as_ref()));
        let _ = fs::remove_dir_all(root);
    }
}
