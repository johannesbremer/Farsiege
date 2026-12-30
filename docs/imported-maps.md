# Imported arenas

Highlands uses **Mushroom Gorge 1.0.9** by Stealth5061, with contributions from Eclipsen and khazhyk. Summit uses **Race for Victory 3 1.2.10** by MonsieurApple, Plastix and IM_A_H0B0, with contributions from Anxuiz, Torn_Ares and KasiCrafter. Credits and versions come from the supplied worlds' map.xml files.

## Regenerating the terrain

From the repository root, run `python3 scripts/import-worlds.py /path/to/overcast-maps/maps`. The two world directories must contain the original Java Edition Anvil region files. The converter uses only the Python standard library. The room and client both embed the generated terrain, so running the game requires no external world files.

Each source cell occupies one Farsiege cell. The converter swaps the horizontal axes to put teams along X, centers Mushroom Gorge, and lifts Race for Victory 3 by two blocks. The two maps use Farsiege materials and supported stair and ladder orientations. The importer omits the detached spectator platforms, thin decorations and invisible barriers. Slabs become full blocks. Chests, lava and mechanisms become static blocks. Minecraft scripts, inventories and game modes are excluded.

Run `python3 scripts/build-scenery.py` after importing the worlds. It bakes the eight symmetrical scenery layers in `crates/arena/src/map/scenery`. Blossom Pass uses the Highlands surface heights to plant its cherry trees. Saltwater Forum adds the temples and colonnades to Summit. The client defines block pigments and lighting in `crates/client/src/theme.rs`.

The simulation adds team spawns, iron, cannons, scoring pads and flags. Highlands uses the two outer castles. Summit puts A and C in the side towers and B in the rear tower. Return any enemy flag to the home pad to score. Players may carry one flag each.

Run `cargo test --locked -p rift-arena --lib published_protocol` to check the terrain against the published checksums. Follow the [protocol versioning steps](../protocol/README.md#changing-the-protocol) when shipping terrain changes.
