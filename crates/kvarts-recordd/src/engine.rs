//! One run of `kvarts-record-engine`: the stream it draws from, the process, its answers.
//! Dropping `Run` stops the engine and lets it finish its file.
use crate::{settings::Settings, Msg};
use anyhow::{bail, Context, Result};
use kvarts_proto::{CastCommand, CastEvent, CastTarget, EngineCommand, EngineEvent, EngineSink};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::mpsc,
};

/// an engine that does not end after this long is killed
const FINISH: Duration = Duration::from_secs(20);

pub struct Run {
    pub id: u64,
    commands: mpsc::UnboundedSender<EngineCommand>,
}

impl Run {
    pub fn send(&self, c: EngineCommand) {
        let _ = self.commands.send(c);
    }
}

/// what became of a run
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Finished,
    /// the user chose nothing
    Cancelled,
    /// the monitor or the window is gone
    Closed,
    Failed(String),
}

pub enum What {
    Replay { folder: Option<PathBuf> },
    File(PathBuf),
}

pub fn start(id: u64, target: CastTarget, what: What, s: Settings, to: mpsc::UnboundedSender<Msg>) -> Run {
    let (commands, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let end = run(id, target, what, s, rx, &to).await.unwrap_or_else(|e| End::Failed(format!("{e:#}")));
        let _ = to.send(Msg::Ended(id, end));
    });
    Run { id, commands }
}

fn program() -> PathBuf {
    let near = std::env::current_exe().ok().map(|p| p.with_file_name("kvarts-record-engine")).filter(|p| p.exists());
    near.unwrap_or_else(|| "kvarts-record-engine".into())
}

async fn line<T: serde::Serialize>(w: &mut (impl AsyncWriteExt + Unpin), v: &T) -> Result<()> {
    let mut l = serde_json::to_vec(v)?;
    l.push(b'\n');
    w.write_all(&l).await?;
    Ok(())
}

async fn run(id: u64, target: CastTarget, what: What, s: Settings, mut commands: mpsc::UnboundedReceiver<EngineCommand>, to: &mpsc::UnboundedSender<Msg>) -> Result<End> {
    // the stream lives as long as this connection
    let mut cast = UnixStream::connect(kvarts_ipc::runtime_dir().join("cast.sock")).await.context("kvarts-wmd does not answer")?;
    let (r, mut w) = cast.split();
    let mut cast = BufReader::new(r).lines();
    line(&mut w, &CastCommand::Open { target, cursor: s.cursor, replay: matches!(what, What::Replay { .. }) }).await?;
    let (node, width, height) = loop {
        tokio::select! {
            l = cast.next_line() => match serde_json::from_str(&l?.context("kvarts-wmd ended")?)? {
                CastEvent::Ready => {}
                CastEvent::Opened { node, width, height, what } => {
                    let _ = to.send(Msg::What(id, what));
                    break (node, width.max(0) as u32, height.max(0) as u32);
                }
                CastEvent::Cancelled => return Ok(End::Cancelled),
                CastEvent::Closed => return Ok(End::Closed),
                CastEvent::Failed { error } => bail!(error),
            },
            // nothing is asked of an engine that is not there yet; `None` = the run was dropped
            c = commands.recv() => if c.is_none() { return Ok(End::Cancelled) },
        }
    };
    let _ = to.send(Msg::Size(id, width, height));

    let replay = matches!(what, What::Replay { .. });
    let sink = match what {
        What::File(path) => EngineSink::File { path: path.to_string_lossy().into() },
        What::Replay { folder } => EngineSink::Replay { secs: s.secs, max_mb: s.buffer_mb(width, height), disk: folder.map(|f| f.to_string_lossy().into()) },
    };
    let mut child = tokio::process::Command::new(program())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("kvarts-record-engine")?;
    let mut stdin = child.stdin.take();
    let mut out = BufReader::new(child.stdout.take().context("stdout")?).lines();
    line(stdin.as_mut().unwrap(), &s.job(node, width, height, sink)).await?;

    let mut end = End::Finished;
    let mut closed = false;
    let mut deadline = None;
    loop {
        // closing stdin tells the engine to finish; its last answers are still read
        if stdin.is_none() && deadline.is_none() {
            deadline = Some(tokio::time::Instant::now() + FINISH);
        }
        tokio::select! {
            l = out.next_line() => match l? {
                Some(l) => match serde_json::from_str(&l) {
                    Ok(EngineEvent::Failed { error }) => end = End::Failed(error),
                    Ok(e) => { let _ = to.send(Msg::Engine(id, e)); }
                    Err(_) => eprintln!("kvarts-recordd: engine: {l}"),
                },
                None => break,
            },
            c = commands.recv(), if stdin.is_some() => {
                let sent = match (&c, &mut stdin) {
                    (Some(c), Some(w)) => line(w, c).await.is_ok(),
                    _ => false,
                };
                if !sent {
                    stdin = None;
                }
            }
            l = cast.next_line(), if stdin.is_some() => {
                let open = matches!(&l, Ok(Some(l)) if !matches!(serde_json::from_str(l), Ok(CastEvent::Closed)));
                if !open {
                    end = End::Closed;
                    closed = true;
                    stdin = None;
                }
            }
            _ = tokio::time::sleep_until(deadline.unwrap_or_else(tokio::time::Instant::now)), if deadline.is_some() => {
                let _ = child.kill().await;
                bail!("the engine did not finish");
            }
        }
    }
    let status = child.wait().await?;
    // the engine failed because its picture went away (kvarts-wmd restarted, the monitor slept): replay looks for it
    // again. A recording still tells: its file may be broken.
    if closed && replay {
        return Ok(End::Closed);
    }
    if !status.success() && matches!(end, End::Finished | End::Closed) {
        end = End::Failed(format!("the engine ended: {status}"));
    }
    Ok(end)
}
