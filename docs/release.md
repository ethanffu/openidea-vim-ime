# Release runbook for v0.1.0

The release and both proposed pull requests are drafts. Local packages are unsigned. Obtain separate authorization for signing keys, repositories, forks, pushes, tags, uploads, releases, issues, comments, PRs and merges. Do not publish before the desktop checks in [validation.md](validation.md) pass.

## Release notes

Vim IME 0.1.0 brings per-file Rime ASCII switching to OpenIDEA Vim mode on Linux with Niri. Install the matching x86-64 helper before enabling the plugin. It leaves Hangul alone. OpenIDEA 0.1.60 supports the component but batches input events. Allow time after Esc or use a host containing the low-latency fix. See the README for the focus race and remote project restrictions.

## Build, sign and distribute

1. Use the reviewed source commit in `upand0wn/openidea-vim-ime`, the locked dependencies and the release CLI named in CI. Run the README checks and build on a clean x86-64 GNU/Linux runner. Record glibc requirements with `readelf --version-info target/release/openidea-vim-ime` and test the archive on the target distribution.
2. After approval, create one Ed25519 key with `umask 077` and `openidea-plugin keygen "$KEY_FILE"` on a trusted offline machine. Use a new path outside every checkout. Store the seed and an encrypted backup privately. Only the printed 32-byte base64 public key goes into the registry. Never pass the seed on a command line or put it in CI.
3. Sign the component and verify the exact release files in a separate folder. The native helper runs outside WASM and needs its own checksum. Authenticate the checksum list separately through a trusted release channel. The plugin signature does not cover the helper.

```sh
set -eu
pkg=upand0wn.vim-ime-0.1.0.oiplugin
native=openidea-vim-ime-0.1.0-linux-x86_64.tar.gz
mkdir dist/signed
openidea-plugin pack . --key "$KEY_FILE" --publisher upand0wn --out "dist/signed/$pkg"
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
cat >dist/registry/publishers/upand0wn.toml <<TOML
name = "upand0wn"
owners = ["upand0wn"]
keys = ["$PUBLIC_KEY"]
revoked-keys = []
TOML
pkg=upand0wn.vim-ime-0.1.0.oiplugin
digest=$(sha256sum "dist/signed/$pkg")
cat >dist/registry/plugins/upand0wn.vim-ime.toml <<TOML
repository = "https://github.com/upand0wn/openidea-vim-ime"

[[versions]]
version = "0.1.0"
package = "https://github.com/upand0wn/openidea-vim-ime/releases/download/v0.1.0/$pkg"
sha256 = "${digest%% *}"
TOML
```

Review both files against current ownership, release metadata and the latest registry CLI. Keep earlier versions on updates. Add new keys before removing old ones and use an endorsement for rotation. Request revocation if compromised. Registry CI checks the hash, signature and package, with daily compatibility checks. Address reported breakage within 30 days.

### Proposed registry PR

**Title** — Add upand0wn and Vim IME 0.1.0

**Plugin** — upand0wn.vim-ime · https://github.com/upand0wn/openidea-vim-ime

**What changed** — Register a new MIT-licensed publisher entry and plugin for OpenIDEA Vim users on Niri. Vim IME uses events.input for mode transitions, events for editor and file lifecycle, and storage for per-file preferences. It requires process:openidea-vim-ime because the sandbox cannot talk to Fcitx5. The separately installed helper uses fixed Rime operations and checks foreground ownership. The README documents stock delivery latency.

- [ ] The package is built from the listed repository and signed with my publisher key.
- [ ] The release package passes `openidea-plugin check`.

Attach the final signed digest, CLI output, CI link and verified desktop results. Local evidence is recorded separately.

## Independent OpenIDEA follow-up

Search existing issues before posting. Use the bug form for reproducible delivery latency. A new API for focus identity or ordering is a separate feature request that needs acceptance and a `planned` label. Do not reopen [#2085](https://github.com/l0ng-ai/openidea/issues/2085) as a new API request.

**Bug title** — Vim input-mode events arrive after subsequent commands

Enable Vim in a clean project, subscribe to input-mode-changed, type in Insert and press Esc followed by dd. Record when the frontend posts the notification. On 0.1.60 the key sequence finishes before the notification reaches IPC. Expect prompt delivery even on first use or after idle. Include the version, platform and measurements from the validation notes.

**PR title** — fix(plugins): deliver Vim mode changes without waiting for event batches

### What and why

Flush the frontend queue on a Vim mode change, wake the host pump and make matching queues immediately eligible. Keep sequential mode handlers from cancelling a state save already in progress. Other event kinds retain the existing scheduling policy. No SDK or WIT change.

### How it was verified

No visible change to the UI. The frontend queue regression failed before the fix and passed after it. Under nested Niri with Fcitx5 and Wanxiang, median time from synthetic key launch to Rime write request fell from 630 to 11.5 ms (20 samples each). After 308 seconds idle with Luna Pinyin it fell from 2597 to 39 ms (one sample each). Back-to-back input can still beat the asynchronous notification. Include [timing evidence and checks](validation.md), the keyboard interaction recording and a link to the independently maintained plugin. Link the accepted bug with the actual issue number. Check the upstream PR template again before submission.
