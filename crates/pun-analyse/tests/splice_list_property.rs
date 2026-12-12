use std::path::Path;

// array_splice()'s `@param-out` asks `$replacement is array<ReplacementKey, ReplacementValue>`. A
// sealed list `array{Token}` is such an array, so the `list<Token>` keeps its value type instead of
// becoming a bare `list` (and `$this->tokens[$i]->end` a property of mixed). A keyed array and a
// list that does not match a conditional stay as PHPStan types them.
#[test]
fn splice_keeps_the_list_value_type() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/splice-list-property");
    let mut project = pun_analyse::Project::new(vec![root.join("splice.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/splice-list-property/expected-phpstan.json"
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
