# Vim IME

Automatic input method switching for OpenIDEA Vim mode.

[简体中文](README.zh-CN.md) · [Validation](docs/validation.md) · [Release process](docs/release.md)

Targets local OpenIDEA (plugin API 1.23+) on x86-64 Linux, Niri/Wayland, Fcitx5 and Rime. OpenIDEA 0.1.60 loads the plugin but batches mode events for about 500 ms and may wait another two seconds for idle plugins ([issue #10150](https://github.com/l0ng-ai/openidea/issues/10150)), so fast commands such as Esc followed by `dd` can reach the IME first. The low-latency host fix ([PR #10151](https://github.com/l0ng-ai/openidea/pull/10151), `6f68edcb`) is available starting in [`v0.1.61-nightly.20261214`](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.61-nightly.20261214) and upcoming `0.1.61+` releases; using a build containing that fix is strongly recommended for responsiveness. No claim of lossless keystrokes.

## Behavior

- On the first observed Vim mode, remember Rime's ASCII flag for that file. Normal and all Visual modes request ASCII. Insert and Replace share a preference. Leaving either records the current flag and returning restores it.
- Other files start in ASCII. A direct editor switch can save the outgoing Insert state while applying the incoming mode. Closing a file clears its preference. Project closure removes entries under its root.
- The last mode in a batch wins. The plugin compares its path with the invocation editor and ignores unknown modes. It never changes mappings, reads the document, polls the editor or simulates keys.
- The helper requires a desktop parent named `openidea` and a focused Niri window with matching PID and app ID. It checks the current input method and Rime schema, reads the flag and rechecks focus and input method before a necessary write. Hangul and other methods are skipped. Without Niri IPC it does nothing.

## Build and install from source

Use Rust 1.100 with Cargo, the WASI Preview 2 target, D-Bus tools for tests and the [v0.1.60 CLI](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.60) on PATH. The workflow in [.github/workflows/ci.yml](.github/workflows/ci.yml) pins the CLI download checksum. With a project-local toolchain in `.tools`, first run `export RUSTUP_HOME="$PWD/.tools" PATH="$PWD/.tools:$PATH"`.

```sh
rustup target add wasm32-wasip2
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
scripts/build
scripts/local install
```

The build creates the WASM, an unsigned local package, a Linux helper archive and SHA256SUMS in `dist/`. Installation links this folder through the official CLI and symlinks the release executable into `~/.local/bin`. Keep the checkout and target directory. Make sure OpenIDEA inherits that PATH, NIRI_SOCKET and the session bus. Open Settings → Plugins, review the linked plugin and approve only the expected executable. Enable Settings → Editor → Vim and select Rime. Refocus a file to publish its mode. No vimrc or Rime changes are needed.

For a published release, run `sha256sum -c SHA256SUMS` in the download directory, extract the trusted helper archive into an empty folder and install its executable as `~/.local/bin/openidea-vim-ime` (mode 755; the prebuilt Linux x86-64 helper requires `GLIBC_2.34` and imports `GLIBC_2.39` weak symbols). Install the matching signed `.oiplugin` package from disk or the marketplace. Use one installation method at a time.

**Update** by rebuilding both components and reloading Plugins, or replacing both release artifacts. Review any changed executable pin. **Remove** a linked build with `scripts/local uninstall` before deleting the checkout. For a package, uninstall in Plugins and remove only the helper you installed. Reload Plugins or restart. If needed, toggle Rime back manually.

## Optional advanced workflow: patched Linux desktop

This workflow is only for testing a **separate OpenIDEA checkout** from source (for example, to debug host changes). Most users can install [`v0.1.61-nightly.20261214`](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.61-nightly.20261214) or a later release that already includes [l0ng-ai/openidea#10151](https://github.com/l0ng-ai/openidea/pull/10151) (`6f68edcb`). OpenIDEA 0.1.60 still batches mode events. Follow OpenIDEA's Linux build prerequisites, install its locked pnpm dependencies and put Python 3, pnpm and the plugin CLI on PATH. After installing the helper above, point `OPENIDEA_HOST` at an OpenIDEA checkout that includes `#10151` (default: `../openidea-vim-ime-host`) and run from the plugin checkout:

```sh
export OPENIDEA_HOST="/path/to/patched-openidea"
scripts/desktop build
scripts/desktop install
~/.local/bin/openidea-vim-ime-dev
```

Use `scripts/desktop install --reuse-grant` **instead of the first install** to carry over an existing approval for this exact linked checkout and helper, including its original binary pin. Otherwise approve the plugin in Settings. Never approve an unfamiliar binary. Only a new WebKit profile is seeded with Vim enabled. Existing settings and grants are preserved.

The launcher runs `target/desktop/openidea` with embedded web assets, a separate application ID (`ai.l0ng.openidea.vimime`) and isolated settings, plugins and history. It redirects the scheduler service file and disables service management. It needs no frontend server. Keep this checkout and the helper. Both applications can run at once. Avoid editing the same document concurrently. Use `/usr/bin/openidea` to return to stock. Close the separate app before rebuilding or running `scripts/desktop uninstall`. Uninstall removes its CLI link and owned launcher and keeps the profile and local binary. The stock installation and shared helper have their own uninstall procedure above.

## Trust and limitations

| Capability | Use |
| --- | --- |
| `events.input` | Vim mode notifications only |
| `events` | Editor focus, file and project closure |
| `storage` | Local file paths, ASCII flags and active state across idle reclamation |
| `process:openidea-vim-ime` | Launch the pinned native bridge. Sandboxed WASM lacks the user session bus. |

Process access is high risk. Inspect the executable before approval. The helper accepts exactly one of `read`, `ascii`, `chinese`. No shell, arbitrary D-Bus calls, daemon, telemetry or network. Only a running Fcitx owner is addressed. Method timeout is 50 ms, process watchdog 180 ms and plugin failure backoff 0.5–5 s. Recovery requires another mode event. Do not grant the helper on a remote machine. OpenIDEA runs plugins where the project lives, and the parent check excludes the normal remote server.

Fcitx5 Rime acts on the most recent context. Neither the editor snapshot nor the compositor can prove the current widget or make a D-Bus write atomic. There are no terminal, chat, search or settings hooks. A delayed event, same-process window switch or rapid focus loss can still target the wrong context. Splits sharing a path share a preference. Events lack a sequence number and window identity. Changes during a missing event or while Rime is unavailable cannot be reconstructed. A manual IME change in Normal may persist until the next transition. Unclean shutdown can leave saved state. Idle and disable share a deactivation hook and project close has no editor identity. The plugin avoids blind restoration on exit.

MIT · [License](LICENSE)
