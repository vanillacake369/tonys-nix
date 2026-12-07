# Generates platform-specific zellij config from a single base.
# Differences: copy_command, Ctrl unbinds (darwin only), kitty protocol (darwin only),
# and runtime paths.
{
  isDarwin,
  fishPath ? "fish",
  pluginDir ? "~/.config/zellij/plugins",
  pickerPath ? null,
  notifications ? null,
}: let
  base = builtins.readFile ../dotfiles/zellij/config.kdl.base;

  pickerModes =
    if pickerPath == null
    then []
    else ["sessions" "tabs" "panes" "all" "session-manager"];
  pickerCommand = mode: ''ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_PROTECTED_STRATEGY=plugin exec ~/.config/zellij/scripts/zellij-pane-picker --${mode}'';
  agentPickerCommand = ''exec ~/.config/zellij/scripts/zellij-pane-picker --agents'';
  agentPickerPath =
    if pickerPath == null
    then agentPickerCommand
    else "export PATH=${pickerPath}:$PATH; ${agentPickerCommand}";

  escapeKdlString = value:
    builtins.replaceStrings ["\\" "\""] ["\\\\" "\\\""] value;
  notifierPlugin =
    if notifications == null
    then ""
    else ''
      "file:${escapeKdlString pluginDir}/zellij-nav-notifier.wasm" {
          command "${escapeKdlString notifications.command}"
          backend "${escapeKdlString notifications.backend}"
          zellij "${escapeKdlString notifications.zellij}"
      }'';

  pluginMetadata = builtins.fromTOML (builtins.readFile ../dotfiles/zellij/nav-plugins/zellij-plugin.toml);

  forgotPluginEntries = builtins.concatStringsSep "\n" (
    map
    (entry: "                \"${escapeKdlString entry.label}\" \"${escapeKdlString entry.keys}\"")
    pluginMetadata.forgot
  );

  copyCommand =
    if isDarwin
    then ''copy_command "pbcopy"''
    else ''copy_command "xclip -selection clipboard"'';

  kittyLine =
    if isDarwin
    then "support_kitty_keyboard_protocol true"
    else "// support_kitty_keyboard_protocol false";

  ctrlUnbinds =
    if isDarwin
    then ''
      unbind "Ctrl /"
              unbind "Ctrl space"
              unbind "Ctrl s"''
    else "";
in
  builtins.replaceStrings
  ([
      ''copy_command "pbcopy"''
      "support_kitty_keyboard_protocol true"
      ''        unbind "Ctrl /"
                unbind "Ctrl space"
                unbind "Ctrl s"''
      ''default_shell "fish"''
      "                # @ZELLIJ_FORGOT_PLUGIN_ENTRIES@"
      "file:~/.config/zellij/plugins"
      agentPickerCommand
      "    # @ZELLIJ_AGENT_NOTIFIER@"
    ]
    ++ map (mode: ''Run "sh" "-lc" "${pickerCommand mode}"'') pickerModes)
  ([
      copyCommand
      kittyLine
      ctrlUnbinds
      ''default_shell "${fishPath}"''
      forgotPluginEntries
      "file:${pluginDir}"
      agentPickerPath
      notifierPlugin
    ]
    ++ map (mode: ''Run "/bin/sh" "-c" "PATH=${pickerPath}:$PATH ${pickerCommand mode}"'') pickerModes)
  base
