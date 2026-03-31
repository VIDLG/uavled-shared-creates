# uavled-shared-crates

This repository extracts the reusable Rust workspace crates from `ledjs-ai` into a standalone Git repository.

## Included crates

- `ts-js-effect`: TypeScript stripping, preprocessing, validation, and simulation helpers
- `ble-gatt-core`: Generic BLE/GATT transport primitives
- `ota-core`: OTA transfer helpers over an existing transport
- `uavled-protocol`: UAVLED-specific BLE UUIDs, protocol rules, and helpers
- `agent-core`: Shared typed operations for CLI, MCP, and desktop adapters
- `uavled-cli`: CLI adapter crate
- `uavled-mcp`: MCP stdio/http server crate

## Important dependency note

`ts-js-effect` now uses the public Git repository for `mquickjs-rs`:

- `https://github.com/VIDLG/mquickjs-rs`

If you prefer to pin a tag or commit, edit `crates/ts-js-effect/Cargo.toml`.

## Typical next steps

1. Review crate names, descriptions, and licenses.
2. Add a top-level `LICENSE` file before publishing.
3. Decide whether `uavled-cli` and `uavled-mcp` should stay in this repo or move to separate adapter repos.
4. Push this folder to a new GitHub repository.

## Initialize remote

```powershell
git remote add origin <your-new-repo-url>
git add .
git commit -m "Extract reusable UAVLED crates"
git push -u origin main
```
