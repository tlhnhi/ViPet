# Feathers, sound and higher flights

Status: **brief approved by the customer on 2026-12-25.** Built and verified on the local branch `feathers-sound-height`, and delivered. On 2026-12-25 the customer approved publishing it as 2.1.0. The temporary branch on GitHub is deleted.

## Problem

Android has no falling feathers. The customer heard no chirping on a real phone with 2.0.0. On both systems the bird sometimes flies low, near the bottom of the screen.

## Acceptance criteria

1. On Android, feathers sometimes fall when the bird takes off or preens, and always when it is annoyed. They sway down, land and fade, as often as with Clingy on Mild on Windows.
2. Feathers never block touches. None are left after Quit or while the screen is off.
3. A tap makes a clearly audible sound at normal media volume. The app has a volume slider, and says why the bird is silent when it is. It stays silent on vibrate.
4. The emulator test checks that Android really plays the sound.
5. Ordinary flights use 35% to 95% of the height above the bird, mostly 60% and more. On wide screens two in three do, and the rest are at 35% to 60%. Flights to the pointer, escapes on a wide screen and falls stay as they are. (On an upright screen escapes were loops before, and are now as high as the others, so that the feather can be seen.)
6. The bird stays on the screen. Windows stays under 50 MB of memory and about 1% of a CPU core.
7. README, changelog, the phone test guide and `CLAUDE.md` are current.

Out of scope: notes on Android, new sounds or art, a release.

## Findings about the sound

- Not reproduced. The bird is silent on vibrate and silent mode, on purpose. Only one line at the end of a paragraph said so.
- Android always played at volume 40, which is 16% of the samples: a song peaked at about 8% of full scale. There was no setting.
- Android 17 silences apps in the background, but not one with a foreground service like ours.
- The emulator test never looked at sound.

## Design

- **Height** (`flight.rs`). `soar` picks from 60-95% with a chance of 85% on upright screens and 67% on wide ones, else from 35-60%. On a wide screen only a flight that the bird chose itself soars. There the loop is narrower than it is high, and faster, so that the bird is not in the air for too long.
- **Feathers.** `core/src/props.rs` has their fall and fading, for both systems. `Pet::sheds` lets a bird with Clingy off lose feathers as with Mild. On Android the Rust half moves one feather at a time and `step` tells where it is; Java shows it in its own window, which is there from the start, behind the bird, and invisible without a feather.
- **Why one feather:** from Android 12, touches do not pass through windows of another app that together cover more than 80%. The feather's window has at most that opacity, and two that overlap would block touches. A new feather replaces the old one.
- **Sound.** Volume slider in the app, 70 at first (49% of the samples, three times as loud as before). Letting go of it plays a chirp. Under it the page says whether the bird is silent now and why. The test report has the same, and how much of the last sound was played. Each finished sound is written to the Android log, which the emulator test reads.

## Verification

- Final emulator run on GitHub (51756917104): Android 7, 9, 11 and 14 all passed. Whole sounds were played, a feather fell, and on Android 14 it was 80% opaque and a touch passed through it.
- Tests: 76 in the core and 18 for Android pass, and so does clippy. In simulated flights 67% to 71% were high on wide screens (81% with a window near the top) and 86% to 87% on upright ones, between 35% and 95% everywhere.
- Windows, three copies for 75 seconds: 25 MB of memory, 0.2% to 0.8% of one CPU core.
- An independent review found six defects, all fixed: a sideways jump at take-off from a window at the side, high escapes on wide screens, low flights to high windows, a feather that ignored a moving ground, a feather lost when the bird was picked up, and feathers of small birds that faded before landing.
- The checks of the pull request found one more: a bird that was flying while the phone was turned flew on to its old landing spot, off the screen, for some seconds. 2.0.0 did that too. Fixed, with a test.
- Not checked: how loud it is on a real phone, vibrate mode, other Android versions. **The cause of the silence on the customer's phone is not confirmed;** they will test it.
