# VAY Engine 1.1 user guide

## Install or run the editor

On 64-bit Windows, extract the installer archive and run VAY-Engine-1.1.0-Setup.exe. It installs for the current user. The Start menu contains the editor, this guide and a shortcut to the writable workspace under `%LOCALAPPDATA%\VAY Engine\Workspace`. Use the Start menu shortcut to keep your files together. Uninstalling leaves the workspace intact.

For portable use, extract the editor to a writable folder and launch `vay-engine.exe` from that folder. For a standalone game, extract its entire archive and run `vay-player.exe`. Keep its filename, game.json and companion sprites together. Only open games and scripts you trust. The Windows builds are unsigned.

The editor needs a graphics adapter supported by wgpu. Audio is optional. If the window fails to open, update your graphics driver and start the executable from PowerShell to see startup errors. For an installation check without graphics or sound, use `./vay-engine.exe --self-test`.

## Terminal engraving

Launch the editor from a UTF-8 terminal at least 68 columns wide to see the VAY banner. In Windows Terminal, run `.\vay-engine.exe --banner` from the editor folder to print it and exit. On Linux use `./vay-engine --banner`. Set `NO_COLOR` for plain text, or use `--no-banner` to launch the editor without printing it. Redirected output from `--banner` contains plain text. Exports, self-tests and game players skip the startup banner.

For a shell-only version, run `bash scripts/vay.sh` from the source directory. It uses ANSI palette colors 173 and 73.

The same lettering appears on the launcher. Hover over the VAY icon in an open project to see it again.

## Build a two-scene game

1. Choose **Blank 2D**. Open **Scene settings and HUD** and name the first scene. Add a player, a pickup and an exit. Drag them apart. Choose **Play** and move with the arrow keys. Collect the pickup and reach the exit. Choose **Stop** to return to editing.
2. Use **Duplicate** on the scene bar. Rename the copy and move the pickup or add hazards. **+ Scene** adds an empty scene instead. Use **Earlier** and **Later** to change the selected scene's order.
3. Click the scene selector to return to scene 01. Play from there to test the full sequence. Each nonfinal scene needs an exit. Reaching an exit with every pickup advances after 0.75 seconds of active simulation. At the last exit, the completion screen remains visible. R restarts the current scene.
4. Open **Projects & export**. Save a named snapshot, then choose **Export player**. The exported player starts at scene 01 even if you were editing a different scene. Test the exported folder before sharing it.

Each builder project supports 16 ordered scenes. Playback resets the timer, collected items, script state and points at each transition. Stop returns to the scene currently being played. Switching scenes clears selection and scene undo history. **Remove** requires confirmation and cannot be undone. Save a named snapshot before removing a scene. Keep at least one scene.

Drop Lab and Signal Run are independent, single-scene templates. They cannot be inserted in a builder sequence.

## Autosave and recovery

While a project is open, the editor checks for changes every 20 seconds, when switching projects, and on normal exit. It saves changed project data under `.vay-recovery/` and retains the latest eight copies across the working directory. It writes a temporary file before renaming it. Incomplete writes are not shown.

After a crash, restart in the same workspace and choose **Recover unsaved work** on the launcher or in **Projects & export**. Choose a recent copy and save it under a new name. If recovery is missing, verify your working directory and check for a recovery error in the toolbar. Changes since the last successful write, unapplied inspector or script drafts and live game progress cannot be restored. External PNGs are referenced by name. Back up the workspace, including `sprites/`, separately.

## Custom gameplay in the builder

Open **Lua rules**. The editor loads a saved script as inactive. Inspect it before pressing **Apply & restart**, close the rules window, then play. Only applied code goes into snapshots and exports. Exported games execute saved rules automatically. The same script governs every scene, with fresh state at each restart and transition.

```lua
local bonus = 0
return function(event, t, dt, x, y, left)
    if event == "collect" then
        bonus = bonus + 1
        return { points = 25 }
    elseif event == "update" then
        return { speed = 5 + 0.25 * bonus, jump = 11 }
    elseif event == "win" then
        return { points = 100 }
    end
end
```

Events are start, update, collect, loss and win. Times are in seconds. X and Y are the player's position in board units, and left counts uncollected pickups. The update handler can return speed from 0 to 10 and jump from 1 to 16. Omit a field to keep the scene value. Jump applies only when gravity is enabled. Other events can award up to 10,000 points each. Text labels support `{points}` for script points and `{scene}` for the one-based scene number. The built-in `{score}` counts pickups.

Scripts have access to Lua math and the callback interface. They cannot directly create or delete objects through this API. The code limit is 16 KiB, with 1 MiB of Lua memory and 25,000 instructions per call. Runtime errors disable the script and restore built-in movement. Still treat scripts as trusted code.

## Make a game from a blank scene

1. Add a **Player**, **Pickup** and **Exit** in the left panel. Drag them to separate locations. Hold Shift while dragging to snap to quarter units. Select an object to change its name, size, position or color.
2. Click **Scene settings and HUD**. Gravity at zero gives top-down controls. For a platformer, add a wide **Block** under the player and raise gravity. Use **Hazard** for dangers and **Art** for scenery. Set width above 16 to scroll horizontally. **View** pans the editor. **Follow player** tracks the player in play mode.
3. Add HUD text. Use `{score}`, `{total}` and `{time}` to insert live values. The X and Y sliders position the text relative to the viewport. Labels stay on screen when the camera moves.
4. Click **Play**. Move with WASD or the arrow keys. Space jumps in platform mode. Collect every pickup and enter the exit. Without an exit, the scene remains a sandbox. **Stop** restores the authored level. Press R to retry.
5. Save a snapshot at any stage. Play and export require one player inside the level and clear of solid blocks. Copy the full exported folder.

### Object relationships

- The **Parent** menu preserves world position. X and Y then edit offsets from the parent. Children inherit translation only. Deleting a parent detaches its children in place. The player stays at the root.
- Four named layers control player interactions with objects. The player and target must each accept the other's layer. Uncheck the hazard layer on the player to walk through hazards. Blocks attached to the player do not block its own movement.
- F1 applies a local PNG to the selected object using the first frame of a strip. F2 stores an independent object prefab without its parent or children. The F3 animation tool remains specific to Drop Lab.
- The builder supports up to 256 objects, 16 text labels and 64 undo entries, with redo until the next edit or scene switch. It uses axis-aligned boxes and built-in roles. Use the builder callbacks above to customize movement and scoring.

### Copper Crossing

Collect five copper rings and reach the violet gate. Jump before each red barrier. The visor follows the player as a child object. Open **Scene settings and HUD** to inspect the counter, timer and follow camera. The game and blank projects use the same editor and player.


## Projects and export

At launch, choose a template or filter saved projects by name. The most recently modified snapshots appear first. During editing, open **Projects & export** in the toolbar. Select a template or reopen a saved snapshot. Confirming **Replace** discards the current workspace, including unsaved edits. Save first to keep your changes.

- **Save snapshot** writes a named JSON file under `projects/`. Names accept 1–48 ASCII letters, digits, hyphens and underscores. Use a new name for each revision. Existing files are preserved.
- **Export player** creates `dist/<name>/` for the current operating system. Copy the entire directory, including `game.json` and any sprites. Keep the name `vay-player.exe` on Windows or `vay-player` on Linux. The player reads its data beside the executable and hides authoring controls.
- Both commands capture the level design. Scores, active balls and game progress reset at launch. Snapshots reference local sprite files by name. Export copies the selected PNGs, and fails if they are missing or invalid.
- The editor resolves paths relative to its working directory. Start it in a writable folder. The Drop Lab sidebar's **Save scene** is a separate quick save that overwrites `scene.local.json`.

## Editor workspace

Open a project and choose **Edit pegs** or **Edit level**. Drag the panel boundaries to resize the scene list, viewport and inspector. Select an object on the left to inspect its name, transform and type-specific components on the right. Signal Run validates role changes immediately and keeps the pilot role fixed. Drop Lab requires **Apply** for inspector changes.

The bottom shelf is available in both editors. Click a tab again to collapse it.

| Default key | Panel | Use |
| --- | --- | --- |
| F1 | Assets | Drop local PNG files onto the open editor. Assign thumbnails to the ball, peg or terrain. Existing files are never overwritten. |
| F2 | Prefabs | Select a peg or non-pilot actor, enter a unique name and save. Click a saved prefab to place an independent copy in a free position. Undo removes the placement. |
| F3 | Animator | Capture the current sprite timeline and speed for each Drop Lab state. |
| F4 | Performance | View the last 120 frame intervals, average FPS, CPU time when available, object count and particles. The graph requests continuous redraws. It measures editor frames, including idle gaps. |
| F5 | Keys | Assign F1 through F8 to the five panels. Reusing a key swaps assignments. Click **Save keys** to persist the layout shortcuts. |

Prefab definitions live in `prefabs/` and bindings in `vay-editor.local.json` in the working directory. Both stay local. Snapshots include placed objects, independently of the prefab file. The editor does not propagate subsequent changes to copies. Keep a working directory per project if you want separate asset libraries.

### Drop Lab animation states

1. Open **Animator** and **Edit timeline**. Choose an animated strip, set its in and out frames, playback speed and ping-pong mode.
2. Capture the timeline into **Idle**, **Falling** or **Scoring**. Each state uses the existing sprite assignments. For visible idle and scoring effects, assign an animated strip to pegs.
3. Close the sprite browser. A drop triggers Falling. A score takes priority for 0.45 seconds, then playback returns to Falling if a ball remains, or Idle otherwise. Each transition restarts the captured range. Empty states use the default timeline.

Animation settings travel with scenes, snapshots and exported players. The shelf and key bindings are editor-only.

## Signal Run

Move the teal ring with WASD or arrow keys. Collect every gold diamond while avoiding red patrols. The timer starts with the first movement. Press R to retry.

Choose **Edit level** to freeze play. Select an object on the board or in the scene list, then click empty space to move it. Adjust the coordinates or radius, add gold beacons, red patrols and decorative stars, or delete an object. Undo restores recent edits. Every level needs one pilot and at least one beacon. The editor validates starting positions. Playtest custom levels to check that they are winnable.

### Terrain and light

In **Edit level**, pick **Wall**, **Trail** or **Erase** and click or drag over the 16 × 9 grid. Undo restores one tile per step. Walls block the pilot and cast shadows from the moving pilot light. Trails mark the floor without blocking movement. Adjust **Light** to set its radius in board units or use zero to turn it off. The editor rejects walls on object starts and patrol paths. A custom layout can still isolate a beacon.

**Select** returns to object editing. The scene list groups objects by role. Choosing an object also switches back to Select. Older project files without a map open with an empty floor.

### Tile textures and lighting

In **Edit level**, open **Tile textures** and refresh after adding PNGs under `sprites/`. Choose separate artwork for floors, walls and trails. The editor uses the first frame of each strip. Missing files use the standard appearance in the editor and block export until fixed. The player bundle includes the PNGs you selected.

**Light** controls the pilot lamp. **Glows** controls up to 12 additional lights in object order. Moving patrols emit red light and beacons emit amber until collected. Walls block all these lights. Set either radius to zero to disable that group.

### Signal Run gameplay rules

Choose **Lua rules → Example → Apply & restart**, then close the rules window and move the pilot. Each collected beacon awards a larger bonus. A restart clears callback state. Reopened snapshots keep code inactive until you apply it. The standalone player automatically runs the saved rules. Only run trusted projects and bundles.

The script returns a function of `event, t, dt, x, y, left`. It receives elapsed seconds, step duration, pilot coordinates and the number of remaining beacons. It can keep state in local variables. Return nil to use the defaults.

| Event | Optional result |
| --- | --- |
| update | A table with speed (0–10 board units per second) and patrol (0–2 times normal speed). Defaults are 4.5 and 1. |
| start, collect, win, loss | A table with points (0–10,000 per event). |

The environment provides math and Lua language constructs. Source is limited to 16 KiB. The runtime has a 1 MiB Lua memory limit and a 25,000-instruction budget per call. Invalid drafts leave previously applied rules intact. Runtime failures disable the callback and restore default controls. Only applied source is saved and exported. Patrol speed is specific to Signal Run. The builder uses jump instead.

## Drop Lab effects and scripting

- **Finish particles** controls burst count, speed, lifetime, gravity, arc, size and color. Preview emits a burst near the center finish lane. At most 4,096 particles are alive at once.
- **Audio mixer** sets master, drop and score volume. Test buttons play the individual channels when an audio device is available and sound is enabled.
- **Launch script** can create a local copy of the built-in script. Enable **Watch local file** and edit `launch.local.lua` in the working directory. Use trusted scripts only. The editor checks for changes twice per second. A failed update keeps the previous curve. Turning off watching retains that curve. **Use built-in script** clears it.

Return a pure function of horizontal position, for example:

```lua
return function(x)
    return 2 * math.sin(x)
end
```

Local scripts have access to math and run with resource limits. The editor evaluates 257 evenly spaced positions over the board, clamps speed to ±12 and interpolates between samples. Sharp changes can be smoothed. Saved scenes, snapshots and exported players carry the sampled curve and effects settings. The script source stays local and watching is disabled on load.

## Drop Lab controls

| Control | Effect |
| --- | --- |
| Click in Play | Drop at the pointer's horizontal position |
| Space / R | Pause or resume / clear the round |
| Edit pegs | Freeze play. Select or drag a peg, click free space to add one, or use Delete in the inspector. Each committed change clears the round. |
| Undo / Redo | In edit mode, step through 64 peg edits. Loading or restoring a board clears history. |
| Camera / Fit | Zoom up to 4×, right-drag to pan, or fit the full board. Zoom affects the view only. |
| Gravity / Bounce | Change acceleration live or restart with new restitution |
| Save scene / Load | Overwrite or read scene.local.json in the working directory |
| Restore factory board | Restore embedded settings and geometry in memory |

## Scene editor

Choose **Edit pegs** to open the scene panel on the right. Expand **Pegs** to select an object by name. **Focus** centers the camera as far as the board edges allow. The hierarchy currently lists the board’s static pegs and shows a read-only count of runtime balls.

1. Choose a peg in the list or on the board. Rename it, adjust X and Y, set the clockwise angle or scale from 0.5× to 2×. The outline previews the transform. Red marks an invalid placement.
2. Choose **Apply** to commit or **Revert** to discard. Apply before changing selection, dragging, leaving edit mode or saving. **Snap** rounds coordinates to quarter units. A completed drag counts as one undo step.
3. **Duplicate** places a copy on a nearby free spot along the same row or column. **Delete** removes the selection. Both operations support undo and redo.
4. Choose **Play** and drop a ball. Scale changes both the sprite and its circular physics collider. Rotation changes the sprite only. Use an asymmetric sprite to see the angle clearly.

Old coordinate pairs still load. New saves use objects with position, degrees, scale and name. The Rust field `Scene.pegs` now holds `Vec<Peg>`. Construct a default peg with `Peg::new(position)`. Keep a copy of older saves if you plan to use an older editor.

## Animation timeline

In **Browse sprites**, select an animated strip. Click a frame to pause and inspect it. Drag **In** and **Out** to trim the range, toggle **Ping-pong** to reverse at each end, or use **Full** to clear the trim. The ball and peg share the same playback range, clamped to their individual strip lengths. The range and playback mode are included in snapshots and exports.

## Sprite browser

Open **Browse sprites** to preview the 12-frame Orbit animation. Assign it to pegs to see the entire board animate, then switch the pegs back to Jade. The shared clock runs at 1–30 FPS. Pause animation and use Step for frame inspection. The preview can advance while physics is paused.

1. Put a PNG in the working directory's `sprites/` folder. Use a square for a still image or a single horizontal row of equal square frames. For example, a 768 × 64 image plays as 12 frames.
2. Click **Refresh**, select the thumbnail or name from the list, then choose **Use for balls** or **Use for pegs**.
3. Save the scene to store filenames and playback speed. A missing file falls back to a built-in sprite. Restore the file and refresh to reconnect it.

The browser reads the first 32 PNG files in filename order. Each image can contain up to 64 frames within 2048 × 512 pixels and 4 MiB. Use trusted local artwork. Local sprites are ignored by Git. The export command bundles referenced PNGs in a sibling sprites folder.
