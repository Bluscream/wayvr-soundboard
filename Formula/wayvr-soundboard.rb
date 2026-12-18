# Homebrew (Linuxbrew) formula, e.g. for Bazzite / immutable distros.
# This repository doubles as a tap: brew tap bluscream/wayvr-soundboard https://github.com/Bluscream/wayvr-soundboard
class WayvrSoundboard < Formula
  desc "Soundboard panel for WayVR that plays into a PipeWire virtual microphone"
  homepage "https://github.com/Bluscream/wayvr-soundboard"
  version "0.1.0"
  license "MIT"

  # Filled in at release time: `shasum -a 256 wayvr-soundboard-*-linux`.
  on_linux do
    on_intel do
      url "https://github.com/Bluscream/wayvr-soundboard/releases/download/v0.1.0/wayvr-soundboard-x86_64-linux"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
    on_arm do
      url "https://github.com/Bluscream/wayvr-soundboard/releases/download/v0.1.0/wayvr-soundboard-aarch64-linux"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
  end

  depends_on :linux

  def install
    bin.install Dir["wayvr-soundboard-*-linux"].first => "wayvr-soundboard"
  end

  def caveats
    <<~EOS
      Finish the setup (virtual mic, config, WayVR panel) with:
        wayvr-soundboard install --sounds ~/Music/Soundboard
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/wayvr-soundboard --version")
  end
end
