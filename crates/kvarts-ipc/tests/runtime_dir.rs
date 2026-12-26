//! `runtime_dir` precedence. One test only: it edits the process environment.
use kvarts_ipc::runtime_dir;

#[test]
fn runtime_dir_precedence() {
    unsafe {
        std::env::set_var("KVARTS_RUNTIME_DIR", "/tmp/kvarts-dev-x");
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/1");
    }
    assert_eq!(runtime_dir(), std::path::PathBuf::from("/tmp/kvarts-dev-x"));
    assert_eq!(kvarts_ipc::grants::file(), std::path::PathBuf::from("/tmp/kvarts-dev-x/grants.json"));
    unsafe { std::env::remove_var("KVARTS_RUNTIME_DIR") };
    assert_eq!(runtime_dir(), std::path::PathBuf::from("/run/user/1/kvarts"));
    unsafe { std::env::remove_var("XDG_RUNTIME_DIR") };
    let d = runtime_dir();
    let s = d.to_string_lossy();
    assert!(s.starts_with("/tmp/kvarts-"), "{s}");
    assert!(s["/tmp/kvarts-".len()..].chars().all(|c| c.is_ascii_digit()), "per-user folder, never a shared /tmp/kvarts: {s}");
}
