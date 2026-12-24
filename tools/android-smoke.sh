#!/bin/bash
# Tries an APK on the running emulator: does the bird appear, react, survive, and rest with the screen off?
# Usage: tools/android-smoke.sh app.apk folder-for-screenshots
set -euo pipefail
apk=$1 out=$2 app=io.github.tlhnhi.vipet
mkdir -p "$out"
trap 'adb logcat -d > "$out/logcat.txt" || true; adb shell dumpsys window windows > "$out/windows.txt" || true' EXIT
fail() { echo "FAILED: $1"; adb exec-out screencap -p > "$out/failed.png" || true; exit 1; }
shot() { adb exec-out screencap -p > "$out/$1.png"; }
# Left, top, right and bottom of the bird's window.
bird() {
    adb shell dumpsys window windows | tr -d '\r' | awk '/Window #.*ViPet bird/ {on=1} on && match($0, /[ m][Ff]rame=\[-?[0-9]+,-?[0-9]+\]\[-?[0-9]+,-?[0-9]+\]/) {print substr($0, RSTART, RLENGTH); exit}' \
        | sed 's/.*=\[//; s/\]\[/ /; s/,/ /g; s/\]//'
}
cpu() { adb shell "cat /proc/$1/stat" | awk '{print $14 + $15}'; } # In hundredths of a second.

sdk=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
adb install -r "$apk"
adb logcat -c
adb shell am start -W -n $app/.MainActivity
sleep 4; shot 1-permission-page
[ -z "$(bird)" ] || fail 'the bird shows without permission'
adb shell appops set $app SYSTEM_ALERT_WINDOW allow
[ "$sdk" -lt 33 ] || adb shell pm grant $app android.permission.POST_NOTIFICATIONS
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity
sleep 4; shot 2-control-page
[ -n "$(bird)" ] || fail 'no bird after the permission'
adb shell input keyevent HOME
sleep 2; shot 3-home
pid=$(adb shell pidof $app | tr -d '\r')

read -r l t r b <<< "$(bird)"; echo "bird at $l $t $r $b"
x=$(((l + r) / 2)) y=$(((t + 2 * b) / 3))
adb shell input tap $x $y; shot 4-tapped
read -r l t r b <<< "$(bird)"; x=$(((l + r) / 2)) y=$(((t + 2 * b) / 3))
# Hold it, carry it up, and look while it is up there.
adb shell input draganddrop $x $y $x $((y / 3)) 2500 & drag=$!
sleep 2; shot 5-carried; wait $drag; shot 6-dropped
echo "after the drag: $(bird)"
sleep 6
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
sleep 4; shot 7-turned; echo "turned: $(bird)"
adb shell settings put system user_rotation 0
sleep 3

awake=$(cpu "$pid"); sleep 15; awake=$(($(cpu "$pid") - awake))
adb shell input keyevent SLEEP; sleep 2
dark=$(cpu "$pid"); sleep 15; dark=$(($(cpu "$pid") - dark))
adb shell input keyevent WAKEUP; adb shell wm dismiss-keyguard || true
sleep 3; shot 8-woken
echo "CPU in 15 seconds: $((awake * 10)) ms with the screen on, $((dark * 10)) ms with it off"
adb shell dumpsys meminfo $app | grep -E 'TOTAL|Native Heap|Dalvik Heap' | head -4 || true
[ "$dark" -le 5 ] || fail 'the bird works while the screen is off'
[ "$(adb shell pidof $app | tr -d '\r')" = "$pid" ] || fail 'the app ended or started again'
[ -n "$(bird)" ] || fail 'the bird is gone'
if adb logcat -d | grep -E "FATAL EXCEPTION|Fatal signal.*vipet"; then fail 'it crashed'; fi
echo PASSED
