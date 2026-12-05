{
  perSystem =
    { pkgs, ... }:
    {
      # Browser smoke test: `nix develop .#e2e -c python e2e/smoke.py`
      devshells.e2e = {
        packages = [ (pkgs.python3.withPackages (p: [ p.playwright ])) ];
        env = {
          PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers}";
          PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "true";
        };
      };
    };
}
