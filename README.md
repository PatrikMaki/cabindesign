# Cabindesign

Design a small cabin in 2D and 3D, on your own or with an AI. It works out the floor area and
volume as you draw, and tells what the Finnish rules for small buildings say about the design.

*Suunnittele pieni mökki 2D:nä ja 3D:nä, itse tai tekoälyn kanssa. Ohjelma on suomeksi ja
englanniksi, laskee kerrosalan ja tilavuuden ja kertoo, mitä Suomen säännöt sanovat.*

![The plan and the 3D view of a cabin with a sleeping loft](docs/screenshot.png)

## Status

The first version works on the desktop (Bevy + egui), in Finnish and English:

- a 2D plan and a 3D view of the same cabin, side by side
- walking inside with W A S D and the mouse, up to the loft too, with the headroom at each spot
- walls, doors, windows, partitions, a sleeping loft, gable and shed roofs
- furnishing: sofa, chairs, tables, bed, mattress, cabinets, stair chest, tatami platform and more
- floor area and volume as you draw, and findings from the Finnish rules
- undo, project files (JSON) and an automatic copy of the work in hand
- an MCP server, a local HTTP API and a command line, for AIs and other programs

What comes next is in [TODO.md](TODO.md).

## In the browser

<https://patrikmaki.github.io/cabindesign/> is the same program with nothing to install. It needs a
computer with a mouse and downloads about 9 MB the first time. Cabins are saved in that browser only,
so download the important ones: File > Download as a file. The installed program opens the same
files. The AI tools below need the installed program.
[docs/hosting.md](docs/hosting.md) tells how to put the page on a server of your own.

## Install

Packages for Mac, Windows and Linux are under
[Releases](https://github.com/PatrikMaki/cabindesign/releases). Nobody has paid for signing them,
so the system warns the first time:

- Mac: try to open it once, then allow it in System Settings > Privacy & Security > Open Anyway.
- Windows: More info > Run anyway.

It has been used on a Mac so far; tell in an issue how it does elsewhere.

To build it yourself you need [Rust](https://rustup.rs) 1.89 or later, and on Debian or Ubuntu
`sudo apt install libudev-dev libwayland-dev libxkbcommon-dev`.

## Use

```sh
cargo run --release              # opens the last work, or an example cabin
cargo run --release -- --help    # options
./test.sh                        # formatting, lints and tests
```

On the plan: click to choose, drag to move, `R` turns, `Delete` removes, `Cmd/Ctrl+Z` undoes,
`Cmd/Ctrl+D` copies, `Cmd/Ctrl+S` saves. In 3D: drag to go round, right-drag to move, scroll to zoom.

## Use with an AI

`cabin` (`crates/cabin-tools`) has the same tools behind three doors. They work on the saved
cabins in `~/Documents/Cabindesign`, so save a cabin in the app first. While it is open there, the
changes show within about a second, and undo in the app takes them back. If you have unsaved
changes, the app asks which version to keep.

```sh
cargo install --path crates/cabin-tools      # puts `cabin` in ~/.cargo/bin

# MCP. Claude Code finds it by itself in this folder (.mcp.json); elsewhere:
claude mcp add --scope user cabindesign -- cabin mcp

# HTTP, for programs on this computer only; the description is at /openapi.json
cabin http --port 7878
curl -H 'Content-Type: application/json' -d '{"cabin":"Mökki"}' localhost:7878/tools/get_cabin

# Command line
cabin help
cabin create_cabin cabin=Mökki from=example
cabin add_furniture cabin=Mökki kind=chair x=4000 y=1500
cabin undo cabin=Mökki
```

Other MCP programs that start local servers take the command `cabin` with the argument `mcp`.
Services that run in the cloud, such as ChatGPT in the browser, cannot reach it: it stays on this
computer.

## The rules

`crates/cabin-core/src/rules.rs` has the rules and their sources. The limits (30 m², 120 m³, no
cooking stove) are from the Building Act (751/2023); the loft rules follow Helsinki's guide, and
other municipalities may read them otherwise. The volume includes the floor and roof structures,
the careful reading. **The program does not give legal advice: always ask the municipality's
building control.**

`crates/cabin-core/src/guide.rs` explains the rules in plain words, each with its source. The app
shows them under "The rules and their sources", and the tools as `rules_guide`.

## Code

- `crates/cabin-core`: the model, commands with undo, measurements, rules and 3D shapes; no UI.
- `crates/cabin-app`: the program, for the desktop and the browser. `web/index.html` is its page, and
  `scripts/web.sh` builds it.
- `crates/cabin-tools`: `cabin`, the tools over MCP, HTTP and the command line.

## Licence

Copyright (C) 2026 Patrik Mäki

This program is free software: you can redistribute it and/or modify it under the terms of the GNU
General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. It comes with no warranty. See [LICENSE](LICENSE).
