#!/usr/bin/env bash
# Runs the overlay in a headless GNOME Shell in a container and checks how
# GNOME treats it (check.py). Nothing on the host changes.
#
# Usage: tests/gnome/run.sh stock|patched
#   stock:   Ubuntu's GNOME, without gnome-hide-from-capture.
#   patched: with the patched Mutter packages and the extension of a
#            gnome-hide-from-capture checkout at $HFC_REPO, its packages
#            built with its scripts/build.sh.
#
# Needs the release binary (scripts/cargo.sh build --release) and the
# session image (docker build --target session -t pa-rs-session:26.04 ci/).
#
# PA_CHECK names another script in this folder to run in the session, such
# as measure.py; PA_MEASURE_CMD is passed on to it.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
image="${PA_SESSION_IMAGE:-pa-rs-session:26.04}"
mode="${1:-}"
mounts=(--volume "${root}:/src:ro")
install=":"

die() {
    echo "${0##*/}: $*" >&2
    exit 1
}

[[ -x "${root}/target/release/presenter-assist" ]] || die "build the release binary first"
case "${mode}" in
    stock) ;;
    patched)
        [[ -d "${HFC_REPO:-}/work/debs" ]] || die "set HFC_REPO to a gnome-hide-from-capture checkout with built packages"
        mounts+=(--volume "$(cd "${HFC_REPO}" && pwd):/hfc:ro")
        install="dpkg -i /hfc/work/debs/{gir1.2-mutter-18,libmutter-18-0,mutter-common,mutter-common-bin}_*.deb > /dev/null"
        ;;
    *) die "usage: ${0##*/} stock|patched" ;;
esac

docker run --rm --user root "${mounts[@]}" --env PA_CHECK="${PA_CHECK:-}" --env PA_MEASURE_CMD="${PA_MEASURE_CMD:-}" "${image}" bash -c "set -euo pipefail; ${install}
    # GNOME Shell needs a system bus; without logind's seats folder it uses
    # its stand-in login manager.
    mkdir -p /run/dbus && dbus-daemon --system --fork
    rm -rf /run/systemd/seats
    exec runuser -u ubuntu -- /src/tests/gnome/in-session.sh ${mode}"
