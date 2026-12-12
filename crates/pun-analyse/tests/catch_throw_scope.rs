use std::path::Path;

// MethodCallHandler takes a call's throw point from the scope before the call invalidates `$this`: the catch
// sees `$this->pending` as the `array{}` it was assigned, while one assigned the tokens stays a list.
#[test]
fn a_catch_sees_properties_as_they_were_where_the_call_threw() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catch-throw-scope");
    let mut project = pun_analyse::Project::new(vec![root.join("catch.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/catch-throw-scope/expected-phpstan.json"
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
