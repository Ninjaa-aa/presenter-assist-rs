#!/usr/bin/env bash
# Installs Presenter Assist for the current user, without sudo: the binary
# into ~/.local/bin and the desktop file into ~/.local/share/applications.
# With --remove, takes both away again (and the GNOME shortcuts).
#
# Usage: scripts/install-linux.sh [path/to/presenter-assist] | --remove
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
bin_dir="${HOME}/.local/bin"
app_dir="${XDG_DATA_HOME:-${HOME}/.local/share}/applications"

if [[ "${1:-}" == --remove ]]; then
    if [[ -x "${bin_dir}/presenter-assist" ]]; then
        "${bin_dir}/presenter-assist" shortcuts remove || true
    fi
    rm -f -- "${bin_dir}/presenter-assist" "${app_dir}/presenter-assist.desktop"
    echo "Removed Presenter Assist."
    exit 0
fi

binary="${1:-${root}/target/release/presenter-assist}"
[[ -x "${binary}" ]] || { echo "${0##*/}: no binary at ${binary}; build it first" >&2; exit 1; }
target="${bin_dir}/presenter-assist"
# GLib ignores a desktop file whose Exec program isn't on GNOME's PATH, and
# ~/.local/bin often isn't until the next login: name the binary in full.
case "${target}" in
    *[\"\`\$\\\|\&]*) echo "${0##*/}: can't name ${target} in a desktop file" >&2; exit 1 ;;
esac
# The desktop entry spec writes a literal % as %%.
exec_path="${target//%/%%}"
install -D -m 755 -- "${binary}" "${target}"
mkdir -p -- "${app_dir}"
sed "s|^Exec=.*|Exec=\"${exec_path}\"|" "${root}/packaging/linux/presenter-assist.desktop" \
    > "${app_dir}/presenter-assist.desktop"
chmod 644 -- "${app_dir}/presenter-assist.desktop"
echo "Installed ${bin_dir}/presenter-assist."
case ":${PATH}:" in
    *":${bin_dir}:"*) ;;
    *) echo "Add ${bin_dir} to your PATH to run it by name." ;;
esac
