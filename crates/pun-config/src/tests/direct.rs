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
fn rector_php_reads_static_builder_chain() {
    let d = dir(&[("composer.json", r#"{"require":{"php":"^8.4"}}"#)]);
    let root = &d;
    let text = r#"<?php

declare(strict_types=1);

use Rector\Config\RectorConfig;
use Rector\DeadCode\Rector\ClassMethod\RemoveUselessParamTagRector;
use Rector\DeadCode\Rector\Foreach_\RemoveUnusedForeachKeyRector;
use Rector\Renaming\Rector\FuncCall\RenameFunctionRector;
use Rector\Set\ValueObject\SetList;
use Pest\Rector\Set\PestSetList;
use Rector\PHPUnit\Set\PHPUnitSetList;

return RectorConfig::configure()
    ->withPaths([__DIR__ . '/src', __DIR__ . '/tests/'])
    ->withSkip([
        RemoveUnusedForeachKeyRector::class => [__DIR__ . '/src/Sub'],
        RemoveUselessParamTagRector::class,
        __DIR__ . '/tests/Fixtures',
        '*/legacy/*',
    ])
    ->withPreparedSets(
        deadCode: true,
        codeQuality: false,
        codingStyle: true,
        typeDeclarations: true,
        privatization: true,
    )
    ->withSets([
        SetList::NAMED_ARGS,
        PestSetList::CODING_STYLE,
        PHPUnitSetList::PHPUNIT_CODE_QUALITY,
    ])
    ->withRules([RenameFunctionRector::class])
    ->withConfiguredRule(RenameFunctionRector::class, ['split' => 'explode']);
"#;
    let rc = crate::migrate::read_rector_php(root, &root.join("rector.php"), text).unwrap();
    let src = clean(&root.join("src"));
    let tests = clean(&root.join("tests"));
    let sub = clean(&root.join("src/Sub"));
    let fixtures = clean(&root.join("tests/Fixtures"));
    assert_eq!(rc.paths, [src, tests]);
    assert_eq!(rc.skip_paths, [fixtures, "*/legacy/*".to_string()]);
    assert_eq!(
        rc.skip_rules
            .get("Rector\\DeadCode\\Rector\\Foreach_\\RemoveUnusedForeachKeyRector"),
        Some(&json!([sub]))
    );
    assert_eq!(
        rc.skip_rules
            .get("Rector\\DeadCode\\Rector\\ClassMethod\\RemoveUselessParamTagRector"),
        Some(&Value::Null)
    );
    assert!(
        rc.rules
            .contains(&"Rector\\Renaming\\Rector\\FuncCall\\RenameFunctionRector".to_string())
    );
    assert_eq!(
        rc.configured
            .get("Rector\\Renaming\\Rector\\FuncCall\\RenameFunctionRector")
            .unwrap()
            .configuration,
        json!({"split": "explode"})
    );
    assert_eq!(rc.settings, Vec::<String>::new());
    assert!(!rc.php_sets);

    let r = crate::migrate::from_rector(root, &rc);
    for set in [
        "rector/dead-code",
        "rector/coding-style",
        "rector/type-declaration",
        "rector/privatization",
        "rector/named-args",
        "pest/coding-style",
        "rector-phpunit/phpunit-code-quality",
    ] {
        assert!(r.sets.contains(&set.to_string()), "{set}: {:?}", r.sets);
    }
    assert!(
        r.want
            .iter()
            .any(|(id, _)| id == "lint/functions/require-strict-array-search"),
        "{:?}",
        r.want
    );
    assert_eq!(
        r.options
            .get("lint/refactor/rename-function")
            .and_then(|t| t.get("split"))
            .and_then(toml::Value::as_str),
        Some("explode")
    );
    assert!(
        r.want.iter().any(|(id, _)| id == "lint/pest/no-only"),
        "{:?}",
        r.want
    );
    assert!(
        r.overrides.iter().any(|(paths, id)| {
            paths == &vec!["src/Sub".to_string()] && id == "lint/dead-code/no-unused-foreach-key"
        }),
        "{:?}",
        r.overrides
    );
}

fn clean(p: &std::path::Path) -> String {
    p.display().to_string()
}

#[test]
fn rector_php_reads_levels_php_sets_settings_and_root_files() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        ("rector.php", "<?php\n"),
        ("other.php", "<?php\n"),
        (".hidden.php", "<?php\n"),
        (".phpstorm.meta.php", "<?php\n"),
    ]);
    let root = &d;
    let text = r#"<?php

use Rector\Config\RectorConfig;

return RectorConfig::configure()
    ->withPaths([__DIR__ . '/src'])
    ->withPreparedSets(true, false, false, false, false, false)
    ->withTypeCoverageLevel(0)
    ->withDeadCodeLevel(0)
    ->withCodeQualityLevel(0)
    ->withPhpSets(php83: true)
    ->withImportNames()
    ->withTreatClassesAsFinal()
    ->withPhpVersion(80300)
    ->withFileExtensions(['php'])
    ->withIndent(' ', 2)
    ->withFluentCallNewLine()
    ->withTypeGuardedClasses(['App\\Base'])
    ->withRootFiles();
"#;
    let rc = crate::migrate::read_rector_php(root, &root.join("rector.php"), text).unwrap();
    assert!(rc.php_sets);
    assert!(
        rc.rules.contains(
            &"Rector\\DeadCode\\Rector\\Foreach_\\RemoveUnusedForeachKeyRector".to_string()
        )
    );
    assert!(
        rc.rules
            .contains(&"Rector\\TypeDeclaration\\Rector\\Closure\\AddClosureVoidReturnTypeWhereNoReturnRector".to_string())
    );
    assert!(
        rc.configured
            .contains_key("Rector\\Renaming\\Rector\\FuncCall\\RenameFunctionRector")
    );
    assert!(
        rc.rules.iter().any(|c| c.starts_with("Rector\\Php83\\")),
        "{:?}",
        rc.rules
    );
    assert_eq!(
        rc.settings,
        [
            "auto_import_names",
            "auto_import_doc_block_names",
            "remove-unused-imports",
            "treat_classes_as_final",
            "php_version_features",
            "indent-size",
            "new_line_on_fluent_call",
            "type_guarded_classes",
        ]
    );
    // withRootFiles() appends PHP files in the root, including dot files but not .phpstorm.meta.php.
    let root_path = clean(root);
    for name in ["rector.php", "other.php", ".hidden.php"] {
        assert!(
            rc.paths.contains(&format!("{root_path}/{name}")),
            "{name}: {:?}",
            rc.paths
        );
    }
    assert!(!rc.paths.iter().any(|p| p.ends_with(".phpstorm.meta.php")));
    let r = crate::migrate::from_rector(root, &rc);
    assert!(r.sets.contains(&"rector/dead-code".to_string()));
    assert!(r.sets.contains(&"rector/php-polyfills".to_string()));
    assert!(r.sets.contains(&"rector/php-sets".to_string()));
    assert!(
        r.want
            .iter()
            .any(|(id, _)| id == "lint/dead-code/no-unused-foreach-key")
    );
}

#[test]
fn rector_php_loads_direct_lint_config() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        (
            "rector.php",
            r#"<?php

use Rector\Config\RectorConfig;
use Rector\DeadCode\Rector\ClassMethod\RemoveUselessParamTagRector;

return RectorConfig::configure()
    ->withPaths([__DIR__ . '/src'])
    ->withPreparedSets(deadCode: true)
    ->withSkip([
        RemoveUselessParamTagRector::class => [__DIR__ . '/src/Sub'],
        '*/legacy/*',
    ])
    ->withImportNames();
"#,
        ),
        ("outside.php", "<?php\n"),
    ]);
    std::fs::create_dir_all(d.join("src/Sub")).unwrap();
    std::fs::write(d.join("src/A.php"), "<?php\n").unwrap();
    std::fs::write(d.join("src/Sub/B.php"), "<?php\n").unwrap();
    let cfg = load(
        &d,
        &Options {
            config: Some("rector.php".into()),
            scope: Some(Scope::Lint),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(cfg.sources.iter().any(|s| s.ends_with("rector.php")));
    assert_eq!(cfg.lint.sets, ["rector/dead-code"]);
    assert!(cfg.lint.exclude.contains(&"rector.php".to_string()));
    assert!(cfg.lint.exclude.contains(&"outside.php".to_string()));
    assert!(cfg.lint.exclude.contains(&"legacy/*".to_string()));
    assert!(cfg.lint.exclude.contains(&"*/legacy/*".to_string()));
    assert!(
        cfg.lint
            .rules
            .iter()
            .any(|r| r.id == "lint/dead-code/no-unused-foreach-key")
    );
    assert!(
        cfg.lint.overrides.iter().any(|o| o.files == ["src/Sub"]
            && o.rules
                .iter()
                .any(|r| r.id == "lint/phpdoc/no-useless-param" && r.level.is_none())),
        "{:?}",
        cfg.lint.overrides
    );
    // RemoveUselessParamTagRector is skipped only under src/Sub, so it runs elsewhere.
    assert!(
        cfg.lint
            .rules
            .iter()
            .any(|r| r.id == "lint/phpdoc/no-useless-param")
    );
}

#[test]
fn rector_php_dynamic_constructs_fail_with_the_file_name() {
    let d = dir(&[("composer.json", r#"{"require":{"php":"^8.4"}}"#)]);
    let cases = [
        (
            "variable",
            "<?php\nuse Rector\\Config\\RectorConfig;\n$paths = [__DIR__ . '/src'];\nreturn RectorConfig::configure()->withPaths($paths);\n",
            "variable `$paths`",
        ),
        (
            "closure",
            "<?php\nuse Rector\\Config\\RectorConfig;\nreturn RectorConfig::configure()->withPaths(array_map(fn ($p) => $p, [__DIR__]));\n",
            "can't be evaluated statically",
        ),
        (
            "require",
            "<?php\nrequire __DIR__ . '/vendor/autoload.php';\nreturn Rector\\Config\\RectorConfig::configure();\n",
            "`require`",
        ),
        (
            "conditional",
            "<?php\nif (true) { return Rector\\Config\\RectorConfig::configure(); }\n",
            "`if`",
        ),
        (
            "unknown method",
            "<?php\nreturn Rector\\Config\\RectorConfig::configure()->withSetProviders(Foo::class);\n",
            "`->withSetProviders()` is not supported",
        ),
        (
            "unknown set",
            "<?php\nuse Rector\\Config\\RectorConfig;\nuse Rector\\Set\\ValueObject\\SetList;\nreturn RectorConfig::configure()->withSets([SetList::NOPE]);\n",
            "unknown Rector set constant",
        ),
        (
            "nonzero level",
            "<?php\nuse Rector\\Config\\RectorConfig;\nreturn RectorConfig::configure()->withDeadCodeLevel(2);\n",
            "supports level 0 only",
        ),
    ];
    for (name, text, needle) in cases {
        std::fs::write(d.join("rector.php"), text).unwrap();
        let err = format!(
            "{:#}",
            load(
                &d,
                &Options {
                    config: Some("rector.php".into()),
                    scope: Some(Scope::Lint),
                    ..Default::default()
                },
            )
            .unwrap_err()
        );
        assert!(err.contains("rector.php"), "{name}: {err}");
        assert!(err.contains(needle), "{name}: {err}");
    }
}

#[test]
fn rector_php_reads_set_paths_composer_based_and_php_version_constant() {
    let d = dir(&[("composer.json", r#"{"require":{"php":"^8.4"}}"#)]);
    let root = &d;
    let text = r#"<?php

use Rector\Config\RectorConfig;
use Rector\Set\ValueObject\SetList;
use Rector\ValueObject\PhpVersion;

return RectorConfig::configure()
    ->withSets([
        __DIR__ . '/vendor/rector/rector/config/set/php82.php',
        SetList::PHP_83,
    ])
    ->withComposerBased(phpunit: true)
    ->withPhpVersion(PhpVersion::PHP_83);
"#;
    let rc = crate::migrate::read_rector_php(root, &root.join("rector.php"), text).unwrap();
    assert_eq!(rc.settings, ["php_version_features"]);
    let r = crate::migrate::from_rector(root, &rc);
    assert_eq!(
        r.sets,
        [
            "rector/php82",
            "rector/php83",
            "rector-phpunit/composer-based"
        ]
    );
}

#[test]
fn direct_config_auto_discovery_per_command() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        (
            "pint.json",
            r#"{"preset":"empty","rules":{"single_quote":true}}"#,
        ),
        (
            "phpstan.neon.dist",
            "parameters:\n    level: 0\n    paths: [src]\n",
        ),
        (
            "rector.php",
            "<?php\nuse Rector\\Config\\RectorConfig;\nreturn RectorConfig::configure()->withPaths([__DIR__ . '/src'])->withPreparedSets(deadCode: true);\n",
        ),
    ]);
    let format = load(
        &d,
        &Options {
            scope: Some(Scope::Format),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(format.preset, "empty");
    assert!(format.sources.iter().any(|s| s.ends_with("pint.json")));

    let analyse = load(
        &d,
        &Options {
            scope: Some(Scope::Analyse),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(analyse.analyse.preset.name(), "phpstan/level_0");
    assert_eq!(analyse.analyse.paths, ["src"]);
    assert!(
        analyse
            .sources
            .iter()
            .any(|s| s.ends_with("phpstan.neon.dist"))
    );

    let lint = load(
        &d,
        &Options {
            scope: Some(Scope::Lint),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(lint.lint.sets, ["rector/dead-code"]);
    assert!(lint.sources.iter().any(|s| s.ends_with("rector.php")));

    // `pun check` does not mix several tools' direct configs.
    let err = format!(
        "{:#}",
        load(
            &d,
            &Options {
                scope: Some(Scope::All),
                ..Default::default()
            },
        )
        .unwrap_err()
    );
    assert_eq!(err, NO_CONFIG);

    // `--no-config` and an explicit preset still bypass discovery.
    let none = load(
        &d,
        &Options {
            no_config: true,
            scope: Some(Scope::Format),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(none.sources.iter().all(|s| !s.ends_with("pint.json")));
}

#[test]
fn direct_config_discovery_prefers_pun_toml_and_explicit_config() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        ("pint.json", r#"{"preset":"psr12"}"#),
        ("pun.toml", "[format]\npreset = \"empty\"\n"),
    ]);
    let auto = load(
        &d,
        &Options {
            scope: Some(Scope::Format),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(auto.preset, "empty");
    assert!(auto.sources.iter().any(|s| s.ends_with("pun.toml")));
    let explicit = load(
        &d,
        &Options {
            config: Some("pint.json".into()),
            scope: Some(Scope::Format),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(explicit.preset, "psr12");
    assert!(explicit.sources.iter().any(|s| s.ends_with("pint.json")));
}

#[test]
fn direct_config_discovery_prefers_phpstan_neon_over_dist() {
    let d = dir(&[
        ("composer.json", r#"{"require":{"php":"^8.4"}}"#),
        ("phpstan.neon", "parameters:\n    level: 5\n"),
        ("phpstan.neon.dist", "parameters:\n    level: 9\n"),
    ]);
    let cfg = load(
        &d,
        &Options {
            scope: Some(Scope::Analyse),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(cfg.analyse.preset.name(), "phpstan/level_5");
    assert!(cfg.sources.iter().any(|s| s.ends_with("phpstan.neon")));
}
