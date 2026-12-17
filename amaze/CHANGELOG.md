# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.7.1](https://github.com/sunsided/amaze/compare/v0.7.0...v0.7.1) - 2026-12-17

### Fixed

- Fix the crates.io keyword that exceeds 20 characters ([#263](https://github.com/sunsided/amaze/pull/263))

## [0.7.0](https://github.com/sunsided/amaze/compare/v0.6.0...v0.7.0) - 2026-12-17

### Changed

- Build without std, and carve small mazes without an allocator ([#258](https://github.com/sunsided/amaze/pull/258))

### Dependencies

- Bump proptest from 1.11.0 to 1.12.0 in the cargo-minor-patch group across 1 directory ([#262](https://github.com/sunsided/amaze/pull/262))
- Bump the cargo-major group across 1 directory with 3 updates ([#261](https://github.com/sunsided/amaze/pull/261))

### Security

- Harden CI, releases and lints ([#259](https://github.com/sunsided/amaze/pull/259))
