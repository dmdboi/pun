use super::*;
use crate::extensions::Switch;

#[test]
fn pint_json_loads_directly_for_format_only() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        (
            "pint.json",
            r#"{
                "preset": "empty",
                "rules": {
                    "array_syntax": true,
                    "concat_space": {"spacing": "one"},
                    "single_quote": true
                },
                "exclude": ["legacy", "build"],
                "notPath": ["app/Skip.php"],
                "notName": ["*.inc"],
                "in": ["src", "app"]
            }"#,
        ),
    ]);
    let cfg = load(
        &d,
        &Options {
            config: Some("pint.json".into()),
            scope: Some(Scope::Format),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(cfg.preset, "empty");
    let names = names(&cfg.rules);
    for rule in ["array_syntax", "concat_space", "single_quote"] {
        assert!(names.contains(&rule), "{rule}: {names:?}");
    }
    let concat = cfg.rules.iter().find(|r| r.name == "concat_space").unwrap();
    assert_eq!(concat.options, json!({"spacing": "one"}));
    assert_eq!(
        cfg.rules
            .iter()
            .find(|r| r.name == "array_syntax")
            .unwrap()
            .options,
        Value::Null
    );
    assert_eq!(cfg.finder.in_dirs, ["src", "app"]);
    assert_eq!(cfg.finder.exclude, ["legacy", "build"]);
    assert_eq!(cfg.finder.not_path, ["app/Skip.php"]);
    assert_eq!(cfg.finder.not_name, ["*.inc"]);

    // Pint's finder scope belongs to [format]; none of it leaks through shared [files] into other commands.
    assert!(cfg.files.paths.is_empty());
    assert!(cfg.files.exclude.is_empty());
    assert!(cfg.lint.exclude.is_empty());
    assert!(cfg.analyse.exclude.is_empty());
    assert!(cfg.analyse.paths.is_empty());
    assert!(cfg.lint.rules.is_empty());
    assert!(cfg.lint.overrides.is_empty());
    let shown = cfg.show();
    assert_eq!(shown["format"]["exclude"], json!(["legacy", "build"]));
    assert_eq!(shown["format"]["not-path"], json!(["app/Skip.php"]));
    assert_eq!(shown["files"]["paths"], json!([]));
    assert_eq!(shown["files"]["exclude"], json!([]));
    assert_eq!(shown["lint"]["exclude"], json!([]));
    assert_eq!(shown["analyse"]["exclude"], json!([]));
}

#[test]
fn phpstan_neon_and_dist_load_directly() {
    for file in ["phpstan.neon", "phpstan.neon.dist"] {
        let d = dir(&[("composer.json", r#"{"require":{"php":"^8.4"}}"#)]);
        for dir in [
            "src/Generated",
            "app/Generated",
            "stubs",
            "vendor/larastan/larastan",
            "vendor/nesbot/carbon",
        ] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
        }
        std::fs::write(d.join("src/Foo.php"), "<?php\n").unwrap();
        for (name, content) in [
            (
                "composer.lock",
                r#"{"packages":[{"name":"larastan/larastan","version":"v3.0.0"},{"name":"nesbot/carbon","version":"3.8.0"},{"name":"laravel/framework","version":"v12.0.0"}]}"#,
            ),
            ("vendor/larastan/larastan/extension.neon", "parameters:\n"),
            ("vendor/nesbot/carbon/extension.neon", "parameters:\n"),
            (
                "phpstan-baseline.neon",
                "parameters:\n    ignoreErrors:\n        - '#baseline#'\n",
            ),
            (
                file,
                r#"includes:
    - vendor/larastan/larastan/extension.neon
    - vendor/nesbot/carbon/extension.neon
    - phpstan-baseline.neon
parameters:
    level: 6
    paths:
        - src
        - app
    excludePaths:
        analyseAndScan:
            - app/Generated
        analyse:
            - src/Generated
    ignoreErrors:
        - '#^Call to an undefined method#'
        -
            identifier: method.notFound
            path: src/Foo.php
            count: 2
    stubFiles:
        - stubs/Foo.stub
    scanFiles:
        - stubs/helpers.php
    scanDirectories:
        - stubs
    bootstrapFiles:
        - bootstrap.php
    checkFunctionNameCase: true
    phpVersion: 80400
"#,
            ),
        ] {
            std::fs::write(d.join(name), content).unwrap();
        }
        let cfg = load(
            &d,
            &Options {
                config: Some(file.into()),
                scope: Some(Scope::Analyse),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cfg.analyse.preset.name(), "phpstan/level_6", "{file}");
        assert_eq!(cfg.analyse.paths, ["src", "app"], "{file}");
        assert_eq!(
            cfg.analyse.exclude,
            ["app/Generated", "src/Generated"],
            "{file}"
        );
        assert_eq!(cfg.analyse.stubs, ["stubs/Foo.stub"], "{file}");
        assert_eq!(cfg.analyse.scan, ["stubs/helpers.php", "stubs"], "{file}");
        assert_eq!(cfg.analyse.bootstrap, ["bootstrap.php"], "{file}");
        assert_eq!(cfg.analyse.ignore.len(), 2, "{file}");
        assert_eq!(
            cfg.analyse.ignore[0].message.as_deref(),
            Some("#^Call to an undefined method#")
        );
        let second = &cfg.analyse.ignore[1];
        assert_eq!(second.rule.as_deref(), Some("analyse/undefined/method"));
        assert_eq!(second.identifier.as_deref(), Some("method.notFound"));
        assert_eq!(second.paths, ["src/Foo.php"]);
        assert_eq!(second.count, Some(2));
        assert_eq!(
            cfg.extension_switches.get("laravel"),
            Some(&Switch::On),
            "{file}"
        );
        assert_eq!(
            cfg.extension_switches.get("carbon"),
            Some(&Switch::On),
            "{file}"
        );
        assert_eq!(cfg.php.to_string(), "8.4", "{file}");
        let option = cfg
            .analyse
            .rules
            .iter()
            .find(|r| r.id == "analyse/undefined/method")
            .expect("undefined/method is on at level 6");
        assert_eq!(
            option.options,
            json!({"check-function-name-case": true}),
            "{file}"
        );
        // PHPStan's paths/excludes are [analyse]'s; [files] stays empty.
        assert!(cfg.files.paths.is_empty());
        assert!(cfg.files.exclude.is_empty());
        assert!(cfg.lint.exclude.is_empty());
    }
}

#[test]
fn explicit_pun_toml_still_loads_as_toml() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        (
            "pun.toml",
            "[format]\npreset = \"empty\"\n[format.rules]\n\"operators/concat-spacing\" = { spacing = \"one\" }\n",
        ),
        (
            "custom.toml",
            "[format]\npreset = \"psr12\"\n[format.rules]\n\"strings/single-quote\" = false\n",
        ),
    ]);
    for (file, preset) in [("pun.toml", "empty"), ("custom.toml", "psr12")] {
        let cfg = load(
            &d,
            &Options {
                config: Some(file.into()),
                scope: Some(Scope::Format),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cfg.preset, preset);
        assert!(cfg.sources.iter().any(|s| s.ends_with(file)));
    }
    let cfg = load(
        &d,
        &Options {
            config: Some("pun.toml".into()),
            scope: Some(Scope::Format),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        cfg.rules
            .iter()
            .find(|r| r.name == "concat_space")
            .unwrap()
            .options,
        json!({"spacing": "one"})
    );
}

#[test]
fn rector_config_gives_a_clear_error() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        (
            "rector.php",
            "<?php\nreturn Rector\\Config\\RectorConfig::configure()->withPaths([__DIR__ . '/src']);\n",
        ),
    ]);
    let err = load(
        &d,
        &Options {
            config: Some("rector.php".into()),
            scope: Some(Scope::Lint),
            ..Default::default()
        },
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("rector.php"), "{msg}");
    assert!(msg.contains("can't read rector.php directly"), "{msg}");
    assert!(msg.contains("pun migrate"), "{msg}");
    assert!(msg.contains("--config pun.toml"), "{msg}");
}
