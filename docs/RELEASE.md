# Release Guide

This document describes how to build and publish DvoraQ releases.

## Versioning

Use semantic versioning for `Cargo.toml` and Git tags.

- Patch (`0.1.x`): bug fixes and reliability improvements
- Minor (`0.x.0`): new user-visible features without breaking behavior
- Major (`x.0.0`): breaking behavior or distribution model changes

Tag format is `vX.Y.Z` (example: `v0.1.0`).

## Preconditions

- `version` in `Cargo.toml` is updated to the intended release version.
- Working tree is clean and committed.
- CI is passing.

## Local Validation

Run from repository root:

```powershell
cargo check
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo build --release
```

Smoke test:

- Tray icon appears
- Left-click toggles active/inactive state
- Right-click menu shows toggle and quit
- Typing remaps to Dvorak without modifiers
- QWERTY shortcuts remain correct with Ctrl/Alt/Win
- Held-key disable case does not leave stuck key state (hold remapped key, disable, release, re-enable)
- Tray icon recovers after Explorer restart (`TaskbarCreated` path)

Optional manifest verification (`mt.exe` on PATH):

```powershell
$exe = Join-Path $PWD 'target\release\dvoraq.exe'
mt.exe -nologo "-inputresource:$exe;#1" -out:target\release\embedded.manifest.xml
Select-String -Path target\release\embedded.manifest.xml -Pattern requestedExecutionLevel
```

Expected: `level="asInvoker" uiAccess="false"`

## Publish a Release (Recommended: GitHub UI)

This repository has a manual release workflow in `.github/workflows/release.yml`.

1. Open GitHub repository Actions tab.
2. Select workflow `Release`.
3. Click `Run workflow`.
4. Enter `tag` in format `vX.Y.Z` (example: `v0.1.0`).
5. Start workflow.

Workflow guards:

- Tag must match `vX.Y.Z`
- Tag version must match `version` in `Cargo.toml`

Output assets:

- `dist/dvoraq-windows-x64.zip`
- `dist/dvoraq-windows-x64.zip.sha256`

## Publish a Release (Tag Push)

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## Package Contents

Expected zip contents:

- `dvoraq.exe`
- `README.md`
- `LICENSE`

## Checksum Verification

```powershell
$zip = 'dist\dvoraq-windows-x64.zip'
$shaFile = 'dist\dvoraq-windows-x64.zip.sha256'
$expected = (Get-Content $shaFile).Split(' ')[0].Trim().ToLower()
$actual = (Get-FileHash -Path $zip -Algorithm SHA256).Hash.ToLower()
"expected: $expected"
"actual:   $actual"
if ($expected -eq $actual) { 'checksum ok' } else { 'checksum mismatch' }
```
