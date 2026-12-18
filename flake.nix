{
  description = "Soundboard panel for WayVR that plays into a PipeWire virtual microphone";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (pkgs: rec {
        wayvr-soundboard = pkgs.rustPlatform.buildRustPackage {
          pname = "wayvr-soundboard";
          version = cargoToml.workspace.package.version;
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          # pw-play, pw-link, pw-dump, wpctl and pipewire are taken from the system PATH
          # (services.pipewire provides them). No wrapProgram: WayVR's buttons call this
          # binary by its own resolved path, which would bypass a wrapper's PATH changes.
          meta = {
            description = "Soundboard panel for WayVR that plays into a PipeWire virtual microphone";
            homepage = "https://github.com/Bluscream/wayvr-soundboard";
            license = pkgs.lib.licenses.mit;
            platforms = pkgs.lib.platforms.linux;
            mainProgram = "wayvr-soundboard";
          };
        };
        default = wayvr-soundboard;
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = [ pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt pkgs.pipewire ];
        };
      });
    };
}
