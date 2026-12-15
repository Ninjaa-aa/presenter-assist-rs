# HTTP, JSON, base64 and JPEG

Checked 15 December 2026.

- **HTTP: `ureq` 3 with `rustls`** and the platform certificate verifier.
  It is blocking, which suits one request at a time from a worker thread and
  needs no async runtime. `reqwest` would bring Tokio for no gain here. One
  HTTP layer (`crates/pa-providers/src/http.rs`) sets the 45 s timeout and
  turns failures into readable messages for every provider.
- **No redirects.** ureq 3 follows up to 10 by default, and on a 301, 302
  or 303 it drops only `Authorization` and `Cookie`, so `x-api-key` and
  `x-goog-api-key` would go along to the new address. The agent sets
  `max_redirects(0)`, and a test checks a redirect is reported, not
  followed.
- **TLS crypto:** rustls uses `aws-lc-rs`, which needs a C compiler for the
  target. That is why the whole workspace can't be cross-linted for Windows
  and macOS from Linux; those builds run on their own CI runners.
- **JSON:** `serde_json`. **Base64:** `base64` 0.22.
- **JPEG:** `jpeg-encoder` 0.6 to encode captures; `jpeg-decoder` 0.3 only
  to make the held capture's thumbnail and in tests.
- **Not measured:** alternative crates weren't benchmarked; the whole
  binary's size and speed are in [../measurements.md](../measurements.md).
