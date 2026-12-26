//! One conversation with polkit's helper, which runs PAM as root and tells polkitd about a success itself.
//! socket: write `user\ncookie\n`; setuid program (older polkit): `helper USER`, write `cookie\n`.
//! It then sends `PAM_PROMPT_ECHO_OFF …` and friends (escaped like a C string), `SUCCESS` or `FAILURE`.
use crate::{Core, Input, users::User};
use anyhow::{Context, Result, bail};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::mpsc,
};

const SOCKET: &str = "/run/polkit/agent-helper.socket";
const PROGRAM: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";

pub struct Request {
    pub action: String,
    pub message: String,
    pub icon: String,
    pub cookie: String,
    pub users: Vec<User>,
    pub program: crate::program::Program,
}

/// `true` = accepted. `first` = what the user typed: it answers the first hidden prompt.
pub async fn authenticate(core: &Core, user: &str, cookie: &str, first: String, rx: &mut mpsc::UnboundedReceiver<Input>) -> Result<bool> {
    if let Ok(s) = UnixStream::connect(SOCKET).await {
        let (r, mut w) = s.into_split();
        w.write_all(format!("{user}\n{cookie}\n").as_bytes()).await?;
        return converse(core, r, w, first, rx).await;
    }
    let mut child = tokio::process::Command::new(PROGRAM)
        .arg(user)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("polkit's helper does not start")?;
    let mut w = child.stdin.take().context("no stdin")?;
    let r = child.stdout.take().context("no stdout")?;
    w.write_all(format!("{cookie}\n").as_bytes()).await?;
    converse(core, r, w, first, rx).await
}

async fn converse(core: &Core, r: impl AsyncRead + Unpin, mut w: impl AsyncWrite + Unpin, first: String, rx: &mut mpsc::UnboundedReceiver<Input>) -> Result<bool> {
    let mut first = Some(first);
    let mut lines = BufReader::new(r).lines();
    while let Some(line) = lines.next_line().await? {
        let line = unescape(&line);
        let (kind, text) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        match kind {
            "SUCCESS" => return Ok(true),
            "FAILURE" => return Ok(false),
            "PAM_ERROR_MSG" | "PAM_TEXT_INFO" => core.show(|v| {
                if !v.info.is_empty() {
                    v.info.push('\n');
                }
                v.info.push_str(text.trim());
            }),
            "PAM_PROMPT_ECHO_OFF" | "PAM_PROMPT_ECHO_ON" => {
                let secret = kind == "PAM_PROMPT_ECHO_OFF";
                // the typed password answers a hidden prompt only: never where it would be shown or logged
                let answer = match first.take().filter(|_| secret) {
                    Some(a) => a,
                    None => {
                        core.show(|v| {
                            v.prompt = text.trim().trim_end_matches(':').to_string();
                            v.secret = secret;
                            v.waiting = true;
                        });
                        let a = loop {
                            match rx.recv().await {
                                Some(Input::Answer(a)) => break a,
                                Some(Input::User(_)) => {}
                                None => bail!("the window is gone"),
                            }
                        };
                        core.show(|v| v.waiting = false);
                        a
                    }
                };
                // one line: the helper reads up to the first newline
                w.write_all(format!("{}\n", answer.split('\n').next().unwrap_or("")).as_bytes()).await?;
            }
            _ => bail!("the helper said something unknown"),
        }
    }
    bail!("the helper stopped without an answer")
}

/// the reverse of GLib's `g_strescape`
fn unescape(s: &str) -> String {
    let mut out = vec![];
    let mut it = s.bytes().peekable();
    while let Some(b) = it.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        match it.next() {
            Some(b'n') => out.push(b'\n'),
            Some(b't') => out.push(b'\t'),
            Some(b'r') => out.push(b'\r'),
            Some(b'b') => out.push(8),
            Some(b'f') => out.push(12),
            Some(b'v') => out.push(11),
            // \ooo: every byte outside ASCII arrives like this
            Some(d @ b'0'..=b'7') => {
                let mut v = u32::from(d - b'0');
                for _ in 0..2 {
                    match it.next_if(|c| (b'0'..=b'7').contains(c)) {
                        Some(c) => v = v * 8 + u32::from(c - b'0'),
                        None => break,
                    }
                }
                out.push(v as u8);
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    #[test]
    fn escapes_are_undone() {
        assert_eq!(unescape(r#"PAM_TEXT_INFO a\tb \"c\" \\ \320\237"#), "PAM_TEXT_INFO a\tb \"c\" \\ П");
    }

    /// the typed password goes to the hidden prompt, and the verdict comes back
    #[tokio::test]
    async fn a_password_is_given_once() {
        let core = crate::Core::new();
        let (_tx, mut rx) = mpsc::unbounded_channel();
        for (verdict, ok) in [("SUCCESS", true), ("FAILURE", false)] {
            let (mine, mut theirs) = UnixStream::pair().unwrap();
            let helper = tokio::spawn(async move {
                theirs.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").await.unwrap();
                let mut got = [0; 7];
                theirs.read_exact(&mut got).await.unwrap();
                assert_eq!(&got, b"secret\n");
                theirs.write_all(format!("{verdict}\n").as_bytes()).await.unwrap();
            });
            let (r, w) = mine.into_split();
            assert_eq!(converse(&core, r, w, "secret".into(), &mut rx).await.unwrap(), ok);
            helper.await.unwrap();
        }
    }

    #[test]
    fn every_c_escape_is_undone() {
        assert_eq!(unescape(r"a\nb\tc\rd"), "a\nb\tc\rd");
        assert_eq!(unescape(r"\b\f\v"), "\u{8}\u{c}\u{b}");
        assert_eq!(unescape(r"\\"), "\\");
        assert_eq!(unescape(r#"\"q\""#), "\"q\"");
        assert_eq!(unescape("plain"), "plain");
        assert_eq!(unescape(""), "");
    }

    #[test]
    fn octal_escapes_rebuild_utf8() {
        // "Пароль" as g_strescape prints it
        assert_eq!(unescape(r"\320\237\320\260\321\200\320\276\320\273\321\214"), "Пароль");
        assert_eq!(unescape(r"\101"), "A");
        assert_eq!(unescape(r"\0"), "\0");
        assert_eq!(unescape(r"\1012"), "A2", "three octal digits at most");
        assert_eq!(unescape(r"\18"), "\u{1}8");
    }

    #[test]
    fn a_trailing_backslash_and_invalid_bytes_do_not_panic() {
        assert_eq!(unescape("abc\\"), "abc");
        assert_eq!(unescape(r"\377"), "\u{fffd}");
        assert_eq!(unescape(r"\q"), "q");
    }

    async fn run_helper(script: Vec<&'static str>, first: &str, tx_answers: Vec<&str>) -> (Result<bool>, Vec<u8>, String) {
        let core = crate::Core::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        for a in tx_answers {
            tx.send(Input::Answer(a.into())).unwrap();
        }
        let (mine, mut theirs) = UnixStream::pair().unwrap();
        let helper = tokio::spawn(async move {
            for l in script {
                theirs.write_all(l.as_bytes()).await.unwrap();
                theirs.write_all(b"\n").await.unwrap();
            }
            // hang up our writing side after the script, so the other end sees the end of the conversation
            theirs.shutdown().await.unwrap();
            let mut got = vec![];
            theirs.read_to_end(&mut got).await.unwrap();
            got
        });
        let (r, w) = mine.into_split();
        let res = converse(&core, r, w, first.into(), &mut rx).await;
        // closing our half lets the fake helper finish reading
        let info = match core.snapshot() {
            crate::AuthEvent::Snapshot { request } => request.map(|r| r.info).unwrap_or_default(),
        };
        drop(rx);
        let got = helper.await.unwrap();
        (res, got, info)
    }

    #[tokio::test]
    async fn success_without_any_prompt_is_accepted() {
        let (r, sent, _) = run_helper(vec!["SUCCESS"], "pw", vec![]).await;
        assert!(r.unwrap());
        assert!(sent.is_empty(), "nothing is sent when nothing was asked");
    }

    #[tokio::test]
    async fn a_visible_prompt_never_receives_the_typed_password() {
        let (r, sent, _) = run_helper(vec!["PAM_PROMPT_ECHO_ON Login: ", "SUCCESS"], "hunter2", vec!["bob"]).await;
        assert!(r.unwrap());
        assert_eq!(sent, b"bob\n");
        assert!(!String::from_utf8_lossy(&sent).contains("hunter2"));
    }

    #[tokio::test]
    async fn the_password_answers_the_first_hidden_prompt_and_later_ones_ask_again() {
        let (r, sent, _) = run_helper(vec!["PAM_PROMPT_ECHO_OFF Password: ", "PAM_PROMPT_ECHO_OFF Code: ", "SUCCESS"], "pw", vec!["123456"]).await;
        assert!(r.unwrap());
        assert_eq!(sent, b"pw\n123456\n");
    }

    #[tokio::test]
    async fn an_answer_is_cut_at_the_first_newline() {
        let (r, sent, _) = run_helper(vec!["PAM_PROMPT_ECHO_OFF Password: ", "FAILURE"], "line1\nline2", vec![]).await;
        assert!(!r.unwrap());
        assert_eq!(sent, b"line1\n");
    }

    #[tokio::test]
    async fn an_unknown_message_is_an_error() {
        let (r, _, _) = run_helper(vec!["WHAT is this"], "pw", vec![]).await;
        assert!(r.unwrap_err().to_string().contains("unknown"));
    }

    #[tokio::test]
    async fn the_helper_hanging_up_is_an_error_not_a_verdict() {
        let (r, _, _) = run_helper(vec![], "pw", vec![]).await;
        assert!(r.unwrap_err().to_string().contains("without an answer"));
        let (r, _, _) = run_helper(vec!["PAM_TEXT_INFO hello"], "pw", vec![]).await;
        assert!(r.is_err());
    }

    #[tokio::test]
    async fn closing_the_window_while_a_prompt_waits_is_an_error() {
        let core = crate::Core::new();
        let (tx, mut rx) = mpsc::unbounded_channel::<Input>();
        drop(tx);
        let (mine, mut theirs) = UnixStream::pair().unwrap();
        theirs.write_all(b"PAM_PROMPT_ECHO_ON Name: \n").await.unwrap();
        let (r, w) = mine.into_split();
        let e = converse(&core, r, w, String::new(), &mut rx).await.unwrap_err();
        assert!(e.to_string().contains("window is gone"));
    }

    #[tokio::test]
    async fn user_switches_while_a_prompt_waits_are_ignored_not_answers() {
        let core = crate::Core::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        tx.send(Input::User(1)).unwrap();
        tx.send(Input::Answer("x".into())).unwrap();
        let (mine, mut theirs) = UnixStream::pair().unwrap();
        theirs.write_all(b"PAM_PROMPT_ECHO_ON Name: \nSUCCESS\n").await.unwrap();
        let (r, w) = mine.into_split();
        assert!(converse(&core, r, w, String::new(), &mut rx).await.unwrap());
        let mut got = [0u8; 2];
        theirs.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"x\n");
    }

    #[tokio::test]
    async fn escaped_messages_are_decoded_before_they_are_interpreted() {
        // "SUCCESS" never needs escaping, but a prompt in Russian does
        let (r, sent, _) = run_helper(vec![r"PAM_PROMPT_ECHO_ON \320\230\320\274\321\217: ", "SUCCESS"], "", vec!["a"]).await;
        assert!(r.unwrap());
        assert_eq!(sent, b"a\n");
    }
}
