use std::path::Path;

// The falsey context of `A && B` keeps a holder only for a condition that narrows its expression
// (ConditionalExpressionHolderRecipe::evaluate()). `$spec[1] !== '1'` leaves an offset no local holds
// as `string`, so it must not prove `$hex` after the early return, while `$s === null` still does.
#[test]
fn a_conjunction_holder_needs_a_guard_that_narrows_its_offset() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/conjunction-offset-guard");
    let mut project = pun_analyse::Project::new(vec![root.join("guards.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/conjunction-offset-guard/expected-phpstan.json"
    ))
    .unwrap();
    assert!(oracle["errors"].as_array().unwrap().is_empty());
    let want: Vec<_> = oracle["files"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|file| file["messages"].as_array().unwrap())
        .map(|e| {
            serde_json::json!([
                e["line"],
                e["identifier"],
                e["message"],
                e.get("tip").unwrap_or(&serde_json::Value::Null),
                e["ignorable"]
            ])
        })
        .collect();
    assert_eq!(got, want);
}
