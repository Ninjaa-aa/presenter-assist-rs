#!/usr/bin/env bash
# Starts a headless GNOME Shell (with gnome-hide-from-capture in patched
# mode) and runs check.py in it. Runs inside the container; see run.sh.
set -euo pipefail

readonly UUID="hide-from-capture@ninjaa-aa.github.io"
readonly EXT_DIR="${HOME}/.local/share/gnome-shell/extensions/${UUID}"

shell_eval() {
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
        --method org.gnome.Shell.Eval "$1"
}

wait_for() {
    local _
    for _ in $(seq 100); do
        [[ "$(shell_eval "$2" 2> /dev/null)" == "$3" ]] && return
        sleep 0.3
    done
    fail "timed out waiting for $1"
}

fail() {
    echo "in-session.sh: $1; GNOME Shell log:" >&2
    cat "${XDG_RUNTIME_DIR}/shell.log" >&2
    exit 1
}

in_dbus() {
    local mode="$1" status=0 pids=()

    if [[ "${mode}" == patched ]]; then
        gsettings set org.gnome.shell enabled-extensions "['${UUID}']"
        GSETTINGS_SCHEMA_DIR="${EXT_DIR}/schemas" \
            gsettings set org.gnome.shell.extensions.hide-from-capture hidden-apps "['presenter-assist']"
    fi
    # A plain background, so anything drawn over it shows in the cast.
    gsettings set org.gnome.desktop.background picture-uri ''
    gsettings set org.gnome.desktop.background picture-uri-dark ''
    gsettings set org.gnome.desktop.background picture-options none
    gsettings set org.gnome.desktop.background primary-color '#3465a4'
    gsettings set org.gnome.desktop.background color-shading-type solid
    gsettings set org.gnome.desktop.notifications show-banners false

    # What a GNOME session gives D-Bus-activated services, such as the
    # screen-sharing portal.
    dbus-update-activation-environment XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland \
        WAYLAND_DISPLAY=wayland-0
    pipewire > /dev/null 2>&1 &
    wireplumber > /dev/null 2>&1 &
    gnome-shell --headless --unsafe-mode --virtual-monitor 1280x800 \
        > "${XDG_RUNTIME_DIR}/shell.log" 2>&1 &

    gdbus wait --session --timeout 60 org.gnome.Shell || fail "GNOME Shell did not start"
    if [[ "${mode}" == patched ]]; then
        wait_for "the extension" "Main.extensionManager.lookup('${UUID}')?.state" "(true, '1')"
    fi
    wait_for "GNOME Shell to start" "Main.layoutManager._startingUp" "(true, 'false')"
    shell_eval "Main.overview.hide()" > /dev/null || fail "could not close the overview"
    wait_for "the overview to close" "Main.overview.visible || Main.overview.animationInProgress" "(true, 'false')"

    python3 "/src/tests/gnome/${PA_CHECK:-check.py}" "${mode}" || status=$?
    mapfile -t pids < <(jobs -p)
    kill "${pids[@]}" 2> /dev/null || true
    [[ "${status}" -eq 0 ]] || fail "check.py failed"
}

main() {
    local mode="${1:-}"

    if [[ "${2:-}" == --in-dbus ]]; then
        in_dbus "${mode}"
        return
    fi
    XDG_RUNTIME_DIR="$(mktemp -d)"
    export XDG_RUNTIME_DIR
    # Installed the way users install it, so GNOME can match the window.
    /src/scripts/install-linux.sh /src/target/release/presenter-assist > /dev/null
    if [[ "${mode}" == patched ]]; then
        mkdir -p -- "${EXT_DIR}"
        cp -r -- "/hfc/extension/${UUID}/." "${EXT_DIR}/"
        glib-compile-schemas --strict -- "${EXT_DIR}/schemas"
    fi
    exec dbus-run-session -- "$0" "${mode}" --in-dbus
}

main "$@"
