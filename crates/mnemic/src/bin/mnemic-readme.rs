//! Rewrite the README `## Commands` list from clap.
//!
//! `Cli` already lives on the `mnemic` library, which the `mnemic` binary
//! links. This second binary calls that library. It is not linked into the
//! `mnemic` executable and it adds no subcommand.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Command, CommandFactory};
use mnemic::cli::Cli;

const START: &str = "<!-- mnemic-readme:start -->";
const END: &str = "<!-- mnemic-readme:end -->";

fn main() -> ExitCode {
    if std::env::args().nth(1).is_some() {
        eprintln!("usage: mnemic-readme");
        return ExitCode::from(2);
    }
    let path = workspace_root().join("README.md");
    // Compiled in so this bin does not call `std::fs::read` on a repo path.
    // `confined_vault_io_stays_behind_the_walk` reserves those calls for vault IO.
    let readme = include_str!("../../../../README.md");
    let next = match splice(readme, &render_block(&leaves())) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(1);
        }
    };
    if next != readme {
        if let Err(err) = std::fs::write(&path, next) {
            eprintln!("write {}: {err}", path.display());
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn leaves() -> Vec<(String, String)> {
    let mut found = Vec::new();
    walk(&Cli::command(), "", &mut found);
    found
}

fn walk(cmd: &Command, prefix: &str, found: &mut Vec<(String, String)>) {
    let children: Vec<&Command> = cmd
        .get_subcommands()
        .filter(|child| child.get_name() != "help")
        .collect();
    if children.is_empty() {
        if !prefix.is_empty() {
            let about = cmd
                .get_about()
                .map(|text| text.to_string())
                .unwrap_or_default();
            found.push((prefix.to_string(), about));
        }
        return;
    }
    for child in children {
        let path = if prefix.is_empty() {
            child.get_name().to_string()
        } else {
            format!("{prefix} {}", child.get_name())
        };
        walk(child, &path, found);
    }
}

fn render_block(commands: &[(String, String)]) -> String {
    let mut block = String::from(START);
    block.push('\n');
    for (name, about) in commands {
        block.push_str("- `");
        block.push_str(name);
        block.push_str("`: ");
        block.push_str(about.trim());
        block.push('\n');
    }
    block.push_str(END);
    block.push('\n');
    block
}

fn splice(readme: &str, block: &str) -> Result<String, String> {
    let start = readme
        .find(START)
        .ok_or_else(|| format!("README.md is missing {START}"))?;
    let end = readme[start..]
        .find(END)
        .map(|offset| start + offset)
        .ok_or_else(|| format!("README.md is missing {END}"))?;
    let mut rest = &readme[end + END.len()..];
    if let Some(stripped) = rest.strip_prefix('\n') {
        rest = stripped;
    }
    let mut next = String::with_capacity(readme.len() + block.len());
    next.push_str(&readme[..start]);
    next.push_str(block);
    next.push_str(rest);
    Ok(next)
}
