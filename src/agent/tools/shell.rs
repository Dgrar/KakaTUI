use std::{path::Path, time::Duration};

use color_eyre::eyre::{Result, eyre};
use tokio::{process::Command, time::timeout};

use crate::agent::tools::tool::ToolOutput;

pub const WHITELISTED_COMMANDS: &[&str] = &[
    "cargo", "git", "ls", "dir", "pwd", "echo", "cat", "head", "tail", "wc", "rg", "grep", "find",
    "where", "which", "rustc",
];

const CARGO_ALLOWED_SUBCOMMANDS: &[&str] = &[
    "test", "check", "build", "clippy", "metadata", "tree", "version", "doc",
];

const GIT_ALLOWED_SUBCOMMANDS: &[&str] = &[
    "status",
    "log",
    "diff",
    "show",
    "rev-parse",
    "ls-files",
    "blame",
    "describe",
];

pub fn is_auto_approved(cmd: &str, args: &[String]) -> bool {
    let program = Path::new(cmd)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(cmd);

    let subcommand = args.first().map(String::as_str);

    match program {
        "cargo" => subcommand.is_some_and(|sub| CARGO_ALLOWED_SUBCOMMANDS.contains(&sub)),
        "git" => subcommand.is_some_and(|sub| GIT_ALLOWED_SUBCOMMANDS.contains(&sub)),
        _ => WHITELISTED_COMMANDS.contains(&program),
    }
}

pub async fn execute_command(
    program: String,
    args: &[String],
    timeout_secs: Option<u64>,
) -> Result<ToolOutput> {
    let mut cmd = Command::new(&program);
    cmd.args(args).kill_on_drop(true);

    let limit = Duration::from_secs(timeout_secs.unwrap_or(20));

    let output = match timeout(limit, cmd.output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => {
            return Err(eyre!("Error: {e}"));
        }
        Err(e) => {
            return Err(eyre!("Timeout: {e}"));
        }
    };

    let formated_command = format!("{program} {}", args.join(" "));

    let format_out = |bytes: Vec<u8>| -> String {
        let s = String::from_utf8_lossy(&bytes);
        s.chars().take(4000).collect()
    };

    Ok(ToolOutput {
        for_agent: format!(
            "Status: {} Stderr: {} Stdout: {}",
            output.status,
            format_out(output.stderr),
            format_out(output.stdout)
        ),
        for_tui: format!("Executing: {formated_command}"),
    })
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    #[tokio::test]
    async fn command_test() {
        let result =
            execute_command("cargo".to_string(), ["-V".to_string()].as_slice(), None).await;

        assert!(result.is_ok())
    }
    #[tokio::test]
    async fn command_err_test() {
        let result = execute_command(
            "kakatui".to_string(),
            ["-V
        "
            .to_string()]
            .as_slice(),
            Some(2),
        )
        .await;
        assert!(result.is_ok());
    }
}

#[cfg(test)]
mod whitelist_tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn allows_whitelisted_commands() {
        assert!(is_auto_approved("ls", &args(&[])));
        assert!(is_auto_approved("cargo", &args(&["test"])));
        assert!(is_auto_approved("cargo.exe", &args(&["clippy"])));
        assert!(is_auto_approved("git", &args(&["status"])));
        assert!(is_auto_approved("git.exe", &args(&["log", "-n", "5"])));
    }

    #[test]
    fn rejects_non_whitelisted_or_dangerous_commands() {
        assert!(!is_auto_approved("rm", &args(&["-rf", "target"])));
        assert!(!is_auto_approved("cargo", &args(&["clean"])));
        assert!(!is_auto_approved("cargo", &args(&["publish"])));
        assert!(!is_auto_approved("cargo", &args(&[])));
        assert!(!is_auto_approved("git", &args(&["push"])));
        assert!(!is_auto_approved("git", &args(&["reset", "--hard"])));
    }
}
