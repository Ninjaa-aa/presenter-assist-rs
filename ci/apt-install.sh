#!/bin/sh
# Installs Ubuntu packages for the CI images. A mirror can briefly list a
# package version it has already replaced, which fails the install with a
# 404; each retry fetches a fresh package index first.
set -eu

printf 'Acquire::Retries "5";\nAcquire::http::Timeout "30";\n' > /etc/apt/apt.conf.d/80-retries
for attempt in 1 2 3; do
    if apt-get update && apt-get install -y --no-install-recommends "$@"; then
        rm -rf /var/lib/apt/lists/*
        exit 0
    fi
    if [ "$attempt" -lt 3 ]; then
        echo "apt-install: attempt $attempt failed; trying again in 30 s" >&2
        sleep 30
    fi
done
exit 1
