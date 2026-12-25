# Bird size setting

Status: **brief approved by the customer on 2026-12-25**, with all recommended values. Built on the branch `bird-size` and verified on Windows, where the customer tried it and is satisfied. The customer approved pushing it for testing, but **not releasing**: no merge, tag or release until they say so. Android is being tested by GitHub on the pull request.

## Problem

The bird has one fixed size. On a phone it feels too big, and on Windows nobody can change it.

## Scope

A **Size** slider in the settings of both systems, kept between starts. 100% is today's size.

| | Smallest | Largest | Default |
|---|---|---|---|
| Android | 50% | 100% | 75% |
| Windows | 50% | 100% | 100% |

Out of scope: new art, resizing with a gesture or the mouse wheel, a size for each character.

## Acceptance criteria

1. Both settings pages have a Size slider in steps of 5% that shows the percentage.
2. The bird on the screen changes right away, without a restart, and its feet stay on the ground.
3. The size is kept after a restart. A missing or damaged value gives the default, and one out of range the nearest limit.
4. At every size it walks without sliding feet, stays on the screen, and can be clicked, petted, picked up and thrown.
5. On Windows, a stolen pointer is still at the tip of the beak, and a note is still held by it, at every size.
6. Notes keep their size, so that their text stays readable. Feathers follow the bird.
7. On Android, the window that takes touches shrinks with the bird.
8. Someone who updates on Windows sees no change until they move the slider.
9. Windows stays under 50 MB of memory. README and changelog describe the setting.

## Facts

- Measured on the masked lovebird, standing: 75 points high at 100%, 56 at 75%, 38 at 50%.
- The art is 256 pixels for 128 points, so it is stretched when size x display scaling is over 200%.
- 101 frames are kept in memory. Calculated: 27 MB at 200% display scaling, and 60 MB there with a bird of 150%.

## Assumptions

- Android has no saved size yet, so the bird of current users shrinks to 75% when they update.
- A smaller bird also moves more slowly, in proportion, because its steps are shorter.

## Design

- **Two scales.** `Character::load(source, display_scale, size)`: `display_scale` stays the monitor's, and the new `scale` = `display_scale` x `size` is the bird's. `World::scale()` returns the bird's, so its steps, hops, flights, petting and reach all shrink with it.
- **What belongs to the screen and not to the bird** uses `display_scale`: the width of a note, how deep the taskbar is, and how far a finger may move before it is petting.
- **Setting.** `size` in `settings.toml`, in percent, 100 by default. A wrong type gives the default and does not touch the other settings; a number out of range gives the nearest limit; others are rounded to 5.
- **`Pet::resized`** after every change: lets go of the pointer and of a note, and moves a bird that would now be partly past the side, or its flight, to where the new size fits. A bird that is getting a note walks back in by itself.
- **Windows.** A Size row (label, slider, percentage) between Character and Clingy. It applies while dragging, like the volume, and is saved when the slider is let go.
- **Android.** "Size of the bird: 75%" and a slider in the app, above the Dock part. `Bird.setSize` reloads the art; the service then makes a new bitmap and resizes the window in place. The art keeps the same sharpness on the screen as now. The size is saved even while the bird is not there.
- Reloading the art takes about 100 ms on the development PC at 100% display scaling and 320 ms at 200%, so it happens once per 5% step, and on Android only once the slider rests for a moment.
- Rejected: scaling the finished picture instead of reloading. It needs no reload, but Windows would show a blurred bird, and its clicks and distances would need the second scale anyway.

## Challenge (QA) and decisions

- Changed: throw limit, hops and turning use the bird's scale on both systems; a flight to a note is aimed again; a bird that is coming back is never moved; the longest chase lasts longer for a small bird, so that it still crosses the screen; a failed load brings the old size back; a held bird stays under the pointer or the finger.
- Measured: while the size changes at 200% display scaling, memory peaked at 64 MB, because two sets of pictures existed for a moment. Now the old ones are freed first, and it peaks at 41 MB. An added character still needs both, because it may fail to load.
- Accepted: when the size changes in the seconds after the bird let go of a note, there can be a gap of up to 14 points between them.

## Verification

QA ran the program and extra tests. Criteria 1 to 6, 8 and 9 pass on Windows, after one fix: a size set with the mouse wheel was shown but not saved. The volume had the same fault, and is fixed too. For Android, the Rust half passes its tests, and the Java half has only been read. `tools/android-smoke.sh` checks the slider, the window and the saved size on emulators once the branch is on GitHub.

Known: a `settings.toml` that is not valid TOML still resets every setting, as before. An added character can need up to 64 MB for a moment while its size changes at 200% display scaling.
