# deskgrip

An MCP server that lets any AI see and operate the whole computer on macOS, Windows and Linux. One Rust executable, for any MCP client. The full documentation is in [Portuguese](README.md).

> **Connecting an agent to deskgrip hands the computer over to it.** Full access is the default: there is no list of blocked apps and no confirmation step. Text on the screen may try to mislead the agent. deskgrip tells the model that such text is data, not instructions, but that is a warning, not a barrier. Use `--read-only` if the agent should only look.

What it does its own way:

- every action returns the new screen in the same answer;
- coordinates are pixels of the last image, and a pixel from a stale image is refused;
- `batch` runs up to 50 actions and returns one image;
- a magenta cursor shows where the agent is, on the screen and in the image;
- an emergency key stops everything, and a local log records what was done.

## Try it without granting anything

Needs Rust and, on Linux, `libxkbcommon-dev`.

```sh
git clone https://github.com/edsuuu/deskgrip
cd deskgrip
cargo build --release --locked --bins --examples
DESKGRIP_PLATFORM=fake cargo run --release --locked --example run -- examples/tarefa.json saida
```

## Register it

```sh
claude mcp add --scope user deskgrip -- /path/to/deskgrip
```

```json
{"mcpServers": {"deskgrip": {"command": "/path/to/deskgrip", "args": []}}}
```

To register the simulated desktop, set `DESKGRIP_PLATFORM=fake` in the client's own configuration (`-e` after the name in Claude Code, `"env"` in the JSON). Many clients do not pass the terminal's environment on, and without the variable deskgrip opens the real computer. On Linux such clients also need `DISPLAY` and `DBUS_SESSION_BUS_ADDRESS` there (plus `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` on Wayland).

`deskgrip doctor` tells which system permissions are missing and where to grant them. `Ctrl+Alt+Shift+Esc` or `deskgrip stop` stops everything; only `deskgrip resume`, in a terminal, resumes. An agent that also has a terminal can run that command.

## Known limits

- What has actually run on each system is in the [table in the Portuguese README](README.md#o-que-está-provado). Windows display scales other than 100% are untested. On Wayland, only reading the tree, pressing a button by name and where each control is on the screen were tested, on Sway. There, GTK 4 programs and windows that draw their own frame come without a rectangle, and `click` with `target` refuses.
- On Wayland, `type` only writes what the active layout has, and the portal writes each capture to disk before it is deleted.
- deskgrip is built on [`xa11y`](https://crates.io/crates/xa11y), which ships an MCP server of its own, `xa11y mcp`.

Apache-2.0.
