#!/usr/bin/env bash
# Runs cargo in the build image (ci/Dockerfile) as the calling user, so the
# host needs only Docker. Downloaded crates are cached between runs.
#
# Usage: scripts/cargo.sh <cargo arguments>…
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cache="${XDG_CACHE_HOME:-${HOME}/.cache}/presenter-assist-rs"
mkdir -p "${cache}/registry" "${cache}/git"

exec docker run --rm --user "$(id -u):$(id -g)" \
    --env HOME=/tmp --env CARGO_TERM_COLOR=never \
    --volume "${root}:/src" --workdir /src \
    --volume "${cache}/registry:/opt/cargo/registry" \
    --volume "${cache}/git:/opt/cargo/git" \
    "${PA_IMAGE:-pa-rs-build:26.04}" cargo "$@"
