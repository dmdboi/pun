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

#[test]
fn lint_rector_config_gives_a_clear_error() {
    let dir = project(
        "direct",
        "rector",
        &[
            ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
            (
                "rector.php",
                "<?php\nreturn Rector\\Config\\RectorConfig::configure()->withPaths([__DIR__ . '/src']);\n",
            ),
            ("src/A.php", "<?php\n$a = [1, 2];\n"),
        ],
    );
    let (_, err, code) = run(&dir, &["lint", "--config", "rector.php"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("rector.php"), "{err}");
    assert!(err.contains("can't read rector.php directly"), "{err}");
    assert!(err.contains("pun migrate"), "{err}");
}
