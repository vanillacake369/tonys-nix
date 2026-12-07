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
  zellijConfigDir = "${config.home.homeDirectory}/.config/zellij";
  zellijPluginDir = "${zellijConfigDir}/plugins";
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
  home.packages = [
    packages.zellij
    packages.nav
    packages.zestty
  ];

  home.activation.zellijNavSwitcherPermissions = lib.hm.dag.entryAfter ["linkGeneration"] ''
    cache_dir="$(${packages.zellij}/bin/zellij setup --check 2>/dev/null | ${pkgs.gawk}/bin/awk -F': ' '/\[CACHE DIR\]/ { gsub(/"/, "", $2); print $2; exit }')"
    if [ -n "$cache_dir" ]; then
      permission_file="$cache_dir/permissions.kdl"
      plugin_path="${zellijPluginDir}/zellij-nav-switcher.wasm"
      notifier_path="${zellijPluginDir}/zellij-nav-notifier.wasm"
      mkdir -p "$cache_dir"
      tmp_file="$(mktemp "$cache_dir/.permissions.XXXXXX")"
      if [ -f "$permission_file" ]; then
        ${pkgs.gawk}/bin/awk -v switcher="$plugin_path" -v notifier="$notifier_path" '
          $0 == "\"" switcher "\" {" || $0 == "\"file:" switcher "\" {" ||
          $0 == "\"" notifier "\" {" || $0 == "\"file:" notifier "\" {" { skip = 1; next }
          skip == 1 {
            if ($0 ~ /^[[:space:]]*}/) { skip = 0 }
            next
          }
          { print }
        ' "$permission_file" > "$tmp_file"
      fi
      {
        cat "$tmp_file"
        for prefix in "" "file:"; do
          printf '"%s" {\n' "$prefix$plugin_path"
          printf '    ChangeApplicationState\n    ReadApplicationState\n    ReadCliPipes\n    RunCommands\n'
          printf '}\n"%s" {\n' "$prefix$notifier_path"
          printf '    ReadApplicationState\n    RunCommands\n'
          printf '}\n'
        done
      } > "$tmp_file.next"
      mv "$tmp_file.next" "$permission_file"
      rm -f "$tmp_file"
    fi
  '';

  programs.fish.functions.zellij = {
    wraps = "${packages.zellij}/bin/zellij";
    body = ''
      if not status is-interactive
          command ${packages.zellij}/bin/zellij $argv
          return $status
      end

      if test (count $argv) -gt 0
          command ${packages.zellij}/bin/zellij $argv
          return $status
      end

      set -lx ZELLIJ_REAL_BINARY ${packages.zellij}/bin/zellij
      set -lx ZELLIJ_NAV_SIDECAR_COMMAND $HOME/.config/zellij/scripts/zellij-nav-sidecar
      ${packages.nav}/bin/zellij-nav auto-project
      set -l auto_status $status
      if test $auto_status -eq 2
          command ${packages.zellij}/bin/zellij
          return $status
      end
      return $auto_status
    '';
  };

  home.file = {
    ".config/fish/completions/zellij.fish".source = pkgs.runCommand "zellij-fish-completion" {} ''
      ${packages.zellij}/bin/zellij setup --generate-completion fish > "$out"
    '';

    ".config/zellij/config.kdl".text = zellijConfig;
    ".config/zellij/scripts/zellij-pane-picker" = {
      source = "${packages.nav}/bin/zellij-nav";
      executable = true;
    };
    ".config/zellij/scripts/zellij-context-toggle" = {
      source = "${packages.nav}/bin/zellij-nav";
      executable = true;
    };
    ".config/zellij/scripts/zellij".source = "${packages.zellij}/bin/zellij";
    ".config/zellij/scripts/zellij-nav" = {
      source = "${packages.nav}/bin/zellij-nav";
      executable = true;
    };
    ".config/zellij/scripts/zellij-nav-sidecar" = {
      source = "${packages.nav}/bin/zellij-nav";
      executable = true;
    };
    ".config/zellij/scripts/zellij-nav-plugin-switch" = {
      source = "${packages.nav}/bin/zellij-nav";
      executable = true;
    };
    ".config/zellij/plugins/zellij-nav-switcher.wasm".source = "${packages.navPlugins}/share/zellij/plugins/zellij-nav-switcher.wasm";
    ".config/zellij/plugins/zellij-nav-notifier.wasm".source = "${packages.navPlugins}/share/zellij/plugins/zellij-nav-notifier.wasm";
    ".config/zellij/project-roots.json".text = builtins.toJSON projectRoots;
    ".config/zellij/project-layouts.json".text = builtins.toJSON projectLayouts;
    ".config/zellij/plugins/room.wasm".source = packages.roomWasm;
    ".config/zellij/plugins/zellij-forgot.wasm".source = packages.forgotWasm;
    ".config/zellij/plugins/zestty.wasm".source = packages.zesttyWasm;
    ".config/zestty/config".text = ''
      ZESTTY_PLUGIN_URL="file:${zellijPluginDir}/zestty.wasm"
      ZESTTY_DEFAULT_LAYOUT="compact"
    '';
  };
}
