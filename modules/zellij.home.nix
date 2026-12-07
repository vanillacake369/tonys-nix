{
  config,
  isDarwin,
  lib,
  pkgs,
  ...
}: let
  /*
  * 런타임, Fish 자동완성, 권한 등록은 같은 관리 바이너리를 사용한다.
  * 일반 pkgs.zellij는 nixpkgs의 기본 배포본으로 남는다.
  */
  packages = import ../dotfiles/zellij/packages.nix {inherit pkgs;};
  zellijExe = "${packages.zellij}/bin/zellij";
  navExe = "${packages.nav}/bin/zellij-nav";
  setupPluginPermissions = pkgs.writeShellApplication {
    name = "setup-zellij-plugin-permissions";
    runtimeInputs = [pkgs.coreutils pkgs.gawk];
    text = builtins.readFile ../dotfiles/zellij/scripts/setup-plugin-permissions.sh;
  };
  zellijConfigDir = "${config.home.homeDirectory}/.config/zellij";
  zellijPluginDir = "${zellijConfigDir}/plugins";
  switcherPlugin = "zellij-nav-switcher.wasm";
  notifierPlugin = "zellij-nav-notifier.wasm";
  navAliases = [
    "zellij-context-toggle"
    "zellij-nav"
    "zellij-nav-plugin-switch"
    "zellij-nav-sidecar"
    "zellij-pane-picker"
  ];
  projectRoots = [
    "${config.home.homeDirectory}/dev"
    "${config.home.homeDirectory}/work"
  ];
  # Keys may be a canonical project path or its basename. Missing entries are
  # deliberately serialized as no override so Zellij uses default_layout.
  projectLayouts = {};
  zellijConfig = import ../lib/mk-zellij-config.nix {
    inherit isDarwin;
    fishPath = "${pkgs.fish}/bin/fish";
    pluginDir = zellijPluginDir;
    pickerPath = lib.makeBinPath [packages.zellij pkgs.fzf pkgs.git];
    notifications = {
      command = "${zellijConfigDir}/scripts/zellij-nav";
      zellij = "${zellijConfigDir}/scripts/zellij";
      backend =
        if isDarwin
        then "${pkgs.terminal-notifier}/bin/terminal-notifier"
        else "${pkgs.libnotify}/bin/notify-send";
    };
  };
in {
  home.packages =
    [
      packages.zellij
      packages.nav
      packages.zestty
    ]
    ++ lib.optional (!isDarwin) pkgs.libnotify;

  home.activation.zellijNavPluginPermissions = lib.hm.dag.entryAfter ["linkGeneration"] ''
    run ${lib.getExe setupPluginPermissions} ${lib.escapeShellArgs [
      zellijExe
      "${zellijPluginDir}/${switcherPlugin}"
      "${zellijPluginDir}/${notifierPlugin}"
    ]}
  '';

  programs.fish.functions.zellij = {
    wraps = zellijExe;
    body = ''
      if not status is-interactive
          command ${zellijExe} $argv
          return $status
      end

      if test (count $argv) -gt 0
          command ${zellijExe} $argv
          return $status
      end

      set -lx ZELLIJ_REAL_BINARY ${zellijExe}
      set -lx ZELLIJ_NAV_SIDECAR_COMMAND $HOME/.config/zellij/scripts/zellij-nav-sidecar
      ${navExe} auto-project
      set -l auto_status $status
      if test $auto_status -eq 2
          command ${zellijExe}
          return $status
      end
      return $auto_status
    '';
  };

  home.file =
    {
      ".config/fish/completions/zellij.fish".source = pkgs.runCommand "zellij-fish-completion" {} ''
        ${zellijExe} setup --generate-completion fish > "$out"
      '';

      ".config/zellij/config.kdl".text = zellijConfig;
      ".config/zellij/scripts/zellij".source = zellijExe;
      ".config/zellij/plugins/${switcherPlugin}".source = "${packages.navPlugins}/share/zellij/plugins/${switcherPlugin}";
      ".config/zellij/plugins/${notifierPlugin}".source = "${packages.navPlugins}/share/zellij/plugins/${notifierPlugin}";
      ".config/zellij/project-roots.json".text = builtins.toJSON projectRoots;
      ".config/zellij/project-layouts.json".text = builtins.toJSON projectLayouts;
      ".config/zellij/plugins/room.wasm".source = packages.roomWasm;
      ".config/zellij/plugins/zellij-forgot.wasm".source = packages.forgotWasm;
      ".config/zellij/plugins/zestty.wasm".source = packages.zesttyWasm;
      ".config/zestty/config".text = ''
        ZESTTY_PLUGIN_URL="file:${zellijPluginDir}/zestty.wasm"
        ZESTTY_DEFAULT_LAYOUT="compact"
      '';
    }
    // lib.genAttrs (map (name: ".config/zellij/scripts/${name}") navAliases) (_: {
      source = navExe;
      executable = true;
    });
}
