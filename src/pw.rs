//! Everything that touches PipeWire, through its standard command-line tools
//! (`pw-play`, `pw-link`, `pw-dump`, `wpctl`), plus the WayVR label update via `wayvrctl`.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use log::{debug, info, warn};
use rustix::process::{Pid, Signal, kill_process};
use signal_hook::consts::{SIGINT, SIGTERM, SIGUSR1};
use signal_hook::iterator::Signals;
use wayvr_soundboard_core::{VOLUME_LABEL_ID, Volume};

use crate::paths::{PANEL, UNIT};

/// Sink the soundboard plays into; its audio comes out of the virtual mic.
pub const MIX_SINK: &str = "wayvr_soundboard_mix";
/// The virtual microphone apps record from.
pub const MIC_SOURCE: &str = "wayvr_soundboard_mic";
/// Prefix of every playback stream's `node.name`, used by `stop` and live volume changes.
const STREAM_PREFIX: &str = "wayvr_sb_play_";

fn run(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .output()
        .with_context(|| format!("cannot run {cmd:?}"))?;
    if !out.status.success() {
        bail!(
            "{cmd:?} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn port_exists(port: &str) -> Result<bool> {
    Ok(run(Command::new("pw-link").arg("-i"))?
        .lines()
        .any(|l| l == port))
}

/// Makes sure the mix sink exists, starting the mic service if needed.
fn ensure_mix() -> Result<()> {
    let port = format!("{MIX_SINK}:playback_FL");
    if port_exists(&port)? {
        return Ok(());
    }
    info!("virtual mic not running; starting {UNIT}");
    run(Command::new("systemctl").args(["--user", "start", UNIT]))?;
    // systemd reports "started" before PipeWire has published the node; there is no event to
    // wait on from outside the graph, so check briefly.
    for _ in 0..30 {
        if port_exists(&port)? {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    bail!("the virtual mic ({MIX_SINK}) did not appear; check `systemctl --user status {UNIT}`")
}

/// `pw-play -P` properties for one soundboard stream.
///
/// `state.restore-props = false`: otherwise WirePlumber remembers a live volume change as the
/// volume of *every* future `pw-play` stream and overrides `--volume` with it.
fn stream_props(kind: &str, pid: u32, to_mix: bool) -> String {
    format!(
        "{{ node.name = {STREAM_PREFIX}{kind}_{pid} node.dont-reconnect = {to_mix} \
         state.restore-props = false }}"
    )
}

fn spawn_player(file: &Path, volume: Volume, to_mix: bool) -> Result<Child> {
    let mut cmd = Command::new("pw-play");
    let kind = if to_mix { "mic" } else { "spk" };
    cmd.arg("--volume").arg(volume.factor());
    if to_mix {
        cmd.args(["--target", MIX_SINK]);
    }
    cmd.arg("-P")
        .arg(stream_props(kind, std::process::id(), to_mix))
        .arg(file)
        .stdin(Stdio::null());
    cmd.spawn()
        .with_context(|| format!("cannot start pw-play for {}", file.display()))
}

/// Plays `file` to the default output and into the mix sink at the same volume, and blocks
/// until it ends. SIGUSR1 (WayVR sends it when the same button is pressed again), SIGTERM
/// and SIGINT stop it early.
pub fn play(file: &Path, volume: Volume) -> Result<()> {
    if !file.is_file() {
        bail!("sound file {} does not exist", file.display());
    }
    ensure_mix()?;
    let children = [
        spawn_player(file, volume, false)?,
        spawn_player(file, volume, true)?,
    ];
    let pids: Arc<Mutex<Vec<Pid>>> = Arc::new(Mutex::new(
        children
            .iter()
            .filter_map(|c| c.id().try_into().ok().and_then(Pid::from_raw))
            .collect(),
    ));
    let mut signals =
        Signals::new([SIGUSR1, SIGTERM, SIGINT]).context("cannot install signal handlers")?;
    let handle = signals.handle();
    let killer = {
        let pids = Arc::clone(&pids);
        thread::spawn(move || {
            if let Some(sig) = signals.forever().next() {
                debug!("signal {sig}: stopping playback");
                if let Ok(pids) = pids.lock() {
                    for &pid in pids.iter() {
                        // The player may already have exited; nothing to do then.
                        let _ = kill_process(pid, Signal::TERM);
                    }
                }
            }
        })
    };
    for mut child in children {
        let status = child.wait().context("waiting for pw-play failed")?;
        debug!("pw-play exited: {status}");
    }
    handle.close();
    if killer.join().is_err() {
        warn!("signal thread panicked");
    }
    Ok(())
}

/// Process ids of running soundboard players, found through `/proc/*/cmdline`.
fn player_pids() -> Vec<Pid> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
        .filter(|&pid| {
            std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|cmd| {
                let cmd = String::from_utf8_lossy(&cmd);
                cmd.starts_with("pw-play\0") && cmd.contains(STREAM_PREFIX)
            })
        })
        .filter_map(Pid::from_raw)
        .collect()
}

/// Stops every soundboard sound that is playing.
pub fn stop_all() -> usize {
    let pids = player_pids();
    for &pid in &pids {
        if let Err(e) = kill_process(pid, Signal::TERM) {
            debug!("pid {pid:?}: {e}");
        }
    }
    pids.len()
}

/// PipeWire node ids whose `node.name` starts with `prefix`.
fn node_ids(prefix: &str) -> Result<Vec<u64>> {
    let dump: serde_json::Value = serde_json::from_str(&run(&mut Command::new("pw-dump"))?)
        .context("pw-dump returned invalid JSON")?;
    Ok(dump
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| {
            o["info"]["props"]["node.name"]
                .as_str()
                .is_some_and(|n| n.starts_with(prefix))
        })
        .filter_map(|o| o["id"].as_u64())
        .collect())
}

/// Applies `volume` to every sound currently playing and updates the panel label.
pub fn apply_volume_live(volume: Volume) -> Result<()> {
    for id in node_ids(STREAM_PREFIX)? {
        if let Err(e) =
            run(Command::new("wpctl").args(["set-volume", &id.to_string(), &volume.factor()]))
        {
            // A stream can end between pw-dump and wpctl.
            debug!("node {id}: {e:#}");
        }
    }
    update_label(volume);
    Ok(())
}

/// Updates the volume label in the WayVR panel. Optional: without `wayvrctl` or a running
/// WayVR the buttons still work, only the number is not refreshed until the next scan.
fn update_label(volume: Volume) {
    let text = format!("Vol {}%", volume.percent());
    match Command::new("wayvrctl")
        .args(["panel-modify", PANEL, VOLUME_LABEL_ID, "set-text", &text])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) if s.success() => {}
        Ok(s) => debug!("wayvrctl exited with {s}"),
        Err(e) => debug!("wayvrctl not available: {e}"),
    }
}

/// Reconnects a running application's mic input from whatever it records now to the
/// virtual mic. Returns how many input ports were rewired.
pub fn relink_app(node_name: &str) -> Result<usize> {
    let links = run(Command::new("pw-link").arg("-l"))?;
    let mic_port = format!("{MIC_SOURCE}:capture_FL");
    let mut rewired = 0;
    let mut current_input: Option<&str> = None;
    let mut to_unlink = Vec::new();
    let mut inputs = Vec::new();
    for line in links.lines() {
        if !line.starts_with(' ') {
            current_input = line
                .strip_prefix(node_name)
                .filter(|r| r.starts_with(":input"))
                .map(|_| line);
            if let Some(port) = current_input {
                inputs.push(port.to_owned());
            }
        } else if let (Some(input), Some(src)) = (current_input, line.trim().strip_prefix("|<- "))
            && !src.starts_with(MIC_SOURCE)
        {
            to_unlink.push((src.to_owned(), input.to_owned()));
        }
    }
    if inputs.is_empty() {
        bail!("no running audio input named {node_name:?}; is the app recording right now?");
    }
    for (src, dst) in &to_unlink {
        run(Command::new("pw-link").args(["-d", src, dst]))?;
    }
    for input in &inputs {
        // Stereo inputs get matching channels; mono inputs take the left channel.
        let src = if input.ends_with("_FR") {
            format!("{MIC_SOURCE}:capture_FR")
        } else {
            mic_port.clone()
        };
        // Linking an existing link fails harmlessly ("File exists").
        if run(Command::new("pw-link").args([&src, input])).is_ok() {
            rewired += 1;
        }
    }
    Ok(rewired)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_opt_out_of_wireplumber_volume_memory() {
        // Regression: a live `vol 50` was stored by WirePlumber for all pw-play streams and
        // silently forced every later sound to 50%.
        let p = stream_props("mic", 42, true);
        assert!(p.contains("state.restore-props = false"), "{p}");
        assert!(
            p.contains(&format!("node.name = {STREAM_PREFIX}mic_42")),
            "{p}"
        );
        assert!(p.contains("node.dont-reconnect = true"), "{p}");
    }
}
