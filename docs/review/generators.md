---
title: Generators and the registry
applyTo: "amaze/src/generators.rs,amaze/src/generators/**,amaze/src/dungeon.rs,amaze/src/dungeon/**,amaze/src/city.rs,amaze/src/city/**,amaze/src/registry.rs,amaze/src/registry/**,ALGORITHMS.md"
summary: Seeded generators are deterministic, registered with sane parameters, listed in ALGORITHMS.md and free of accidental swastikas.
---

# Generators and the registry

- The same seed and settings give the same map, on every platform and in every build.
  `tests/it/prop_registry.rs` checks this for every registry generator. Use the seeded
  `StdRng` from the settings. Do not use `rand::random`, the thread RNG or hash map
  iteration order inside a generator.
- A new generator gets a registry entry with a kebab-case `id`, a one-sentence
  `description`, a `default_size` and parameters whose defaults lie in range.
- Parameter values from the registry can be out of range. `Generator::generate` clamps
  them. A generator must not panic for any size the registry allows, including 1 × 1.
- `ALGORITHMS.md` lists every registry generator. The `algorithms_md` test fails when the
  table is stale.
- Generators whose output can form crossed corridors break accidental swastikas (see the
  `crossings_never_look_like_pinwheels` registry test). A new grid or corridor generator
  joins that check.
- A change that alters the output for a given seed says so in the PR. The seeded
  regression tests (`tests/it/generator_regression_tests.rs`) then need new snapshots in
  the same change.
- Work and memory scale with the map size. Do not add steps whose cost grows faster than
  the cell count times a small factor, unless the docs state it.
