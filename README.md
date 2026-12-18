<p align="center">
  <img src="docs/banner.svg" alt="wayvr-soundboard: a soundboard in VR that plays into your mic" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Bluscream/wayvr-soundboard/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Bluscream/wayvr-soundboard?style=flat-square&color=3ee0c0"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-2aa6cf?style=flat-square"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-dea584?style=flat-square&logo=rust&logoColor=white">
  <img alt="Linux x86_64 and aarch64" src="https://img.shields.io/badge/platform-Linux%20x86__64%20%7C%20aarch64-0f4a66?style=flat-square&logo=linux&logoColor=white">
  <img alt="PipeWire" src="https://img.shields.io/badge/audio-PipeWire-17a88f?style=flat-square">
  <a href="https://github.com/wayvr-org/wayvr"><img alt="For WayVR" src="https://img.shields.io/badge/for-WayVR-1f8fb0?style=flat-square"></a>
  <br>
  <a href="https://github.com/Bluscream/wayvr-soundboard/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Bluscream/wayvr-soundboard/total?style=flat-square&color=3ee0c0"></a>
  <a href="https://github.com/Bluscream/wayvr-soundboard/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/Bluscream/wayvr-soundboard?style=flat-square&color=2aa6cf"></a>
  <a href="https://github.com/Bluscream/wayvr-soundboard/commits"><img alt="Last commit" src="https://img.shields.io/github/last-commit/Bluscream/wayvr-soundboard?style=flat-square&color=0f4a66"></a>
  <img alt="Static binary, about 2.5 MB" src="https://img.shields.io/badge/binary-static%20%C2%B7%20~2.5%20MB-17a88f?style=flat-square">
  <img alt="Nix flake" src="https://img.shields.io/badge/nix-flake-5277c3?style=flat-square&logo=nixos&logoColor=white">
</p>

<p align="center">
  <b>Press a button in VR, and everyone in your call hears it, and so do you.</b><br>
  A soundboard panel for <a href="https://github.com/wayvr-org/wayvr">WayVR</a> that plays sounds into a virtual microphone,
  mixed with your real voice, for VRChat, Discord or any other app.
</p>

<p align="center">
  <img src="docs/screenshots/panel.png" alt="The soundboard panel: tabs, sound buttons, Send and Listen volumes, icon buttons" width="860"><br>
  <sub>The panel in WayVR's default theme (rendered with WayVR's <code>uidev</code> previewer); it follows whatever WayVR theme you use.</sub>
</p>

---

## Screenshots

<details>
<summary><b>Show screenshots</b> (4)</summary>
<br>

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/screenshots/panel.png" alt="Soundboard panel" width="100%"></td>
    <td align="center" width="50%"><img src="docs/screenshots/settings.png" alt="Settings panel" width="100%"></td>
  </tr>
  <tr>
    <td align="center"><sub><b>The panel</b> · a tab per folder, every sound on one page, icon title bar</sub></td>
    <td align="center"><sub><b>Settings</b> · the gear opens pagination, volume step, max volume and label length</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/paging.png" alt="Optional paging with Prev/Next" width="100%"></td>
    <td align="center"><img src="docs/screenshots/watch.png" alt="WayVR watch with the soundboard bell button" width="100%"></td>
  </tr>
  <tr>
    <td align="center"><sub><b>Optional paging</b> · Pagination set to 20 in the settings</sub></td>
    <td align="center"><sub><b>Watch button</b> · the bell opens the soundboard (seen through the headset)</sub></td>
  </tr>
</table>

</details>

## Contents

1. [Screenshots](#screenshots)
2. [Features](#features)
3. [How it works](#how-it-works)
4. [Requirements](#requirements)
5. [Install](#install)
6. [First-time setup](#first-time-setup)
7. [Using the soundboard](#using-the-soundboard)
8. [Organising your sounds](#organising-your-sounds)
9. [Commands](#commands)
10. [Configuration](#configuration)
11. [Updating and uninstalling](#updating-and-uninstalling)
12. [Troubleshooting](#troubleshooting)
13. [Development](#development)
14. [License](#license)

## Features

- **A button for every sound.** Point it at one or more folders; every `mp3`, `wav`, `ogg`,
  `oga`, `flac` and `opus` file becomes a button.
- **Tabs from folders.** Each subfolder gets a tab, and buttons wrap at a fixed panel width.
  VR has room, so a tab shows all its sounds at once; set `page_size` to page big tabs instead.
- **Plays into your mic, with your voice.** Sounds go to a virtual microphone, *VR Soundboard Mic*,
  that also carries your real microphone. Apps just record from it.
- **Two volumes, right in VR.** *Send* sets how loud sounds go into the mic (what others hear),
  *Listen* how loud you hear them yourself. Each has its own **−** / **+** in the title bar.
- **Icons and settings in VR.** The title bar uses icons (with text tooltips), and the gear opens a
  settings panel for pagination, volume step, maximum volume and label length.
- **Tap again to stop.** Pressing a playing sound's button stops it; **Stop** stops everything.
- **App routing.** `wayvr-soundboard route VRChat.exe` switches an app to the soundboard mic right
  away (it stays connected even if the mic restarts) and remembers it from your next login on.
- **One native binary.** Written in Rust, with no daemon of its own: the virtual mic is a tiny
  PipeWire process managed by systemd. The optional `install.sh` only downloads the binary.
- **Guided setup.** `install` asks for your sound folder, panels to keep, paging and which apps to
  route; every question can also be answered with an option, or skipped with `--yes`.
- **Careful with your files.** It only ever overwrites or deletes files it generated itself
  (they carry a `GENERATED by wayvr-soundboard` marker).

## How it works

```
your real mic (default source) ──── voice loopback ────┐
                                                       ▼
 soundboard button ── pw-play ───────────► wayvr_soundboard_mix (sink)
         │                                             │
         └── pw-play ──► your headset/speakers          ▼
                                            "VR Soundboard Mic" ──► VRChat / Discord / OBS
```

- `wayvr-soundboard install` sets up a small PipeWire process (`wayvr-soundboard-mic.service`) with
  two loopbacks: one turns the *mix* sink into the **VR Soundboard Mic** source, the other feeds
  your default microphone into that mix. Both virtual devices have the lowest priority, so a real
  device is always preferred as your default.
- It generates a WayVR custom panel (`~/.config/wayvr/theme/gui/wayvr-soundboard.xml`) whose
  buttons call `wayvr-soundboard play <id>`.
- Each sound is played twice: once to your normal output at the *Listen* volume, once into the mix at
  the *Send* volume.

Your main audio is never restarted, and your real devices' settings are not touched.

## Requirements

| What | Why |
| :--- | :--- |
| Linux (x86_64 or aarch64) with **PipeWire** + **WirePlumber** | The virtual mic and playback (`pipewire`, `pw-play`, `pw-link`, `pw-dump`, `pw-metadata`, `wpctl` ship with PipeWire). mp3 and opus playback needs a recent libsndfile (any current distro). |
| **systemd** user session | Runs the virtual mic in the background |
| **[WayVR](https://github.com/wayvr-org/wayvr)** | Shows the panel in VR (tested with 26.8) |
| *Optional:* `wayvrctl` from the [WayVR releases](https://github.com/wayvr-org/wayvr/releases) | Live volume numbers and settings values in the panels |
| *Optional:* `xdg-open` (`xdg-utils`) | The settings panel's "open config" / "open sound folder" buttons |

WayVR and PipeWire are Linux-only, so this tool is too.

## Install

### One line

```bash
curl -fsSL https://raw.githubusercontent.com/Bluscream/wayvr-soundboard/main/install.sh | bash
```

[`install.sh`](install.sh) downloads the statically linked binary for your CPU (runs on any distro),
checks it against the release's `SHA256SUMS`, installs it to `~/.local/bin` and starts the setup,
which asks a few questions:

| Question | Skip it with |
| :--- | :--- |
| Folder with your sounds (default `Soundboard` in your music folder, usually `~/Music/Soundboard`; created if missing) | `--sounds DIR` (repeatable; must exist) |
| Keep your own WayVR panels registered? | `--extra-panel NAME` (repeatable) or `--no-extra-panels` |
| Split big tabs into pages? (default: your current setting, off on a new install) | `--page-size N` or `--no-paging` |
| Which running apps should hear the soundboard? | `--route APP` (repeatable) or `--no-route` |

Pass options after `bash -s --`, for example fully unattended:

```bash
curl -fsSL https://raw.githubusercontent.com/Bluscream/wayvr-soundboard/main/install.sh | bash -s -- --sounds ~/Sounds --route VRChat.exe --yes
```

`--yes` answers everything you did not pass with the defaults; without a terminal (CI, `ssh` without
`-t`) the setup does that by itself. On an existing setup, questions default to your current
choices, so pressing Enter through them changes nothing.

### Package managers

After installing a package, run `wayvr-soundboard install` once (it asks the same questions).

| Where | How |
| :--- | :--- |
| **Homebrew** (great on Bazzite and other immutable distros) | `brew tap bluscream/wayvr-soundboard https://github.com/Bluscream/wayvr-soundboard && brew trust bluscream/wayvr-soundboard && brew install wayvr-soundboard` |
| **Nix** | `nix profile install github:Bluscream/wayvr-soundboard` |
| **Arch Linux** | Not on the AUR yet. Build the included PKGBUILD: `git clone https://github.com/Bluscream/wayvr-soundboard && cd wayvr-soundboard/packaging/aur/wayvr-soundboard-bin && makepkg -si` (or `wayvr-soundboard` to build from source, `wayvr-soundboard-git` for the latest commit) |
| **Cargo** | `cargo install --git https://github.com/Bluscream/wayvr-soundboard --locked` |

> [!NOTE]
> **Why no AppImage or Flatpak?** The release binary is already a single static file with no
> dependencies. An AppImage would also break the panel: its buttons call the program by path, and
> an AppImage runs from a temporary mount whose path changes on every start. For the same reason,
> use `nix profile install` rather than `nix run`.

## First-time setup

### 1. Restart WayVR

WayVR only loads new panels when it starts, so restart it once after the first install.

### 2. Add a button to your watch

Open `~/.config/wayvr/theme/gui/watch.xml` and add this button next to your other watch buttons
(for example after the volume buttons):

```xml
<Button macro="button_style" _press="::OverlayToggle wayvr-soundboard" tooltip_str="Soundboard" tooltip_side="top">
  <sprite color="on_background_variant" width="40" height="40" src_builtin="icons/bell.svg" />
</Button>
```

### 3. Point your apps at the soundboard mic

The setup offers this for apps that are recording at that moment. Otherwise select
**VR Soundboard Mic** as the microphone in the app, or let the tool do it:

```bash
wayvr-soundboard route VRChat.exe
```

The name is the app's name as shown by `wpctl status` under *Streams* (for Proton games, the
`.exe` name). A running app is switched immediately, and stays on the soundboard mic even when the
mic service restarts. Small rule files make it start on the soundboard mic every time, from your
next login on (they are read when PipeWire's PulseAudio service starts). Until then, run `route`
again after restarting the app.

> [!WARNING]
> **Never make "VR Soundboard Mic" your system-wide default microphone.** It mixes in your default
> microphone, so it would record itself and feed back.

## Using the soundboard

<p align="center">
  <img src="docs/screenshots/title-bar.png" alt="Title bar: Volume, Send and Listen with minus and plus, rescan, reload, stop, settings, close" width="760">
</p>

| Control | What it does |
| :--- | :--- |
| Sound button | Plays the sound to you and into the mic. Press it again while it plays to stop it. |
| Tab buttons | Switch folder. The highlighted tab is the current one; the number is how many sounds it has. |
| **Volume: − Send % +** | How loud sounds go into the mic (what others hear), in steps of 10 % (0-150 %). |
| **− Listen % +** | How loud you hear the sounds yourself. Both apply to sounds already playing too. |
| ⟳ Rescan | Picks up added or removed sounds and folders, then reloads the panel. |
| ⇄ Reload | Re-reads the panel from disk. |
| ■ Stop | Stops every sound. |
| ⚙ Settings | Opens the settings panel. |
| ✕ Close | Closes the panel. |
| **‹ Prev** / **Next ›** | Only with pagination on: page through big tabs. |

Hover any icon to see its name.

### Settings

The gear opens **Soundboard settings**: pick a value and it applies at once (the main panel reloads
by itself; on very large or network sound folders press ⇄ Reload if the layout did not change yet).
The current values update live with `wayvrctl`; without it they refresh when WayVR restarts.

| Setting | Choices | Same as |
| :--- | :--- | :--- |
| Pagination | Off, 20, 30, 50, 100 buttons per page | `wayvr-soundboard set page_size 30` / `off` |
| Volume step | 5, 10, 20 % | `set volume_step 10` |
| Max volume | 100, 150, 200 % | `set volume_max 150` |
| Label length | 20, 28, 40 characters | `set label_max_chars 28` |

Its top-right buttons open `config.toml` and your sound folder on the desktop.

If a button does nothing after you changed your sounds from a terminal, press **Reload**: buttons of
an outdated panel refuse to play rather than playing a different sound.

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

- Button labels are the file names without the extension, sorted alphabetically. Emoji are removed
  (WayVR's font cannot draw them) and long names are shortened with "…". Hover a button to see the
  full file name.
- Tabs are sorted alphabetically, ignoring a leading `_` (so `_UNSORTED` sorts as "UNSORTED");
  "Other" always comes last.
- Files whose names contain control characters (such as line breaks) or are not valid UTF-8 are
  skipped. Other formats (m4a, aac, webm, …) are skipped because `pw-play` cannot decode them;
  convert them to `opus` or `mp3`.

## Commands

| Command | What it does |
| :--- | :--- |
| `wayvr-soundboard install [OPTIONS]` | Sets up the virtual mic, config and panels; asks for anything not given as an option (see [Install](#one-line)). Safe to re-run; also upgrades. |
| `wayvr-soundboard scan` | Rescans the folders and rewrites the panel. |
| `wayvr-soundboard play ID\|FILE` | Plays a sound by panel id or file path (`./123` for a file named `123`). |
| `wayvr-soundboard stop` | Stops all soundboard sounds. |
| `wayvr-soundboard vol [send\|listen] [up\|down\|get\|PERCENT]` | `vol` shows both volumes; `vol send up`, `vol listen 80`, … change one; `vol up` (the 0.1 form) changes both. |
| `wayvr-soundboard route APP` | Switches an app to the soundboard mic now and remembers it from the next login on. |
| `wayvr-soundboard set KEY VALUE` | Changes a setting, like the settings panel does (`page_size`, `volume_step`, `volume_max`, `label_max_chars`). |
| `wayvr-soundboard open config\|sounds` | Opens `config.toml` or the first sound folder on the desktop. |
| `wayvr-soundboard uninstall [--purge]` | Removes everything it created; `--purge` also deletes the config. |

Add `RUST_LOG=debug` in front of any command for detailed output.

## Configuration

`~/.config/wayvr-soundboard/config.toml` (created by `install`):

```toml
sound_dirs = ["/home/me/Music/Soundboard"]  # folders to scan
split_dirs = ["Sounds"]     # top-level folders whose subfolders become separate tabs
volume_step = 10            # percent per -/+ press
volume_max = 150            # above 100 amplifies and may distort
label_max_chars = 28        # longer names are shortened with "…"
# page_size = 30            # optional paging (off by default); also in the settings panel
extra_panels = []           # your own WayVR custom panels to keep registered
```

Run `wayvr-soundboard scan` (or press ⟳ Rescan) after editing it. Re-running `install` or a
settings button only rewrites this file when a value actually changes (it is then rewritten without
comments).

**Your own WayVR panels:** WayVR reads a single `custom_panels` list, which this tool writes. If you
have hand-made panels in `~/.config/wayvr/theme/gui/`, list them in `extra_panels` (or pass
`--extra-panel NAME` to `install`) so they stay registered. `install` warns when another WayVR
config file also sets `custom_panels`.

| File | Purpose |
| :--- | :--- |
| `~/.config/wayvr-soundboard/config.toml` | Settings |
| `~/.config/wayvr-soundboard/volume-send`, `volume-listen` | Current volumes |
| `~/.config/wayvr-soundboard/sounds.list` | Button id → file |
| `~/.config/wayvr/theme/gui/wayvr-soundboard.xml`, `wayvr-soundboard-settings.xml` | The generated panels |
| `~/.config/wayvr-soundboard/icons/` | Title-bar icons ([Material Symbols](https://fonts.google.com/icons), Apache 2.0) |
| `~/.config/wayvr/conf.d/wayvr-soundboard.yaml` | Registers the panels with WayVR |
| `~/.config/pipewire/wayvr-soundboard.conf` | The virtual mic |
| `~/.config/systemd/user/wayvr-soundboard-mic.service` | Runs the virtual mic |
| `~/.config/pipewire/pipewire-pulse.conf.d/60-wayvr-soundboard-*.conf`, `~/.config/pipewire/client.conf.d/60-wayvr-soundboard-*.conf` | App routes |

(`~/.config` stands for `$XDG_CONFIG_HOME` if you set it.)

## Updating and uninstalling

**Update:** run the install one-liner again (or update the package and run
`wayvr-soundboard install` once). Your config and volumes are kept.

**Uninstall:**

```bash
wayvr-soundboard uninstall --purge && rm ~/.local/bin/wayvr-soundboard
```

Then remove the watch button you added and restart WayVR. Apps that were routed to the soundboard
mic use your default mic again after they restart. Uninstalling also removes the panel
registration, including any `extra_panels` you listed; re-add those to WayVR yourself if needed.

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

Restart WayVR once after the first install (and once after upgrading from 0.1, which had no settings
panel), and make sure your watch button uses `::OverlayToggle wayvr-soundboard`.
`~/.config/wayvr/conf.d/wayvr-soundboard.yaml` must list `wayvr-soundboard` and
`wayvr-soundboard-settings`.
</details>

<details>
<summary><b>A sound button does nothing</b></summary>

Run the same sound from a terminal to see the reason: `wayvr-soundboard play ./path/to/file.mp3`.
Typical causes: the panel is outdated (press **Reload**), or the file is damaged.
</details>

<details>
<summary><b>My other custom WayVR panels disappeared</b></summary>

Add them to `extra_panels` in the config (or `install --extra-panel NAME`) and run `scan`.
</details>

<details>
<summary><b>The volume numbers don't change</b></summary>

The volume itself changes; the numbers need `wayvrctl` on your `PATH`. Without it, it updates on the
next ⟳ Rescan.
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
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --release
```

| Path | Contents |
| :--- | :--- |
| `crates/wayvr-soundboard-core` | All logic without side effects: config, folder scanning, tabs/pages, panel and settings XML, icons, sound list, volumes. Fully unit-tested. |
| `src/` | The binary: CLI, setup wizard, PipeWire playback and routing, install/uninstall. |
| `install.sh` | The one-line installer: downloads and verifies the binary, then runs `install`. |
| `assets/` | The PipeWire config and systemd unit that `install` writes. |
| `packaging/aur/`, `Formula/`, `flake.nix` | AUR PKGBUILDs, Homebrew formula (this repo is also a tap), Nix flake. |

Clippy runs in pedantic mode with no warnings allowed, `unsafe` is forbidden, and a test keeps every
source file under 1000 lines. Release binaries are static musl builds
(`cargo build --release --target x86_64-unknown-linux-musl`, likewise for aarch64). The included
**Release** workflow builds and publishes them; it only runs when started by hand.

## License

[MIT](LICENSE)
