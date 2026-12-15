# PipeWire

Checked 15 December 2026.

The portal hands the app a PipeWire file descriptor and a node id. The app
connects with the `pipewire` crate 0.9 (bindings to libpipewire 0.3),
negotiates a raw video format, takes one frame, and stops
(`crates/pa-capture/src/pipewire.rs`, `grab_jpeg`).

- **Formats:** the app offers BGRx, BGRA, RGBx and RGBA and reads the
  frame row by row, respecting the stride, which can be wider than the
  image. `crates/pa-capture/tests/encode.rs` covers padded strides.
- **Memory:** the app doesn't ask for DMA-BUF, so frames arrive in memory
  it can map, with no GPU import code.
- **One frame:** after the first frame the stream stops; a 5 s timeout
  covers a stream that never produces one.
- **Building:** needs `libpipewire-0.3-dev` and `clang` for the bindings;
  both are in the build image (`ci/Dockerfile`). The binary links
  `libpipewire-0.3.so.0`, present on Ubuntu desktops.
- **Measured:** on the owner's laptop, before the screen locked, captures
  took 91 to 205 ms with no dialog, and a 3072x1920 screen became a
  1568x980 JPEG. In the headless session `--check-capture` takes 62 to
  85 ms.
