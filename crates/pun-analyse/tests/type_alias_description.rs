use std::path::Path;

// A `@phpstan-type` alias's type ends at the end of its line (phpdoc-parser's
// parseTypeAliasTagValue), so a blank line and prose after it are text and the alias keeps its
// type. Prose on the type's own line is still a parse error that makes the alias mixed.
#[test]
fn type_alias_followed_by_prose_keeps_its_type() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/type-alias-description");
    let mut project = pun_analyse::Project::new(vec![root.join("aliases.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/type-alias-description/expected-phpstan.json"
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
