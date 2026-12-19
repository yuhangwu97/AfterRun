# Contributing

Use a Mac, Xcode command-line tools, a current stable Rust toolchain, Node 22.12+ and pnpm as pinned in package.json. Install with `pnpm install --frozen-lockfile` and use `pnpm desktop` for the desktop. Frontend-only mode has no simulated native backend.

- `crates/core` owns inventory, settings, daily trends, task registry, transaction journal and process checks.
- `src-tauri` maps narrow commands to the shared engine and runs the menu and scheduler.
- `src` owns the bilingual desktop interface. Check both themes and languages and the minimum 830 × 600 window.
- `crates/cli` owns JSON output and the restricted MCP transport.
- [Inventory rules](docs/RULES.md) describe known source paths and how to add a new read-only group. Keep cleanup decisions out of YAML.

Run the static checks before submitting a change.

```sh
pnpm build
cargo fmt --all --check
cargo clippy --locked --release --workspace -- -D warnings
```

For file handling changes, manually exercise a dedicated, private profile with disposable data. The OS Trash is shared with the real user even when HOME is overridden. Use ordinary app recovery to restore only the items you created. Never empty the system Trash. Check conflicts, file changes, active files, links and interruption recovery.

Explain the user-visible change, affected tool versions, behavior under restricted permissions and a recovery path. Keep filesystem paths, account identifiers, logs and conversations out of public reports. See [Security](SECURITY.md) for sensitive findings.
