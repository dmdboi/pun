use std::path::Path;

// ArgumentsHandler invalidates an object argument only for a callee whose hasSideEffects() is yes: passing an
// object to a method returning a string keeps `$this->data`, while a void method on `$this` forgets it.
#[test]
fn an_object_argument_is_invalidated_only_by_a_callee_with_side_effects() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/call-argument-invalidation");
    let mut project = pun_analyse::Project::new(vec![root.join("calls.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/call-argument-invalidation/expected-phpstan.json"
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
