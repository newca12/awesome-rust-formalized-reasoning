{
  description = "awesome-rust-formalized-reasoning — curated Rust formal methods list — reproducible dev shell";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    { nixpkgs
    , rust-overlay
    , flake-utils
    , ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };

        # Parse Cargo.toml dynamically
        cargoToml = fromTOML (builtins.readFile ./Cargo.toml);
        rustVersion =
          if cargoToml.package ? rust-version then
            cargoToml.package.rust-version
          else if
            (cargoToml ? workspace)
            && (cargoToml.workspace ? package)
            && (cargoToml.workspace.package ? rust-version)
          then
            cargoToml.workspace.package.rust-version
          else
            "latest";

        rustToolchain =
          (
            if rustVersion == "latest" then
              pkgs.rust-bin.stable.latest.default
            else
              pkgs.rust-bin.stable.${rustVersion}.default
          ).override
            {
              extensions = [
                "rust-src"
                "rust-analyzer"
              ];
            };

        # Provide OpenSSL and CA certificates for network tools and TLS verification.
        opensslLibs = with pkgs; [
          openssl
          cacert
        ];
      in
      {
        devShells.default = pkgs.mkShell {
          nativeBuildInputs = [
            rustToolchain
            pkgs.pkg-config
          ];

          buildInputs = [
            pkgs.openssl
          ];

          packages = with pkgs; [
            git
            cargo-nextest
            curl
            fd
            jaq
            ripgrep
            unzip
          ];

          PKG_CONFIG_PATH = "${pkgs.openssl.dev}/lib/pkgconfig";
          SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath opensslLibs;

          shellHook = ''
            echo "awesome-rust-formalized-reasoning dev shell — $(rustc --version)"
            echo "  lint README:   cargo run -- lint"
            echo "  sort README:   cargo run -- sort --check"
            echo "  check links:   cargo run -- check-links"
            echo "  stats:         cargo run -- stats"
            echo "  metadata:      cargo run -- update-metadata --dry-run"
            echo "  tests:         cargo test"
          '';
        };

        # `nix fmt` formats this flake.
        formatter = pkgs.nixpkgs-fmt;
      }
    );
}
