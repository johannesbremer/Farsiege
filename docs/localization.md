# Translating Farsiege

Use [English](../crates/client/locales/en/) as the source. Edit `game.ftl` for in-game text and `web.json` for the browser launcher in `crates/client/locales/<language>/`.

- Keep message IDs and variable names intact. See `need-bricks` for plurals.
- Keep Farsiege, Tide, Flare, map names, player names and room codes unchanged.
- Match touch instructions to button labels. Check that translated hints fit on screen.

For a new language, add both files, register its code in [build.rs](../crates/client/build.rs) and its native name in [locale.rs](../crates/client/src/locale.rs). Extend the HUD tests and check fonts and decimal separators.

Run `cargo test --locked -p farsiege --lib` for catalog and layout checks. The [web build](releases.md#web) checks launcher translations.

Preview a language or use expanded labels to spot clipping.

```sh
cargo run --locked -- --language fr --guide
cargo run --locked -- --language pseudo
```
