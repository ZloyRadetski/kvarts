//! kvarts-recordd: screen recording and instant replay.
//!
//! The daemon itself only decides: what runs, where files go, what the UI shows. The picture is captured and encoded
//! by `kvarts-record-engine`, a process that exists only while something is recorded, so that a session without a
//! recording pays nothing for it.
//!
//! With arguments it is the command for shortcuts: `kvarts-recordd save`, see `cli.rs`.

mod cli;
mod daemon;
mod engine;
mod files;
mod settings;
mod watch;

use kvarts_proto::{EngineEvent, RecordCommand};

/// everything the daemon reacts to, in one queue: one place changes the state
pub enum Msg {
    Command(RecordCommand),
    Settings(Box<settings::Settings>, Option<String>),
    Screens(watch::Screens),
    Locked(bool),
    /// the size of the picture of a run is known
    Size(u64, u32, u32),
    /// what the user picked for a run
    What(u64, Option<kvarts_proto::ScreenPickResult>),
    Engine(u64, EngineEvent),
    Ended(u64, engine::End),
    /// is there still room for this recording
    Disk(u64),
    /// look again: a pause is over
    Look,
    Quit,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return cli::run(&args);
    }
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(daemon::run())
}
