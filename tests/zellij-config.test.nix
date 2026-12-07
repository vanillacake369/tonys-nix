{
  lib,
  check,
}: let
  darwinConfig = import ../lib/mk-zellij-config.nix {isDarwin = true;};
  linuxConfig = import ../lib/mk-zellij-config.nix {isDarwin = false;};
  managedConfig = import ../lib/mk-zellij-config.nix {
    isDarwin = true;
    fishPath = "/nix/store/test-fish/bin/fish";
    pluginDir = "/Users/test/.config/zellij/plugins";
    pickerPath = "/nix/store/test-zellij/bin:/nix/store/test-fzf/bin";
    notifications = {
      command = "/nix/store/test-nav/bin/zellij-nav";
      backend = "/nix/store/test-notifier/bin/terminal-notifier";
      zellij = "/nix/store/test-zellij/bin/zellij";
    };
  };
  navPluginMetadata = builtins.fromTOML (builtins.readFile ../dotfiles/zellij/nav-plugins/zellij-plugin.toml);
  zellijConfigBase = builtins.readFile ../dotfiles/zellij/config.kdl.base;

  directSection =
    builtins.elemAt
    (builtins.split ''shared_except "locked" "scroll" "search" "entersearch" "renametab" "renamepane" \{'' darwinConfig)
    2;
  directSectionBody =
    builtins.elemAt (builtins.split ''
      shared_except''
    directSection)
    0;
in [
  (check "zellij-config: platform clipboard and deterministic paths" (
    lib.hasInfix ''copy_command "pbcopy"'' darwinConfig
    && lib.hasInfix ''copy_command "xclip -selection clipboard"'' linuxConfig
    && lib.hasInfix ''default_shell "/nix/store/test-fish/bin/fish"'' managedConfig
    && lib.hasInfix ''file:/Users/test/.config/zellij/plugins/zellij-forgot.wasm'' managedConfig
  ))
  (check "zellij-config: core keyboard policy is stable" (
    lib.hasInfix "support_kitty_keyboard_protocol true" darwinConfig
    && lib.hasInfix ''fish_features "no-query-term"'' darwinConfig
    && lib.hasInfix ''fish_features "no-query-term"'' linuxConfig
    && lib.hasInfix "keybinds clear-defaults=true" darwinConfig
    && lib.hasInfix ''bind "Ctrl g" { SwitchToMode "locked"; }'' darwinConfig
  ))
  (check "zellij-config: losing the terminal detaches and preserves the session" (
    lib.hasInfix "\non_force_close \"detach\"\n" darwinConfig
    && lib.hasInfix "\non_force_close \"detach\"\n" linuxConfig
  ))
  (check "zellij-config: zellij 0.45 keybindings are explicit under cleared defaults" (
    builtins.all (binding: lib.hasInfix binding darwinConfig) [
      ''bind "Shift f" { ToggleFocusNoUiFullscreen; SwitchToMode "normal"; }''
      ''bind "Shift s" { NewPane "stacked"; SwitchToMode "normal"; }''
      ''bind "[" { FocusGuestSession; SwitchToMode "normal"; }''
      ''bind "]" { FocusHostSession; SwitchToMode "normal"; }''
      ''bind "f" { ToggleHostFullscreen; SwitchToMode "normal"; }''
      ''bind "[" { ScrollToPreviousPrompt; }''
      ''bind "]" { ScrollToNextPrompt; }''
      ''bind "m" { SelectCommandAtScrollPosition; }''
      ''bind "c" { CopyLastCommandOutput; SwitchToMode "normal"; }''
    ]
  ))
  (check "zellij-config: direct shortcuts route to navigation entrypoints" (
    builtins.all (binding: lib.hasInfix binding directSectionBody) [
      ''zellij-pane-picker --panes''
      ''zellij-pane-picker --tabs''
      ''ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_PROTECTED_STRATEGY=plugin exec ~/.config/zellij/scripts/zellij-pane-picker --sessions''
      ''zellij-pane-picker --all''
      ''ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_PROTECTED_STRATEGY=plugin-sidecar ZELLIJ_NAV_FOCUS_UNDERLYING=1 exec ~/.config/zellij/scripts/zellij-context-toggle''
      ''LaunchOrFocusPlugin "file:~/.config/zellij/plugins/zellij-forgot.wasm"''
      ''skip_plugin_cache true''
    ]
    && !(lib.hasInfix ''bind "Alt 6"'' darwinConfig)
    && !(lib.hasInfix ''bind "Alt g"'' directSectionBody)
  ))
  (check "zellij-config: picker shortcuts opt into protected plugin routing" (
    lib.count
    (command: command == ''ZELLIJ_NAV_PROTECTED_STRATEGY=plugin'')
    (lib.splitString " " directSectionBody)
    >= 4
    && lib.hasInfix ''ZELLIJ_NAV_PROTECTED_STRATEGY=plugin-sidecar ZELLIJ_NAV_FOCUS_UNDERLYING=1 exec ~/.config/zellij/scripts/zellij-context-toggle'' directSectionBody
  ))
  (check "zellij-config: managed picker opens in a non-login shell with packaged tools" (
    builtins.all (mode:
      lib.hasInfix ''Run "/bin/sh" "-c" "PATH=/nix/store/test-zellij/bin:/nix/store/test-fzf/bin:$PATH ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_PROTECTED_STRATEGY=plugin exec ~/.config/zellij/scripts/zellij-pane-picker --${mode}"'' managedConfig)
    ["sessions" "tabs" "panes" "all" "session-manager"]
  ))
  (check "zellij-config: agent prefix waits for s and advertises the dashboard" (
    lib.hasInfix ''bind "Alt a" { SwitchToMode "tmux"; }'' managedConfig
    && lib.hasInfix ''
      tmux {
              bind "n" { SwitchToMode "normal"; GoToNextAttention; }
              bind "s" {
                  SwitchToMode "normal"
                  MessagePlugin "nav-agents"''
    managedConfig
    && lib.hasInfix ''nav-agents location="file:/Users/test/.config/zellij/plugins/zellij-nav-switcher.wasm"'' managedConfig
    && lib.hasInfix ''picker_command "export PATH=/nix/store/test-zellij/bin:/nix/store/test-fzf/bin:$PATH; exec ~/.config/zellij/scripts/zellij-pane-picker --agents"'' managedConfig
    && lib.hasInfix ''"AGENTS / Dashboard" "Alt+a → s"'' managedConfig
    && lib.hasInfix ''"AGENTS / Next alert" "Alt+a → n"'' managedConfig
  ))
  (check "zellij-config: managed desktop notifier loads without a pane" (
    lib.hasInfix ''"file:/Users/test/.config/zellij/plugins/zellij-nav-notifier.wasm"'' managedConfig
    && lib.hasInfix ''command "/nix/store/test-nav/bin/zellij-nav"'' managedConfig
    && lib.hasInfix ''backend "/nix/store/test-notifier/bin/terminal-notifier"'' managedConfig
    && lib.hasInfix ''zellij "/nix/store/test-zellij/bin/zellij"'' managedConfig
    && !(lib.hasInfix ''zellij-nav-notifier.wasm'' darwinConfig)
  ))
  (check "zellij-config: native manager shows sessions while attention remains enabled" (
    lib.hasInfix "\n    session-manager location=\"zellij:session-manager\" {\n        sessions_only true\n    }\n" managedConfig
    && !(lib.hasInfix ''ToggleSessionCard'' managedConfig)
    && !(lib.hasInfix ''"AGENTS / Inbox"'' managedConfig)
    && lib.hasInfix ''
      attention {
          enabled true
          host_status false
          startup_card "never"''
    managedConfig
  ))
  (check "zellij-config: forgot plugin entries are generated from plugin metadata" (
    navPluginMetadata.forgot
    == [
      {
        label = "Plugin / zellij-nav-switcher";
        keys = "Alt Space, Alt Shift P/T/S";
      }
      {
        label = "Session / Repo picker";
        keys = "zr";
      }
      {
        label = "Session / Reload projects";
        keys = "Alt s, r";
      }
    ]
    && lib.hasInfix ''"Plugin / zellij-nav-switcher" "Alt Space, Alt Shift P/T/S"'' managedConfig
    && lib.hasInfix ''"Session / Repo picker" "zr"'' managedConfig
    && lib.hasInfix ''"Session / Reload projects" "Alt s, r"'' managedConfig
    && lib.hasInfix ''exec ~/.config/zellij/scripts/zellij-nav reload-projects'' managedConfig
    && lib.hasInfix ''close_on_exit true'' zellijConfigBase
    && !(lib.hasInfix ''"Plugin / zellij-nav-switcher" "Alt Space, Alt Shift P/T/S"'' zellijConfigBase)
    && !(lib.hasInfix ''"Session / Repo picker" "Alt g, zr"'' zellijConfigBase)
    && lib.hasInfix ''# @ZELLIJ_FORGOT_PLUGIN_ENTRIES@'' zellijConfigBase
  ))
  (check "zellij-config: forgot plugin includes zellij 0.45 keymap reminders" (
    builtins.all (entry: lib.hasInfix entry managedConfig) [
      ''"Pane Mode / New stacked pane" "p -> Shift s"''
      ''"Pane Mode / Toggle no-UI fullscreen" "p -> Shift f"''
      ''"Move Mode / Move pane left" "m -> h, m -> Left"''
      ''"Move Mode / Move pane right" "m -> l, m -> Right"''
      ''"Move Mode / Move pane next" "m -> n, m -> Tab"''
      ''"Move Mode / Move pane previous" "m -> p"''
      ''"Tab Mode / Break pane to new tab" "t -> b"''
      ''"Tab Mode / Break pane left" "t -> ["''
      ''"Tab Mode / Break pane right" "t -> ]"''
      ''"Scroll Mode / Previous prompt" "e -> ["''
      ''"Scroll Mode / Next prompt" "e -> ]"''
      ''"Scroll Mode / Select command" "e -> m"''
      ''"Scroll Mode / Copy last command output" "e -> c"''
      ''"Session Mode / Focus guest session" "s -> ["''
      ''"Session Mode / Focus host session" "s -> ]"''
      ''"Session Mode / Toggle host fullscreen" "s -> f"''
    ]
  ))
  (check "zellij-config: compact layout and one agent mode entrypoint" (
    lib.hasInfix ''default_layout "compact"'' managedConfig
    && builtins.length (lib.splitString ''SwitchToMode "tmux"'' managedConfig) == 2
  ))
]
