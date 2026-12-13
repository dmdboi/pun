use std::path::Path;

// `(array)` on a union of an array, a scalar and `null` keeps the array member whatever the order of
// the union (`string|array<mixed>|null` is `array<mixed>`), as PHPStan's UnionType::toArray(). Without
// `null`, and with a list member that absorbs `array{}`, the cast stays as PHPStan types it.
#[test]
fn array_cast_keeps_the_array_member() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/array-cast-null-union");
    let mut project = pun_analyse::Project::new(vec![root.join("cast.php")], vec![]);
    project.level = 6;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/array-cast-null-union/expected-phpstan.json"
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
