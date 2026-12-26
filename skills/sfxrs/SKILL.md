---
name: sfxrs
description: Generate, inspect, and vary retro game sound effects with the sfxrs command-line tool. Use when a user requests a short synthesized sound effect or needs an existing sfxrs project rendered as WAV.
---

# sfxrs sound effects

Use the `sfxrs` command-line program to create WAV sound effects. It runs without an audio device.

## Find the executable

1. Check whether `sfxrs-cli` or `sfxrs` is available on `PATH` by running its `--version` command. Prefer `sfxrs-cli` for a standalone console binary.
2. If this skill was installed from a platform release archive, use the bundled executable at `bin/sfxrs-cli` (on Windows, `bin/sfxrs-cli.exe`). Run its `--version` command before using it.
3. If no bundled executable or PATH command is available and this repository is present, build with `cargo build --release --no-default-features --features cli --bin sfxrs-cli`, then use `target/release/sfxrs-cli` (on Windows, `target/release/sfxrs-cli.exe`).
4. If no executable is available, tell the user that the CLI must be installed or built; do not claim that a file was created.

## Commands

List the available preset IDs:

```sh
sfxrs preset list
```

Render a preset. Pick the closest category based on the requested action and mood:

```sh
sfxrs render --preset pickup-coin --seed 42 --output assets/audio/coin.wav
```

Preset IDs: `pickup-coin`, `laser-shoot`, `explosion`, `powerup`, `hit-hurt`, `jump`, `blip-select`.

Create a randomized sound or a small variation of a saved project:

```sh
sfxrs render --random --seed 42 --output assets/audio/texture.wav --save-project assets/audio/texture.json
sfxrs render --mutate assets/audio/texture.json --seed 43 --output assets/audio/texture-variant.wav
```

Render an existing project, optionally overriding its export settings:

```sh
sfxrs render --project assets/audio/texture.json --sample-rate 44100 --bit-depth 16 --output assets/audio/texture.wav
sfxrs project show assets/audio/texture.json
```

Supported sample rates are `8000`, `11025`, `16000`, `22050`, `24000`, `32000`, `44100`, and `48000`. Supported PCM bit depths are `8`, `16`, and `24`.

## Workflow

1. Choose an output path that matches the user's project layout. Check whether it already exists before writing; avoid overwriting user data unless the user asked to replace it.
2. Use a seed when reproducibility matters. A seed reproduces generated parameters within the same sfxrs version.
3. Run one render command. For an existing project, use `--project`; for a variation use `--mutate`; for a new sound use `--preset` or `--random`.
4. Confirm the command succeeded and the output file exists. If practical, inspect the WAV metadata with an available local tool.
5. Report the output path, chosen preset or source project, seed if used, and export format. Do not describe the sound as auditioned unless it was actually played or analyzed.

Each `render` command requires exactly one of `--project`, `--preset`, `--random`, or `--mutate`. Errors are printed to stderr and return a nonzero exit code.
