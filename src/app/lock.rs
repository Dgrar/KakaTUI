use color_eyre::eyre::{Context, Result};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::app::App;

impl App {
    pub fn create_lock(&self) -> Result<()> {
        let dir_path = self.current_dir.join(".kakatui");
        match fs::create_dir(&dir_path) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e).wrap_err_with(|| format!("Error al crear '{:?}'", dir_path)),
        }

        let gitignore_path = self.current_dir.join(".gitignore");

        create_or_edit_gitignore(gitignore_path, ".kakatui/")?;

        let lock_path = self.current_dir.join(".kakatui/session.lock");

        let mut file = OpenOptions::new()
            .write(true)
            .open(&lock_path)
            .wrap_err_with(|| format!("Error al abrir '{:?}'", lock_path))?;

        let id = std::process::id();
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
        writeln!(file, "pid={}", id)
            .wrap_err_with(|| format!("Error al escribir en '{:?}'", lock_path))?;
        writeln!(file, "started_at={}", now.as_millis())
            .wrap_err_with(|| format!("Error al escribir en '{:?}'", lock_path))?;
        Ok(())
    }
}

fn create_or_edit_gitignore(gitignore_path: PathBuf, entry: &str) -> Result<()> {
    let content: String = match fs::read_to_string(&gitignore_path) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(e).wrap_err_with(|| format!("Error al leer '{:?}'", gitignore_path));
        }
    };

    let already_ignored = content
        .lines()
        .any(|line| matches!(line.trim(), ".kakatui" | ".kakatui/"));

    if !already_ignored {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&gitignore_path)
            .wrap_err_with(|| format!("Error al abrir '{:?}'", gitignore_path))?;

        if !content.is_empty() && !content.ends_with('\n') {
            writeln!(file)?;
        }

        writeln!(file, "{}", entry)
            .wrap_err_with(|| format!("Error al escribir en '{:?}'", gitignore_path))?;
    }
    Ok(())
}
