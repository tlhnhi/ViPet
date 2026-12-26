# A friendlier settings screen, and one permission less

Status: **brief approved by the customer on 2026-12-26**, with a temporary branch on GitHub for the Android checks. In design. Branch: `settings-redesign`.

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
