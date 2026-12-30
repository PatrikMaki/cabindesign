# cabindesign

A 3d and 2d tool to design a cabin. also with mcp top be able to use with ai like claude, chatgpt, gemini, or local llm. can calculate the area of the cabin and initiallu should support finnish regulations.

## Status

The first version works on the desktop (Bevy + egui), in Finnish and English:

- a 2D plan and a 3D view of the same cabin, side by side
- walls, doors, windows, partitions, a sleeping loft, gable and shed roofs
- furnishing: sofa, chairs, tables, bed, mattress, cabinets, stair chest, tatami platform and more
- floor area and volume as you draw, and findings from the Finnish rules
- undo, project files (JSON) and an automatic copy of the work in hand

Not made yet: the MCP server, terraces, the plot, drawings for print.

## Use

```sh
cargo run --release              # opens the last work, or an example cabin
cargo run --release -- --help    # options
./test.sh                        # formatting, lints and tests
```

On the plan: click to choose, drag to move, `R` turns, `Delete` removes, `Cmd/Ctrl+Z` undoes,
`Cmd/Ctrl+D` copies, `Cmd/Ctrl+S` saves. In 3D: drag to go round, right-drag to move, scroll to zoom.

## The rules

`crates/cabin-core/src/rules.rs` has the rules and their sources. The limits (30 m², 120 m³, no
cooking stove) are from the Building Act (751/2023); the loft rules follow Helsinki's guide, and
other municipalities may read them otherwise. The volume includes the floor and roof structures,
the careful reading. **The program does not give legal advice: always ask the municipality's
building control.**

## Code

- `crates/cabin-core`: the model, commands with undo, measurements, rules and 3D shapes; no UI.
- `crates/cabin-app`: the desktop program.
