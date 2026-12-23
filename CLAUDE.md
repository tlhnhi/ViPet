# ViPet

A lightweight desktop pet for Windows, in native Rust. `README.md` is for users and must stay current with every change they can notice. `docs/RELEASING.md` covers publishing.

## Decisions that stand

- **Light on old laptops**: under 50 MB of memory and about 1% of one CPU core on average, on Windows 10 with 4 GB of RAM. No browser engine or UI framework.
- **No tray icon.** Starting ViPet opens the settings. Starting it again opens the settings of the running one. Starting with Windows (`--startup`) opens nothing. Only one ViPet runs at a time, whichever bird it has. The right-click menu on the pet has Settings, Pause, Mute and Quit.
- The attention setting is called **Clingy**: Off, Mild (default), Needy. Off never touches the pointer and leaves nothing on the screen.
- A stolen pointer is held in the **beak**, for three seconds at most, and shaking the mouse always frees it. Clicks during a theft must hit only the bird, never what is behind it.
- Rejected, do not add: footprints, and moving other apps' windows.
- No account, telemetry or network access.
- **One file, nothing to install**: no installer and no zip. Each program has exactly **one** character built in, chosen at build time with `VIPET_CHARACTER` (default `masked-lovebird`). Every release has both `masked-lovebird` and `green-lovebird`, as two programs.
- Characters are data: a new one must need no code change. Users can add some in a `characters` folder beside the program; only then does Settings show the Character list.
- All artwork and sounds are original (CC0). Never add art without a license that allows public redistribution.
- The current lovebird art stays for now. The owner plans to add their own character designs much later.

## Known problems

- After a double-click on the program, Settings can open behind other windows instead of in front (seen by the owner in 1.0.0). A second start then looks as if nothing happened.

## Ideas for later versions

Feeding, mood, several pets at once, importing characters inside the app, macOS, Linux.

## Code

- `src/behavior.rs` decides what the pet does. It has no Windows code, uses a seeded random generator, and returns `Event`s (sound, feather, note).
- `src/scenery.rs` finds window edges; `src/character.rs` loads art and sounds; `src/settings.rs` and `src/sound.rs` do what they say.
- `src/platform/windows/` holds everything specific to Windows: the pet is one small layered window, and feathers and notes have their own.
- `tools/artgen` draws all art, the icons and the README picture, and makes the sounds. Change the art there, not in the PNG files.
- Art: 256×256 PNG, facing right, feet at `baseline`. `characters/green-lovebird/character.toml` documents every setting.

## Checks

```
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- A running ViPet locks `target\release\vipet.exe`. Never stop one that the user started. Build with `--target-dir` somewhere else instead.
- Only one ViPet runs at a time (mutex `Local\ViPet.SingleInstance`), so a live test beside the user's needs a copy with other mutex and window class names.
- The C runtime is linked in (`.cargo/config.toml`), so that ViPet starts on a fresh PC. Keep it that way.
- The code is not formatted with rustfmt; follow the style around you.
