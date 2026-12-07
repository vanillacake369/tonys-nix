{
  lib,
  check,
}: let
  discoverModules = import ../lib/discover-modules.nix {inherit lib;};

  discovered = discoverModules ../modules;
  hasModule = name: paths:
    builtins.any (path: builtins.baseNameOf path == name) paths;
in [
  (check "Home Manager discovers the shell, terminal and locale modules" (
    builtins.all (name: hasModule name discovered.homeManager) [
      "fish.home.nix"
      "zellij.home.nix"
      "fonts.home.nix"
      "locale.home.nix"
    ]
  ))
  (check "platform entrypoints are selected by suffix" (
    builtins.all (path: lib.hasSuffix ".home.nix" (toString path)) discovered.homeManager
    && discovered.nixos != []
    && builtins.all (path: lib.hasSuffix ".nixos.nix" (toString path)) discovered.nixos
  ))
]
