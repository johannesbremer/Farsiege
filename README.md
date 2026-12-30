# Farsiege

Build bridges and capture the flag in first-person voxel battles from 4v4 to 64v64.

[**Play in your browser**](https://johannesbremer.github.io/Farsiege/) · [Windows](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-windows-x86_64-Setup.exe) · [macOS](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-macos-universal.dmg) · [All downloads](https://github.com/johannesbremer/Farsiege/releases/latest)

![A blue player builds a bridge above the red flag on Sunvault (4v4)](docs/sunvault.png)

![Red and blue teams exchange arrows across a broken bridge on Summit (64v64)](docs/summit.png)

### Performance diagnostics

During play, press **F3** or choose **FPS** in the pause menu. The overlay and local console update once per second. Leaving the match turns diagnostics off. No measurements are sent to the server.

- FPS, average frame time and longest frame time show rendering stalls.
- Memory shows resident process memory on native clients and WebAssembly linear memory in the browser. The arrow count includes only arrows stuck in the world.
- Online, ACK measures the time from submitting an input to seeing it acknowledged, including simulation and snapshot scheduling. Snapshot age measures time since the client last applied a server update. A dash means no sample was available.

To compare optimized client builds, run the same command on each with other heavy workloads stopped.

```sh
cargo test --locked --release -p farsiege --lib net::performance -- --ignored --nocapture --test-threads=1
```

The benchmarks cover simulation, actor meshes, snapshot replay, small and large arrow batches, and a Summit bot match after arrows start expiring. They measure CPU work and packed mesh bytes. Use the overlay to check actual frame times on the target device.

For CPU frame build times at p99, p99.9 and the slowest observed frame, run

```sh
cargo test --locked --release -p farsiege --lib frame_tails -- --ignored --nocapture --test-threads=1
```

Each Fjord and Summit run starts at minute 0 or fast-forwards the simulation to minute 45, warms up for two seconds, then measures 10,800 frames at a simulated 60 FPS. The timer covers singleplayer simulation, terrain and scene updates, HUD construction and mesh packing. It excludes text layout, GPU work and presentation. Fast-forwarding measures the cost of the late game state without reproducing 45 minutes of continuous rendering or device heating.
