{
  lib,
  pkgs,
  stockPkgs,
  homeConfig,
}: let
  inherit (homeConfig) home;
  zellijExe = builtins.unsafeDiscardStringContext "${home.file.".config/zellij/scripts/zellij".source}";
  navExe = "${home.file.".config/zellij/scripts/zellij-nav".source}";
  managed = lib.findFirst (package: "${package}/bin/zellij" == zellijExe) null home.packages;
  completion = home.file.".config/fish/completions/zellij.fish".source;
  permissionSetup = home.activation.zellijNavSwitcherPermissions.data;
in {
  stockIsolated =
    pkgs.zellij.drvPath
    == stockPkgs.zellij.drvPath
    && pkgs.zellij-unwrapped.drvPath == stockPkgs.zellij-unwrapped.drvPath
    && managed != null
    && managed.drvPath != pkgs.zellij.drvPath;
  sharedEntrypoints =
    homeConfig.programs.fish.functions.zellij.wraps
    == zellijExe
    && lib.hasInfix zellijExe homeConfig.programs.fish.functions.zellij.body
    && lib.hasInfix zellijExe completion.buildCommand
    && lib.hasInfix zellijExe permissionSetup
    && lib.hasInfix (builtins.dirOf zellijExe) home.file.".config/zellij/config.kdl".text
    && builtins.all (name: "${home.file.".config/zellij/scripts/${name}".source}" == navExe) [
      "zellij-pane-picker"
      "zellij-context-toggle"
      "zellij-nav-sidecar"
      "zellij-nav-plugin-switch"
    ];
}
