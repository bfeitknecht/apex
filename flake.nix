{
  # The tools for this repository: `nix develop`, or direnv (`.envrc`).
  description = "apex: the personal site (Rust: native, browser, SSH; Typst)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
      # nixpkgs rustc has no std for wasm32.
      rust =
        pkgs:
        pkgs.rust-bin.stable.latest.default.override {
          targets = [ "wasm32-unknown-unknown" ];
        };
      # One formatter per file type (treefmt.toml). `nix fmt`, `just fmt`, CI
      # and Zed's format on save all run this, so the output is the same.
      treefmt =
        pkgs:
        pkgs.writeShellApplication {
          name = "treefmt";
          runtimeInputs = [
            pkgs.nixfmt
            pkgs.prettier
            pkgs.taplo
            pkgs.just
            (rust pkgs)
            pkgs.ruff
            pkgs.typstyle
          ];
          text = ''exec ${pkgs.lib.getExe pkgs.treefmt} "$@"'';
        };
    in
    {
      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShellNoCC {
          packages = [
            (treefmt pkgs)
            pkgs.just
            (rust pkgs)
            pkgs.kubectl
            pkgs.python3
            pkgs.ruff
            pkgs.static-web-server
            pkgs.trunk
            pkgs.typst
            pkgs.uv
            # trunk takes the wasm-bindgen from PATH when its version matches Cargo.lock
            pkgs.wasm-bindgen-cli_0_2_130
          ];
        };
      });
      formatter = forAllSystems treefmt;
    };
}
