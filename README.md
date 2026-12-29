# Farsiege

Build bridges and capture the flag in first-person voxel battles from 4v4 to 64v64.

[**Play in your browser**](https://johannesbremer.github.io/Farsiege/) · [Windows setup](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-windows-x86_64-Setup.exe) · [macOS](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-macos-universal.dmg) · [All downloads](https://github.com/johannesbremer/Farsiege/releases/latest)

![A bridge below the snowy peaks of Summit (64v64)](docs/summit.png)

![The blue team building out from its base on Highlands (32v32)](docs/highlands.png)

## Run from source

```sh
cargo run --locked
```

## Measure client performance

Run the single-threaded CPU replay and the native graphics benchmark with the same build profile on each revision.

```sh
cargo test --locked -p farsiege --lib client_replay -- --ignored --nocapture --test-threads=1
cargo run --locked -p farsiege --example frame_time -- --play --map summit --ticks 30 --mute
```

For bandwidth, compression and decompression timings, see the [snapshot benchmark](protocol/README.md#measuring-snapshot-traffic).

The replay measures simulation, actor mesh construction, vertex packing and snapshot processing on Sunvault and Summit. It feeds the same ordered snapshots individually and in groups of six (400 ms of game time), checking the final tick and terrain. This models delayed delivery without a live socket. Timings exclude network transit and GPU work.

The graphics benchmark holds the scene at tick 30, skips 120 warmup frames and measures 300 frame intervals at 1360 × 800. It requests uncapped presentation and one Bevy compute worker. The OS and graphics driver can use other cores. On macOS the scripted scene uses the same serialized rendering as screenshots.

Alternate the two builds several times on the same machine. Compare median and p95 times with other workloads idle. Lower is better. Use `--release` on both Cargo commands for production optimization.
