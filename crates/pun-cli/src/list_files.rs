use crate::Exit;
use crate::agent;
use crate::finder::Command;
use anyhow::{Result, bail};
use clap::Args;
use pun_config::Options;
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub(crate) struct ListFilesArgs {
    /// Paths to list instead of `[files] paths`.
    paths: Vec<PathBuf>,
    /// List one command's files: its own `exclude` added (`format` also applies Pint's finder rules).
    #[arg(long, value_enum)]
    command: Option<CommandArg>,
    /// End each name with a NUL byte, for `xargs -0`.
    #[arg(short = '0', long)]
    zero_terminate: bool,
    /// Output format: `json` prints an array.
    #[arg(long)]
    format: Option<String>,
    /// The configuration that should be used.
    #[arg(long)]
    config: Option<PathBuf>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum CommandArg {
    Format,
    Lint,
    Analyse,
}

pub(crate) fn run(a: ListFilesArgs) -> Result<Exit> {
    let json = match a.format.as_deref() {
        None => false,
        Some("json") => true,
        Some(f) => bail!("--format={f}: expected `json`"),
    };
    let root = super::root()?;
    let scope = a.command.map(|c| match c {
        CommandArg::Format => pun_config::Scope::Format,
        CommandArg::Lint => pun_config::Scope::Lint,
        CommandArg::Analyse => pun_config::Scope::Analyse,
    });
    let cfg = pun_config::load(
        &root,
        &Options {
            config: a.config,
            ignore_php_constraint: crate::ignore_php_constraint(),
            scope,
            ..Default::default()
        },
    )?;
    let command = a.command.map(|c| match c {
        CommandArg::Format => (Command::Format, "format"),
        CommandArg::Lint => (Command::Lint, "lint"),
        CommandArg::Analyse => (Command::Analyse, "analyse"),
    });
    let paths = crate::finder::files(&cfg, command.map(|c| c.0), &a.paths)?;
    let paths: Vec<&Path> = (paths.iter())
        .map(|f| f.strip_prefix(&root).unwrap_or(f))
        .collect();
    if a.zero_terminate && !json {
        // The names as they are on disk, for `xargs -0`: a name that isn't UTF-8 must not change.
        let mut out = std::io::stdout().lock();
        for p in paths {
            out.write_all(p.as_os_str().as_encoded_bytes())?;
            out.write_all(b"\0")?;
        }
        return Ok(Exit::Success);
    }
    let files: Vec<String> = paths.iter().map(|f| f.display().to_string()).collect();
    let out = if json {
        serde_json::to_string(&files)? + "\n"
    } else {
        let list: String = files.iter().fold(String::new(), |mut out, f| {
            let _ = writeln!(out, "{f}");
            out
        });
        if agent::enabled() {
            let detail: Vec<String> = command
                .map(|c| format!("{} set", c.1))
                .into_iter()
                .collect();
            let count = agent::count(files.len(), "file");
            eprint!("{}", agent::render(&count, &detail, "", &[], false));
        }
        list
    };
    std::io::stdout().write_all(out.as_bytes())?;
    Ok(Exit::Success)
}
