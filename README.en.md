[한국어](README.md) · [English](README.en.md)

# tonys-nix

## Why

I built this so I could get back to work on a new machine without setting up my shell, keybindings,
and language tools again. Shared settings live in Git. Each machine keeps its own host binding and
hardware configuration, and credentials stay in a separate store.

## What it manages

tonys-nix configures development environments on NixOS, Apple Silicon Macs, WSL, and Linux.
The [flake](flake.nix) defines the system and home configurations. Home Manager sets up Fish,
Zellij, WezTerm, keybindings, and command-line and language tools. The editor configuration
lives in [tonys-nvim](https://github.com/vanillacake369/tonys-nvim), and the agent runtime
lives in [tonys-agent-harness](https://github.com/vanillacake369/tonys-agent-harness).

## Install and use

You'll need `git` and `just`. Run the commands as your regular user. Check that your login
has a matching profile in `profiles/`. To add one, copy an [existing profile](profiles/personal.nix),
fill in values that can be public, and add it to Git. The `limjihoon` login maps to `personal`.

```sh
git clone https://github.com/vanillacake369/tonys-nix.git
cd tonys-nix
just plan       # Resolve the target and check that it builds
just            # Run preflight and core checks, then apply the configuration
```

If Nix isn't installed, run `just setup nix` before `just plan` to set up Nix and
`/etc/nix/nix.conf`. The plan builds into the Nix store and prints the target and output paths.
Use `just apply` to activate the system or home configuration.

| To do this | Run |
| --- | --- |
| Update your home configuration | `just apply home` |
| Select a named home profile | `just plan home personal`, `just apply home personal` |
| Build or apply the system configuration | `just plan system`, `just apply system` |
| Sync Homebrew apps on a Mac | `just sync brew` |
| Browse available commands | `just --list` |
| List live image formats | `just image list` |

**macOS.** If the first plan needs a host binding, run `DARWIN_CONFIG=tonys-mac just plan`.
Applying with the same setting saves the binding to
`${XDG_CONFIG_HOME:-~/.config}/tonys-nix/hosts/<LocalHostName>/config-name`.
Put machine-specific nix-darwin options in `darwin.nix` in that directory. Values from this
local module can appear in the Nix store.

**NixOS.** Match the machine's hostname to the [declared host](nodes/tony.nixos.nix) and prepare
`/etc/nixos/hardware-configuration.nix`. On a new machine, generate the configuration with
`sudo nixos-generate-config --show-hardware-config`, review the disk and filesystem settings,
and save it to that path.

## Architecture

`just` selects the host and profile. The flake evaluates the configuration and builds it in
the Nix store. The apply step activates the system and home configurations separately.

| Location | What it owns |
| --- | --- |
| [`nodes/`](nodes) · [`profiles/`](profiles) | System hosts and user home profiles |
| [`modules/`](modules) | `*.nixos.nix` and `*.home.nix` modules |
| [`pkgs/`](pkgs) · [`lib/`](lib) | Package overlays and shared configuration functions |
| [`dotfiles/`](dotfiles) | Application settings and [Zellij navigation](dotfiles/zellij/README.md) |
| [`recipes/`](recipes) · [`tests/`](tests) | Setup and apply commands, and regression tests |

To change a setting, start with the module, package, or config file that owns it.
Put user choices in profiles and reusable settings in modules.

## Testing and contributing

Run the tests before applying a change. They cover host and profile selection, generated keymaps,
Zellij package wiring, navigation, notifications, and plugin permissions.

```sh
just test                # Nix guards, Rust unit tests, and Bats integration tests
just check all           # Tests, lint, formatting, and flake builds for the current platform
nix fmt                  # Format Nix files
bats tests/just.bats      # Run only the Just integration tests
```

Update the [test](tests) closest to the behavior you change. Check host-specific changes with the
relevant profile or machine-local module. [CI](.github/workflows/ci.yml) runs the same test command.

## License

[MIT](LICENSE)
