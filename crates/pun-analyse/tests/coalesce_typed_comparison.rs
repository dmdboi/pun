use std::path::Path;

// `($a['k'] ?? null) === $v` narrows `$a['k']` to `$v`'s type, and so `$a` to the members with the key, when `$v`
// cannot be the fallback (PHPStan's TypeSpecifier::create() for a coalesce). `array_intersect_key()` on the narrowed
// shape then keeps the optional keys a spread puts back. Controls: the false branch, a compared value that may be
// the fallback, and a spread without a required key, which stays without it.
#[test]
fn a_coalesce_compared_with_a_typed_value_narrows_the_array() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coalesce-typed-comparison");
    let mut project = pun_analyse::Project::new(vec![root.join("shape.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/coalesce-typed-comparison/expected-phpstan.json"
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
