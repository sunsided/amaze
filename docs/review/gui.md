---
title: GUI (native and web)
applyTo: "amaze-gui/**,.github/workflows/pages.yml"
summary: amaze-gui builds natively and for wasm32 with trunk, on its own MSRV.
---

# GUI (native and web)

- `amaze-gui` builds natively and for `wasm32-unknown-unknown`. The `web demo` workflow
  (`pages.yml`) builds the web version with trunk on every PR and deploys it from `main`.
- `amaze-gui` has its own `rust-version` (1.92), above the library's. Do not raise the
  library's MSRV for the GUI.
- Code for one target sits behind `#[cfg(target_arch = "wasm32")]` or its negation. The web
  build cannot block, spawn threads or read files.
- Long generation runs must not freeze the UI. Keep them incremental or traced, as the
  existing generators are.
- The GUI uses only the public API of `amaze`. If it needs more, extend the library's API.
