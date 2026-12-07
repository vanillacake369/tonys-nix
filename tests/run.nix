{
  lib,
  pkgs,
  stockPkgs,
  homeConfigs,
}: let
  check = name: pass: {inherit name pass;};
  specs = [
    ./modules.test.nix
    ./profiles.test.nix
    ./overlays.test.nix
    ./locale-fonts.test.nix
    ./fish.test.nix
    ./keymap.test.nix
    ./zellij-config.test.nix
  ];
  unitChecks = lib.concatMap (path: import path {inherit lib check;}) specs;
  packageChecks = lib.concatLists (lib.mapAttrsToList (
      profile: homeConfig:
        lib.mapAttrsToList
        (name: check "${profile}: Zellij ${name}")
        (import ./zellij-package.nix {
          inherit lib pkgs stockPkgs;
          homeConfig = homeConfig.config;
        })
    )
    homeConfigs);
  results = unitChecks ++ packageChecks;
  names = map (result: result.name) results;
  failures = map (result: result.name) (builtins.filter (result: !result.pass) results);
  summary = {
    total = builtins.length results;
    passed = builtins.length results - builtins.length failures;
  };
in
  assert lib.assertMsg (builtins.length (lib.unique names) == builtins.length names) "Guard test names must be unique";
    if failures != []
    then throw ("Guard tests failed:\n" + lib.concatStringsSep "\n" failures)
    else
      pkgs.runCommand "guard-tests" {} ''
        echo '${builtins.toJSON summary}' > "$out"
      ''
