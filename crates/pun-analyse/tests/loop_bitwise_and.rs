use std::path::Path;

// `& 0xFF` keeps its int<0, 255> range inside a loop, as in PHPStan, while `|` and `>>` on a plain int stay int.
#[test]
fn loop_bitwise_and_keeps_its_range() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/loop-bitwise-and");
    let mut project = pun_analyse::Project::new(vec![root.join("escape.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80500);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/loop-bitwise-and/expected-phpstan.json"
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
