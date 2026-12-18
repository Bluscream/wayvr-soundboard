# Homebrew (Linuxbrew) formula, e.g. for Bazzite / immutable distros.
# This repository doubles as a tap: brew tap bluscream/wayvr-soundboard https://github.com/Bluscream/wayvr-soundboard
#   then: brew trust bluscream/wayvr-soundboard && brew install wayvr-soundboard
class WayvrSoundboard < Formula
  desc "Soundboard panel for WayVR that plays into a PipeWire virtual microphone"
  homepage "https://github.com/Bluscream/wayvr-soundboard"
  # The asset names carry no version, so Homebrew cannot infer it from the URL.
  version "0.2.0"
  license "MIT"

  # Top-level url: Homebrew validates every tap formula for all platforms, macOS included.
  # `depends_on :linux` below still refuses to install anywhere but Linux.
  url "https://github.com/Bluscream/wayvr-soundboard/releases/download/v0.2.0/wayvr-soundboard-x86_64-linux"
  sha256 "f58937ae78ae52bb6bed5b12363f535159e35c7fae6ed53937aad613523101fe"

  on_arm do
    url "https://github.com/Bluscream/wayvr-soundboard/releases/download/v0.2.0/wayvr-soundboard-aarch64-linux"
    sha256 "67af257b96c91c72e7b0f6fef0b0dc72759917f93bf25a59f97063eba8b62363"
  end

  depends_on :linux

  def install
    bin.install Dir["wayvr-soundboard-*-linux"].first => "wayvr-soundboard"
  end

  def caveats
    <<~EOS
      Finish the setup (virtual mic, config, WayVR panel) with:
        wayvr-soundboard install
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/wayvr-soundboard --version")
  end
end
