#!/usr/bin/env bash
# wayvr-soundboard installer.
#
#   curl -fsSL https://raw.githubusercontent.com/Bluscream/wayvr-soundboard/main/install.sh | bash
#   curl -fsSL .../install.sh | bash -s -- --sounds ~/Sounds --route VRChat.exe --yes
#
# Downloads the latest release binary for this CPU, checks it against the release's
# SHA256SUMS, installs it to ~/.local/bin and starts `wayvr-soundboard install`, which asks
# for anything not given as an option. All arguments are passed to `wayvr-soundboard install`
# (see `wayvr-soundboard install --help`). This script holds no setup logic of its own.
set -euo pipefail
IFS=$'\n\t'

REPO="Bluscream/wayvr-soundboard"
BIN_DIR="${WAYVR_SOUNDBOARD_BIN_DIR:-$HOME/.local/bin}"
# Global, not local to main(): the EXIT trap runs after main() has returned.
TMP_DIR=""

cleanup() {
    if [[ -n "$TMP_DIR" && -d "$TMP_DIR" ]]; then
        rm -rf -- "$TMP_DIR"
    fi
}
trap cleanup EXIT

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

main() {
    local arch base asset
    [[ "$(uname -s)" == Linux ]] || die "wayvr-soundboard is Linux-only (WayVR and PipeWire are)"
    arch="$(uname -m)"
    case "$arch" in
    x86_64 | aarch64) ;;
    amd64) arch=x86_64 ;;
    arm64) arch=aarch64 ;;
    *) die "no prebuilt binary for $arch; build it with: cargo install --git https://github.com/$REPO --locked" ;;
    esac
    command -v curl >/dev/null || die "curl is required"
    command -v sha256sum >/dev/null || die "sha256sum is required"

    asset="wayvr-soundboard-$arch-linux"
    # Override for mirrors or testing a build before it is released.
    base="${WAYVR_SOUNDBOARD_BASE_URL:-https://github.com/$REPO/releases/latest/download}"
    TMP_DIR="$(mktemp -d)"

    printf 'Downloading %s\n' "$asset"
    curl -fsSL --retry 3 -o "$TMP_DIR/$asset" "$base/$asset"
    curl -fsSL --retry 3 -o "$TMP_DIR/SHA256SUMS" "$base/SHA256SUMS"
    (cd "$TMP_DIR" && grep -F "  $asset" SHA256SUMS | sha256sum -c --quiet -) ||
        die "checksum mismatch for $asset"

    install -Dm755 "$TMP_DIR/$asset" "$BIN_DIR/wayvr-soundboard"
    printf 'Installed %s (%s)\n\n' "$BIN_DIR/wayvr-soundboard" "$("$BIN_DIR/wayvr-soundboard" --version)"

    # `curl | bash` feeds this script through stdin, so the setup questions read the terminal
    # directly. Without a terminal (CI, ssh without -t) stdin stays the pipe, and the setup
    # answers everything with defaults by itself.
    if [[ -r /dev/tty ]] && { : </dev/tty; } 2>/dev/null; then
        "$BIN_DIR/wayvr-soundboard" install "$@" </dev/tty
    else
        "$BIN_DIR/wayvr-soundboard" install "$@" </dev/null
    fi

    case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) printf '\nNote: %s is not on your PATH; add it to run wayvr-soundboard directly.\n' "$BIN_DIR" ;;
    esac
}

main "$@"
