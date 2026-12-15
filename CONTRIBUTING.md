# Contributing

Thanks for helping. Please keep to the project's scope: presentations and
work walkthroughs. Changes aimed at interviews, exams, proctoring or
assessment software won't be accepted.

## Before you open a pull request

Run what CI runs. With Docker only:

```sh
docker build --target build -t pa-rs-build:26.04 ci/
scripts/cargo.sh fmt --all --check
scripts/cargo.sh clippy --workspace --all-targets --locked -- -D warnings
scripts/cargo.sh test --workspace --locked
```

For changes to the window, capture or shortcuts on Linux, also run the GNOME
session test:

```sh
scripts/cargo.sh build --release --locked
docker build --target session -t pa-rs-session:26.04 ci/
tests/gnome/run.sh stock
```

The build image has the Windows and macOS standard libraries, so the crates
without TLS can be linted for those systems from Linux:

```sh
scripts/cargo.sh clippy -p pa-core -p pa-store -p pa-capture -p pa-platform \
    --all-targets --locked --target x86_64-pc-windows-gnu -- -D warnings
```

## Where code goes

- Rules and decisions go in `pa-core`, with a unit test. It does no I/O.
- Anything that touches files, the network, the screen or the window goes
  in the crate for that job (see the table in the README), behind a small
  interface the core or the app calls.
- The app (`crates/presenter-assist`) only turns the core's effects into
  window changes and draws the card.
- Write down any choice others would ask about in `docs/decisions.md`.

## Commits

One logical change per commit, each building and passing tests on its own.
Never commit API keys or other secrets.
