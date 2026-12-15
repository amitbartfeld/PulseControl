# Contributing

Thanks for your interest in PulseControl. Please open an issue before introducing a major feature or hardware backend. Include your laptop model, OS and a redacted diagnostic report.

## Development

- Install stable Rust and the platform desktop prerequisites documented in the README.
- Run `cargo test --locked`, `cargo check --locked --all-targets` and `cargo fmt --check`.
- Keep hardware control operations capability-gated and bounded. Do not assume vendor interfaces work on every product.
- Never add raw embedded-controller register writes, unofficial kernel drivers or privileged changes without a reviewed design.
- Test actual device writes on suitable hardware before labeling a feature supported.

For UI changes, provide screenshots in both themes. Process background work through the engine instead of blocking the interface. Keep user data and diagnostic logs local.
