use std::path::Path;

// An arrow function whose body is a void call is `Closure(...): void` (PHPStan's ClosureTypeResolver reads the body's
// getKeepVoidType()), while a `null` body and a nullable call keep their own return types.
#[test]
fn arrow_function_void_body_returns_void() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/arrow-void-return");
    let mut project = pun_analyse::Project::new(vec![root.join("printer.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/arrow-void-return/expected-phpstan.json"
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
