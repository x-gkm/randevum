{
  perSystem =
    { pkgs, ... }:
    {
      devshells.default.nativeBuildInputs = [
        # Builds and serves the Yew frontend. It downloads the wasm-bindgen CLI
        # matching Cargo.lock on first use.
        pkgs.trunk
        pkgs.binaryen
      ];
    };
}
