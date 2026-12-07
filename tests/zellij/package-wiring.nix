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
  permissionSetup = home.activation.zellijNavPluginPermissions;
  pluginPaths = map (name: ".config/zellij/plugins/zellij-nav-${name}.wasm") ["switcher" "notifier"];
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
    && lib.hasInfix (builtins.dirOf zellijExe) home.file.".config/zellij/config.kdl".text
    && builtins.all (
      name: let
        alias = home.file.".config/zellij/scripts/${name}";
      in
        "${alias.source}" == navExe && alias.executable
    ) [
      "zellij-nav"
      "zellij-pane-picker"
      "zellij-context-toggle"
      "zellij-nav-sidecar"
      "zellij-nav-plugin-switch"
    ];
  retiredEntrypointsAbsent =
    !(home.file ? ".config/zellij/scripts/zellij-nav-lib")
    && !(home.file ? ".config/zellij/scripts/zellij-nav-dispatch")
    && !(builtins.pathExists ../../dotfiles/zellij/scripts/zellij-nav-lib);
  pluginPermissions =
    permissionSetup.after
    == ["linkGeneration"]
    && lib.hasInfix zellijExe permissionSetup.data
    && builtins.all (
      path:
        lib.hasSuffix "/share/zellij/plugins/${builtins.baseNameOf path}" "${home.file.${path}.source}"
        && lib.hasInfix "${home.homeDirectory}/${path}" permissionSetup.data
    )
    pluginPaths;
}
