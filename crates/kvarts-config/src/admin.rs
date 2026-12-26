//! One command with administrator rights. The password is asked by the session's own agent (`kvarts-authd`),
//! which shows the command. Nothing runs as root before that, and Kvarts keeps no root helper of its own.
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// the password window was closed, or the user is not allowed to
    Refused,
    /// the command ran (or could not be started) and failed: what it said
    Failed(String),
}

fn outcome(code: Option<i32>, said: &str) -> Outcome {
    match code {
        Some(0) => Outcome::Done,
        // pkexec's own codes: 126 dismissed, 127 not authorized
        Some(126 | 127) => Outcome::Refused,
        _ => Outcome::Failed(said.trim().to_string()),
    }
}

/// Runs `program` (a full path: root's `PATH` is not ours) and waits, the password included: call it on a worker
/// thread. The arguments go as they are, no shell in between.
pub fn run<S: AsRef<std::ffi::OsStr>>(program: &str, args: &[S]) -> Outcome {
    debug_assert!(program.starts_with('/'));
    match Command::new("pkexec").arg("--disable-internal-agent").arg(program).args(args).stdin(Stdio::null()).output() {
        Ok(o) => outcome(o.status.code(), &String::from_utf8_lossy(&o.stderr)),
        Err(e) => Outcome::Failed(format!("pkexec: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_password_window_is_not_a_failure_of_the_command() {
        assert_eq!(outcome(Some(0), ""), Outcome::Done);
        assert_eq!(outcome(Some(126), "x"), Outcome::Refused);
        assert_eq!(outcome(Some(127), "x"), Outcome::Refused);
        assert_eq!(outcome(Some(1), " no such process\n"), Outcome::Failed("no such process".into()));
        assert_eq!(outcome(None, ""), Outcome::Failed(String::new()));
    }
}
