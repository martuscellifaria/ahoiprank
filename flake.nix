{
  description = "ahoiprank";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachSystem [ "x86_64-linux" "aarch64-linux" ] (system:
      let
        pkgs = import nixpkgs { inherit system; };
        manifest = (pkgs.lib.importTOML ./Cargo.toml).package;

        runtimeLibs = with pkgs; [
          wayland
          libxkbcommon
        ];
      in
      {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = manifest.name;
          version = manifest.version;
          src = pkgs.lib.cleanSource ./.;
          cargoLock.lockFile = ./Cargo.lock;

          strictDeps = true;

          nativeBuildInputs = with pkgs; [
            pkg-config
            makeBinaryWrapper
            installShellFiles
          ];

          buildInputs = runtimeLibs;

          postInstall = ''
            install -Dm644 assets/ahoiprank.desktop $out/share/applications/ahoiprank.desktop
            install -Dm644 assets/ahoiprank.png $out/share/icons/hicolor/256x256/apps/ahoiprank.png
          '';

          postFixup = ''
            wrapProgram $out/bin/${manifest.name} \
              --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibs}
          '';

          meta.mainProgram = manifest.name;
          meta.platforms = pkgs.lib.platforms.linux;
        };

        devShells.default = pkgs.mkShell {
          inputsFrom = [ self.packages.${system}.default ];
          packages = with pkgs; [
            rust-analyzer
            rustfmt
            clippy
          ];
          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
        };
      }
    );
}
