# Translating Riftward

The lobby language button and **L** switch between English, French, German, Spanish and Italian. Riftward starts with the saved choice, then checks the device language and falls back to English. Regional variants share a catalog. A manual selection is saved in browser storage or the native app’s configuration directory when writable.

## Editing text

Use the [English catalog](../crates/client/locales/en/game.ftl) as the source. Edit the corresponding file under `crates/client/locales/<language>/`. The client compiles Fluent messages into Rust and caches plain labels on language changes. The WebAssembly download, error screen and HTML controls use `web.json` because they must work before the game starts.

- Keep message IDs and variable names intact. Reorder variables as needed. Check `need-bricks` for a plural example.
- Keep Riftward, Tide, Flare, map names, player names and room codes unchanged. Translate the surrounding sentence. `stolen` and `you-stole` distinguish third and second person.
- Match action names in touch instructions to the buttons. Keep hints concise. Try the guide, crafting menu and drills with both control schemes.
- When drafting with AI, provide the relevant controls, gameplay context and glossary. Have a fluent speaker play through each changed screen and review agreement, tone and line length.

## Shared vocabulary

Use the Minecraft Java Edition item names where the game mechanics overlap. These terms were checked against the 1.21.5 language data for France, Germany, Spain and Italy. Riftward’s seals, cores and practice drills have their own names.

| English | Français | Deutsch | Español | Italiano |
| --- | --- | --- | --- | --- |
| Iron sword | Épée en fer | Eisenschwert | Espada de hierro | Spada di ferro |
| Iron axe | Hache en fer | Eisenaxt | Hacha de hierro | Ascia di ferro |
| Water bucket | Seau d’eau | Wassereimer | Cubo con agua | Secchio d’acqua |
| Shield | Bouclier | Schild | Escudo | Scudo |
| Bedrock | Bedrock | Grundgestein | Piedra base | Roccia di fondo |
| Ladder | Échelle | Leiter | Escalera de mano | Scala a pioli |
| TNT | TNT | TNT | Dinamita | TNT |

## Review and testing

Run `cargo test --locked -p riftward --lib` to check catalog coverage, variable formatting, font support and panel dimensions. During development, missing Fluent messages use English. The coverage test lists gaps so they can be filled before release. The [web build](releases.md#web) checks the launcher catalogs. Its smoke tests save screenshots in `target/web-test/`.

Desktop overrides apply to a single launch. The pseudo locale expands plain labels to expose tight layouts.

```sh
cargo run --locked -- --language fr --guide
cargo run --locked -- --language de --craft
cargo run --locked -- --language es --drill skyway
cargo run --locked -- --language it --mode flag
cargo run --locked -- --language pseudo
```

## Weblate setup

Use English as the source for both components. The [Weblate Fluent format](https://docs.weblate.org/en/latest/formats/fluent.html) supports the monolingual file layout below. Configure translations to come back through reviewed pull requests.

| Component | Format | File mask | Monolingual base file |
| --- | --- | --- | --- |
| Game | Fluent | `crates/client/locales/*/game.ftl` | `crates/client/locales/en/game.ftl` |
| Launcher | JSON | `crates/client/locales/*/web.json` | `crates/client/locales/en/web.json` |

For a new language, add both files, register its code in `crates/client/build.rs` and its native name in `crates/client/src/locale.rs`. Extend the HUD tests with the new catalog, verify its decimal separator and check that all fonts support the script.
