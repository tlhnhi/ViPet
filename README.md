# ViPet

![A cartoon lovebird walking, singing, playing with a ball, showing hearts, and sleeping](assets/banner.png)

A small lovebird that lives on your Windows desktop or [Android phone](#on-android), in blue, green, or yellow and blue. It walks and hops along your taskbar, flies around, perches on your windows, sings, plays with its ball, and takes naps. It also likes attention, and you choose how much.

ViPet is free and open source. It has no account, ads, or tracking, and it never uses the internet.

## Get ViPet

### On Windows

ViPet is one file. There is nothing to install. You need 64-bit Windows 10 (version 1803 or later) or Windows 11.

1. Open the [latest release](../../releases/latest) and download the bird you like:
   - `ViPet-masked-lovebird.exe`: blue, with a black head and white chest
   - `ViPet-green-lovebird.exe`: green, with a peach face
   - `ViPet-euwing-lovebird.exe`: light blue, with a yellow head and chest and blue wings
2. Put it anywhere you like and double-click it.
3. If Windows says it **protected your PC**, choose **More info**, then **Run anyway**. Windows shows this for new programs without a paid signing certificate. To check your download first, run `Get-FileHash` and the file name in PowerShell, for example `Get-FileHash ViPet-green-lovebird.exe`, and compare the result with `SHA256SUMS.txt` on the release page.

The settings window opens each time you start ViPet. If you do not see it, look behind your other windows. Close it when you are done; the bird stays.

### On Android

For phones with Android 5 or later, with the masked or the euwing lovebird.

1. On your phone, open the [latest release](../../releases/latest) and download one bird: `ViPet-masked-lovebird.apk` or `ViPet-euwing-lovebird.apk`. Installing the other one later replaces it.
2. Open the file. Android asks whether your browser may install apps; allow it. If Play Protect warns about an unknown app, choose to install anyway.
3. Open **ViPet**, tap **Open the permission page**, and let ViPet display over other apps. That is the only permission the bird needs. On Android 13 or later, ViPet then asks whether it may show notifications; they are for its controls and are optional.

Tap the bird, rub it, or hold your finger on it to pick it up. Now and then it loses a feather, which falls and fades away. It walks along the bottom of the screen, and on top of the keyboard when that is open. To let it walk higher, for example on top of the icons of your home screen, move the slider under **Where it walks** in ViPet. It then keeps that height in every app while you hold the phone upright. Pause, mute and quit are in the notification and in the app. If the bird is too large or too small for you, move the slider under **Size**, from Small to Big; it starts at Medium.

**My bird is gone after I locked the phone.** When the screen has been off for a minute, the bird goes to its nest to rest and ViPet ends. Tap the notification "Your bird went home", or open ViPet, to bring it back.

**I hear nothing on my phone.** The bird is silent on purpose while your phone is on silent or vibrate, and during a call. Open ViPet: under **Volume** it says whether you can hear the bird now, and if not, why. Its sounds follow the media volume of your phone.

Some apps, such as Contacts on newer versions of Android, hide everything that floats over them, and the bird with it. [docs/ANDROID-TESTING.md](docs/ANDROID-TESTING.md) has test cases for anyone who wants to help. The rest of this page is about Windows.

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

When you move the pointer to the taskbar, the bird often runs at it with an open beak. Move the pointer away or click, and it stops. If it catches the pointer, it flies off with it for up to three seconds. It does not do this from the top of a window, during a nap, or with **Clingy** set to Off.

Clicks on the empty space around the bird go through to whatever is behind it.

## Settings

The settings open when you start ViPet. While it is running, right-click the bird and choose **Settings**, or start ViPet again. Changes apply right away.

**Clingy** is how much the bird wants your attention:

| Level | What it does |
|---|---|
| Off | Lives its own life. It reacts when you pet, click, or pick it up, but never touches your pointer and leaves nothing on the screen |
| Mild (default) | Sometimes follows your pointer or lands on it, and often tries to grab it near the taskbar. Loses feathers, and now and then drags in a note from the side of the screen. They fade away by themselves |
| Needy | All of that more often, and it sometimes comes to take your pointer from anywhere on its screen |

**To get your pointer back,** shake the mouse, keep pulling, or click. A click while the bird has your pointer only touches the bird, never what is behind it.

**Size** goes from Small, half its full size, to Big, which it is at first. Its notes keep their size, so that you can read them. A smaller bird also takes smaller steps, so it gets around more slowly.

**Tell me when Claude is done** is for people who use Claude Code in a terminal; see [below](#when-claude-is-done).

You can also set the volume, mute the sound, let ViPet stay visible during fullscreen games and videos (it hides by default), and start ViPet with Windows (off by default; the settings stay closed then).

## When Claude is done

If you use [Claude Code](https://claude.com/claude-code) in a terminal, the bird can watch its sessions and tell you when you are needed. Turn on **Tell me when Claude is done** in Settings; it is off at first. The line below it says how many sessions the bird watches.

- **Blue panel, DONE:** a session that worked for at least 30 seconds has finished. It shows the name of the project's folder and how long Claude worked, and fades after 20 seconds.
- **Amber panel, NEEDS YOU:** a session waits for your permission or your answer. It fades when you have answered, or after 60 seconds.

The bird runs with the panel to a place near the middle of the screen, just above the taskbar. Long names take several lines. The panel flashes six times and then twice every six seconds, so that you notice it. It does not flash if animations are off in Windows.

Click a panel to remove it. While you are away from the mouse and keyboard, it stays until you are back. While the bird is paused or hidden, the news waits. This also works with **Clingy** set to Off.

Good to know:

- The folder names are on your screen, also while you share it.
- Stopping Claude yourself looks the same as finishing.
- The bird sees sessions that run in Windows on this computer, not those in WSL or in the cloud.
- It reads files that Claude Code does not document, so an update of Claude Code can end this until ViPet has an update too. Settings then says that it cannot read the sessions.

## Common questions

**I started it a second time and got only the settings.** Only one ViPet runs at a time, so starting it again opens the settings of the bird you already have.

**How do I switch to another bird?** Quit ViPet, then start the other bird's file. Only one bird runs at a time, and they all use the same settings. To have the new bird start with Windows, turn on **Start ViPet with Windows** in its settings; it then replaces the previous one.

**The bird is sitting on my pointer. Can I still click?** Yes, your clicks go straight through it. It leaves within about eight seconds, or right away if you jerk the mouse.

**I hear nothing.** Check **Mute sound** and the volume in Settings, and ViPet's volume in the Windows volume mixer.

**Can I remove a note?** Click it, or wait about 14 seconds. Panels about Claude stay a little longer.

**The bird disappeared.** It hides while a fullscreen app is in front on its screen, and comes back about a second after you leave it. To reach the settings in the meantime, start ViPet again.

**How do I move the bird to another screen?** Drag it there. It stays on that screen until you move it again.

**Why did it fly away from my window?** It gets startled when the window under it moves, and falls when that window closes or gets covered.

**Why does it never sit on some windows?** It needs a visible top edge with room above it, so it skips maximized windows and ones close to the top of the screen.

**Can ViPet see what is in my windows?** It only checks their position, size, and whether they have a title. It never reads their contents. It also checks where your mouse pointer is, so the bird can react to it, and does not record it.

**Can ViPet see what I do in Claude?** Only if you turn on **Tell me when Claude is done**, and then only the small status files that Claude Code keeps for its sessions, in `.claude\sessions` or the folder that you chose for Claude Code. It also asks Windows whether those sessions are still running. ViPet uses four things from it: whether the session is working, since when, the folder it works in, and when its program started. It does not use anything else in there, never opens your conversations, keys or Claude settings, and saves and sends nothing.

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

The animations ViPet knows are `idle`, `walk`, `hop`, `fly`, `carry` (flying off with the pointer), `chase` (running to grab the pointer), `fall`, `held`, `sleep`, `preen`, `sing`, `play`, `happy` (petted), `surprised` (clicked), `annoyed` (clicked too often), and `look_up` (watching the pointer). Your character skips or simplifies anything you leave out. To leave an animation out, also delete its `[animations.…]` part from `character.toml`; otherwise the character does not load.

Start from a copy of [characters/green-lovebird](characters/green-lovebird): its `character.toml` explains every setting and holds the texts of the notes. Your character appears the next time you open Settings. For a quick test, start the program with the folder name after it.

### Build your own program

You can also build a ViPet program with your character inside, without changing any code. You need the tools listed under [For developers](#for-developers).

1. Get the source code of ViPet and put your character's folder in its `characters` folder, for example `characters/my-bird`.
2. If you want your own program icon, add an `icon.ico` to that folder. Without one, the icon is made from `idle/00.png`.
3. In the ViPet folder, run this. It empties the `dist` folder first:
   ```
   powershell -ExecutionPolicy Bypass -File tools\package.ps1 -Characters my-bird
   ```

Your program is `dist\ViPet-my-bird.exe`. If you share it, share the `LICENSES.txt` beside it too, and make sure you have the right to share the artwork and sounds. Say that you made it: the only official ViPet programs are the ones on this project's [releases page](../../releases).

## For developers

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools with the Windows SDK. Run `cargo build --release`, then start `target\release\vipet.exe`.

| Command | What it does |
|---|---|
| `cargo test` | Runs the tests |
| `cargo run --release -p artgen` | Redraws all the lovebirds, their icons, and the picture above, and remakes the sounds, **overwriting** those files |
| `powershell -ExecutionPolicy Bypass -File tools\measure.ps1` | Measures memory and CPU |
| `powershell -ExecutionPolicy Bypass -File tools\package.ps1` | Builds the files for a release into `dist` |

Each program has one character built in: the one in `characters` that the `VIPET_CHARACTER` environment variable names, or `masked-lovebird`. `tools\package.ps1` builds one program for each bird; to build only one, add `-Characters green-lovebird`.

[CHANGELOG.md](CHANGELOG.md) lists what changed. [docs/RELEASING.md](docs/RELEASING.md) explains how to publish a version.

Code layout: `core/` is what every system shares: `behavior/` decides what the pet does, `scenery.rs` finds window edges to stand on, `character.rs` loads artwork and sounds, `props.rs` makes feathers fall and things fade, and `settings.rs` keeps the user's choices. `src/platform/` holds everything specific to Windows.

`android/` has the Android app: `android/native` is its Rust half, and `android/app` the Java half. GitHub builds it and tries it on emulators, so you need no Android tools; to build it yourself, see the top of `tools/package-android.ps1`.

## License and credits

- Code: [MIT](LICENSE)
- Lovebird artwork, icon, and sounds: original to this project, [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)
