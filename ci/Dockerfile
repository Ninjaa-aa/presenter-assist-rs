# Build and test environment for Presenter Assist, on Ubuntu 26.04 LTS with
# the pinned Rust release from rust-toolchain.toml (Rust has no LTS releases).
# Used by CI and for local builds (see README.md). Binaries built here run on
# an Ubuntu 26.04 desktop, which has the same runtime libraries.
FROM ubuntu:26.04 AS build

ARG DEBIAN_FRONTEND=noninteractive
ARG RUST_VERSION=1.100.1

RUN printf 'Acquire::Retries "5";\nAcquire::http::Timeout "30";\n' > /etc/apt/apt.conf.d/80-retries \
    && apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates clang curl git libclang-dev pkg-config \
        libpipewire-0.3-dev libspa-0.2-dev libdbus-1-dev \
        libx11-dev libx11-xcb-dev libxcb1-dev libxcb-randr0-dev libxcb-shape0-dev \
        libxcb-xfixes0-dev libxcb-shm0-dev libxkbcommon-dev libxkbcommon-x11-dev \
        libwayland-dev libegl1-mesa-dev libgl1-mesa-dev libxrandr-dev libxi-dev \
        libxcursor-dev libgbm-dev \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --no-modify-path --profile minimal --default-toolchain "${RUST_VERSION}" \
        --component clippy,rustfmt \
    && chmod -R a+rwX /opt/rustup /opt/cargo \
    && rustc --version && cargo --version

# Standard libraries for checking the Windows and macOS code from Linux
# (cargo check only; those builds run on their own CI runners).
RUN rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin \
    && chmod -R a+rwX /opt/rustup /opt/cargo

# session: a headless GNOME Shell with XWayland, PipeWire and GStreamer, to
# run the built overlay in GNOME for the tests in tests/gnome. With the
# packages and extension of gnome-hide-from-capture mounted, it checks the
# two projects together.
FROM ubuntu:26.04 AS session

ARG DEBIAN_FRONTEND=noninteractive

RUN printf 'Acquire::Retries "5";\nAcquire::http::Timeout "30";\n' > /etc/apt/apt.conf.d/80-retries \
    && apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates dbus dbus-x11 gir1.2-gst-plugins-base-1.0 gir1.2-gstreamer-1.0 \
        gir1.2-gtk-4.0 gjs gnome-shell gstreamer1.0-pipewire gstreamer1.0-plugins-base \
        gstreamer1.0-plugins-good libegl1 libgl1-mesa-dri libpipewire-0.3-0 pipewire \
        libx11-6 libx11-xcb1 libxcursor1 libxi6 libxkbcommon-x11-0 libxrandr2 \
        python3-gi wireplumber xdg-desktop-portal xdg-desktop-portal-gnome xwayland \
    && rm -rf /var/lib/apt/lists/*

USER ubuntu
WORKDIR /home/ubuntu
