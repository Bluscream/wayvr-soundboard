# wayvr-soundboard

A soundboard panel for [WayVR](https://github.com/wayvr-org/wayvr) on Linux. Point it at your
sound folders and it builds an in-VR panel with a button per sound. Pressing a button plays the
sound in your headset **and** into a virtual microphone ("VR Soundboard Mic") that VRChat,
Discord or any other app can record from, mixed with your real voice.

- Native Rust, no runtime besides PipeWire's own tools.
- Subfolders become tabs; large tabs are paginated (30 buttons per page by default), so the panel
  never grows without limit in either direction.
- One shared volume for you and the mic (**Vol − / Vol +** in the panel): if others hear it loud,
  so do you.
- Tap a playing sound again to stop it, or press **Stop**.

## Requirements

PipeWire with WirePlumber, `pw-play` / `pw-link` / `pw-dump` / `wpctl` (shipped with PipeWire),
systemd user services, and WayVR. Optional: `wayvrctl` (from the WayVR releases) for the live
volume readout.

## Install

```bash
cargo build --release
install -Dm755 target/release/wayvr-soundboard ~/.local/bin/wayvr-soundboard
wayvr-soundboard install --sounds ~/Music/Soundboard
```

`install` is safe to re-run; it also upgrades. Then:

1. Restart WayVR once so it loads the `sounds` panel.
2. Add a watch button that opens it, e.g. in `~/.config/wayvr/theme/gui/watch.xml`:
   `<Button macro="button_style" _press="::OverlayToggle sounds">…</Button>`
3. Select **VR Soundboard Mic** as the microphone in your apps, or let the tool do it:
   `wayvr-soundboard route VRChat.exe` (the name is the app's stream in `wpctl status`).

Never make "VR Soundboard Mic" your system default microphone: it mixes in the default mic and
would record itself.

If you have your own WayVR custom panels, pass `--extra-panel <name>` for each so they stay
registered (WayVR reads a single `custom_panels` list).

## Commands

| Command | What it does |
| :--- | :--- |
| `install --sounds DIR [--extra-panel NAME]` | Virtual mic service, config, panel |
| `scan` | Rescan folders and rewrite the panel (the panel's **Rescan folder** button) |
| `play ID\|FILE` | Play a sound to your speakers and the mic |
| `stop` | Stop all soundboard sounds |
| `vol [up\|down\|get\|PERCENT]` | Shared volume, applied live to playing sounds |
| `route APP` | Make an app record from the soundboard mic, now and after restarts |
| `uninstall [--purge]` | Remove everything it created (`--purge` also deletes the config) |

## Configuration

`~/.config/wayvr-soundboard/config.toml`:

```toml
sound_dirs = ["/home/me/Audio"]
split_dirs = ["Sounds"]   # Sounds/<sub>/… gets one tab per <sub>
volume_step = 10
volume_max = 150          # above 100 amplifies and may clip
label_max_chars = 28
page_size = 30
extra_panels = []
```

## How the audio is routed

```
real mic (default source) ──voice loopback──┐
                                            ▼
soundboard sound ─────────────► wayvr_soundboard_mix (sink)
        │                                   │
        └─► your speakers                   ▼
                                VR Soundboard Mic ──► VRChat / Discord
```

The mic runs as a separate PipeWire client (`wayvr-soundboard-mic.service`), so installing it
never restarts your main audio.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
```

`crates/wayvr-soundboard-core` holds all logic that does not touch PipeWire or WayVR (scanning,
panel XML, volume) and is fully unit-tested.

## License

MIT
