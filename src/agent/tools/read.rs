use std::{
    fs,
    path::{Path, PathBuf},
};

use color_eyre::eyre::{Result, eyre};

use crate::agent::tools::tool::ToolOutput;

fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}

fn resolve_existing(root: &Path, relative: &str) -> Result<PathBuf> {
    let canon_root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());

    let relative = relative
        .trim()
        .trim_start_matches(|c| c == '/' || c == '\\');
    let joined = canon_root.join(relative);

    let canon = std::fs::canonicalize(&joined)
        .map_err(|e| eyre!("No se pudo abrir '{}': {e}", display_path(&joined)))?;

    if !canon.starts_with(&canon_root) {
        return Err(eyre!(
            "Ruta fuera del espacio de trabajo: {}",
            display_path(&canon)
        ));
    }

    Ok(canon)
}

pub async fn read_file(
    root: &Path,
    path: String,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Result<ToolOutput> {
    let canon = resolve_existing(root, &path)?;

    let content = match fs::read_to_string(&canon) {
        Ok(s) => s,
        Err(e) => return Err(eyre!("No se pudo leer '{}': {e}", display_path(&canon))),
    };

    let lines: Vec<&str> = content.lines().collect();

    let start = start_line.unwrap_or(1).max(1);
    let end = end_line.unwrap_or(start + 200).min(lines.len());

    if start > lines.len() {
        return Ok(ToolOutput {
            for_agent: "Empty file".to_string(),
            for_tui: "Empty file".to_string(),
        });
    }

    let text = lines[start - 1..end]
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{}: {line}", start + i))
        .collect::<Vec<_>>()
        .join("\n");

    Ok(ToolOutput {
        for_agent: text,
        for_tui: format!("Reading: {}", display_path(&canon)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reads_file_inside_root() {
        let root = std::env::temp_dir().join("kakatui_read_test_ok");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("sample.txt"), "uno\ndos\ntres\n").unwrap();

        let out = read_file(&root, "sample.txt".to_string(), None, None)
            .await
            .unwrap();

        assert!(out.for_agent.contains("1: uno"));
        assert!(out.for_agent.contains("2: dos"));

        std::fs::remove_dir_all(&root).ok();
    }

    #[tokio::test]
    async fn rejects_path_outside_root() {
        let base = std::env::temp_dir().join("kakatui_read_test_outside");
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(base.join("outside.txt"), "secreto").unwrap();

        let err = read_file(&root, "../outside.txt".to_string(), None, None)
            .await
            .unwrap_err();

        assert!(err.to_string().contains("fuera del espacio"));

        std::fs::remove_dir_all(&base).ok();
    }
}
