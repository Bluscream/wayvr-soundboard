<p align="center">
  <img src="docs/banner.svg" alt="wayvr-soundboard: a soundboard in VR that plays into your mic" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Bluscream/wayvr-soundboard/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Bluscream/wayvr-soundboard?style=flat-square&color=3ee0c0"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-2aa6cf?style=flat-square"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-dea584?style=flat-square&logo=rust&logoColor=white">
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-0f4a66?style=flat-square&logo=linux&logoColor=white">
  <img alt="PipeWire" src="https://img.shields.io/badge/audio-PipeWire-17a88f?style=flat-square">
  <a href="https://github.com/wayvr-org/wayvr"><img alt="For WayVR" src="https://img.shields.io/badge/for-WayVR-1f8fb0?style=flat-square"></a>
  <br>
  <a href="https://github.com/Bluscream/wayvr-soundboard/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Bluscream/wayvr-soundboard/total?style=flat-square&color=3ee0c0"></a>
  <a href="https://github.com/Bluscream/wayvr-soundboard/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/Bluscream/wayvr-soundboard?style=flat-square&color=2aa6cf"></a>
  <a href="https://github.com/Bluscream/wayvr-soundboard/commits"><img alt="Last commit" src="https://img.shields.io/github/last-commit/Bluscream/wayvr-soundboard?style=flat-square&color=0f4a66"></a>
  <img alt="Binary size" src="https://img.shields.io/badge/binary-~2.7%20MB%20static-17a88f?style=flat-square">
  <a href="https://aur.archlinux.org/packages/wayvr-soundboard"><img alt="AUR" src="https://img.shields.io/aur/version/wayvr-soundboard?style=flat-square&logo=archlinux&label=AUR&color=1793d1"></a>
</p>

<p align="center">
  <b>Press a button in VR, and everyone in your call hears it, and so do you.</b><br>
  A soundboard panel for <a href="https://github.com/wayvr-org/wayvr">WayVR</a> that plays sounds into a virtual microphone,
  mixed with your real voice, for VRChat, Discord or any other app.
</p>

<p align="center">
  <img src="docs/screenshots/panel.png" alt="The soundboard panel open in VR" width="760">
</p>

---

## Contents

1. [Features](#features)
2. [How it works](#how-it-works)
3. [Requirements](#requirements)
4. [Install](#install)
5. [First-time setup](#first-time-setup)
6. [Using the soundboard](#using-the-soundboard)
7. [Organising your sounds](#organising-your-sounds)
8. [Commands](#commands)
9. [Configuration](#configuration)
10. [Updating and uninstalling](#updating-and-uninstalling)
11. [Troubleshooting](#troubleshooting)
12. [Development](#development)
13. [License](#license)

## Features

- **A button for every sound.** Point it at one or more folders; every audio file becomes a button
  (mp3, wav, ogg, flac, opus, m4a, aac, webm, mka, mp4).
- **Tabs from folders.** Each subfolder gets a tab. Big tabs are split into pages of 30 buttons, and
  tabs wrap onto extra rows, so the panel never grows forever in any direction.
- **Plays into your mic, with your voice.** Sounds go to a virtual microphone, *VR Soundboard Mic*,
  that also carries your real microphone. Apps just record from it.
- **You always hear what others hear.** One shared volume for your headset and the mic, adjustable
  in VR with **Vol −** / **Vol +**. Nobody can blast sounds at others while keeping it quiet for
  themselves.
- **Tap again to stop.** Pressing a playing sound's button stops it; **Stop** stops everything.
- **Automatic app routing.** `wayvr-soundboard route VRChat.exe` points an app at the soundboard
  mic, now and after every restart.
- **One native binary.** Written in Rust. No Python, no scripts, no background daemon of its own:
  the virtual mic is a tiny PipeWire process managed by systemd.

## How it works

```
your real mic (default source) ──── voice loopback ────┐
                                                       ▼
 soundboard button ── pw-play ───────────► wayvr_soundboard_mix (hidden sink)
         │                                             │
         └── pw-play ──► your headset/speakers          ▼
                                            "VR Soundboard Mic" ──► VRChat / Discord / OBS
```

- `wayvr-soundboard install` sets up a small PipeWire process (`wayvr-soundboard-mic.service`) with
  two loopbacks: one turns a hidden *mix* sink into the **VR Soundboard Mic** source, the other
  feeds your default microphone into that mix.
- It generates a WayVR custom panel (`~/.config/wayvr/theme/gui/sounds.xml`) whose buttons call
  `wayvr-soundboard play <id>`.
- Each sound is played twice at the same volume: once to your normal output, once into the mix.

Your main audio is never restarted, and nothing touches your real devices' settings.

## Requirements

| What | Why |
| :--- | :--- |
| Linux with **PipeWire** + **WirePlumber** | The virtual mic and playback (`pw-play`, `pw-link`, `pw-dump`, `wpctl` ship with PipeWire) |
| **systemd** user session | Runs the virtual mic in the background |
| **[WayVR](https://github.com/wayvr-org/wayvr)** | Shows the panel in VR (tested with 26.8) |
| *Optional:* `wayvrctl` from the [WayVR releases](https://github.com/wayvr-org/wayvr/releases) | Live volume number in the panel |

## Install

### One line (prebuilt binary)

```bash
mkdir -p ~/.local/bin ~/Music/Soundboard && curl -fsSL -o ~/.local/bin/wayvr-soundboard "https://github.com/Bluscream/wayvr-soundboard/releases/latest/download/wayvr-soundboard-$(uname -m)-linux" && chmod +x ~/.local/bin/wayvr-soundboard && ~/.local/bin/wayvr-soundboard install --sounds ~/Music/Soundboard
```

This downloads the binary for your CPU (x86_64 or aarch64, statically linked, so any distro works),
creates `~/Music/Soundboard` for your sounds, and sets everything up. Use any folder you like
instead of `~/Music/Soundboard`.

### Package managers

After installing the package, run `wayvr-soundboard install --sounds ~/Music/Soundboard` once.

| Where | Command |
| :--- | :--- |
| **Arch (AUR)** | `yay -S wayvr-soundboard-bin` (prebuilt), `wayvr-soundboard` (from source) or `wayvr-soundboard-git` |
| **Nix** | `nix run github:Bluscream/wayvr-soundboard -- install --sounds ~/Music/Soundboard` |
| **Homebrew** (Bazzite and other immutable distros) | `brew install --formula ./packaging/homebrew/wayvr-soundboard.rb` from a clone |
| **Cargo** | `cargo install --git https://github.com/Bluscream/wayvr-soundboard --locked` |

The recipes live in [`packaging/`](packaging/) and [`flake.nix`](flake.nix).

> [!NOTE]
> **Why no AppImage or Flatpak?** The release binary is already a single static file with no
> dependencies, so it runs on every distro. An AppImage would also break the panel: its buttons
> call the program by path, and an AppImage runs from a temporary mount whose path changes on every
> start. Windows and macOS are not supported because WayVR and PipeWire are Linux-only.

### From source

```bash
cargo install --git https://github.com/Bluscream/wayvr-soundboard --locked && wayvr-soundboard install --sounds ~/Music/Soundboard
```

## First-time setup

### 1. Restart WayVR

WayVR only loads new panels when it starts, so restart it once after installing.

### 2. Add a button to your watch

Open `~/.config/wayvr/theme/gui/watch.xml` and add this button next to your other watch buttons
(for example after the volume buttons):

```xml
<Button macro="button_style" _press="::OverlayToggle sounds" tooltip_str="Soundboard" tooltip_side="top">
  <sprite color="on_background_variant" width="40" height="40" src_builtin="icons/bell.svg" />
</Button>
```

<p align="center">
  <img src="docs/screenshots/watch.png" alt="WayVR watch with the soundboard bell button" width="420"><br>
  <sub>The bell button on the watch opens the soundboard.</sub>
</p>

### 3. Point your apps at the soundboard mic

Either select **VR Soundboard Mic** as the microphone in the app, or let the tool do it:

```bash
wayvr-soundboard route VRChat.exe
```

The name is the app's recording stream as shown by `wpctl status` under *Streams*. Routing works
immediately and is remembered after the app restarts.

> [!WARNING]
> **Never make "VR Soundboard Mic" your system-wide default microphone.** It mixes in your default
> microphone, so it would record itself and feed back.

## Using the soundboard

<p align="center">
  <img src="docs/screenshots/volume-controls.png" alt="Title bar with Vol -, Vol 100%, Vol + and Rescan folder" width="640">
</p>

| Control | What it does |
| :--- | :--- |
| Sound button | Plays the sound to you and into the mic. Press it again while it plays to stop it. |
| Tab buttons | Switch folder. The highlighted tab is the current one; the number is how many sounds it has. |
| **‹ Prev** / **Next ›** | Page through tabs with more than 30 sounds. |
| **Vol −** / **Vol +** | Shared volume for you and the mic, in steps of 10 % (0-150 %). Applies to sounds already playing too. |
| **Rescan folder** | Picks up added or removed sounds. Press **Reload** afterwards. |
| **Reload** | Re-reads the panel from disk. |
| **Stop** | Stops every sound. |

New folders (new tabs) appear after **Rescan folder** and **Reload**; only the very first install
needs a WayVR restart.

## Organising your sounds

Tabs come from the folder layout:

```
Soundboard/
├── Memes/            → tab "Memes"
│   └── vine-boom.mp3
├── Music/            → tab "Music"
├── Sounds/           → split: one tab per subfolder (see split_dirs)
│   ├── Discord/      → tab "Discord"
│   └── Teamspeak/    → tab "Teamspeak"
└── airhorn.mp3       → tab "Other"
```

- Button labels are the file names without the extension. Emoji are removed (WayVR's font cannot
  draw them) and long names are shortened with "…". Hover a button to see the full file name.
- Tabs are sorted alphabetically, ignoring a leading `_` (so `_UNSORTED` sorts as "UNSORTED");
  "Other" always comes last.

## Commands

| Command | What it does |
| :--- | :--- |
| `wayvr-soundboard install --sounds DIR [--extra-panel NAME]` | Sets up the virtual mic, config and panel. Safe to re-run; also upgrades. `--sounds` can be repeated. |
| `wayvr-soundboard scan` | Rescans the folders and rewrites the panel. |
| `wayvr-soundboard play ID\|FILE` | Plays a sound by panel id or file path. |
| `wayvr-soundboard stop` | Stops all soundboard sounds. |
| `wayvr-soundboard vol [up\|down\|get\|PERCENT]` | Shows or changes the shared volume. |
| `wayvr-soundboard route APP` | Makes an app record from the soundboard mic, now and after restarts. |
| `wayvr-soundboard uninstall [--purge]` | Removes everything it created; `--purge` also deletes the config. |

Add `RUST_LOG=debug` in front of any command for detailed output.

## Configuration

`~/.config/wayvr-soundboard/config.toml` (created by `install`):

```toml
sound_dirs = ["/home/me/Music/Soundboard"]  # folders to scan
split_dirs = ["Sounds"]     # top-level folders whose subfolders become separate tabs
volume_step = 10            # percent per Vol -/+ press
volume_max = 150            # above 100 amplifies and may distort
label_max_chars = 28        # longer names are shortened with "…"
page_size = 30              # buttons per page before Prev/Next appear
extra_panels = []           # your own WayVR custom panels to keep registered
```

Run `wayvr-soundboard scan` (or press **Rescan folder**) after editing it.

**Your own WayVR panels:** WayVR reads a single `custom_panels` list, which this tool writes. If you
have hand-made panels in `~/.config/wayvr/theme/gui/`, list them in `extra_panels` (or pass
`--extra-panel NAME` to `install`) so they stay registered.

| File | Purpose |
| :--- | :--- |
| `~/.config/wayvr-soundboard/config.toml` | Settings |
| `~/.config/wayvr-soundboard/volume` | Current volume |
| `~/.config/wayvr-soundboard/sounds.list` | Button id → file |
| `~/.config/wayvr/theme/gui/sounds.xml` | The generated panel |
| `~/.config/wayvr/conf.d/wayvr-soundboard.yaml` | Registers the panel with WayVR |
| `~/.config/pipewire/wayvr-soundboard.conf` | The virtual mic |
| `~/.config/systemd/user/wayvr-soundboard-mic.service` | Runs the virtual mic |
| `~/.config/wireplumber/wireplumber.conf.d/60-wayvr-soundboard-*.conf` | App routes |

## Updating and uninstalling

**Update:** run the install one-liner again. Your config and volume are kept.

**Uninstall:**

```bash
wayvr-soundboard uninstall --purge && rm ~/.local/bin/wayvr-soundboard
```

Then remove the watch button you added and restart WayVR.

## Troubleshooting

<details>
<summary><b>Others can't hear the sounds</b></summary>

- Check the app is recording from **VR Soundboard Mic** (or run `wayvr-soundboard route <App>`).
- Check you are not muted in the app.
- `systemctl --user status wayvr-soundboard-mic.service` should say *active (running)*.
</details>

<details>
<summary><b>"VR Soundboard Mic" is missing from an app's microphone list</b></summary>

Many apps list devices only when they start. Restart the app, or use `wayvr-soundboard route <App>`,
which works without the app listing it.
</details>

<details>
<summary><b>The panel does not show up</b></summary>

Restart WayVR once after the first install, and make sure your watch button uses
`::OverlayToggle sounds`. `~/.config/wayvr/conf.d/wayvr-soundboard.yaml` must list `sounds`.
</details>

<details>
<summary><b>My other custom WayVR panels disappeared</b></summary>

Add them to `extra_panels` in the config (or `install --extra-panel NAME`) and run `scan`.
</details>

<details>
<summary><b>The volume number doesn't change</b></summary>

The volume itself changes; the number needs `wayvrctl` on your `PATH`. Without it, it updates on the
next **Rescan folder**.
</details>

<details>
<summary><b>Echo or feedback</b></summary>

"VR Soundboard Mic" must not be your system default microphone. Set your real microphone as the
default again.
</details>

## Development

```bash
git clone https://github.com/Bluscream/wayvr-soundboard && cd wayvr-soundboard
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
cargo build --release
```

| Path | Contents |
| :--- | :--- |
| `crates/wayvr-soundboard-core` | All logic without side effects: config, folder scanning, tabs/pages, panel XML, volume. Fully unit-tested. |
| `src/` | The binary: CLI, PipeWire playback and routing, install/uninstall. |
| `assets/` | The PipeWire config and systemd unit that `install` writes. |

Lints are pedantic Clippy with warnings treated as errors in CI, `unsafe` is forbidden, and a test
keeps every source file under 1000 lines. Releases are built by the manual **Release** workflow.

## License

[MIT](LICENSE)
