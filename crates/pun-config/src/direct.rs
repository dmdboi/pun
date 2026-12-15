//! Direct reading of existing tool config files (`pint.json`, `phpstan.neon`, `rector.php`) with the migrations
//! in [`crate::migrate`], without writing or requiring `pun.toml`.

use crate::composer::Composer;
use crate::migrate::{self, Parts};
use crate::{Config, Options, Scope, parse};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Pint,
    Phpstan,
    Rector,
}

/// Detect a tool config by its filename or extension. `.toml` always stays a Pun config.
pub(crate) fn kind(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_str()?;
    if name.ends_with(".toml") {
        return None;
    }
    if name == "pint.json" || name.ends_with(".json") {
        return Some(Kind::Pint);
    }
    if name == "rector.php" || name.ends_with("rector.php") {
        return Some(Kind::Rector);
    }
    if name == "phpstan.neon"
        || name == "phpstan.neon.dist"
        || name == "phpstan.dist.neon"
        || name.ends_with(".neon")
        || name.ends_with(".neon.dist")
    {
        return Some(Kind::Phpstan);
    }
    None
}

fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn check_scope(root: &Path, path: &Path, kind: Kind, scope: Option<Scope>) -> Result<()> {
    let Some(scope) = scope else {
        return Ok(());
    };
    let name = shown(root, path);
    match (scope, kind) {
        (Scope::All, _) => Ok(()),
        (Scope::Format, Kind::Pint)
        | (Scope::Analyse, Kind::Phpstan)
        | (Scope::Lint, Kind::Rector) => Ok(()),
        (Scope::Format, _) => bail!(
            "{name}: this is not a Pint format config; use it with `pun analyse --config {name}` or convert it with `pun migrate`"
        ),
        (Scope::Analyse, _) => bail!(
            "{name}: this is not a PHPStan analyse config; use it with `pun format --config {name}` or convert it with `pun migrate`"
        ),
        (Scope::Lint, _) => bail!(
            "{name}: this is not a Rector lint config; use it with `pun format --config {name}` or `pun analyse --config {name}`, or convert it with `pun migrate`"
        ),
    }
}

// Only rules Pun has ported can run; this mirrors `pun migrate`, which passes its native fixers.
fn runnable(name: &str) -> bool {
    let Some(id) = crate::rule_of(name) else {
        return false;
    };
    let Some((command, rest)) = id.split_once('/') else {
        return false;
    };
    let entry = crate::mapping::section(&["rules", command])
        .table()
        .get(rest);
    entry
        .and_then(|e| e.get("ported"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

fn string_list(v: Option<&toml::Value>) -> Vec<String> {
    v.and_then(toml::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Load `path` (already resolved against `root`) as its direct tool config, scoped to the requested command.
pub(crate) fn load(
    root: &Path,
    path: &Path,
    kind: Kind,
    opts: &Options,
    composer: &Composer,
    sources: Vec<PathBuf>,
) -> Result<Config> {
    check_scope(root, path, kind, opts.scope)?;
    match kind {
        Kind::Pint => from_pint(root, path, opts, composer, sources),
        Kind::Phpstan => from_phpstan(root, path, opts, composer, sources),
        Kind::Rector => bail!(
            "{}: Pun can't read rector.php directly yet; run `pun migrate` to convert it to pun.toml, then use `--config pun.toml`",
            shown(root, path)
        ),
    }
}

fn from_pint(
    root: &Path,
    path: &Path,
    opts: &Options,
    composer: &Composer,
    sources: Vec<PathBuf>,
) -> Result<Config> {
    let m = migrate::from_pint(path, root, opts.preset.as_deref(), &runnable)
        .with_context(|| format!("can't read {} as a Pint config", shown(root, path)))?;
    let mut parts = m.parts;

    // `from_pint` puts `in` and `exclude` under [files] for `pun migrate`. A direct format config keeps both
    // format-only: `in` becomes the format finder's roots below, and `exclude` stays in [format].
    let keys: toml::Table = if parts.files.trim().is_empty() {
        toml::Table::new()
    } else {
        toml::from_str(&parts.files).context("invalid converted Pint finder")?
    };
    let in_dirs = string_list(keys.get("paths"));
    let excludes = string_list(keys.get("exclude"));
    parts.files.clear();
    if !excludes.is_empty() {
        let list = toml::Value::try_from(&excludes)
            .expect("string list")
            .to_string();
        parts.format.push_str(&format!("exclude = {list}\n"));
    }

    // Direct format config loads Pun's format configuration only; Pint's risky rules and finder-derived lint
    // overrides belong to `pun migrate`, not to a format-scoped config.
    parts.lint.clear();
    parts.lint_rules.clear();
    parts.lint_skip_files.clear();
    parts.lint_skip_rules.clear();
    parts.overrides.clear();
    parts.analyse.clear();
    parts.analyse_rules.clear();
    parts.analyse_ignores.clear();

    let text = parts.render();
    let mut cfg = parse(root, path, &text, opts, composer, sources)?;
    if !in_dirs.is_empty() {
        cfg.finder.in_dirs = in_dirs;
    }
    Ok(cfg)
}

fn from_phpstan(
    root: &Path,
    path: &Path,
    opts: &Options,
    composer: &Composer,
    sources: Vec<PathBuf>,
) -> Result<Config> {
    let name = shown(root, path);
    let phpstan = migrate::phpstan::from_phpstan(root, path)
        .with_context(|| format!("can't read {name} as a PHPStan config"))?;
    let mut parts = Parts::default();
    parts.extensions = migrate::extensions(composer);
    migrate::phpstan::compose(root, &mut parts, &phpstan)
        .with_context(|| format!("can't load {name} as a PHPStan config"))?;
    let text = parts.render();
    parse(root, path, &text, opts, composer, sources)
}
