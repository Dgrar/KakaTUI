use std::{
    fmt::format,
    fs,
    path::{Component, Path, PathBuf},
};

use color_eyre::eyre::{Result, eyre};
use tokio::fs::create_dir_all;

use crate::agent::tools::tool::ToolOutput;

fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}

fn resolve_target(root: &Path, relative: &str) -> Result<PathBuf> {
    let canon_root = fs::canonicalize(root)
        .map_err(|e| eyre!("Error al canonizar la raíz del proyecto: {e}"))?;

    let rel_path = Path::new(relative.trim());

    if rel_path.is_absolute() {
        return Err(eyre!("La ruta debe ser relativa al espacio de trabajo"));
    }

    let mut target = canon_root.clone();
    for component in rel_path.components() {
        match component {
            Component::Normal(part) => target.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !target.pop() || !target.starts_with(&canon_root) {
                    return Err(eyre!("Ruta fuera del espacio de trabajo"));
                }
            }
            _ => return Err(eyre!("Componente de ruta no válido")),
        }
    }

    if target.exists() {
        let canon_target = fs::canonicalize(&target)?;
        if !canon_target.starts_with(&canon_root) {
            return Err(eyre!(
                "Ruta fuera del espacio de trabajo: {}",
                display_path(&canon_target)
            ));
        }
        return Ok(canon_target);
    }

    Ok(target)
}

pub async fn write_file(root: &Path, file: String, content: String) -> Result<ToolOutput> {
    let canon = resolve_target(root, &file)?;

    if let Some(parent) = canon.parent() {
        create_dir_all(parent).await?;
    }

    tokio::fs::write(&canon, &content).await?;

    Ok(ToolOutput {
        for_agent: content,
        for_tui: format!("Editing {}", display_path(&canon)),
    })
}
