# ViPet

![A cartoon lovebird walking, singing, playing with a ball, showing hearts, and sleeping](assets/banner.png)

A small lovebird that lives on your Windows desktop, in blue or green. It walks and hops along your taskbar, flies around, perches on your windows, sings, plays with its ball, and takes naps. It also likes attention, and you choose how much.

ViPet is free and open source. It has no account, ads, or tracking, and it never uses the internet.

## Get ViPet

ViPet is one file. There is nothing to install. You need 64-bit Windows 10 (version 1803 or later) or Windows 11.

1. Open the [latest release](../../releases/latest) and download the bird you like:
   - `ViPet-masked-lovebird.exe`: blue, with a black head and white chest
   - `ViPet-green-lovebird.exe`: green, with a peach face
2. Put it anywhere you like and double-click it.
3. If Windows says it **protected your PC**, choose **More info**, then **Run anyway**. Windows shows this for new programs without a paid signing certificate. To check your download first, run `Get-FileHash` and the file name in PowerShell, for example `Get-FileHash ViPet-green-lovebird.exe`, and compare the result with `SHA256SUMS.txt` on the release page.

The settings window opens each time you start ViPet. If you do not see it, look behind your other windows. Close it when you are done; the bird stays.

## Controls

| To do this | Do this |
|---|---|
| Pet it | Rub the mouse pointer back and forth over it, without pressing a button |
| Surprise it | Click it. Click three times quickly and it gets annoyed and flies off |
| Pick up the bird | Hold the left mouse button on it and drag |
| Drop or throw it | Let go; it keeps the speed of your mouse, then flies off or lands |
| Pause, mute, open settings, or quit | Right-click the bird |

A paused bird takes a nap where it is until you turn **Pause** off.

The bird also watches your pointer when it is close.

Clicks on the empty space around the bird go through to whatever is behind it.

## Settings

The settings open when you start ViPet. While it is running, right-click the bird and choose **Settings**, or start ViPet again. Changes apply right away.

**Clingy** is how much the bird wants your attention:

| Level | What it does |
|---|---|
| Off | Lives its own life. It reacts when you pet, click, or pick it up, but never touches your pointer and leaves nothing on the screen |
| Mild (default) | Sometimes follows your pointer or lands on it. Leaves feathers, and now and then a note. They fade away by themselves |
| Needy | All of that more often, and it sometimes flies off with your pointer in its beak, for up to three seconds |

**To get your pointer back,** shake the mouse, keep pulling, or click. A click while the bird has your pointer only touches the bird, never what is behind it.

You can also set the volume, mute the sound, let ViPet stay visible during fullscreen games and videos (it hides by default), and start ViPet with Windows (off by default; the settings stay closed then).

## Common questions

**I started it a second time and got only the settings.** Only one ViPet runs at a time, so starting it again opens the settings of the bird you already have.

**How do I switch to the other bird?** Quit ViPet, then start the other file. Only one bird runs at a time, and both use the same settings. To have the new bird start with Windows, turn on **Start ViPet with Windows** in its settings; it then replaces the other one.

**The bird is sitting on my pointer. Can I still click?** Yes, your clicks go straight through it. It leaves within about eight seconds, or right away if you jerk the mouse.

**I hear nothing.** Check **Mute sound** and the volume in Settings, and ViPet's volume in the Windows volume mixer.

**Can I remove a note?** Click it, or wait about 14 seconds.

**The bird disappeared.** It hides while a fullscreen app is in front on its screen, and comes back about a second after you leave it. To reach the settings in the meantime, start ViPet again.

**How do I move the bird to another screen?** Drag it there. It stays on that screen until you move it again.

**Why did it fly away from my window?** It gets startled when the window under it moves, and falls when that window closes or gets covered.

**Why does it never sit on some windows?** It needs a visible top edge with room above it, so it skips maximized windows and ones close to the top of the screen.

**Can ViPet see what is in my windows?** It only checks their position, size, and whether they have a title. It never reads their contents. It also checks where your mouse pointer is, so the bird can react to it, and does not record it.

**How do I update?** Quit ViPet and replace the file with the new one. Your settings stay.

**I moved the file and ViPet no longer starts with Windows.** Start it from the new place and turn on **Start ViPet with Windows** again.

**How do I remove it?** Turn off **Start ViPet with Windows**, quit ViPet, and delete the file. Your settings are in `%APPDATA%\ViPet`; delete that folder too. ViPet saves nothing else.

## Make your own character

Put a folder named `characters` beside the ViPet program, with one folder inside it for each character. Once there is one, a **Character** list appears in Settings.

```
characters/
  my-bird/
    character.toml     name, author, license, size, animation speeds
    idle/00.png ...    required
    walk/00.png ...    optional, like all other animations
    sleep/00.png ...
    props/             optional feather.png
    sounds/sing/00.wav optional, and more names (16-bit WAV)
```

- Use PNGs with a transparent background, all the same size (256×256 or larger).
- Draw the character facing **right**. ViPet mirrors it for left.
- Keep the feet at the same height in every standing frame, and set that height as `baseline`.

The animations ViPet knows are `idle`, `walk`, `hop`, `fly`, `carry` (flying off with the pointer), `fall`, `held`, `sleep`, `preen`, `sing`, `play`, `happy` (petted), `surprised` (clicked), `annoyed` (clicked too often), and `look_up` (watching the pointer). Your character skips or simplifies anything you leave out.

Start from a copy of [characters/green-lovebird](characters/green-lovebird): its `character.toml` explains every setting and holds the texts of the notes. Your character appears the next time you open Settings. For a quick test, start the program with the folder name after it.

## For developers

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools with the Windows SDK. Run `cargo build --release`, then start `target\release\vipet.exe`.

| Command | What it does |
|---|---|
| `cargo test` | Runs the tests |
| `cargo run --release -p artgen` | Redraws both lovebirds, their icons, and the picture above, and remakes the sounds, **overwriting** those files |
| `powershell -ExecutionPolicy Bypass -File tools\measure.ps1` | Measures memory and CPU |
| `powershell -ExecutionPolicy Bypass -File tools\package.ps1` | Builds the files for a release into `dist` |

Each program has one character built in: the one in `characters` that the `VIPET_CHARACTER` environment variable names, or `masked-lovebird`. `tools\package.ps1` builds one program for each bird; to build only one, add `-Characters green-lovebird`.

[CHANGELOG.md](CHANGELOG.md) lists what changed. [docs/RELEASING.md](docs/RELEASING.md) explains how to publish a version.

Code layout: `src/behavior.rs` decides what the pet does, `src/scenery.rs` finds window edges to stand on, `src/character.rs` loads artwork and sounds, `src/settings.rs` keeps the user's choices, and `src/platform/` holds everything specific to Windows.

## License and credits

- Code: [MIT](LICENSE)
- Lovebird artwork, icon, and sounds: original to this project, [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)
