//! Everything that touches PipeWire, through its standard command-line tools
//! (`pw-play`, `pw-link`, `pw-dump`, `wpctl`), plus the WayVR label update via `wayvrctl`.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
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
///
/// # Errors
/// Fails when the file is missing, the mic cannot be started, or both players fail (for
/// example because `pw-play` cannot decode the file).
pub fn play(file: &Path, volume: Volume) -> Result<()> {
    if !file.is_file() {
        bail!("sound file {} does not exist", file.display());
    }
    // Handlers first: a signal arriving while the players start must still stop them.
    let mut signals =
        Signals::new([SIGUSR1, SIGTERM, SIGINT]).context("cannot install signal handlers")?;
    let stopped = Arc::new(AtomicBool::new(false));
    let pids: Arc<Mutex<Vec<Pid>>> = Arc::new(Mutex::new(Vec::new()));
    let handle = signals.handle();
    let killer = {
        let (pids, stopped) = (Arc::clone(&pids), Arc::clone(&stopped));
        thread::spawn(move || {
            if let Some(sig) = signals.forever().next() {
                debug!("signal {sig}: stopping playback");
                stopped.store(true, Ordering::SeqCst);
                kill_all(&pids);
            }
        })
    };
    let result = run_players(file, volume, &pids, &stopped);
    handle.close();
    if killer.join().is_err() {
        warn!("signal thread panicked");
    }
    result
}

fn kill_all(pids: &Mutex<Vec<Pid>>) {
    if let Ok(pids) = pids.lock() {
        for &pid in pids.iter() {
            // The player may already have exited; nothing to do then.
            let _ = kill_process(pid, Signal::TERM);
        }
    }
}

fn register(pids: &Mutex<Vec<Pid>>, stopped: &AtomicBool, child: &Child) {
    if let Some(pid) = child.id().try_into().ok().and_then(Pid::from_raw)
        && let Ok(mut list) = pids.lock()
    {
        list.push(pid);
    }
    // A stop that arrived before this player was registered still applies to it.
    if stopped.load(Ordering::SeqCst) {
        kill_all(pids);
    }
}

fn run_players(
    file: &Path,
    volume: Volume,
    pids: &Mutex<Vec<Pid>>,
    stopped: &AtomicBool,
) -> Result<()> {
    ensure_mix()?;
    let mut children = Vec::with_capacity(2);
    for to_mix in [false, true] {
        match spawn_player(file, volume, to_mix) {
            Ok(child) => {
                register(pids, stopped, &child);
                children.push(child);
            }
            Err(e) => {
                kill_all(pids);
                return Err(e);
            }
        }
    }
    let mut failures = 0;
    for mut child in children {
        let status = child.wait().context("waiting for pw-play failed")?;
        debug!("pw-play exited: {status}");
        if !status.success() {
            failures += 1;
        }
    }
    if failures == 2 && !stopped.load(Ordering::SeqCst) {
        bail!(
            "pw-play could not play {} (unsupported or damaged file?)",
            file.display()
        );
    }
    Ok(())
}

/// Process ids of this user's running soundboard players, found through `/proc/*/cmdline`.
fn player_pids() -> Vec<Pid> {
    use std::os::unix::fs::MetadataExt as _;
    let me = rustix::process::getuid().as_raw();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.metadata().is_ok_and(|m| m.uid() == me))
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

/// An application's input ports and the foreign sources currently linked into them, parsed
/// from `pw-link -l`.
#[derive(Debug, Default, PartialEq, Eq)]
struct AppInputs {
    inputs: Vec<String>,
    foreign: Vec<(String, String)>,
}

fn parse_links(links: &str, node_name: &str) -> AppInputs {
    let mut out = AppInputs::default();
    let mut current: Option<&str> = None;
    for line in links.lines() {
        if !line.starts_with(' ') {
            current = line
                .strip_prefix(node_name)
                .filter(|r| r.starts_with(":input"))
                .map(|_| line);
            if let Some(port) = current {
                out.inputs.push(port.to_owned());
            }
        } else if let (Some(input), Some(src)) = (current, line.trim().strip_prefix("|<- "))
            && !src.starts_with(MIC_SOURCE)
        {
            out.foreign.push((src.to_owned(), input.to_owned()));
        }
    }
    out
}

/// Reconnects a running application's mic input to the virtual mic. The new links are made
/// before the old ones are removed, so a failure never leaves the app without a microphone.
/// Returns the number of input ports now fed by the virtual mic.
pub fn relink_app(node_name: &str) -> Result<usize> {
    ensure_mix()?;
    let app = parse_links(&run(Command::new("pw-link").arg("-l"))?, node_name);
    if app.inputs.is_empty() {
        bail!("no running audio input named {node_name:?}; is the app recording right now?");
    }
    let mut linked = 0;
    for input in &app.inputs {
        // Stereo inputs get matching channels; mono inputs take the left channel.
        let ch = if input.ends_with("_FR") { "FR" } else { "FL" };
        let out = Command::new("pw-link")
            .args([&format!("{MIC_SOURCE}:capture_{ch}"), input])
            .output()
            .context("cannot run pw-link")?;
        let err = String::from_utf8_lossy(&out.stderr);
        if out.status.success() || err.contains("File exists") {
            linked += 1;
        } else {
            warn!("cannot link {MIC_SOURCE} to {input}: {}", err.trim());
        }
    }
    if linked < app.inputs.len() {
        bail!("{node_name} could not be connected to the virtual mic; left unchanged");
    }
    for (src, dst) in &app.foreign {
        run(Command::new("pw-link").args(["-d", src, dst]))?;
    }
    Ok(linked)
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

    #[test]
    fn parses_app_links() {
        let links = "VRChat.exe:input_MONO
  |<- wivrn.source:capture_MONO
  |<- wayvr_soundboard_mic:capture_FL
other:input_FL
  |<- x:y
VRChat.exe:output_FL
  |-> sink:playback_FL
";
        let app = parse_links(links, "VRChat.exe");
        assert_eq!(app.inputs, ["VRChat.exe:input_MONO"]);
        assert_eq!(
            app.foreign,
            [(
                "wivrn.source:capture_MONO".to_owned(),
                "VRChat.exe:input_MONO".to_owned()
            )]
        );
        assert!(
            parse_links(links, "VRChat").inputs.is_empty(),
            "prefix must not match"
        );
    }
}
