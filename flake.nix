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
    { nixpkgs, ... }@inputs:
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
              # the Rust toolchain with the wasm32 target (nixpkgs rustc has no wasm std)
              overlays = [ inputs.rust-overlay.overlays.default ];
            }
          )
        );
      # the Rust toolchain with the wasm32 target (nixpkgs rustc has no wasm std)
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
            (rust pkgs)
            pkgs.nixfmt
            pkgs.prettier
            pkgs.taplo
            pkgs.typstyle
            pkgs.ruff
            pkgs.just
          ];
          text = ''exec ${pkgs.lib.getExe pkgs.treefmt} "$@"'';
        };
    in
    {
      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShellNoCC {
          packages = [
            (rust pkgs)
            (treefmt pkgs)
            pkgs.trunk
            # trunk takes the wasm-bindgen from PATH when its version matches Cargo.lock
            pkgs.wasm-bindgen-cli_0_2_130
            pkgs.typst
            # `just serve`: the server of the container image
            pkgs.static-web-server
            pkgs.uv
            # `just unicode`, `just polyring`
            (pkgs.python3.withPackages (ps: [ ps.fonttools ]))
            pkgs.just
          ];
        };
      });
      formatter = forAllSystems treefmt;
    };
}
