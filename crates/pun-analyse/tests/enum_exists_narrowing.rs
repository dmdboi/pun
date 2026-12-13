use std::path::Path;

// `enum_exists($class)` narrows a string to `class-string<UnitEnum>`, as PHPStan's
// ClassExistsFunctionTypeSpecifyingExtension, so `is_a()` in either order gives
// `class-string<Translatable&UnitEnum>`. `class_exists()` and `interface_exists()` still give `class-string`.
#[test]
fn enum_exists_narrows_to_unit_enum_class_strings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/enum-exists-narrowing");
    let mut project = pun_analyse::Project::new(vec![root.join("enums.php")], vec![]);
    project.level = 6;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/enum-exists-narrowing/expected-phpstan.json"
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
