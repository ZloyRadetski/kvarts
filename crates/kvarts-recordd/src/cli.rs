//! `kvarts-recordd <command>`: what shortcuts and scripts call.
use anyhow::{bail, Context, Result};
use kvarts_proto::RecordCommand;
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

const HELP: &str = "kvarts-recordd                         run the daemon
kvarts-recordd save [seconds]          keep the last moments (default: the whole buffer)
kvarts-recordd replay [on|off]         switch the replay buffer
kvarts-recordd record [region|window|screen]   start a recording, or stop the running one
kvarts-recordd stop                    stop the recording
kvarts-recordd pause [on|off]          leave a stretch out of the recording
kvarts-recordd mute [on|off]           silence the microphone in the running recording
kvarts-recordd mic [on|off]            switch the microphone
kvarts-recordd reveal                  show the newest clip
kvarts-recordd status                  print the state (JSON)";

fn parse(args: &[&str]) -> Result<Option<RecordCommand>> {
    let on = |v: Option<&&str>| match v {
        None => Ok(None),
        Some(&"on") => Ok(Some(true)),
        Some(&"off") => Ok(Some(false)),
        Some(v) => bail!("on or off, not {v}"),
    };
    let arg = args.get(1);
    Ok(Some(match args[0] {
        "save" => RecordCommand::Save { secs: arg.map(|s| s.parse().context("seconds")).transpose()? },
        "replay" => RecordCommand::Replay { on: on(arg)? },
        "record" => match arg.copied().unwrap_or("") {
            t @ ("" | "region" | "window" | "screen") => RecordCommand::Record { target: t.into() },
            t => bail!("region, window or screen, not {t}"),
        },
        "stop" => RecordCommand::Stop,
        "pause" => RecordCommand::Pause { on: on(arg)? },
        "mute" => RecordCommand::Mute { on: on(arg)? },
        "mic" => RecordCommand::Mic { on: on(arg)? },
        "reveal" => RecordCommand::Reveal,
        "status" => return Ok(None),
        c => bail!("unknown command {c}\n{HELP}"),
    }))
}

pub fn run(args: &[String]) -> Result<()> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if matches!(args[0], "help" | "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    let cmd = parse(&args)?;
    let mut s = UnixStream::connect(kvarts_ipc::runtime_dir().join("record.sock")).context("kvarts-recordd is not running")?;
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut state = String::new();
    BufReader::new(s.try_clone()?).read_line(&mut state)?;
    let Some(cmd) = cmd else {
        print!("{state}");
        return Ok(());
    };
    writeln!(s, "{}", serde_json::to_string(&cmd)?)?;
    // the daemon closes its side when it has read ours to the end
    s.shutdown(std::net::Shutdown::Write)?;
    s.set_read_timeout(Some(Duration::from_millis(200)))?;
    let _ = s.read(&mut [0; 4096]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        assert_eq!(parse(&["save", "15"]).unwrap(), Some(RecordCommand::Save { secs: Some(15) }));
        assert_eq!(parse(&["record"]).unwrap(), Some(RecordCommand::Record { target: "".into() }));
        assert_eq!(parse(&["mic", "off"]).unwrap(), Some(RecordCommand::Mic { on: Some(false) }));
        assert_eq!(parse(&["pause"]).unwrap(), Some(RecordCommand::Pause { on: None }));
        assert_eq!(parse(&["status"]).unwrap(), None);
        assert!(parse(&["save", "x"]).is_err() && parse(&["record", "me"]).is_err() && parse(&["x"]).is_err());
    }
}
