---
title: no_std and the fixed tier
applyTo: "amaze/src/**/*.rs,amaze/Cargo.toml"
summary: Keep amaze building without std and without alloc. The fixed module stays integer-only and allocation-free.
---

# no_std and the fixed tier

- `amaze` is `#![no_std]` unless the `std` feature is on. Use `core::` and `alloc::` paths.
  Do not use `std::` outside code behind `#[cfg(feature = "std")]` and outside tests.
- A module that allocates starts with `use crate::prelude_alloc::*;` for `Vec`, `String`,
  `Box`, `ToString` and `ToOwned`. Without `std`, the same import gives the float methods
  through `num_traits::Float` and `libm`.
- Use `crate::collections::{HashMap, HashSet}` (`hashbrown`), not `std::collections`. Do
  not let the iteration order of a hash map decide what a seeded generator does: the order
  differs between runs. Sort the items, or use `BTreeMap` or a `Vec`.
- Features that need the OS (`binary-format`, `json-format`, `file-io`, `petgraph`, the
  random `new_random` and `Default` constructors) imply or need `std`. Every other optional
  feature implies `alloc`. A new feature follows the same rule.
- Float `rem_euclid`, `f32::total_cmp` and other methods missing from `core` and `libm` need
  a local helper, such as `wrap_angle` in `solvers/walkers.rs`.
- `amaze::fixed` builds with no features. It uses no heap, no floats, no `rand` and no
  recursion. Cells are `u8` indices, and the code must stay correct for a 16-bit `usize`.
- `fixed` keeps scratch memory small and caller-owned (`&mut [u8]`). Do not add const
  tables or non-zero array initializers: AVR copies read-only data into RAM.
- CI's `no-std` job (`task check:no-std`) builds `thumbv7em-none-eabihf` with no features,
  with `alloc`, and with every optional feature. A new optional feature joins the last
  command in both places.
