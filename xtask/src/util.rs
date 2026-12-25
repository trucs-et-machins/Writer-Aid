//! Shared helpers: output, file access and running external commands.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::failure::Failure;

/// The repository root (the parent of the `xtask` crate).
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Whether `rel` has the extension `ext` (without the dot), ignoring case.
pub(crate) fn has_ext(rel: &str, ext: &str) -> bool {
    Path::new(rel)
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(ext))
}

/// Prints a line to standard output.
pub(crate) fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ignored: std::io::Result<()> = writeln!(out, "{line}");
}

/// Prints a line to standard error.
pub(crate) fn warn(line: &str) {
    let mut err = std::io::stderr().lock();
    let _ignored: std::io::Result<()> = writeln!(err, "{line}");
}

/// Reads a repo-relative text file.
pub(crate) fn read(gate: &str, rel: &str) -> Result<String, Failure> {
    std::fs::read_to_string(root().join(rel))
        .map_err(|error| Failure::new(gate, &format!("cannot read {rel}: {error}")))
}

/// Reads a repo-relative text file, or `None` when it is absent or unreadable.
pub(crate) fn read_optional(rel: &str) -> Option<String> {
    std::fs::read_to_string(root().join(rel)).ok()
}

/// Writes `bytes` to `path` through a temporary sibling and a rename.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = path
        .file_name()
        .map_or_else(std::ffi::OsString::new, std::ffi::OsStr::to_os_string);
    name.push(".tmp");
    let temp = path.with_file_name(name);
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&temp, path)
}

/// Whether `cargo run` sets `key` for the program it starts. A child cargo that inherits it
/// rebuilds every crate whose build script watches it, and the next outer build does so again.
fn set_by_cargo_run(key: &str) -> bool {
    matches!(
        key,
        "CARGO_MANIFEST_DIR" | "CARGO_MANIFEST_PATH" | "CARGO_MANIFEST_LINKS"
    ) || key.starts_with("CARGO_PKG_")
}

/// A command that runs in the repository root, without the variables `cargo run` set.
/// Trunk never phones home for updates.
/// On Windows `pnpm` is a `pnpm.cmd` script, which `Command` does not find by that name.
pub(crate) fn cmd(program: &str, args: &[&str]) -> Command {
    let name = if cfg!(windows) && program == "pnpm" {
        "pnpm.cmd"
    } else {
        program
    };
    let mut command = Command::new(name);
    command.args(args).current_dir(root());
    for (key, _value) in std::env::vars_os() {
        if key.to_str().is_some_and(set_by_cargo_run) {
            command.env_remove(key);
        }
    }
    if program == "trunk" {
        command.env("TRUNK_SKIP_VERSION_CHECK", "true");
    }
    command
}

/// A cargo command with warnings denied, as CI wants.
pub(crate) fn cargo(args: &[&str]) -> Command {
    let mut command = cmd("cargo", args);
    command.env("CARGO_BUILD_WARNINGS", "deny");
    command
}

fn describe(command: &Command) -> String {
    let mut text = command.get_program().to_string_lossy().into_owned();
    for arg in command.get_args() {
        text.push(' ');
        text.push_str(&arg.to_string_lossy());
    }
    text
}

fn spawn_error(gate: &str, command: &Command, error: &std::io::Error) -> Failure {
    let name = command.get_program().to_string_lossy();
    if error.kind() == ErrorKind::NotFound {
        Failure::new(
            gate,
            &format!("`{name}` not found; run `cargo xtask setup`"),
        )
    } else {
        Failure::new(gate, &format!("cannot start `{name}`: {error}"))
    }
}

/// Runs a command with inherited output; fails on a non-zero exit.
pub(crate) fn run(gate: &str, command: &mut Command) -> Result<(), Failure> {
    let status = command
        .status()
        .map_err(|error| spawn_error(gate, command, &error))?;
    if status.success() {
        Ok(())
    } else {
        Err(Failure::new(
            gate,
            &format!("`{}` exited with {status}", describe(command)),
        ))
    }
}

/// Runs a command and returns its standard output; fails on a non-zero exit.
pub(crate) fn capture(gate: &str, command: &mut Command) -> Result<String, Failure> {
    let output = command
        .output()
        .map_err(|error| spawn_error(gate, command, &error))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(Failure::new(
            gate,
            &format!("`{}` exited with {}", describe(command), output.status),
        ))
    }
}

/// Every file git knows or would add, relative to the root, deduplicated.
pub(crate) fn tracked_files(gate: &str) -> Result<Vec<String>, Failure> {
    let text = capture(
        gate,
        &mut cmd(
            "git",
            &["ls-files", "--cached", "--others", "--exclude-standard"],
        ),
    )?;
    let unique: BTreeSet<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    Ok(unique.into_iter().map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::{cmd, set_by_cargo_run};

    #[test]
    fn children_do_not_inherit_what_cargo_run_set() {
        let command = cmd("cargo", &[]);
        for name in ["CARGO_MANIFEST_DIR", "CARGO_PKG_NAME"] {
            let removed = command
                .get_envs()
                .any(|(key, value)| key == name && value.is_none());
            assert!(removed, "{name}");
        }
    }

    #[test]
    fn cargo_settings_reach_children() {
        for name in [
            "CARGO",
            "CARGO_HOME",
            "CARGO_TARGET_DIR",
            "CARGO_INCREMENTAL",
        ] {
            assert!(!set_by_cargo_run(name), "{name}");
        }
    }
}
