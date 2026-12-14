use std::path::Path;

// `A || B` leaves conditional expression holders that a later `!A` resolves to B. PHPStan applies them to the
// PHPDoc scope (`dumpType()`), not to the native scope, and pun-lint's native facts turn Mago's form of them off
// (`Settings::multi_expression_clauses`); `pun analyse` must keep them.
#[test]
fn a_disjunction_narrows_the_other_operand_once_one_is_false() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/disjunction-holders");
    let mut project = pun_analyse::Project::new(vec![root.join("holders.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/disjunction-holders/expected-phpstan.json"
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
