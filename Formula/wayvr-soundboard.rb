# Homebrew (Linuxbrew) formula, e.g. for Bazzite / immutable distros.
# This repository doubles as a tap: brew tap bluscream/wayvr-soundboard https://github.com/Bluscream/wayvr-soundboard
#   then: brew trust bluscream/wayvr-soundboard && brew install wayvr-soundboard
class WayvrSoundboard < Formula
  desc "Soundboard panel for WayVR that plays into a PipeWire virtual microphone"
  homepage "https://github.com/Bluscream/wayvr-soundboard"
  license "MIT"

  on_linux do
    on_intel do
      url "https://github.com/Bluscream/wayvr-soundboard/releases/download/v0.1.0/wayvr-soundboard-x86_64-linux"
      sha256 "1b42640ed497a9e68dc3d799ed8c29c79fa0df0b3f8cd0b0c6b99dfa4f34ef3c"
    end
    on_arm do
      url "https://github.com/Bluscream/wayvr-soundboard/releases/download/v0.1.0/wayvr-soundboard-aarch64-linux"
      sha256 "71fb852883753825d6e1637bcad2ddeb679cc5ad88f9e50731fb6246f5af2465"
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
