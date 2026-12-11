{
  description = "Bono development environment";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      devShells = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          mkShell = withToolchain: pkgs.mkShell {
            packages = pkgs.lib.optionals withToolchain (with pkgs; [ cargo rustc rustfmt ]);
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
              fontconfig
              libglvnd
              libx11
              libxcursor
              libxi
              libxkbcommon
              libxrandr
              vulkan-loader
              wayland
            ]);
          };
        in
        {
          default = mkShell true;
          runtime = mkShell false;
        });
    };
}
