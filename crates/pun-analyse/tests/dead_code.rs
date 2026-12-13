use std::path::Path;

use pun_analyse::{Project, analyse, reports, run};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

type Key = (String, i64, String, String, Option<String>);

fn check(neon: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dead_code");
    let dir = root.to_string_lossy().into_owned();
    let options = Options {
        config: Some(format!("{dir}/{neon}.neon")),
        ..Options::for_project(&dir)
    };
    let config = resolve(&options).unwrap_or_else(|e| panic!("{e}"));
    let prefix = format!("{dir}/");
    let mut got: Vec<Key> = analyse(&root, &config)
        .unwrap()
        .into_iter()
        .map(|e| {
            let file = e.file.strip_prefix(&prefix).unwrap_or(&e.file);
            let file = file
                .split(" (in context of ")
                .next()
                .unwrap_or(file)
                .to_string();
            (file, e.line, e.identifier, e.message, e.tip)
        })
        .collect();
    got.sort();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(root.join(format!("expected-{neon}.json"))).unwrap())
            .unwrap();
    let mut want: Vec<Key> = expected["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| reports(e["identifier"].as_str().unwrap_or("")))
        .map(|e| {
            (
                e["file"]
                    .as_str()
                    .unwrap()
                    .split(" (in context of ")
                    .next()
                    .unwrap()
                    .to_string(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
                e["tip"].as_str().map(str::to_string),
            )
        })
        .collect();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn unreachable_walk_preserves_labels_and_independent_declarations() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dead_code/unreachable-walk.php");
    let mut project = Project::new(vec![path], vec![]);
    project.level = 4;
    let mut got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|error| {
            (
                error.line,
                error.identifier,
                error.message,
                error.tip,
                error.can_be_ignored,
            )
        })
        .collect();
    got.sort();
    let unreachable = "Unreachable statement - code above always terminates.";
    let mut want: Vec<_> = [
        (6, "deadCode.unreachable", unreachable),
        (12, "deadCode.unreachable", unreachable),
        (14, "expr.resultUnused", "Expression \"'reachable'\" on a separate line does not do anything."),
        (20, "deadCode.unreachable", unreachable),
        (20, "function.inner", "Inner named functions are not supported by PHPStan. Consider refactoring to an anonymous function, class method, or a top-level-defined function. See issue #165 (https://github.com/phpstan/phpstan/issues/165) for more details."),
        (21, "expr.resultUnused", "Expression \"'nested-reachable'\" on a separate line does not do anything."),
        (23, "deadCode.unreachable", unreachable),
        (30, "expr.resultUnused", "Expression \"'early-bound-reachable'\" on a separate line does not do anything."),
        (35, "expr.resultUnused", "Expression \"'class-reachable'\" on a separate line does not do anything."),
        (39, "deadCode.unreachable", unreachable),
    ]
    .into_iter()
    .map(|(line, identifier, message)| (line, identifier.to_owned(), message.to_owned(), None, true))
    .collect();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn default_toggles() {
    check("phpstan");
}

#[test]
fn bleeding_edge_toggles() {
    check("phpstan-bleeding");
}

#[test]
fn bleeding_edge() {
    check("phpstan-edge");
}

#[test]
fn callback_purity_requires_a_flagged_parameter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let expected: Value = serde_json::from_slice(
        &std::fs::read(root.join("levels/5/Functions/CallUserFuncRuleTest.json")).unwrap(),
    )
    .unwrap();
    let case = expected["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["method"] == "testNoNamedArguments")
        .unwrap();
    let data = root.join("rules/data");
    let paths = case["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| data.join(path.as_str().unwrap()))
        .collect();
    let mut project = Project::new(paths, Vec::new());
    project.level = 5;
    let prefix = format!("{}/", data.display());
    let mut got: Vec<Key> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| {
            (
                e.file.strip_prefix(&prefix).unwrap_or(&e.file).to_string(),
                e.line,
                e.identifier,
                e.message,
                e.tip,
            )
        })
        .collect();
    let mut want: Vec<Key> = case["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["file"].as_str().unwrap().to_string(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
                e["tip"].as_str().map(str::to_string),
            )
        })
        .collect();
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn native_continuation_through_project_inference_matches_phpstan() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dead_code");
    let expected: Value =
        serde_json::from_str(include_str!("fixtures/dead_code/native-inference.json")).unwrap();
    let mut project = Project::new(vec![root.join("native-inference.php")], vec![]);
    project.level = 4;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let mut actual: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|error| {
            (
                error.line,
                error.identifier,
                error.message,
                error.tip,
                error.can_be_ignored,
            )
        })
        .collect();
    actual.sort();
    assert_eq!(serde_json::to_value(actual).unwrap(), expected["errors"]);
}

#[test]
fn function_certainty_tips_match_phpstan_full_records() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let expected: Value =
        serde_json::from_str(include_str!("fixtures/dead_code/certainty/expected.json")).unwrap();
    let mut differences = Vec::new();
    for (case, file) in [
        ("shapes", "dead_code/certainty/shapes.php"),
        ("certainty", "native-calls/certainty.php"),
        ("controls", "dead_code/certainty/controls.php"),
    ] {
        for level in [0, 4, 5] {
            let mut project = Project::new(vec![fixtures.join(file)], vec![]);
            project.level = level;
            project.php_version = pun_analyse::PhpVersion::from_id(80500);
            let mut actual: Vec<_> = run(&project)
                .unwrap()
                .into_iter()
                .map(|error| {
                    (
                        Path::new(&error.file)
                            .file_name()
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .to_owned(),
                        error.line,
                        error.identifier,
                        error.message,
                        error.tip,
                        error.can_be_ignored,
                    )
                })
                .collect();
            actual.sort();
            let key = format!("{case}-{level}");
            let actual = serde_json::to_value(actual).unwrap();
            if actual != expected["cases"][&key] {
                differences.push(serde_json::json!({"case": key, "actual": actual, "expected": expected["cases"][&key]}));
            }
        }
    }
    assert!(
        differences.is_empty(),
        "{}",
        serde_json::to_string_pretty(&differences).unwrap()
    );
}

#[test]
fn outer_loop_exit_points_match_phpstan_full_records() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dead_code");
    let expected: Value =
        serde_json::from_str(include_str!("fixtures/dead_code/outer-loop-exits.json")).unwrap();
    let mut project = Project::new(vec![root.join("outer-loop-exits.php")], vec![]);
    project.level = 4;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let analysis = pun_analyse::analyse_project(&project).unwrap();
    let mut actual: Vec<_> = analysis
        .errors
        .into_iter()
        .map(|error| {
            (
                Path::new(&error.file)
                    .strip_prefix(&root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned(),
                error.line,
                error.identifier,
                error.message,
                error.tip,
                error.can_be_ignored,
            )
        })
        .collect();
    actual.sort();
    let actual = serde_json::to_value(actual).unwrap();
    println!("outer-loop-exit-records={actual}");
    assert!(analysis.general.is_empty(), "{:?}", analysis.general);
    assert_eq!(actual, expected["errors"]);
}

#[test]
fn instanceof_reads_native_types_when_phpdoc_types_are_not_certain() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dead_code/phpdoc-instanceof");
    let expected: Value = serde_json::from_str(include_str!(
        "fixtures/dead_code/phpdoc-instanceof/expected.json"
    ))
    .unwrap();
    for certain in [false, true] {
        let mut project = Project::new(vec![root.join("instanceof.php")], vec![]);
        project.level = 7;
        project.php_version = pun_analyse::PhpVersion::from_id(80500);
        project.treat_php_doc_types_as_certain = Some(certain);
        let actual: Vec<_> = run(&project)
            .unwrap()
            .into_iter()
            .map(|error| (error.line, error.identifier, error.message))
            .collect();
        // The treatPhpDocTypesAsCertain tip on the `true` records is a known gap (levels/gaps.txt)
        let expected: Vec<_> = expected[certain.to_string()]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["line"].as_i64().unwrap(),
                    e["identifier"].as_str().unwrap().to_owned(),
                    e["message"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(actual, expected, "treatPhpDocTypesAsCertain: {certain}");
    }
}

#[test]
fn comparisons_calls_and_flow_read_native_types_when_phpdoc_types_are_not_certain() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dead_code/phpdoc-certain");
    let expected: Value = serde_json::from_str(include_str!(
        "fixtures/dead_code/phpdoc-certain/expected.json"
    ))
    .unwrap();
    for certain in [false, true] {
        let mut project = Project::new(vec![root.join("certain.php")], vec![]);
        project.level = 6;
        project.php_version = pun_analyse::PhpVersion::from_id(80500);
        project.treat_php_doc_types_as_certain = Some(certain);
        let actual: Vec<_> = run(&project)
            .unwrap()
            .into_iter()
            .map(|error| (error.line, error.identifier, error.message))
            .collect();
        // The treatPhpDocTypesAsCertain tip on several `true` records is a known gap (levels/gaps.txt)
        let expected: Vec<_> = expected[certain.to_string()]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["line"].as_i64().unwrap(),
                    e["identifier"].as_str().unwrap().to_owned(),
                    e["message"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(actual, expected, "treatPhpDocTypesAsCertain: {certain}");
    }
}
