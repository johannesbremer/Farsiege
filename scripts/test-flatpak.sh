#!/usr/bin/env bash
# Run in a private CI user installation under dbus-run-session.
set -euo pipefail
cd "$(dirname "$0")/.."
app=io.github.johannesbremer.riftward
arch=$(uname -m)
: "${RUNNER_TEMP:?Use an isolated temporary directory for the Flatpak test}"
export XDG_RUNTIME_DIR="$RUNNER_TEMP/wayland"
export FLATPAK_USER_DIR="$RUNNER_TEMP/flatpak-user"
install -d -m 700 "$XDG_RUNTIME_DIR"
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y --noninteractive flathub org.freedesktop.Platform//26.08
flatpak install --user -y --noninteractive --no-related flathub org.freedesktop.Sdk//26.08
scripts/package-linux.sh
flatpak install --user -y --noninteractive --bundle "dist/Riftward-linux-$arch.flatpak"
ref=$(flatpak info --user --show-ref "$app")
echo "Installed $ref"
[[ "$ref" == "app/$app/$arch/stable" ]]
flatpak info --user --show-permissions "$app" | tee "$RUNNER_TEMP/permissions.ini"
python3 scripts/check-flatpak.py <"$RUNNER_TEMP/permissions.ini"

export WAYLAND_DISPLAY=riftward-ci
weston --backend=headless-backend.so --socket="$WAYLAND_DISPLAY" --idle-time=0 \
  --width=1600 --height=900 --log="$RUNNER_TEMP/weston.log" &
compositor=$!
trap 'kill "$compositor" 2>/dev/null || true' EXIT
for _ in {1..100}; do
  if [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then break; fi
  sleep 0.1
done
if [[ ! -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then cat "$RUNNER_TEMP/weston.log"; exit 1; fi

# Prove the sandbox cannot see an ordinary host file and that the actual
# installed game can write a rendered frame into its own private data.
probe="$RUNNER_TEMP/host-only"
touch "$probe"
# Expand inside the sandbox, not in the host shell.
# shellcheck disable=SC2016
flatpak run --user --command=sh "$app" -ec 'test ! -e "$1"; test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"' sh "$probe"

# Give Flatpak a Unix socket to discover without connecting to any audio device.
# The client enables sound only for launches where Flatpak sets PULSE_SERVER.
install -d -m 700 "$XDG_RUNTIME_DIR/pulse"
python3 -c 'import socket, sys; socket.socket(socket.AF_UNIX).bind(sys.argv[1])' "$XDG_RUNTIME_DIR/pulse/native"
check_silent_launch() {
  # shellcheck disable=SC2016
  flatpak run --user --command=sh "$app" -ec 'test -z "${PULSE_SERVER:-}"; test ! -S "$XDG_RUNTIME_DIR/pulse/native"'
}
check_silent_launch
# shellcheck disable=SC2016
flatpak run --user --socket=pulseaudio --command=sh "$app" -ec 'test -n "$PULSE_SERVER"; test -S "${PULSE_SERVER#unix:}"'
check_silent_launch
echo "Verified that the audio socket is only available for the opted-in launch."

capture="$HOME/.var/app/$app/data/smoke.png"
timeout 240 flatpak run --user --unshare=network --env=WGPU_BACKEND=vulkan "$app" \
  --mute --drill skyway --demo --ticks 217 --screenshot "$capture"
test -s "$capture"
file "$capture" | grep 'PNG image data'

online="$HOME/.var/app/$app/data/match.png"
scripts/with-room.sh timeout 240 node clients/linux/check-room.mjs "$online" \
  flatpak run --user --env=WGPU_BACKEND=vulkan "$app"
test -s "$online"
file "$online" | grep 'PNG image data'
