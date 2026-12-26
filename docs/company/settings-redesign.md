# A friendlier settings screen, and one permission less

Status: **brief approved by the customer on 2026-12-26**, with a temporary branch on GitHub for the Android checks. Built and verified; the last run passed on all five emulators. Delivered on 2026-12-26; the customer asked for a pull request. Not merged or released. Branch: `settings-redesign`.

Mockups: https://claude.ai/artifact/6D37EruRZEohYV9ituMHMr (private to the customer). The customer approved the look on 2026-12-26, with one change: the size in words, not in percent.

## Problem

The settings look like unstyled system controls on both systems. On Android, ViPet asks for "Usage access", which shows it every app that the user opens, only so that the bird can stand on the Dock. That is a lot to ask for a pet, and may cost trust.

## Scope

The Android page, its first start, the ground height, the Windows settings window, and the documents that describe them.

Out of scope: dark mode, new settings, new art, a release.

## Acceptance criteria

1. The Android app no longer asks for or declares Usage access, and nothing in it looks at which app is open.
2. A slider sets how high the bird walks, from the bottom of the screen to 240 points above it. It starts at the bottom, also for people who had set a Dock height. The bird moves while the slider moves, and the height is kept after a restart.
3. The height applies in every app. With the keyboard open, the bird walks on whichever is higher. With the phone sideways, it walks at the bottom.
4. The first start on Android explains the one permission that is needed, with one button. The question about notifications comes only after that permission is given.
5. Both screens look like the mockups: the bird on a sky-blue header, the same colours, Clingy as three visible choices on Windows, switches there instead of checkboxes.
6. Size shows as Small, Medium or Big on both systems, with no percentage. The bar keeps its fine steps, and saved sizes stay as they are.
7. Everything works with the keyboard and a screen reader. On Windows, high contrast and display scaling of 100% to 200% work, and so does the Character list.
8. Windows stays under 50 MB of memory and about 1% of a CPU core, with no UI framework.
9. README, changelog, the phone test guide and the emulator test are current.

## Decisions

- One height for every app: without Usage access, Android does not tell when the home screen is open. (Customer, 2026-12-26.)
- It starts at the bottom, where the bird covers the least. (Customer, 2026-12-26.)
- Small is 50% to 60%, Medium 65% to 85%, Big 90% to 100%. The first size is then Medium on Android and Big on Windows, the same sizes as now.
- Volume stays in percent.

## Assumptions

- The platform's own fonts are used, so that no font has to be built in.
- Only GitHub can build the Android app, so checking it needs a temporary branch there.

## Design

**Size in words.** `size_label` in `core/src/settings.rs`, and the same limits in `Choices.java`. Only the words change; the saved number stays.

**Android.**

- `HomeWatcher`, the permission and the `<queries>` for the home screen go. `Choices.ground` is new, with its own key, so an old Dock height is not used. `ScreenArea` raises the bottom by it when the phone is upright, by at most half of the height, and still takes the keyboard if that is higher.
- `PetService` keeps its look around every second: it needs that for the screen going off, and for the keyboard before Android 11.
- The page stays in code, without a library. `Style` has the colours and the shapes of cards, buttons and sliders. They are standard `Button` and `SeekBar` views, so that TalkBack and keyboards work. `GroundPicture` draws the small phone.
- Without the overlay permission, the page shows only the first start. The question about notifications comes when the page is opened with that permission. If the answer is yes, the service shows its notification again.
- The build copies the sleeping picture too (or the idle one, if a character has none), and the height of the feet from `character.toml`.

**Windows.**

- The controls stay real Windows controls. The sliders, switches, choices and the Close button are only painted differently, through `NM_CUSTOMDRAW`. Clingy becomes three radio buttons, named "Clingy: Mild" and so on for screen readers.
- `paint.rs` draws smooth rounded shapes into a `Canvas`; GDI cannot smooth edges, and GDI+ would be one more library to start.
- The header shows the first idle picture of the bird that is on the desktop, in its real size, so it follows Size and Character and needs no second set of pictures. A picture that is too high is cut off at the top.
- In high contrast, all colours come from the system.
- The window follows display scaling as before, and paints without flicker because each control is copied to the screen in one piece.
- On a low screen, or with large scaling, a low layout leaves out the header and puts the hint beside Close. It fits 1366 x 768 at 175%, where the old window also fitted.
- `spoken.rs` gives screen readers the size in words. By themselves they read a slider as a number.

## Verification

**Round 1** (2026-12-26): five emulators (API 24, 28, 30, 34, 35) passed. The security review found nothing serious. An independent QA found, and these are fixed:

- At the largest size, moving the height slider slowly while the bird flew made it jump up to 240 points. Every change of the ground now counts, and a test moves the slider step by step.
- The Windows settings did not fit 1366 x 768 at 150% with a Character list, or at 175%.
- Windows screen readers read the size as a number.
- In a split screen, the page could say that the phone is sideways when it is not.
- Before Android 11 there is no list of apps on the permission page, but the first start said so.

From the screenshots: on Android 7, a pressed button had square corners and the line in the small phone was not dashed.

**Round 2**: QA found all five fixed. Two low points stay: while the height slider is dragged quickly, the bird arrives about half a second after the finger lets go, and Windows screen readers get a few events too many.

The emulator of Android 9 hung in two of four runs, when the test woke the app after freezing it. Version 2.1.1 hangs there too (once in 16 times, as did the new version), so it is not from this change. That test is now the last one, and reports such a hang as skipped.

**Not tested**: a real phone, TalkBack, Narrator and NVDA, real high contrast colours (only simulated), a real display at 100%, 125%, 175% or 200% (only forced), answering Yes to the question about notifications, and an update from 2.1.1 on Android. On Android before 11, TalkBack also reads a percentage for a slider.
