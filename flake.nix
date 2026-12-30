{
  description = "Run Kreo KB Hub under Wine with a tray, a CLI and a settings app";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
      # The programs run these tools at run time.
      runtimeTools = pkgs: with pkgs; [ wineWow64Packages.stable pulseaudio curl ];
      mingwCC = pkgs: pkgs.pkgsCross.mingwW64.buildPackages.gcc;
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "kreo-hub-linux";
          inherit version;
          src = pkgs.lib.cleanSource ./.;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = with pkgs; [
            pkg-config
            wrapGAppsHook4
            gnumake
            (mingwCC pkgs)
          ];

          # Keep this list in step with the deb, rpm and AUR depends.
          buildInputs = with pkgs; [
            gtk4
            libadwaita
          ];

          # The tests need a session bus. The CI jobs run them.
          doCheck = false;

          # The native hardening flags do not apply to the Windows helper.
          postBuild = ''
            env NIX_HARDENING_ENABLE= make helper SHELL=${pkgs.bash}/bin/bash
          '';

          postInstall = ''
            # `cargo build --workspace` also builds the xtask helper. Use it, then drop it.
            $out/bin/xtask dist-assets --out target/dist-assets
            rm $out/bin/xtask
            mkdir -p target/release
            cp $out/bin/kreo-hub $out/bin/kreo-hubd $out/bin/kreo-hub-settings target/release/
            make install-files SHELL=${pkgs.bash}/bin/bash DESTDIR= PREFIX=$out
          '';

          preFixup = ''
            # The tray starts kreo-hub-settings by name, so the package's own bin goes first.
            gappsWrapperArgs+=(--prefix PATH : ${pkgs.lib.makeBinPath (runtimeTools pkgs)} --prefix PATH : $out/bin)
          '';

          meta = {
            description = "Run Kreo KB Hub under Wine with a tray, a CLI and a settings app";
            homepage = "https://github.com/upayanmazumder/kreo-hub-linux";
            license = pkgs.lib.licenses.mit;
            mainProgram = "kreo-hub";
            platforms = systems;
          };
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer cargo-deny dbus ] ++ runtimeTools pkgs;
        };
      });
    };
}
