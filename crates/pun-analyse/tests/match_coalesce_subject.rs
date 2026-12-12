use std::path::Path;

// MatchHandler specifies each arm as `$subject === $condition` on the subject: matching `'num'` on
// `$address['type'] ?? ''` proves `$address` is the shape, while the default's own arm keeps it nullable.
#[test]
fn a_match_arm_other_than_the_coalesce_default_proves_the_offset_is_set() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/match-coalesce-subject");
    let mut project = pun_analyse::Project::new(vec![root.join("match.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/match-coalesce-subject/expected-phpstan.json"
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
