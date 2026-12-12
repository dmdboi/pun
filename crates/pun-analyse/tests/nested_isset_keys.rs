use std::path::Path;

// `isset(A[$k][$j])` narrows `$k` to the keys of `A` as well as `$j` (PHPStan's
// DefaultNarrowingHelper::createIssetTruthyChainTypes() walks the whole chain). The false branch
// narrows no key, and a literal inner key leaves the holder as it was.
#[test]
fn isset_narrows_the_key_of_every_offset_in_the_chain() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested-isset-keys");
    let mut project = pun_analyse::Project::new(vec![root.join("keys.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/nested-isset-keys/expected-phpstan.json"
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
