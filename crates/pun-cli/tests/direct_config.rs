//! Direct loading of existing tool configs through `--config`, without a pun.toml.
mod common;

use common::{PUN, clean_env, project};
use std::process::Command;

fn run(dir: &std::path::Path, args: &[&str]) -> (String, String, Option<i32>) {
    let out = clean_env(&mut Command::new(PUN), &["PATH", "HOME"])
        .current_dir(dir)
        .env("PUN_AGENT", "0")
        .args(args)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
fn format_reads_pint_json_directly() {
    let dir = project(
        "direct",
        "pint",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            (
                "pint.json",
                r#"{"preset":"empty","rules":{"single_quote":true},"in":["src"],"exclude":["Skip"],"notPath":["Keep.php"]}"#,
            ),
            ("src/A.php", "<?php\n$x = \"a\";\n"),
            ("src/Skip/B.php", "<?php\n$x = \"b\";\n"),
            ("src/Keep.php", "<?php\n$x = \"c\";\n"),
        ],
    );
    let (_, err, code) = run(&dir, &["format", "--config", "pint.json"]);
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert_eq!(
        std::fs::read_to_string(dir.join("src/A.php")).unwrap(),
        "<?php\n$x = 'a';\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("src/Skip/B.php")).unwrap(),
        "<?php\n$x = \"b\";\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("src/Keep.php")).unwrap(),
        "<?php\n$x = \"c\";\n"
    );
    assert!(!dir.join("pun.toml").exists());
}

#[test]
fn analyse_reads_phpstan_neon_directly() {
    let dir = project(
        "direct",
        "phpstan",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            (
                "phpstan.neon.dist",
                "parameters:\n    level: 0\n    paths:\n        - src\n    excludePaths:\n        analyseAndScan:\n            - src/Excluded.php\n",
            ),
            (
                "src/A.php",
                "<?php\n\nfunction f(): void\n{\n    undefined_fn();\n}\n",
            ),
            (
                "src/Excluded.php",
                "<?php\n\nfunction g(): void\n{\n    undefined_other();\n}\n",
            ),
        ],
    );
    let (out, _, code) = run(
        &dir,
        &[
            "analyse",
            "--config",
            "phpstan.neon.dist",
            "--format=raw",
            "--no-cache",
        ],
    );
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("src/A.php"), "{out}");
    assert!(out.contains("undefined_fn"), "{out}");
    assert!(!out.contains("Excluded.php"), "{out}");
    assert!(!dir.join("pun.toml").exists());
}

const RECTOR_FOREACH: &str = r#"<?php

use Rector\Config\RectorConfig;
use Rector\DeadCode\Rector\Foreach_\RemoveUnusedForeachKeyRector;

return RectorConfig::configure()
    ->withPaths([__DIR__ . '/src'])
    ->withPreparedSets(deadCode: true)
    ->withSkip([RemoveUnusedForeachKeyRector::class => [__DIR__ . '/src/Skip']]);
"#;

const FOREACH_KEYS: &str = "<?php\n\nforeach ($items as $key => $value) {\n    echo $value;\n}\n";
const FOREACH_FIXED: &str = "<?php\n\nforeach ($items as $value) {\n    echo $value;\n}\n";

#[test]
fn lint_reads_rector_php_directly() {
    let dir = project(
        "direct",
        "rector",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            ("rector.php", RECTOR_FOREACH),
            ("src/A.php", FOREACH_KEYS),
            ("src/Skip/B.php", FOREACH_KEYS),
            ("outside.php", FOREACH_KEYS),
        ],
    );
    let (out, err, code) = run(&dir, &["lint", "--config", "rector.php", "--fix"]);
    assert_eq!((err.as_str(), code), ("", Some(0)), "{out}");
    assert!(
        out.contains("lint/dead-code/no-unused-foreach-key"),
        "{out}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("src/A.php")).unwrap(),
        FOREACH_FIXED
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("src/Skip/B.php")).unwrap(),
        FOREACH_KEYS
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("outside.php")).unwrap(),
        FOREACH_KEYS
    );
    assert!(!dir.join("pun.toml").exists());
}

#[test]
fn auto_discovers_pint_json_for_format() {
    let dir = project(
        "direct",
        "auto-format",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            (
                "pint.json",
                r#"{"preset":"empty","rules":{"single_quote":true}}"#,
            ),
            ("src/A.php", "<?php\n$x = \"a\";\n"),
        ],
    );
    let (out, err, code) = run(&dir, &["format"]);
    assert_eq!((err.as_str(), code), ("", Some(0)), "{out}");
    assert!(out.contains("format/strings/single-quote"), "{out}");
    assert_eq!(
        std::fs::read_to_string(dir.join("src/A.php")).unwrap(),
        "<?php\n$x = 'a';\n"
    );
    assert!(!dir.join("pun.toml").exists());
}

#[test]
fn auto_discovers_phpstan_neon_for_analyse() {
    let dir = project(
        "direct",
        "auto-analyse",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            (
                "phpstan.neon",
                "parameters:\n    level: 0\n    paths:\n        - src\n",
            ),
            (
                "src/A.php",
                "<?php\n\nfunction f(): void\n{\n    undefined_fn();\n}\n",
            ),
        ],
    );
    let (out, err, code) = run(&dir, &["analyse", "--format=raw", "--no-cache"]);
    assert_eq!(code, Some(1), "{out}{err}");
    assert!(out.contains("src/A.php"), "{out}");
    assert!(out.contains("undefined_fn"), "{out}");
    assert!(!dir.join("pun.toml").exists());
}

#[test]
fn auto_discovers_rector_php_for_lint() {
    let dir = project(
        "direct",
        "auto-lint",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            ("rector.php", RECTOR_FOREACH),
            ("src/A.php", FOREACH_KEYS),
        ],
    );
    let (out, err, code) = run(&dir, &["lint", "--fix"]);
    assert_eq!((err.as_str(), code), ("", Some(0)), "{out}");
    assert!(
        out.contains("lint/dead-code/no-unused-foreach-key"),
        "{out}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("src/A.php")).unwrap(),
        FOREACH_FIXED
    );
    assert!(!dir.join("pun.toml").exists());
}

#[test]
fn explicit_config_works_beside_pun_toml_and_auto_discovery() {
    let dir = project(
        "direct",
        "precedence",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            ("pun.toml", "[format]\npreset = \"empty\"\n"),
            (
                "pint.json",
                r#"{"preset":"empty","rules":{"single_quote":true}}"#,
            ),
            ("src/A.php", "<?php\n$x = \"a\";\n"),
        ],
    );
    // pun.toml wins over pint.json when no --config is passed.
    let (_, err, code) = run(&dir, &["format"]);
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert_eq!(
        std::fs::read_to_string(dir.join("src/A.php")).unwrap(),
        "<?php\n$x = \"a\";\n"
    );
    // An explicit --config wins over both.
    let (_, err, code) = run(&dir, &["format", "--config", "pint.json"]);
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert_eq!(
        std::fs::read_to_string(dir.join("src/A.php")).unwrap(),
        "<?php\n$x = 'a';\n"
    );
}

#[test]
fn check_does_not_mix_direct_configs_without_pun_toml() {
    let dir = project(
        "direct",
        "check",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            ("pint.json", r#"{"preset":"empty"}"#),
            (
                "phpstan.neon",
                "parameters:\n    level: 0\n    paths:\n        - src\n",
            ),
            ("rector.php", RECTOR_FOREACH),
            ("src/A.php", FOREACH_KEYS),
        ],
    );
    let (out, err, code) = run(&dir, &["check", "--color=never"]);
    assert_eq!(out, "");
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.contains("No pun.toml found. Run `pun migrate`"),
        "{err}"
    );
}

#[test]
fn auto_discovered_rector_php_error_names_the_file() {
    let dir = project(
        "direct",
        "auto-lint-error",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            (
                "rector.php",
                "<?php\n$paths = [__DIR__ . '/src'];\nreturn Rector\\Config\\RectorConfig::configure()->withPaths($paths);\n",
            ),
            ("src/A.php", FOREACH_KEYS),
        ],
    );
    let (_, err, code) = run(&dir, &["lint"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("rector.php"), "{err}");
    assert!(err.contains("variable `$paths`"), "{err}");
}
