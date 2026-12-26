#!/bin/bash
# Tries an APK on the running emulator: does the bird appear, react, survive, and rest with the screen off?
# Usage: tools/android-smoke.sh app.apk folder-for-screenshots
set -euo pipefail
apk=$1 out=$2 app=io.github.tlhnhi.vipet
mkdir -p "$out"
# An emulator that stops answering must not hold up the test.
adb() {
    local code=0
    timeout -k 5 60 adb "$@" || code=$?
    [ $code -ne 124 ] || echo "No answer within a minute: adb $*" >&2
    return $code
}
trap 'adb logcat -d > "$out/logcat.txt" || true; adb shell dumpsys window windows > "$out/windows.txt" || true' EXIT
fail() { echo "FAILED: $1"; adb exec-out screencap -p > "$out/failed.png" || true; exit 1; }
shot() { adb exec-out screencap -p > "$out/$1.png"; }
# Left, top, right and bottom of the bird's window.
bird() {
    adb shell dumpsys window windows | tr -d '\r' | awk '/Window #.*ViPet bird/ {on=1} on && match($0, /[ m][Ff]rame=\[-?[0-9]+,-?[0-9]+\]\[-?[0-9]+,-?[0-9]+\]/) {print substr($0, RSTART, RLENGTH); exit}' \
        | sed 's/.*=\[//; s/\]\[/ /; s/,/ /g; s/\]//'
}
# The opacity of the feather's window, and its left, top, right and bottom.
feather() {
    adb shell dumpsys window windows | tr -d '\r' | awk '/Window #/ {on=/ViPet feather/} on' > "$out/feather.txt"
    local alpha; alpha=$(grep -o 'alpha=[0-9.]*' "$out/feather.txt" | head -1 | cut -d= -f2) || true
    echo "${alpha:-1} $(grep -oE '[ m][Ff]rame=\[-?[0-9]+,-?[0-9]+\]\[-?[0-9]+,-?[0-9]+\]' "$out/feather.txt" | head -1 | sed 's/.*=\[//; s/\]\[/ /; s/,/ /g; s/\]//')"
}
visible() { awk -v a="$1" 'BEGIN {exit !(a > 0)}'; }
# Three quick taps on the bird.
annoy() {
    local l t r b x y; read -r l t r b <<< "$(still)"; x=$(((l + r) / 2)) y=$(((t + 2 * b) / 3))
    adb shell "input tap $x $y; input tap $x $y; input tap $x $y"
}
sounds() { adb logcat -d -s ViPet | tr -d '\r' | grep -o 'Sound: .*' || true; }
read_page() {
    adb shell uiautomator dump /sdcard/page.xml > /dev/null 2>&1 || true
    page_text=$(adb shell cat /sdcard/page.xml | tr '>' '\n') || true
}
# The page of the app, with each part on its own line. The tap through the feather can open an old app of the emulator,
# and Android then covers the page with a warning about that app.
page() {
    read_page
    if grep -q 'built for an older version' <<< "$page_text"; then
        echo 'closing a warning about another app'; adb shell input keyevent 4; sleep 1; read_page
    fi
}
# Scrolls from the top of the page until all of something with this text can be seen, and says where it is.
find() {
    local at l t r b
    adb shell "input swipe 60 700 60 1500 150; input swipe 60 700 60 1500 150; input swipe 60 700 60 1500 150"; sleep 1
    for _ in $(seq 8); do
        page; at=$(grep "$1" <<< "$page_text" | grep -o 'bounds="[^"]*"' | head -1 | grep -oE '[0-9]+' | tr '\n' ' ') || true
        if [ -n "$at" ]; then
            read -r l t r b <<< "$at"
            [ $((b - t)) -lt 100 ] || { echo "$at"; return; }
        fi
        adb shell input swipe 60 1300 60 900 400; sleep 1
    done
}
# Waits until the bird is not over this place, and taps it. The bird may be asleep there, for up to a minute.
tap_beside_bird() {
    local l t r b
    for _ in $(seq 120); do
        read -r l t r b <<< "$(bird)"
        if [ "$1" -lt $((l - 40)) ] || [ "$1" -gt $((r + 40)) ] || [ "$2" -lt $((t - 40)) ] || [ "$2" -gt $((b + 40)) ]; then
            adb shell input tap "$1" "$2"; return
        fi
        sleep 1
    done
    fail 'the bird did not leave the place to tap'
}
# Taps the slider for the height, this many percent from its left end.
set_ground() {
    local at l t r b
    adb shell am start -W -n $app/.MainActivity > /dev/null; sleep 2
    at=$(find 'content-desc="Height that the bird walks at'); [ -n "$at" ] || fail 'the page has no slider for the height'
    read -r l t r b <<< "$at"
    tap_beside_bird $((l + 36 + (r - l - 72) * $1 / 100)) $(((t + b) / 2)); sleep 2
}
# The size of the screen the way it is held now, as in 1080x1920.
screen() { adb shell dumpsys window displays | tr -d '\r' | grep -o 'cur=[0-9]*x[0-9]*' | head -1 | cut -d= -f2; }
# pidof cannot be trusted before Android 8.
process() {
    if [ "$sdk" -ge 26 ]; then adb shell pidof $app; else adb shell ps | grep "$app" | awk '{print $2}'; fi | tr -d '\r'
}
cpu() { adb shell "cat /proc/$1/stat" | awk '{print $14 + $15}'; } # In hundredths of a second.

# Waits until the bird stands still and says where.
still() {
    local before='' now
    for _ in $(seq 20); do now=$(bird); [ "$now" != "$before" ] || break; before=$now; sleep 0.3; done
    echo "$now"
}
# The lowest that the feet get in some seconds: the ground, because it flies for a few seconds at most.
ground() {
    local lowest=0 b
    for _ in $(seq 12); do read -r _ _ _ b <<< "$(bird)"; [ "$b" -le "$lowest" ] || lowest=$b; sleep 0.7; done
    echo "$lowest"
}

sdk=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
adb install -r "$apk"
adb logcat -c
adb shell am start -W -n $app/.MainActivity
sleep 4; shot 1-permission-page; page
[ -z "$(bird)" ] || fail 'the bird shows without permission'
grep -q 'text="Open the permission page"' <<< "$page_text" || fail 'the first start does not explain the permission'
package=$(adb shell dumpsys package $app)
! grep -q PACKAGE_USAGE_STATS <<< "$package" || fail 'it still asks for Usage access'
# The page notices the permission by itself, and only then asks about notifications.
adb shell appops set $app SYSTEM_ALERT_WINDOW allow
sleep 5; shot 1-allowed; read_page
[ -n "$(bird)" ] || fail 'no bird right after the permission'
if [ "$sdk" -ge 33 ]; then
    grep -q 'permission_deny_button' <<< "$page_text" || fail 'it does not ask about notifications'
    # A no is an answer: it must not ask again right away.
    read -r l t r b <<< "$(grep 'permission_deny_button' <<< "$page_text" | grep -o 'bounds="[^"]*"' | head -1 | grep -oE '[0-9]+' | tr '\n' ' ')"
    adb shell input tap $(((l + r) / 2)) $(((t + b) / 2)); sleep 3; read_page; shot 1-denied
    ! grep -q 'permission_deny_button' <<< "$page_text" || fail 'it asks about notifications again after a no'
    adb shell pm grant $app android.permission.POST_NOTIFICATIONS
fi
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity
sleep 4; shot 2-control-page
[ -n "$(bird)" ] || fail 'no bird after the permission'
adb shell input keyevent HOME
sleep 2; shot 3-home
pid=$(process); echo "process $pid"

floor=$(ground)
read -r l t r b <<< "$(still)"; echo "bird at $l $t $r $b"
x=$(((l + r) / 2)) y=$(((t + 2 * b) / 3))
adb shell input tap $x $y; shot 4-tapped
read -r l t r b <<< "$(still)"; x=$(((l + r) / 2)) y=$(((t + 2 * b) / 3))
# Hold it, carry it up, and look while it is up there.
if [ "$sdk" -ge 26 ]; then
    adb shell input draganddrop $x $y $x $((y / 3)) 4000 & drag=$!
    sleep 3; read -r _ _ _ up <<< "$(bird)"; shot 5-carried; wait $drag; shot 6-dropped
    echo "carried: from $b up to $up"
    [ "$up" -lt $((b - 200)) ] || fail 'the bird was not carried'
else
    adb shell input swipe $x $y $x $y 1500 # Android 7 can only hold the finger still.
    shot 6-dropped
fi
sleep 6
echo "after the drag: $(bird)"
# Three quick taps make it lose a feather, with sounds. It flies away when it feels like it, so try more than once.
alpha=0
for _ in $(seq 8); do
    annoy
    for _ in $(seq 12); do read -r alpha l t r b <<< "$(feather)"; ! visible "$alpha" || break 2; sleep 0.4; done
done
visible "$alpha" || fail 'it lost no feather'
shot 6-feather; echo "feather at $l $t $r $b, opacity $alpha"
# When it lies still, a tap on it must reach the app behind it. Android 12 and later say so if not.
for _ in $(seq 15); do
    before="$t"; read -r alpha l t r b <<< "$(feather)"
    [ "$t" != "$before" ] || break
    sleep 0.3
done
visible "$alpha" && [ "$b" -ge $((floor - 60)) ] || echo "NOTE: the feather was gone before it lay still ($alpha, $b)"
if [ "$sdk" -ge 31 ]; then
    awk -v a="$alpha" 'BEGIN {exit !(a <= 0.8)}' || fail "the feather is too opaque: $alpha"
    adb shell input tap $(((l + r) / 2)) $(((t + b) / 2)); sleep 1
    ! adb logcat -d | grep 'Untrusted touch' || fail 'the feather blocks touches'
fi
sounds | sort | uniq -c
sounds | awk '/played/ && $3 >= $5 * 0.9 {ok=1} END {exit !ok}' || fail 'Android did not play a whole sound'
# On its page, the volume keys turn the media volume down. The page says that the bird is silent then, and why.
adb shell am start -W -n $app/.MainActivity
sleep 3; adb logcat -c
adb shell "input keyevent 25 25 25 25 25 25 25 25 25 25; input keyevent 25 25 25 25 25 25 25 25 25 25"
sleep 3; shot 6-volume-0; said=''
for _ in $(seq 5); do
    page; said=$(grep -o 'text="You cannot hear[^"]*"' <<< "$page_text") || true
    [ -z "$said" ] || break
    adb shell input swipe 500 1300 500 900 300; sleep 1
done
echo "the page: ${said:-nothing about silence}"
for _ in $(seq 3); do
    annoy; sleep 1; ! sounds | grep -q 'skipped, the media volume' || break
done
sounds | sort | uniq -c
grep -q 'the media volume' <<< "$said" || fail 'the page does not say why the bird is silent'
sounds | grep -q 'skipped, the media volume' || fail 'it plays while the media volume is 0'
adb shell input keyevent 24 24 24 24 24 24 24 24
# The home screen does not turn, but the page of the app does.
adb shell am start -W -n $app/.MainActivity
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
sleep 5; shot 7-turned; size=$(screen); b=$(ground); echo "turned: ground at $b on $size"
# The window ends a few pixels below the feet.
[ "${size%x*}" -gt "${size#*x}" ] || fail 'the screen did not turn'
[ "$b" -le $((${size#*x} + 10)) ] && [ "$b" -gt $((${size#*x} / 2)) ] || fail 'the bird is not on the ground of the turned screen'
adb shell settings put system user_rotation 0
sleep 3
adb shell input keyevent HOME
sleep 2

# With the slider in the middle, it walks higher: on the home screen, in an app and after a restart, but not sideways.
set_ground 50; shot 9-raised-page; inside=$(ground)
adb shell input keyevent HOME; sleep 2; raised=$(ground); shot 9-raised-home
echo "ground: $floor, raised: $raised, on its page: $inside"
[ "$raised" -lt $((floor - 200)) ] && [ "$raised" -gt $((floor - 450)) ] || fail 'the slider does not raise the ground'
[ $((inside - raised)) -le 20 ] && [ $((raised - inside)) -le 20 ] || fail 'the height is not the same in an app'
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity
sleep 4; again=$(ground); echo "after a restart: $again"
[ $((again - raised)) -le 20 ] && [ $((raised - again)) -le 20 ] || fail 'the height was not kept'
pid=$(process)
adb shell settings put system user_rotation 1
sleep 5; shot 10-raised-turned; size=$(screen); b=$(ground); echo "raised and turned: ground at $b on $size"
[ "${size%x*}" -gt "${size#*x}" ] && [ "$b" -gt $((${size#*x} - 200)) ] || fail 'the height also counts sideways'
adb shell settings put system user_rotation 0
sleep 3
adb shell settings put secure show_ime_with_hard_keyboard 1
shown() { adb shell dumpsys input_method | grep -q 'mInputShown=true'; }
# The address of the small test browser. Contacts is the second choice: from about Android 12 it hides
# all floating windows, and before that it may ask about accounts first.
adb shell am start -W -n org.chromium.webview_shell/.WebViewBrowserActivity || true
sleep 5; adb shell input tap 400 140; sleep 4; shot 11-browser
if ! shown; then
    adb shell am start -W -a android.intent.action.INSERT -t vnd.android.cursor.dir/contact
    sleep 5; shot 11-contact
    if ! shown; then adb shell input tap 553 1053; sleep 3; fi
    if ! shown; then adb shell input tap 540 700; sleep 4; fi
fi
if shown; then
    keyboard=$(ground); shot 12-keyboard
    echo "on the keyboard: $keyboard"
    [ "$keyboard" -lt $((raised - 100)) ] || fail 'the keyboard hides the bird'
    adb shell input keyevent BACK
    sleep 4; after=$(ground); echo "after the keyboard: $after"
    [ $((after - raised)) -le 20 ] && [ $((raised - after)) -le 20 ] || fail 'it does not come down after the keyboard'
else
    shot 12-no-keyboard; fail 'the test could not open a keyboard'
fi
set_ground 0; low=$(ground); shot 12-lowered; echo "at the bottom again: $low"
[ "$low" -gt $((floor - 20)) ] || fail 'the slider does not bring it down again'
adb shell input keyevent HOME
sleep 2

awake=$(cpu "$pid"); sleep 15; awake=$(($(cpu "$pid") - awake))
echo "CPU in 15 seconds: $((awake * 10)) ms with the screen on"
# Emulators before Android 7.1 often freeze as a whole when their screen goes off and on, also without ViPet.
dark=0
if [ "$sdk" -ge 25 ]; then
    adb shell input keyevent SLEEP; sleep 2
    dark=$(cpu "$pid"); sleep 15; dark=$(($(cpu "$pid") - dark))
    adb shell input keyevent WAKEUP; adb shell wm dismiss-keyguard || true
    sleep 3; shot 8-woken
    echo "CPU in 15 seconds: $((dark * 10)) ms with the screen off"
    adb logcat -c; heard=''
    for _ in $(seq 4); do annoy; sleep 2; heard=$(sounds); [ -z "$heard" ] || break; done
    [ -n "$heard" ] || fail 'the bird hangs after the screen was off'
else
    echo 'SKIPPED: the screen going off and on'
fi
adb shell dumpsys meminfo $app | grep -E 'TOTAL|Native Heap|Dalvik Heap' | head -4 || true
[ "$dark" -le 5 ] || fail 'the bird works while the screen is off'
[ "$(process)" = "$pid" ] || fail 'the app ended or started again'
[ -n "$(bird)" ] || fail 'the bird is gone'

# After a minute with the screen off it goes to its nest, and a tap on its notification brings it back.
if [ "$sdk" -ge 25 ]; then
    adb shell input keyevent SLEEP; sleep 70
    [ -z "$(bird)" ] || fail 'it did not go to its nest'
    adb shell input keyevent WAKEUP; adb shell wm dismiss-keyguard || true
    sleep 3; adb shell cmd statusbar expand-notifications; sleep 2; shot 8-nest; nest=''
    for _ in $(seq 5); do
        read_page; nest=$(grep 'text="Your bird went home"' <<< "$page_text" | grep -o 'bounds="[^"]*"' | head -1 | grep -oE '[0-9]+' | tr '\n' ' ') || true
        [ -z "$nest" ] || break
        sleep 1
    done
    [ -n "$nest" ] || fail 'no notification says that it went to its nest'
    read -r l t r b <<< "$nest"
    adb shell input tap $(((l + r) / 2)) $(((t + b) / 2)); sleep 4
    adb shell cmd statusbar collapse; sleep 1; shot 8-called-back
    [ -n "$(bird)" ] || fail 'the notification does not bring it back'
    ! adb shell dumpsys notification | grep -q 'Your bird went home' || echo 'NOTE: Android still lists the notification'
    adb logcat -c; heard=''
    for _ in $(seq 4); do annoy; sleep 2; heard=$(sounds); [ -z "$heard" ] || break; done
    [ -n "$heard" ] || fail 'the bird hangs after it came back'
fi

# A tap at the left end of the slider makes the bird smaller, and it stays so after a restart.
wide() { local l r; read -r l _ r _ <<< "$(bird)"; echo $((r - l)); }
adb shell am start -W -n $app/.MainActivity
sleep 3; before=$(wide); slider=$(find 'content-desc="Size of the bird')
[ -n "$slider" ] || fail 'the page has no slider for the size'
read -r l t r b <<< "$slider"
for _ in $(seq 6); do
    tap_beside_bird $((l + 45)) $(((t + b) / 2))
    sleep 3; small=$(wide)
    [ "$small" -ge "$before" ] || break
done
page; grep -q 'text="Small"' <<< "$page_text" || fail 'the page does not name the size'
shot 13-small
echo "width: $before, after the slider: $small"
[ "$small" -lt $((before * 3 / 4)) ] || fail 'the bird did not get smaller'
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity
sleep 4; again=$(wide); echo "after a restart: $again"
[ "$again" -eq "$small" ] || fail 'the size was not kept'
# Quit leaves nothing on the screen.
quit=$(find 'text="Quit"')
[ -n "$quit" ] || fail 'the page has no Quit'
read -r l t r b <<< "$quit"
tap_beside_bird $(((l + r) / 2)) $(((t + b) / 2)); sleep 3; shot 14-quit
! adb shell dumpsys window windows | grep -E 'Window #.*ViPet (bird|feather|feeler)' || fail 'Quit left a window behind'
no_crash() {
    local log; log=$(adb logcat -d)
    ! grep -E "FATAL EXCEPTION|Fatal signal.*vipet" <<< "$log" || fail 'it crashed'
}
no_crash

# A phone may freeze the app before the minute is over. Then it goes to its nest as soon as it can.
# This is the last test, because the emulator of Android 9 sometimes hangs as a whole here, with every version of ViPet.
if [ "$sdk" -ge 25 ]; then
    # Getting the rights to freeze it restarts the connection, and adb may call that an error.
    for _ in $(seq 5); do
        adb root || true; sleep 3; adb wait-for-device || true
        [ "$(adb shell id -u | tr -d '\r')" != 0 ] || break
    done
    adb shell am start -W -n $app/.MainActivity; sleep 3
    tap=$(find 'text="Bring it back"')
    if [ -n "$tap" ]; then read -r l t r b <<< "$tap"; adb shell input tap $(((l + r) / 2)) $(((t + b) / 2)); sleep 3; fi
    [ -n "$(bird)" ] || fail 'the bird does not come back after Quit'
    frozen=$(process); adb shell input keyevent HOME; adb shell input keyevent SLEEP; sleep 3
    adb shell kill -STOP "$frozen"; sleep 65; [ -n "$(bird)" ] || fail 'the test did not freeze the app'
    adb shell input keyevent WAKEUP; code=0; adb shell kill -CONT "$frozen" || code=$?
    if [ $code -eq 124 ]; then
        trap - EXIT
        echo 'SKIPPED: the app after it was frozen, because the emulator hangs'; echo PASSED; exit 0
    fi
    [ $code -eq 0 ] || fail 'the test could not wake the app'
    adb shell wm dismiss-keyguard || true
    sleep 6; [ -z "$(bird)" ] || fail 'it did not go to its nest after the app was frozen'
    echo 'went to its nest after the app was frozen'
    no_crash
fi
echo PASSED
