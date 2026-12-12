use std::path::Path;

// `int ** int` follows PHPStan's ExponentiateHelper and IntegerRangeType::exponentiate(): a range on either side
// gives an int range, an exponent of 0 or 1 gives 1 or the base, and anything else is the benevolent
// `(float|int)` that `intdiv()` accepts. A negative exponent range and a float base keep their reports.
#[test]
fn integer_power_types_match_phpstan() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/integer-power");
    let mut project = pun_analyse::Project::new(vec![root.join("power.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/integer-power/expected-phpstan.json")).unwrap();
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
