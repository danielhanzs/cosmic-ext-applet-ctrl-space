{
  description = "Ctrl Space: control center for COSMIC and standalone Wayland desktops";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in {
      packages = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          runtimeLibs = with pkgs; [
            wayland
            libxkbcommon
            vulkan-loader
            libGL
          ];
          appId = "io.github.danielhanzs.CosmicExtAppletCtrlSpace";
          binName = "cosmic-ext-applet-ctrl-space";
        in {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "ctrl-space";
            version = "2.4.6";
            src = self;
            cargoLock = {
              lockFile = ./Cargo.lock;
              allowBuiltinFetchGit = true;
            };
            nativeBuildInputs = with pkgs; [ pkg-config makeWrapper ];
            buildInputs = runtimeLibs;
            doCheck = false;
            postInstall = ''
              ln -s ${binName} $out/bin/ctrl-space
              wrapProgram $out/bin/${binName} \
                --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibs}
              mkdir -p $out/share/applications $out/share/icons/hicolor/scalable/apps \
                $out/share/metainfo $out/etc/xdg/autostart
              substitute data/${appId}.desktop.in $out/share/applications/${appId}.desktop \
                --replace-fail "@bindir@" "$out/bin"
              cp data/icons/scalable/apps/*.svg $out/share/icons/hicolor/scalable/apps/
              cp data/${appId}.metainfo.xml $out/share/metainfo/
              substitute data/io.github.danielhanzs.CtrlSpace.Standalone.desktop \
                $out/etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop \
                --replace-fail "Exec=${binName}" "Exec=$out/bin/${binName}"
            '';
            meta = with pkgs.lib; {
              description = "Quick settings and control center for COSMIC and Wayland desktops";
              homepage = "https://ctrlspace.dhanzs.dev/";
              license = licenses.gpl3Only;
              platforms = systems;
              mainProgram = "ctrl-space";
            };
          };
        });

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/ctrl-space";
        };
      });
    };
}
