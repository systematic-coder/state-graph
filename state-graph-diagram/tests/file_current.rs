#![allow(clippy::expect_used)]
use state_graph_diagram::assert_file_current;

fn message_of(path: &std::path::Path, text: &str) -> Option<String> {
    let failure = std::panic::catch_unwind(|| assert_file_current(path, text)).err()?;
    Some(
        failure
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_default(),
    )
}

#[test]
fn assert_file_current_rewrites_and_fails_once() {
    let dir = std::env::temp_dir().join(format!("sg-file-current-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("picture.txt");
    let _ = std::fs::remove_file(&path);

    // a missing file is written and the test fails
    let message = message_of(&path, "one\n").expect("a missing file must fail");
    assert!(
        message.contains("was stale and has been rewritten; commit it"),
        "{message}"
    );
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "one\n");
    // the second run passes
    assert!(message_of(&path, "one\n").is_none());
    // a different text fails once more, and then passes
    assert!(message_of(&path, "two\n").is_some());
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "two\n");
    assert!(message_of(&path, "two\n").is_none());
}
