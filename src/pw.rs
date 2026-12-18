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
use wayvr_soundboard_core::{Channel, Volume, Volumes};

use crate::paths::{PANEL, UNIT};

/// Sink the soundboard plays into; its audio comes out of the virtual mic.
pub const MIX_SINK: &str = "wayvr_soundboard_mix";
/// The virtual microphone apps record from.
pub const MIC_SOURCE: &str = "wayvr_soundboard_mic";
/// Prefix of every playback stream's `node.name`, used by `stop` and live volume changes.
const STREAM_PREFIX: &str = "wayvr_sb_play_";

/// Runs a PipeWire tool and returns its stdout. `LC_ALL=C` keeps messages in English so that
/// they can be matched regardless of the user's locale.
fn run(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .env("LC_ALL", "C")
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

/// Plays `file` to the default output (Listen volume) and into the mix sink (Send volume), and blocks
/// until it ends. SIGUSR1 (WayVR sends it when the same button is pressed again), SIGTERM
/// and SIGINT stop it early.
///
/// # Errors
/// Fails when the file is missing, the mic cannot be started, or both players fail (for
/// example because `pw-play` cannot decode the file).
pub fn play(file: &Path, volumes: Volumes) -> Result<()> {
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
    let result = run_players(file, volumes, &pids, &stopped);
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
    volumes: Volumes,
    pids: &Mutex<Vec<Pid>>,
    stopped: &AtomicBool,
) -> Result<()> {
    ensure_mix()?;
    let mut children = Vec::with_capacity(2);
    for to_mix in [false, true] {
        let volume = volumes.get(if to_mix {
            Channel::Send
        } else {
            Channel::Listen
        });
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

/// Process ids of this user's processes whose NUL-separated command line matches `pred`.
fn own_pids(pred: impl Fn(&[&str]) -> bool) -> Vec<Pid> {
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
            std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|raw| {
                let text = String::from_utf8_lossy(&raw);
                let args: Vec<&str> = text.split('\0').collect();
                pred(&args)
            })
        })
        .filter_map(Pid::from_raw)
        .collect()
}

/// Running `wayvr-soundboard play` processes (other than this one).
fn play_pids() -> Vec<Pid> {
    let me = rustix::process::getpid();
    own_pids(|a| {
        a.first().is_some_and(|p| p.ends_with("wayvr-soundboard")) && a.get(1) == Some(&"play")
    })
    .into_iter()
    .filter(|&p| p != me)
    .collect()
}

/// Process ids of this user's running soundboard players (`pw-play` with our stream name).
fn player_pids() -> Vec<Pid> {
    own_pids(|a| a.first() == Some(&"pw-play") && a.iter().any(|x| x.contains(STREAM_PREFIX)))
}

/// Stops every soundboard sound that is playing. The `play` processes get SIGUSR1 (the same
/// signal a second button press sends), so they stop their players and exit cleanly instead
/// of reporting the killed players as a playback error; leftover players are killed directly.
pub fn stop_all() -> usize {
    let plays = play_pids();
    for &pid in &plays {
        if let Err(e) = kill_process(pid, Signal::USR1) {
            debug!("play {pid:?}: {e}");
        }
    }
    let pids = player_pids();
    for &pid in &pids {
        if let Err(e) = kill_process(pid, Signal::TERM) {
            debug!("pid {pid:?}: {e}");
        }
    }
    // Each `play` is one sound; stray players without their `play` count on their own.
    plays.len().max(pids.len() / 2)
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

/// `node.name` prefix of one channel's playback streams (see [`stream_props`]).
fn channel_prefix(ch: Channel) -> String {
    let kind = match ch {
        Channel::Send => "mic",
        Channel::Listen => "spk",
    };
    format!("{STREAM_PREFIX}{kind}_")
}

/// Applies `volume` to the channel's streams currently playing and updates its panel label.
pub fn apply_volume_live(ch: Channel, volume: Volume) -> Result<()> {
    for id in node_ids(&channel_prefix(ch))? {
        if let Err(e) =
            run(Command::new("wpctl").args(["set-volume", &id.to_string(), &volume.factor()]))
        {
            // A stream can end between pw-dump and wpctl.
            debug!("node {id}: {e:#}");
        }
    }
    update_label(ch, volume);
    Ok(())
}

fn update_label(ch: Channel, volume: Volume) {
    set_panel_text(
        PANEL,
        ch.label_id(),
        &format!("{} {}%", ch.title(), volume.percent()),
    );
}

/// Changes a label in a running WayVR panel. Optional: without `wayvrctl` or a running WayVR
/// everything still works, only the text is not refreshed until the next scan.
pub fn set_panel_text(panel: &str, element: &str, text: &str) {
    match Command::new("wayvrctl")
        .args(["panel-modify", panel, element, "set-text", text])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) if s.success() => {}
        Ok(s) => debug!("wayvrctl exited with {s}"),
        Err(e) => debug!("wayvrctl not available: {e}"),
    }
}

/// Names of the apps recording audio right now (for the setup wizard), without our own nodes.
pub fn recording_apps() -> Result<Vec<String>> {
    let dump: serde_json::Value = serde_json::from_str(&run(&mut Command::new("pw-dump"))?)
        .context("pw-dump returned invalid JSON")?;
    let mut apps: Vec<String> = dump
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["info"]["props"]["media.class"] == "Stream/Input/Audio")
        .filter_map(|o| {
            o["info"]["props"]["application.name"]
                .as_str()
                .map(str::to_owned)
        })
        .filter(|a| !a.starts_with("wayvr_soundboard") && !a.is_empty())
        .collect();
    apps.sort_unstable();
    apps.dedup();
    Ok(apps)
}

/// Running recording streams (`Stream/Input/Audio`) whose `application.name` or `node.name`
/// is `app`.
fn app_input_streams(app: &str) -> Result<Vec<u64>> {
    let dump: serde_json::Value = serde_json::from_str(&run(&mut Command::new("pw-dump"))?)
        .context("pw-dump returned invalid JSON")?;
    Ok(input_streams_named(&dump, app))
}

fn input_streams_named(dump: &serde_json::Value, app: &str) -> Vec<u64> {
    dump.as_array()
        .into_iter()
        .flatten()
        .filter(|o| {
            let p = &o["info"]["props"];
            p["media.class"] == "Stream/Input/Audio"
                && (p["application.name"] == app || p["node.name"] == app)
        })
        .filter_map(|o| o["id"].as_u64())
        .collect()
}

/// Points the running app's recording streams at the virtual mic through the `default`
/// metadata (what desktop volume panels do). WirePlumber makes the links itself and re-makes
/// them when the mic restarts. Returns how many streams were switched; 0 when the app is not
/// recording right now.
pub fn route_live(app: &str) -> Result<usize> {
    ensure_mix()?;
    let streams = app_input_streams(app)?;
    for id in &streams {
        run(Command::new("pw-metadata").args([
            "-n",
            "default",
            &id.to_string(),
            "target.object",
            MIC_SOURCE,
        ]))?;
    }
    Ok(streams.len())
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
    fn channel_prefixes_match_stream_names() {
        assert!(stream_props("mic", 1, true).contains(&channel_prefix(Channel::Send)));
        assert!(stream_props("spk", 1, false).contains(&channel_prefix(Channel::Listen)));
    }

    #[test]
    fn finds_app_input_streams_only() {
        let dump = serde_json::json!([
            { "id": 156, "info": { "props": { "media.class": "Stream/Input/Audio",
                "application.name": "VRChat.exe", "node.name": "VRChat.exe" } } },
            { "id": 157, "info": { "props": { "media.class": "Stream/Output/Audio",
                "application.name": "VRChat.exe" } } },
            { "id": 200, "info": { "props": { "media.class": "Stream/Input/Audio",
                "application.name": "Chromium", "node.name": "Chromium input" } } },
            { "id": 3, "type": "PipeWire:Interface:Client" }
        ]);
        assert_eq!(input_streams_named(&dump, "VRChat.exe"), [156]);
        assert_eq!(input_streams_named(&dump, "Chromium input"), [200]);
        assert!(
            input_streams_named(&dump, "VRChat").is_empty(),
            "no prefix matching"
        );
    }
}
