use std::path::Path;

// FuncCallScopeEffectsHelper: calling a `Closure` value that may be impure, inside a class, invalidates
// `$this`'s properties, while a plain callable and a pure-Closure keep them.
#[test]
fn calling_a_closure_that_may_be_impure_forgets_this_properties() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/call-closure-invalidation");
    let mut project = pun_analyse::Project::new(vec![root.join("calls.php")], vec![]);
    project.level = 10;
    project.php_version = pun_analyse::PhpVersion::from_id(80400);
    let got: Vec<_> = pun_analyse::run(&project)
        .unwrap()
        .into_iter()
        .map(|e| serde_json::json!([e.line, e.identifier, e.message, e.tip, e.can_be_ignored]))
        .collect();
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/call-closure-invalidation/expected-phpstan.json"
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
