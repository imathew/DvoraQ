# Contributing

## Development Setup

Requirements:

- Windows 10 or 11
- Rust toolchain (`cargo`, `rustc`) 1.85+ (Edition 2024)
- MSVC target toolchain

Build and run:

```powershell
cargo build
cargo run --release
```

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for full development, validation, and manual test guidance.

## Quality Checks

Before opening a PR, run:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo test --all-targets --features internal-logs
cargo build --release
```

## Resource Files

Windows resources are stored under:

- `assets/icons/`
- `assets/windows/`

`build.rs` embeds these into the executable. If resource files change, rebuild to refresh embedded assets.

## Versioning and Releases

- Keep `version` in `Cargo.toml` aligned with release tag (without leading `v`).
- Use release tags in format `vX.Y.Z`.
- Use the manual `Release` workflow in GitHub Actions for click-to-release.

See [docs/RELEASE.md](docs/RELEASE.md) for the full release process.
