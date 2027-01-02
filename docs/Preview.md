# VAY Engine 1.2.0-alpha.1 testing guide

![Default scene captured from the 3D render target](viewport.png)

This experimental tab runs beside the existing 2D workspace. Each built-in scene has its own edits, camera and undo history. The renderer transforms triangles and computes flat lighting on the CPU. A separate wgpu pass handles rasterization and depth testing.

## Try it

For these checks, build the current preview branch on Windows, Linux or macOS with `cargo run --locked` from a writable checkout. Follow the README prerequisites. The published alpha predates the glTF example. Keep stable projects backed up.

1. Select **3D Preview** at the top of the launcher. Left drag to orbit, right drag to pan and scroll to zoom.
2. Click where the two cubes overlap. Check that Copper is selected. Move it aside with Position X and click the newly exposed teal cube. Rotate it and change its scale.
3. Move the sphere out of view. Select **Sphere** in the inspector and click **Frame selected**. The camera centers on the sphere and adjusts the zoom while keeping the orbit angle. For a large object in a narrow panel, widen the viewport if you reach the zoom limit.
4. Resize the inspector and window. Move between displays with different scaling if available. Check the sphere stays round and clicking near its edge selects it accurately.
5. Orbit, pan and zoom, then click **Reset camera**. The opening view should return. Check that the sphere is still selected and the edited transforms are unchanged.
6. Switch back to **2D**, open Copper Crossing and play it. Switch tabs again. Edits should persist across tab switches. **Reset scene and camera** restores the active sample and clears its history. It leaves saved snapshots alone.

Here is the 700 × 420 preview after moving Teal to X = 8 and choosing **Frame selected**. The camera follows the selection once. You can still orbit and pan freely.

![Teal centered in the viewport with its edited X position visible in the inspector](viewport-frame-selected.png)

## One mesh, two instances

![Copper selected in front of Teal in the glTF preview](instances.png)

These two checks come from [Abdur Rahman Ohi’s 3D roadmap](https://github.com/vaytechlounge/VAY-Engine/blob/1b15e93b3130ac3e62920ca1b3cfed74b925057b/README.md#roadmap).

> Save a scene, reopen it, move one object and undo without affecting its neighbors.
>
> Load two instances of one mesh under different parents. Pick the nearer one, frame it and undo a move without changing the other.

Open **3D Preview** and select **glTF instances**. The editor reads [instances.glb](instances.glb) from the executable. Two child nodes share one 80-triangle crystal. Each parent translates, rotates and scales its child. Colors are editor tints. A glTF viewer may show both crystals in the same color.

1. Click the overlap at the center of the viewport. **Copper** (node 3) should win over **Teal** (node 1). Click **Frame selected**. Copper should fit the view. Choose **Reset camera** to see the overlap again.
2. Drag Copper’s local **Position X** from 0.25 to about 4 in one motion. Click the same spot. Teal should be selected and its local X should still be −0.25.
3. With Teal selected, click **Undo** once. Copper should return to the overlap. **Redo** should move only Copper. Each sample keeps its own last 64 transform edits.
4. Choose **Save**, restart the editor, select **glTF instances** and click **Reopen**. Check that the selection and local transforms return. Move one instance, undo and check its neighbor again.

**Save** replaces one snapshot per sample in the working directory under `.vay-preview/` (`primitives.json`, `instances.json` or `nested.json`). **Reopen** replaces unsaved edits in that sample and starts with its default camera and an empty history. A failed load leaves the active scene intact. Closing the editor loses unsaved edits.

## Nested parent transforms

[Abdur Rahman Ohi proposed the next test](https://github.com/vaytechlounge/VAY-Engine/pull/7#issuecomment-8128860583) after the two-instance example.

> How about rotating the parent and applying nonuniform scale one level above it?

Choose **3D Preview → Nested**. In [nested.glb](nested.glb), Copper sits under **Stretch / Pivot / Copper**. Pivot rotates 35° around Z. Stretch scales X, Y and Z by 1.35, 0.72 and 1.10. The order matters. Copper’s local X now moves it up and right. Teal stays under its original parent.

1. Click the overlap at the center. **Copper** (node 3) should be selected. Choose **Frame selected** and narrow the window. Frame it again. [All tips should fit](nested-frame.png) and clicking the center should still pick Copper.
2. Choose **Reset camera**. Drag Copper’s **Position X** from 0.25 to 2.50 in one motion. Click the same spot. Check that **Teal** (node 1) is selected at X = −0.25.
3. With Teal selected, press **Undo** once. Copper should return to the overlap while Teal remains selected. Select Copper to verify X = 0.25. **Redo** moves Copper again.

| After moving Copper and clicking Teal | After one undo with Teal selected |
| --- | --- |
| ![Teal exposed at the center](nested-move.png) | ![Copper restored with Teal still selected](nested-undo.png) |

Switch between the three samples, then return to **Nested**. Check that its camera, selection and edits persist. Save, reset and reopen to check the local transforms against the original parents.

Run `cargo run --locked -- --self-test` for a headless pick, frame, move and undo check. Run `cargo test --locked nested_` for the hierarchy regressions.

## Open a local GLB

[Abdur Rahman Ohi suggested comparing a file on disk with the bundled scene](https://github.com/vaytechlounge/VAY-Engine/pull/10#issuecomment-8129505732). Try it from a source build with a trusted file.

1. Choose **3D Preview**. Drop [nested.glb](nested.glb) onto the window or click **Open GLB**, enter the path and click **Load**. The **File** tab has its own camera and edits. Switch to **Nested** and back to **File**. Picking the center and framing Copper should match.
2. Reset the camera, move Copper from X = 0.25 to 2.50 in one drag and click Teal. Try opening a truncated **copy** of the file. Leave the original alone. The inspector should [explain the error](glb-error.png). Check the view and selection stay in place.
3. Click **Undo** once. [Copper should return while Teal stays selected](glb-undo.png). Try **Redo**. Open a valid second file and choose **Cancel** to keep the edits, or **Replace** to start fresh.

File edits last for this session. **Reset scene and camera** uses the original in-memory copy. Opening a model never writes to the source or to a built-in snapshot. Run `cargo test --locked disk_glb` to repeat the comparisons and truncated-file checks without a window.

The preview reads the default scene (or the first scene) from a static GLB 2.0 file with one embedded buffer. Use triangle lists on leaf nodes with float XYZ positions and optional unsigned indices. Meshes can share geometry. Local positions must fit ±20 and each scale must be between 0.05 and 10. The editor uses its own tints. It does not load textures or follow external buffer links. Skins, animation, morph targets, sparse geometry and required extensions are unsupported.

For the CPU renderer, keep files within 8 MiB, JSON within 1 MiB, hierarchies within 512 nodes and 32 levels, and geometry within 98,304 source vertices and 32,768 triangles including instances. The bounding box must fit a sphere of radius 25 centered on the box, within 10,000 units per axis.

## Copper Hop

[Ohi suggested moving the finish pad and replaying the same jump](https://github.com/vaytechlounge/VAY-Engine/discussions/1#discussioncomment-20809459). This small offline course uses one ball, fixed boxes and a striped mint pad. It leaves the current scene and its history alone.

1. Open **3D Preview → Playground**. Click **Play**. Use WASD or the arrow keys to roll right until you line up with the pad. Move forward and tap **Space** to clear the lavender wall. Land on the stripes to stop the timer.
2. Click **Edit goal**. Move the pad left by clicking open ground in the far right corner, or set **X** to 1.55 and **Z** to −2.00 with the sliders. The ball returns to the start. Click **Play** again. The old location should no longer finish the course.
3. Try **Restart**. Your new goal should stay put. **Edit goal → Reset goal** puts it back at X = 2.65 and Z = −1.90.
4. Pause and adjust the sun. The floor shadows should change while the ball stays still. **Reset view** restores the starting camera. Switch away from the window during play and check that the game pauses.
5. Choose **Back to scene**. Check that the same object is selected and you can still undo your last edit. Leaving the playground discards unsaved course changes.

### Save and replay a course

On the preview branch, choose **Edit goal**, set X to 1.55 and Z to −2.00, and lower the sun. Select **Save course**. If a save exists, choose **Replace save** or **Cancel**. There is one local slot at `.vay-preview/copper-hop.json` under the working directory.

Leave the playground, return, and choose **Reopen**. Check the pad, stripes and shadows, then press **Play** and land on the relocated pad. Reopen replaces current goal and sunlight edits. It leaves the view alone and starts a fresh run. The file contains no timer, ball position or external assets. A missing, malformed or unsupported save should show an error and preserve your current course.

Run `cargo test --locked playground` for the movement, goal, lighting and timing checks. Physics advances at 120 fixed steps per simulated second. The course uses simple projected floor shadows and a contact marker beneath the ball. It has no external assets or network service.

## Report results or contribute

Comment on the [preview test issue](https://github.com/vaytechlounge/VAY-Engine/issues?q=is%3Aissue+3D+preview) with OS, GPU, driver, display scaling, steps tried and what happened. Passing results help too. Crop private information out of screenshots. Follow SECURITY.md for sensitive reports.

For a code contribution, fork the repository, branch from experimental/3d-viewport and target that branch in your pull request. See CONTRIBUTING.md for standard checks. With a local GPU or software adapter, run `cargo test --locked gpu_depth_readback -- --ignored` to check rendered pixels at multiple sizes.
