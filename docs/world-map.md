# World map

Click **Map** next to the minimap in either the fixed or resizable game window.
The map opens north up on your current tile and plane. A gold diamond tracks
your character while the map is open. Walking and other server activity continue.

| To | Use |
| --- | --- |
| Pan | Drag with the left mouse button or use the arrow keys. |
| Zoom | Scroll at a point to keep it under the pointer, or use the + and – buttons to zoom about the centre. The range is 25% to 800%. |
| Find your character | Click **Find me** or press Home to return to the live position and plane. |
| Change floors | Click **Plane** or press Page Up to cycle through planes 0 to 3. The marker appears on the character’s plane. |
| Switch between the surface and underground | Click **Dungeons** or **Surface**, or press Page Down. This shifts the view by 6,400 tiles north or south, as on the Tutorial Island ladders. Some dungeons have independent coordinates. Drag to explore them. |
| Close | Click **Close** or press Escape. |

## Local data

The native client draws visible regions from the configured 530 cache. It reads
terrain, bridges and wall placements from the named map archives in index 5,
with floor colours from index 2. Regions appear from the centre out and leave
the map cache when they scroll off screen. Missing terrain in a mapped world
appears dark. Missing scenery leaves the floor visible. Without a readable map
index the client uses its deterministic procedural ground and marks the view
**Procedural terrain**.

Place names come from the native teleport, travel, tutorial and Slayer locations.
The client omits overlapping captions at smaller scales. The drawing is a
native rendering of tile data with selected landmarks. It does not include a
pre-rendered map or the complete original label set.

## Verification

From the Rust workspace, run the headless controls and rendering tests, including
a synthetic on-disk map with a bridge and a wall.

```sh
cargo test --locked -p rs2009-client --lib game::atlas
```

To check several distant regions against an existing local 530 cache, run

```sh
RS2009_CACHE=/path/to/cache cargo test --locked -p rs2009-client --lib game::atlas::tests::local_530_atlas -- --ignored
```
