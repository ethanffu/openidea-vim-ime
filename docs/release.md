# Release runbook for v0.1.0

Local `scripts/build` packages are unsigned. Obtain separate authorization for signing keys, repositories, forks, pushes, tags, uploads, releases, issues, comments, PRs and merges. Verify the desktop checks in [validation.md](validation.md) before publishing.

## Release notes

Vim IME 0.1.0 brings per-file Rime ASCII switching to OpenIDEA Vim mode on Linux with Niri. Install the matching x86-64 helper (`GLIBC_2.34` required, `GLIBC_2.39` weak symbols) before enabling the plugin. It leaves Hangul alone. OpenIDEA 0.1.60 loads the component (plugin API 1.23) but batches input events; use [`v0.1.61-nightly.20261214`](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.61-nightly.20261214) or a later build containing the low-latency fix ([l0ng-ai/openidea#10151](https://github.com/l0ng-ai/openidea/pull/10151)) for responsive mode switching. See the README for the focus race and remote project restrictions.

## Build, sign and distribute

1. Use the reviewed source commit in `ethanffu/openidea-vim-ime`, the locked dependencies and the release CLI named in CI. Run the README checks and build on a clean x86-64 GNU/Linux runner. Record glibc requirements with `readelf --version-info target/release/openidea-vim-ime` and test the archive on the target distribution.
2. After approval, create one Ed25519 key with `umask 077` and `openidea-plugin keygen "$KEY_FILE"` on a trusted offline machine. Use a new path outside every checkout. Store the seed and an encrypted backup privately. Only the printed 32-byte base64 public key goes into the registry. Never pass the seed on a command line or put it in CI.
3. Sign the component and verify the exact release files in a separate folder. The native helper runs outside WASM and needs its own checksum. Authenticate the checksum list separately through a trusted release channel. The plugin signature does not cover the helper.

```sh
set -eu
pkg=ethanffu.vim-ime-0.1.0.oiplugin
native=openidea-vim-ime-0.1.0-linux-x86_64.tar.gz
mkdir dist/signed
openidea-plugin pack . --key "$KEY_FILE" --publisher ethanffu --out "dist/signed/$pkg"
openidea-plugin check "dist/signed/$pkg"
cp "dist/$native" dist/signed/
(cd dist/signed && sha256sum "$pkg" "$native" > SHA256SUMS && sha256sum -c SHA256SUMS)
```

4. After approval, attach only those three files to the GitHub release tagged `v0.1.0`. Re-download and verify them. Never register the local unsigned digest. A changed helper may require renewed program approval.

## Registry

Follow [the registry rules](https://github.com/l0ng-ai/openidea-plugins#publishing-a-plugin). Generate the two entries locally from the signed file and the public key. Set PUBLIC_KEY to the public value only. Run from the source root.

```sh
set -eu
: "${PUBLIC_KEY:?Set the publisher public key}"
mkdir -p dist/registry/{publishers,plugins}
cat >dist/registry/publishers/ethanffu.toml <<TOML
name = "ethanffu"
owners = ["ethanffu"]
keys = ["$PUBLIC_KEY"]
revoked-keys = []
TOML
pkg=ethanffu.vim-ime-0.1.0.oiplugin
digest=$(sha256sum "dist/signed/$pkg")
cat >dist/registry/plugins/ethanffu.vim-ime.toml <<TOML
repository = "https://github.com/ethanffu/openidea-vim-ime"

[[versions]]
version = "0.1.0"
package = "https://github.com/ethanffu/openidea-vim-ime/releases/download/v0.1.0/$pkg"
sha256 = "${digest%% *}"
TOML
```

Review both files against current ownership, release metadata and the latest registry CLI. Keep earlier versions on updates. Add new keys before removing old ones and use an endorsement for rotation. Request revocation if compromised. Registry CI checks the hash, signature and package, with daily compatibility checks. Address reported breakage within 30 days.

### Proposed registry PR

**Title** — Add ethanffu and Vim IME 0.1.0

**Plugin** — ethanffu.vim-ime · https://github.com/ethanffu/openidea-vim-ime

**What changed** — Register a new MIT-licensed publisher entry and plugin for OpenIDEA Vim users on Niri. Vim IME uses events.input for mode transitions, events for editor and file lifecycle, and storage for per-file preferences. It requires process:openidea-vim-ime because the sandbox cannot talk to Fcitx5. The separately installed helper uses fixed Rime operations and checks foreground ownership. The README documents stock delivery latency.

- [ ] The package is built from the listed repository and signed with my publisher key.
- [ ] The release package passes `openidea-plugin check`.

Attach the final signed digest, CLI output, CI link and verified desktop results. Local evidence is recorded separately.

## Independent OpenIDEA follow-up

- Bug issue: [l0ng-ai/openidea#10150](https://github.com/l0ng-ai/openidea/issues/10150) (closed) — Vim input-mode events arrive after subsequent commands due to event batching
- Host fix PR: [l0ng-ai/openidea#10151](https://github.com/l0ng-ai/openidea/pull/10151) (merged into `main` as `6f68edcb`, shipped starting in [`v0.1.61-nightly.20261214`](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.61-nightly.20261214)) — `fix(plugins): deliver Vim mode changes without waiting for event batches`

A new API for focus identity or ordering remains a separate feature request that would need upstream acceptance and a `planned` label. Do not reopen [#2085](https://github.com/l0ng-ai/openidea/issues/2085) as a new API request.
