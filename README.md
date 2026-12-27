# Riftward

[**Play in your browser**](https://johannesbremer.github.io/riftward/) · [Download builds](https://github.com/johannesbremer/riftward/releases/latest) · [Controls](#controls) · [Multiplayer](#local-multiplayer-with-durable-objects)

[![Check and ship](https://github.com/johannesbremer/riftward/actions/workflows/ship.yml/badge.svg?branch=main)](https://github.com/johannesbremer/riftward/actions/workflows/ship.yml)

A first-person voxel game for 4v4 to 64v64 built with Rust and Bevy. Rush ahead with a basic kit, mine iron for a tougher fight, or build above the other team and drop onto their defenses with a last-second water landing. Tide wears cyan, Flare wears orange.

![A flag match on Sunvault, captured in the Bevy client](docs/sunvault.png)

## Start playing

Choose **Play Offline** to join a team immediately. Choose **Practice → Sky dive → Start Practice**. Tap **Demo** or press **H** to watch a stair climb, a water landing and a diving strike. Tap **Reset** or press **R** to try it yourself.

| Platform | From the [latest release](https://github.com/johannesbremer/riftward/releases/latest) |
| --- | --- |
| Web | [Play now](https://johannesbremer.github.io/riftward/) in a WebGL 2 browser. The [Web ZIP](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-web.zip) is also suitable for static hosting. |
| [Windows x64 EXE](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-windows-x86_64.exe) | Run the standalone `.exe` directly. It includes the Visual C++ runtime. Windows may warn that the file is unsigned. |
| [macOS universal DMG](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-macos-universal.dmg) | Open the disk image, drag Riftward to Applications and eject the image. One app supports Apple Silicon and Intel. macOS may block this ad hoc signed, unnotarized build. |
| Linux [x86-64](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-linux-x86_64.flatpak) · [ARM64](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-linux-aarch64.flatpak) | Choose the [Wayland Flatpak](docs/releases.md#linux-flatpak) matching `flatpak --default-arch`. Both grant only network, Wayland and GPU access by default. Audio is opt-in at launch. |
| [Android arm64](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-android-arm64.apk) | Install the test APK on a Vulkan-capable Android 9+ device. Each public build has its own test key. Uninstall the previous test build before upgrading. |
| iOS developer builds | The [simulator ZIP](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-ios-simulator-arm64.zip) runs in Xcode Simulator on Apple Silicon. The [unsigned device IPA](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-ios-unsigned.ipa) needs [signing and provisioning](docs/releases.md#ios). Neither installs directly on an iPhone. |

See [builds and signing](docs/releases.md) for platform commands, checksums and the publication policy.

### Build from source

Install Rust through rustup. The [toolchain file](rust-toolchain.toml) selects the compiler and components used by CI. From the repository root, run the following command. The first build compiles Bevy and can take several minutes.

```sh
cargo run --locked
```

Press **Enter** for an offline match with bots filling every open spot. Use **1 / 2** for the game mode, **V** for the map and **Tab** to cycle between offline, multiplayer and practice. **F1** opens the guide. The game embeds its fonts, creates its artwork and sound effects at startup, and plays offline without Node, Cloudflare or an account.

On macOS, build a standalone local app with `scripts/package-macos.sh` and launch it with `open target/Riftward.app`. The app is ad hoc signed for local use. A native build on Linux needs the [Bevy system dependencies](https://github.com/bevyengine/bevy/blob/v0.18.1/docs/linux_dependencies.md) for graphics, Wayland and audio.

### Rush or gear up

You start each life without armor. Running straight through the gate gives you a head start. For an upgrade, select the axe with **2** and hold left click on a silver block by either spawn exit. The basic axe needs 1.8 seconds per block. Each block gives **3 iron**, enough for a weapon or tool. Mine two for armor. Both teams can harvest the smaller piles in the middle.

Press **E** and click a recipe or press its number. The item equips immediately. Hold **Left Shift** to keep crafting and stay on a ladder or a bridge edge. **E** or **Esc** returns to the fight. The match continues while crafting, including offline.

| Craft keys | Result | Cost | Effect |
| --- | --- | --- | --- |
| E then 1 | Iron armor | 6 iron | Reduces damage from hits, arrows and explosions by 30%. Falls still hurt |
| E then 2 | Iron blade | 3 iron | Raises a normal swing from 25 to 34 damage |
| E then 3 | Iron axe | 3 iron | Mines 50% faster and hits for 44 instead of 36 |
| E then 4 | 8 ladders | 4 bricks | Attach to a wall and climb with W or Space |
| E then 5 | 8 stairs | 8 bricks | Build an ascending route, even over open air |
| E then 6 | 8 buttons | 2 bricks | Keep a bedrock square clear of construction |

![The crafting menu with six iron, enough for armor or both tool upgrades](docs/crafting.png)

You can carry 24 iron and up to 32 of each crafted building piece. Mining a placed stair, ladder or button returns that piece. Blasting iron gives no resources. After 30 seconds a deposit returns when the square is clear of players, water and builds. Dying resets your equipment and supplies. Placed blocks stay until broken or the round ends.

### Win the height race

Use the bare wall on an outer pier or start an uphill bridge beside it. With **7**, hold right click low on a wall to extend ladders upward. Walk into the ladder and hold **W** to climb, **Shift** to hang on, or release to slide down. Destroying the backing removes the attached ladder section.

With **8**, face the lane and hold **W + right click**. Add **Shift** to slow down. Each stair has two half-height treads. Keep moving to climb without jumping. Switch to **4** with the same controls to extend a level bridge. Straight builds align with the block grid. Strafe to adjust your line.

For a drop attack, choose **5**, step off and look straight down. Pour as the ground enters reach. A successful water save gives you **0.8 seconds** to switch to a blade or axe and swing for a critical hit. The gold bar over your tools shows the time left. A basic blade deals 37 damage on that first hit, up from 25. A miss or a parry spends the opportunity. You can also score a critical hit by striking during a normal fall.

![Switching to the blade after landing in water in the Sky dive drill](docs/dive-hit.png)

### Prepare a defense

The floor around both flags and both cores covers a 9×9 bedrock foundation. Mine a row of tiles, craft buttons and right-click the exposed bedrock with **9**. Players can cross the buttons. Each one stops **either team** building in that square and the cell directly above it, so leave a gap where you want your own wall. Attackers can remove the button with an axe or blast it with nearby TNT. The bedrock survives.

The side walls and beams are mineable. The flag room has a skylight for a drop from above, and the reactor has an open cannon lane. Try making cover on the approach before mining a seal.

### Try the mechanics

Choose **Practice**, select a drill and press **Enter**. In a drill, **H** shows a demonstration using normal game inputs. **R** resets it for your attempt and **T** moves to the next drill. Free play lets you build anywhere outside protected areas. You can also launch directly into a drill.

```sh
cargo run --locked -- --drill gear
cargo run --locked -- --drill ladder
cargo run --locked -- --drill skyway --demo
cargo run --locked -- --drill trench
cargo run --locked -- --drill bridge
cargo run --locked -- --drill drop
cargo run --locked -- --drill cannon
cargo run --locked -- --drill rig
cargo run --locked -- --drill defend --mode core
cargo run --locked -- --drill defend --mode flag
```

- **Iron gear** — Mine the silver pile ahead and choose an upgrade. Holding left through both blocks gives you enough iron for armor.
- [**Ladder**](docs/ladder.png) — Craft ladders, extend them up the blue stripe and climb onto the roof.
- [**Sky dive**](docs/water-save.png) — Craft eight stairs. Climb, switch to bricks and bridge toward the pad. When prompted, release Shift and right click, select **5** and walk off. Stop moving over the gold square and pour just before landing. Press **1**, look up at the orange guard and left-click before the gold bar runs out. The drill checks that you landed the hit.
- [**Buttons**](docs/defense.png) — Mine the marked floor tile. Put a button on the exposed bedrock.
- **Bridge** — Choose bricks with **4**. Face the gap and hold **W + right click**. You can sprint or hold **Left Shift** for precision. A hit can still knock you off.
- **Water save** — Walk off the high platform, look straight down and right-click with **5** as the floor comes within reach. Water catches you before impact. Scoop up the source with a second click or wait 5.5 seconds for a fresh bucket. A source lasts 14 seconds. Flow seeks nearby drops, spreads up to seven blocks on flat ground and continues below each waterfall.
- **Cannon** — The classic maps have two permanent cannons on the central island. Mountain maps have one near each island’s edge. Either team can use them. Stand within 3.9 blocks with a clear view of the mount and select TNT with **6**. Aim the dotted arc and left-click to fire. Each shot uses one TNT and starts a shared 1.6-second reload. The cannon and its bedrock base survive explosions.
- **TNT rig** — With **5**, pour on the blue tile two blocks ahead. Switch to **6**, right-click the raised orange block, then right-click the flooded blue tile. Both fuses start on placement, so place the booster within 1.3 seconds of the payload. The wet charge has a 1.2-second fuse and preserves the barrel. It launches the dry charge, which has a 2.5-second fuse. Watch the cyan and orange timers above the charges. In a match, raise the payload a block above the water and keep the booster behind it.
- **Repair / Recover** — Place a brick inside the leaking vent in Core Breach. In Capture the Flag, touch your dropped flag before its return timer runs out.

### Match rules

**Combat** rewards positioning. Sprint into a sword strike for a stronger shove, or draw your bow fully to push someone off a bridge. A frontal shield blocks both hits. A brief crosshair marker and click confirm damage dealt. A faint flash and red arc indicate incoming damage and its direction.

**Core Breach** rewards alternating offense and defense. Four diamond-patterned seals surround each reactor. Hold the axe on a seal for about 1.6 seconds or land a close explosive hit. Each open vent drains one unit of charge per tick. A single opening empties a full core in 60 seconds, four in 15. A brick in the opening stops that leak. It cannot restore lost charge. Your own original seals, the center of the reactor and spawn pads are protected.

Friendly bricks in a vent resist mining like stone. Pour water on the outside of an intact or repaired seal to absorb incoming blasts while another teammate goes after the cannon. Gold marks on the two core diagrams indicate open vents. The repair marker points at the nearest gap and the countdown estimates time remaining at the current leak rate. **Drain** credits each unit lost through a vent you opened. **Fixes** counts friendly vent patches.

**Capture the Flag** is first to three. Touch the other team's flag and take it to your stand while your own flag is home. When a carrier dies, the flag drops on the ground for up to 15 seconds. Touch your own dropped flag to return it. Flags lost over the void return immediately. The HUD marks steals, escorts and recoveries.

After eight minutes the side with more charge or captures wins. Equal scores are a draw. Respawning takes about 3.3 seconds. A new round starts ten seconds after the result, with fresh terrain and the same connected players.

Select a map directly in the lobby or press **V** to cycle. Sunvault and Breakwater remain 4v4. Both game modes support all eight maps. On the six mountain maps the entire gap starts empty. Bring extra builders to span the longer crossings.

| Arena | How it plays |
| --- | --- |
| **Sunvault** | Two open gaps on the center lane. Use the purple jump wells and stairs to reach the unfinished high bridges, or flank through the wooded islands. |
| **Breakwater** | A dockyard with two missing spans, outer pontoons and overhead cranes. Build a route under cover or use the piers to fire across the gap. |
| **Crags · 8v8** | Cross 39 blocks between alpine viaducts and fir trails. |
| **Fjord · 12v12** | Cross 51 blocks between glacial channels and lantern bridges. |
| **Caldera · 16v16** | Cross 63 blocks under a volcanic rim. |
| **Spires · 24v24** | Cross 79 blocks between needle peaks and high galleries. |
| **Highlands · 32v32** | Cross 95 blocks between terraced meadows and fir groves. |
| **Summit · 64v64** | Cross 119 blocks beneath a snowcapped range. Take the high trails through the lantern gates. |

![Summit and the map selector](docs/summit.png)

![The Breakwater dockyard and the map switcher in the lobby](docs/breakwater.png)

### Controls

**Touch** starts enabled on iOS, Android and small browser screens (up to 960 CSS pixels wide or 540 high). Use the **Touch** switch on the menu to change it. Play in landscape. Drag on the left to move, push farther forward to sprint and drag on the right to aim. You can keep aiming while holding an attack or build button. Tap a belt slot to change tools or the match clock to show the teams. Toggle **Crouch** to stay on an edge or hold a ladder. Tap **Craft** to spend resources. In multiplayer, tap a room or server field to enter text using the on-screen keys.

| Key or button | Action |
| --- | --- |
| WASD, mouse | Move and look |
| Space | Jump, launch from a purple well, or swim upward |
| Q or Left Ctrl | Hold to sprint. Sprint hits knock enemies farther |
| Left Shift | Crouch and hold the edge |
| E, then 1–6 | Craft and equip. Hold Shift to craft more |
| 1–9 or wheel | Select a tool |
| 1 · Blade | Left-click to strike. Right-click to block frontal hits and arrows |
| 2 · Axe | Hold left to mine. Strike a shield to disable it for 2.5 seconds. Right-click to guard |
| 3 · Bow | Hold left to draw, release to fire. Misses stick in blocks for up to a minute |
| 4 · Brick | Hold W and right-click to bridge forward, left to dismantle |
| 5 · Water | Right-click to pour or recover a source |
| 6 · TNT | Right-click to place and automatically light TNT. Left-click near a cannon to fire |
| 7 · Ladder | Hold right on a wall to extend. Climb with W, hang with Shift |
| 8 · Stair | Right-click to place. Hold Shift + W + right click while looking down to build uphill |
| 9 · Button | Right-click exposed bedrock around the objective |
| Tab + 1 / 2 / 3 / 4 | Ask a teammate to defend, escort you, bridge or push |
| Tab, M, F1 | Hold for the roster, toggle sound, open help |
| Esc | Release the mouse, adjust sensitivity or leave. Offline play pauses while the menu is open |
| H, R, T | Watch, retry or advance in practice |
| F12 | On desktop, save a screenshot to Pictures or the system temp folder. The Linux Flatpak uses its private screenshots directory |

The ten hearts above the hotbar show health in half-heart increments. A five-block drop is safe. A 25-block fall can still kill a full-health player.

Bricks replenish by three every three seconds, up to 64. Mining ordinary terrain also recovers bricks. TNT replenishes every seven seconds, up to six. Friendly players take no damage from your attacks. Your own explosives can hurt you.

### Bot settings

Select **Off**, **Easy**, **Normal** (default) or **Hard** above the map selector, or press **B** in the lobby. The desktop flag is `--bots off|easy|normal|hard`. Off starts a solo match offline. In multiplayer, the first connection sets the room rules until everyone leaves. With bots off, only humans play and empty spots stay available for friends. The team screen shows the active setting. Practice drills keep their scripted players.

Hold **Tab** and press **1–4**, or tap the clock and choose an order. **Defend** sends a bot home, **Escort** follows you, **Bridge** builds toward the far island and **Push** attacks the objective. One available teammate responds for up to 12 seconds. The HUD shows their name and time remaining. A new order replaces yours. Bots still protect themselves, carry flags and handle emergency repairs.

Harder bots acquire melee targets and turn faster, aim more accurately, swing more frequently and react sooner to a fall. Bots occasionally strafe too far on narrow bridges, especially on Easy. Crouching protects them from these missteps.

### Bot tactics

One runner leaves immediately. A raider mines for a tool and can build cover, dismantle a button or fire a cannon. A sentry can invest in armor and dig a defensive trench. A flanker tries a ladder or stairs, reacts to elevated rivals by building higher, and looks for a water landing near a fight. Bots use the same reach, inventory, cooldowns and collision rules as players. Archers favor exposed runners on single-block bridges. They aim ahead of moving players with some error on each shot. Change direction after the arrow leaves the bow to evade it. High builders add extra stairs when facing archers and try to drop onto opponents with a bucket ready. They can still be delayed by a completely rebuilt lane.

## Local multiplayer with Durable Objects

Use Node 22.19 or newer, npm and the Rust WebAssembly target. The room build script can find a rustup toolchain with the target installed even when Homebrew's Rust is first on the path. On a fresh checkout, run these commands from the repository root.

```sh
rustup target add wasm32-unknown-unknown
npm --prefix worker ci
npm --prefix worker run dev
```

Keep Wrangler running. In each client select **Multiplayer** and choose the **same map, mode, room code and server**. For local development set **Server** to `ws://127.0.0.1:8787`. Room codes take 1–24 lowercase letters, digits or hyphens.

For a two-client test, run the same command in two more terminals.

```sh
cargo run --locked -- --server ws://127.0.0.1:8787 --map breakwater --mode flag --join friends
```

The first player in an empty online room gets a fresh arena and a shared 10-second countdown. Tap or click **Tide**, **Flare** or **Random**, or press **1**, **2** or **3**. You can switch until zero. Team sizes range from four to 64 depending on the map. If you joined with more than three seconds left and made no choice, the server picks a random available team at zero.

If you join with three seconds or less left, during a match or on the results screen, you must choose before playing. With bots enabled, a bot keeps playing until you pick. Your choice carries into the next round. When enabled, bots take over on disconnect, and anyone joining a full room gets a room-full message. A match runs while people are connected, including while a player's menu is open. The room resets after the last disconnect. Stop the local Worker with **Ctrl+C**.

If rendering stalls, the client catches up using the latest player state and the final change to each edited block. The match keeps running while you switch tabs. After 30 seconds without any client input, the room gives the seat back to a bot.

Wrangler binds to loopback by default. For a separately hosted compatible Worker, enter its `wss://` origin in the server field or pass `--server wss://your-host`. Rooms are ephemeral and open to anyone who knows the address and code. There is no account system, persistent progression or private lobby password.

### Playing on the same Wi-Fi

Leave Wrangler running on loopback. Build the web client with [the web toolchain](docs/releases.md#web), then start the LAN server from the repository root. Replace `en0` with your private network interface if needed.

```sh
scripts/build-web.sh
node scripts/lan.mjs en0
```

Open the printed HTTP address on each device. The client fills in the server automatically. Use this only on a trusted LAN. Traffic is unencrypted and anyone on that subnet can join. The proxy exposes game files, health and room sockets while keeping the Wrangler development server on loopback.

### Playing over the internet

The [public game](https://johannesbremer.github.io/riftward/) and native apps default to `wss://riftward-rooms.jb-e7a.workers.dev`. Choose **Multiplayer**, the same map, mode and room name, then **Join Room**. To change the address, select the field and type, press **Ctrl+V** or **Cmd+V**, or choose **Paste**. On a browser that blocks clipboard access, long-press the field to paste. **Default** restores the public server. Rooms are public to anyone who knows those settings.

To host your own server, start by building the room with `npm --prefix worker run build`. Run `npx wrangler deploy` in `worker/` with your Cloudflare account. Share `https://johannesbremer.github.io/riftward/#server=riftward-rooms.YOUR-SUBDOMAIN.workers.dev` with the returned hostname. This fills in the secure WebSocket address. Everyone still selects Multiplayer and joins the same map, mode and room. Desktop players can enter `wss://riftward-rooms.YOUR-SUBDOMAIN.workers.dev` directly.

## Development

All clients and the Durable Object use the same Rust types for player inputs and frames. The [WebSocket contract](protocol/README.md) includes generated schemas, input masks and terrain checksums. CI rejects edits to a published version, and mismatched clients see the required version before joining.

- [Shared simulation](crates/arena/src) handles collision, movement, terrain, bot decisions, weapons and objectives at 30 ticks per second. Bot decisions produce the same movement and item commands a human uses.
- [Bevy client](crates/client/src) renders exposed faces in dirty 8×8 chunks. It predicts local movement and reconciles unacknowledged input against the server's snapshots.
- [Wasm room](crates/room/src/lib.rs) compiles the shared game rules into a module. [The Worker](worker/src/index.ts) gives each `/v9/{map}/{mode}/{code}` path its own Durable Object, Wasm instance and WebSockets. The server owns players, crafting costs, equipment, projectiles, voxels and scores. It sends snapshots with changed blocks and events at 15 Hz. Late joiners get the current map patch.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm --prefix worker run check
npm --prefix worker test
```

The regular Worker tests check every map at capacity and all four classic map and mode combinations through the compiled Wasm module and start an isolated local Wrangler instance for socket tests. The optional real-time test plays all four classic map and mode combinations through a rematch. Finish the live test before rebuilding the Worker, since a development reload can disconnect players. The separate native socket test requires `npm --prefix worker run dev` on port 8787.

```sh
RIFTWARD_LIVE_ROUNDS=1 npm --prefix worker test
cargo test --locked -p riftward native_clients_share_an_authoritative_match -- --ignored
```

Run fast, renderer-free matches in both modes to check navigation and balance. Add `--verbose` to print the first round's player positions every ten simulated seconds. Use `--tactics` to inspect the opening builds and gear choices once per simulated second.

```sh
cargo run --locked -p rift-arena --example scrimmage -- 30
cargo run --locked -p rift-arena --example scrimmage -- 30 breakwater
```

To capture a native frame, pass `--screenshot PATH`. The game saves a 1360×800 PNG and exits. For offline captures, `--ticks N` advances the simulation before rendering. Add `--craft` to inspect inventory or `--drill skyway --demo --ticks 217` to capture a drop.

## Design references and credits

The original arenas, voxel textures, characters, tools and effects were made for Riftward. The historical [PGM core](https://pgm.dev/docs/modules/objectives/dtc) and [flag](https://pgm.dev/docs/modules/objectives/ctf) rules informed the attack, repair and recovery loops. The [PvP reference](https://minecraft.wiki/w/Tutorial%3APvP_%28Java_Edition%29) informed timing, shielding and knockback. Riftward uses its own combat values and a four-vent charge system.

[Veloren's codebase guide](https://book.veloren.net/contributors/developers/codebase-structure.html) and [meshing reference](https://docs.veloren.net/veloren_voxygen/mesh/greedy/index.html) informed the separation of simulation and rendering. Rendering uses [Bevy 0.18](https://bevy.org/news/bevy-0-18/). Multiplayer follows Cloudflare's [WebSocket server](https://developers.cloudflare.com/durable-objects/examples/websocket-server/) and [WebAssembly](https://developers.cloudflare.com/workers/runtime-apis/webassembly/) documentation. The bundled [Barlow fonts](https://github.com/jpt/barlow) use the [SIL Open Font License](assets/fonts/OFL.txt).
