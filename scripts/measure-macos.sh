#!/usr/bin/env bash
# Measures CPU and memory of the MindsKiBoard that is already running. It asks
# you to set up each case, then reads process counters only. Does not launch,
# change or stop the app. About five minutes.
set -euo pipefail
export LC_ALL=C

name=mindskiboard
settle=5
pid=$(pgrep -x "$name" || true)
case "$pid" in
"") echo "Open target/release/MindsKiBoard.app first." >&2; exit 1 ;;
*[!0-9]*) echo "More than one $name is running; quit all but one." >&2; exit 1 ;;
esac
path=$(ps -o comm= -p "$pid")
case "$path" in
*/debug/*) echo "This is a debug build; measure the release bundle." >&2; exit 1 ;;
esac

# CPU seconds used so far, from [hours:]minutes:seconds.
cpu() { ps -o time= -p "$pid" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; print s }'; }
rss() { ps -o rss= -p "$pid" | tr -d ' '; }

results=""
measure() { # name seconds cpu-target instructions
    echo
    echo "== $1 ($2 s)"
    echo "$4"
    read -r -p "Press Enter when ready, or s and Enter to skip: " answer
    [ "$answer" != s ] || return 0
    echo "Starts in $settle s."
    sleep "$settle"
    echo "Measuring."
    local before start most=0 now
    before=$(cpu)
    start=$(perl -MTime::HiRes=time -e 'print time')
    local end=$((SECONDS + $2))
    while [ "$SECONDS" -lt "$end" ]; do
        sleep 2
        now=$(rss)
        [ "$now" -le "$most" ] || most=$now
    done
    local after stop footprint
    after=$(cpu)
    stop=$(perl -MTime::HiRes=time -e 'print time')
    footprint=$(top -l 1 -pid "$pid" -stats mem | tail -1 | tr -d ' ')
    results+=$(awk -v n="$1" -v c="$after" -v b="$before" -v e="$stop" -v s="$start" \
        -v m="$most" -v f="$footprint" -v t="$3" 'BEGIN {
            cpu = (c - b) / (e - s) * 100; mib = m / 1024
            size = f + 0
            if (f ~ /K/) size /= 1024; else if (f ~ /G/) size *= 1024
            verdict = t == "-" ? "-" : (cpu < t && mib <= 100 && size <= 100 ? "ok" : "OVER")
            printf "| %s | %.2f%% | %.1f MiB | %.0f MiB | %s |", n, cpu, mib, size, verdict }')$'\n'
    printf '\a'
    echo "Done."
}

idle="Then do not touch the mouse or keyboard."
measure "Idle, visible" 60 1 "English, Key effect None, RGB off, keyboard visible. $idle"
measure "Idle, hidden" 60 1 "Hide the keyboard to the menu bar. $idle"
typing="Turn Remap on, click into an empty TextEdit document, and type fast until the beep."
measure "Typing" 30 - "Show the keyboard. $typing"
measure "Typing, RGB and Glow" 30 - "Turn on RGB lighting and Key effect Glow. $typing"
measure "Idle after typing, RGB on" 60 1 "Keep RGB on. $idle"
measure "Idle, Japanese" 60 1 "Turn RGB off, choose Japanese and convert one word (nihongo, Space, Enter). $idle"

echo
echo "macOS $(sw_vers -productVersion), $(sysctl -n machdep.cpu.brand_string), $(date +%F)"
echo "CPU: average, 100% is one core. Resident: highest seen; macOS compresses unused"
echo "memory, which makes it look small. Footprint: at the end, as in Activity Monitor."
echo "Targets while idle: CPU < 1%, resident and footprint <= 100 MiB."
echo
echo "| Case | CPU | Resident | Footprint | Target |"
echo "|---|---|---|---|---|"
printf '%s' "$results"
