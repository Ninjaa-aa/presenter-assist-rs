# Model APIs

Checked 15 December 2026.

- **Anthropic:** `POST /v1/messages` with `anthropic-version: 2023-06-01`;
  the screenshot goes as an `image` block with a base64 `source` and
  `media_type` `image/jpeg`. Base64 images on the API may be up to 10 MB
  ([vision docs](https://platform.claude.com/docs/en/build-with-claude/vision)).
- **Gemini:** `POST /v1beta/models/{model}:generateContent` with the key in
  `x-goog-api-key`; the screenshot goes as an `inline_data` part with
  `mime_type` `image/jpeg`
  ([image understanding](https://ai.google.dev/gemini-api/docs/generate-content/image-understanding)).
- **OpenAI-compatible servers** (Ollama, LM Studio and others): `POST
  {baseUrl}/chat/completions` with the image as a `data:image/jpeg;base64`
  URL in an `image_url` part. Plain `http` is refused except to localhost,
  so a screenshot never crosses a network unencrypted.
- A 1568 px JPEG at quality 80 is well under every limit above.
- **Thinking and the token limit:** current Claude models, Haiku 5.5
  included, think by default, and thinking counts toward `max_tokens`
  (Claude API skill reference, checked 15 December 2026). The Anthropic
  request asks for up to 4096 tokens instead of 600, so a long think
  can't crowd out the answer. Turning thinking off isn't an option for
  every model (Opus 5.5 rejects it), so the request leaves it at the
  model's default. Not run against the real Anthropic API: no key was
  available.
- **Tested:** each provider's exact request and real response shapes,
  including errors, against a local server (`crates/pa-providers/tests`).
  Real Gemini answers in all five modes through
  `crates/pa-providers/examples/ask.rs`: explain in 2.5 s, a typed
  question in 1.7 s, ask without the screen in 1.0 s. One extract attempt
  got Gemini's temporary "high demand" error, shown to the user as is; the
  retry worked.
- **Busy models:** on the laptop, Gemini answered about one request in
  five with 503 "This model is currently experiencing high demand"; the
  same request worked a moment later. A 503, or Anthropic's 529
  ("overloaded"), is now retried once after a second before the error
  shows. Other errors are not retried.
- **Prompts:** typed questions first used the explain prompt and got
  talking points instead of an answer; they now have their own prompt.
