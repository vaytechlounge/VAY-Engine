<img src="docs/terminal.png" width="320" alt="VAY in copper and teal terminal blocks">

# VAY Engine

VAY Engine is an open-source Rust game engine from VAY Studios. Build and export **2D games** in the stable editor, or try the **experimental 3D viewport** alongside the 2D workspace in the preview build.

[User guide](docs/Guide.md) · [Roadmap](#roadmap) · [Discussions](https://github.com/vaytechlounge/VAY-Engine/discussions) · [Discord](https://discord.gg/5cuchxRfgN) · [Contribute](CONTRIBUTING.md)

## Choose a build

| Build | What you can do |
| --- | --- |
| [Stable 1.1.0](https://github.com/vaytechlounge/VAY-Engine/releases/tag/v1.1.0) · Windows installer or portable | Create 2D scenes, script gameplay in Lua, simulate physics with Rapier and export standalone games. |
| [Preview 1.2.0-alpha.1](https://github.com/vaytechlounge/VAY-Engine/releases/tag/v1.2.0-alpha.1) · Windows portable | Switch between 2D and 3D in one editor. Orbit, pan, zoom, pick objects and edit their position, rotation and scale. |
| [Preview branch](https://github.com/vaytechlounge/VAY-Engine/tree/experimental/3d-viewport) · Build from source | Also try **Frame selected** and **Reset camera** from [PR #7](https://github.com/vaytechlounge/VAY-Engine/pull/7). These controls arrived after alpha.1. |

Windows builds are unsigned. Extract the preview into a fresh folder. **3D edits last only for the current session.** Saving, model import, physics and game export are currently unavailable in 3D.

## Explore the 3D preview

**On the preview branch** you can [play Copper Hop](docs/Preview.md#copper-hop), move the finish pad, adjust the sunlight and save a course for your next session. These changes are newer than the downloadable alpha. Run the editor from this branch to try them.

![Two overlapping cubes and a sphere on a plane, captured from the 3D render target](https://raw.githubusercontent.com/vaytechlounge/VAY-Engine/v1.2.0-alpha.1/docs/viewport.png)

Choose **3D Preview** in the launcher. Click the overlapping cubes, move the front cube aside and select the one behind it. Drag to orbit, right drag to pan and scroll to zoom. Switch back to **2D** to return to your project.

The [3D viewport](https://github.com/vaytechlounge/VAY-Engine/blob/experimental/3d-viewport/src/viewport.rs) shares the editor’s wgpu device and queue. It draws into its own color and depth textures. The existing 2D renderer stays independent.

**Help test it.** Try the [alpha walkthrough](https://github.com/vaytechlounge/VAY-Engine/blob/v1.2.0-alpha.1/docs/Preview.md) or [latest branch checklist](https://github.com/vaytechlounge/VAY-Engine/blob/experimental/3d-viewport/docs/Preview.md). We especially need [reports from physical monitors with different scaling](https://github.com/vaytechlounge/VAY-Engine/issues/4). Include the build, OS, GPU and scaling on each display.

## Build a 2D game

![Copper Crossing in the VAY scene editor, rendered headlessly](docs/editor.png)

**Try it in five minutes.** Open Copper Crossing, press Play and collect the pickups. Stop, move a hazard and play again. Use Projects & export to save a snapshot or export a standalone player. Only open trusted projects and scripts.

Run `bash scripts/vay.sh` or `cargo run --locked -- --banner` for the [source engraving](src/main.rs) without opening the editor. The launcher and toolbar logo use the same block lettering.

### Example projects

[User guide](docs/Guide.md) covers installation, recovery, scene creation, collision settings, Lua callbacks, keyboard controls and game export.

| Entry point | Use |
| --- | --- |
| Blank 2D | Build a top-down game or platformer with up to 16 linked scenes. |
| Copper Crossing | Inspect a side-scrolling game with a follow camera, HUD and parented artwork. |
| Drop Lab | Edit a Rapier pegboard with animated sprites, sound and finish effects. |
| Signal Run | Paint terrain and change a timed collection game with Lua. |

## Windows builds

On pushes to main, [Engine checks](https://github.com/vaytechlounge/VAY-Engine/actions/workflows/ci.yml) builds optimized x64 binaries and retains the installer, portable editor and two standalone games for 14 days. These builds are unsigned. The installer is per-user. The portable editor writes to the working directory.

## Run on Windows

Install stable Rust with the MSVC toolchain and Visual Studio Build Tools with Desktop development with C++. Use a recent graphics driver. The default checkout runs the stable 2D editor. In PowerShell, run the following commands.

```powershell
git clone https://github.com/vaytechlounge/VAY-Engine.git
Set-Location VAY-Engine
cargo run --locked
```

For the latest 3D controls, run `git switch experimental/3d-viewport` in the cloned repository, then `cargo run --locked`. Use `git switch main` to return to 2D development.

On Debian or Ubuntu install build-essential, pkg-config and libasound2-dev alongside Rust. Run from a graphical session with a wgpu-compatible adapter. Audio is optional at runtime.

## Packaging and tests

From the repository root in PowerShell with Rust and Inno Setup 6 installed, use a fresh output directory for sample exports.

```powershell
cargo fmt --check
cargo test --locked
cargo build --release --locked
./target/release/vay-engine.exe --self-test
./scripts/package.ps1
./target/release/vay-engine.exe --export-sample dist
./target/release/vay-engine.exe --export-copper dist
./dist/SignalRun/vay-player.exe --check-game
./dist/CopperCrossing/vay-player.exe --check-game
```

The installer definition is in [packaging/VAY.iss](packaging/VAY.iss). The release workflow installs into a temporary directory, verifies the guide, runs the installed self-test and checks uninstallation. The self-test checks the template, logo, headless launcher drawing and scripted launch. The player check loads game data without a display. Neither replaces a desktop graphics and audio test.

Version 1 reads v0.9 single-scene builder projects as one-scene sequences. New project files can reference code and multiple scenes. Keep old backups when switching editor versions. The maximum serialized project size is 8 MiB.

## License and community

The engine and original examples use the [MIT license](LICENSE). See [VAY branding](BRANDING.md) for the logo and [third-party notices](THIRD_PARTY.txt) for Windows dependencies. Include the relevant notices with exported players. Report sensitive issues through the [security policy](SECURITY.md).

New to Rust? Try a tutorial, reproduce an editor issue or show us your first level in [Discussions](https://github.com/vaytechlounge/VAY-Engine/discussions).

### Crediting VAY Engine

If you publish a game or project made with VAY Engine, please include this line in your credits, About screen or README so others can find the source and examples.

> Made with VAY Engine by VAY Studios · [github.com/vaytechlounge/VAY-Engine](https://github.com/vaytechlounge/VAY-Engine)

This public credit and link are optional. When distributing copies or substantial portions of the engine, including an exported player that contains engine code, include the copyright and permission notices from [LICENSE](LICENSE). A public credit alone does not satisfy that requirement.

## Architecture

- [Scene sequencing](src/builder/sequence.rs) maintains the ordered campaign while editing one active scene. [Recovery](src/recovery.rs) commits changed snapshots using same-directory renames.

- [Reusable objects](src/objects.rs) store a name, position, circular bounds and game-specific behavior. [Signal Run](src/signal.rs) uses these objects for its level and separate live state. [Project storage](src/project.rs) validates templates, snapshots and player bundles.

- [Simulation](src/lib.rs) owns a hecs world. Static discs have geometry. Moving discs also have a Rapier body handle and lifetime. The fixed 120 Hz loop caps elapsed time at 100 ms, limits active balls to 32 and removes stalled balls after 12 seconds.
- [Desktop application](src/main.rs) uses egui through eframe's wgpu backend. The [graphics module](src/graphics.rs) maps clicks through the camera and draws cached textures. The example draws shaded sprites, contact-style shadows and finish particles, scores exits and synthesizes tones with rodio. World coordinates span 16 by 9 units with Y increasing downwards.
- [Launch script](assets/launch.lua) returns a function from drop position to horizontal speed. Only embed trusted project scripts. The host clamps speed to 12 units per second in either direction.
- [Board](assets/board.json) stores gravity, bounce and up to 256 pegs. The loader rejects malformed settings and overlapping placements before replacing the running scene.

Run `cargo fmt --check`, `cargo test --locked` and `cargo build --locked` before merging. Tests exercise the simulation, scripting, scoring and headless editor geometry. Windows CI checks optimized packaging. Check GPU presentation, audio and the release build on a desktop.

## Roadmap

These milestones describe the proposed order of work. Dates and scope may change with testing and contributor feedback.

| Milestone | Goal | How we’ll check it |
| --- | --- | --- |
| 1.2 · Editor reliability | Refine camera controls, picking and 2D undo. | Move the window between monitors at 100% and 150% scaling, resize the panel and select both cubes. Verify existing 2D projects still open, play and export. |
| 1.3 · Editable 3D scenes | Add persistent object IDs, scene saving and transform undo. | Save a scene, reopen it, move one object and undo without affecting its neighbors. |
| 1.4 · Desktop testing | Expand project templates, test desktop builds and evaluate Steam distribution. | Build and export a 2D game from a clean installation. Check software eligibility before committing to Steam. |
| 1.5 · glTF import | Preserve mesh instances and parent transforms. | Load two instances of one mesh under different parents. Pick the nearer one, frame it and undo a move without changing the other. |
| 1.6 · Replayable courses | Copper Hop now saves one goal and lighting setup. Next, support named courses. | Save two courses, restart the editor and play each independently. |
| 1.7 · Editable obstacles | Add movable box obstacles with a matching collision preview and Undo. | Move a wall, verify the new collision, then undo and replay the original route. |
| 1.8 · Portable 3D projects | Bundle a course and its local assets. | Move the folder to a second computer and reopen it offline. |
| 2.0 · Standalone 3D games | Export a playable course without the editor. | Run on a clean machine with no project directory or Rust toolchain. |

### Contribute

Start with a [good first issue](https://github.com/vaytechlounge/VAY-Engine/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22good%20first%20issue%22) or [review the viewport](https://github.com/vaytechlounge/VAY-Engine/pull/6). Target `experimental/3d-viewport` for 3D changes. See the [contribution guide](CONTRIBUTING.md) for local checks.

## Contributors

[Abdur Rahman Ohi (@ohi07)](https://github.com/ohi07) started VAY Engine and maintains it with the help of the [project’s contributors](https://github.com/vaytechlounge/VAY-Engine/graphs/contributors).

**[Rashed (@rashed4t4y)](https://github.com/rashed4t4y)** helped build the 3D preview, from [camera controls](https://github.com/vaytechlounge/VAY-Engine/pull/7) and [independent edits to shared mesh instances](https://github.com/vaytechlounge/VAY-Engine/pull/9) to [nested transforms](https://github.com/vaytechlounge/VAY-Engine/pull/10) [opening local GLB files](https://github.com/vaytechlounge/VAY-Engine/pull/11) and [Copper Hop](https://github.com/vaytechlounge/VAY-Engine/pull/13). His tests and walkthroughs show how to verify that a failed import leaves your edits, selection and Undo history intact.

Thanks to [@ansh1325](https://github.com/orgs/community/discussions/216564#discussioncomment-20796290) for the rendering advice and [@AbuSufian777](https://github.com/orgs/community/discussions/216564#discussioncomment-20798689) for the display scaling guidance.

Commercial VAY Studios games remain separate from the engine.
