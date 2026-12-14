# Validation on Arch Linux

Host reference [v0.1.60](https://github.com/l0ng-ai/openidea/tree/v0.1.60), development base [385c083](https://github.com/l0ng-ai/openidea/tree/385c0833804020cde98584fc00203b2c96caaad4). Installed packages were openidea-bin 0.1.60-1, Fcitx5 5.1.25 and fcitx5-rime 5.1.17. Vim was enabled. The selected engine was Rime, schema wanxiang, ASCII on. The group also contained Hangul.

## Event path and timing boundaries

The [Vim tracker](https://github.com/l0ng-ai/openidea/blob/v0.1.60/src/features/vim/engine.ts) publishes on editor focus and vim-mode-change. It checks the active DOM element even when the window is in the background. The [editor API](https://github.com/l0ng-ai/openidea/blob/v0.1.60/src/editor/api.ts) emits inputModeChanged. The [workbench queue](https://github.com/l0ng-ai/openidea/blob/v0.1.60/src/features/plugins/runtimeUi.tsx) batches these for 500 ms. The backend captures the editor at flush time and serializes window calls to plugin_post_events. The [desktop pump](https://github.com/l0ng-ai/openidea/blob/v0.1.60/src-tauri/src/commands/plugin.rs) waits up to 250 ms. The [host](https://github.com/l0ng-ai/openidea/blob/v0.1.60/crates/ide-host/src/plugins/mod.rs) groups by plugin and client and normally waits 2 s for an idle plugin. One actor serves multiple windows. A newer batch of the same kinds can request soft cancellation. The default idle timeout is 300 s.

[API 1.4](https://github.com/l0ng-ai/openidea/pull/2207) introduced the notification requested in [#2085](https://github.com/l0ng-ai/openidea/issues/2085). The v0.1.60 SDK imports the 1.23 WIT world. Its CLI reported plugin API 1.23. The manifest activates on four specific events. The plugin reads editor path metadata only. The native process runs synchronously via the approved program API, which checks for completion every 10 ms. Rime [chooses the most recent context](https://github.com/fcitx/fcitx5-rime/blob/5.1.17/src/rimeservice.cpp). Its focus check guards the information popup, not the state mutation.

### Browser frontend

A temporary Playwright probe used the upstream Vim clipboard fixture, a disposable document and Chromium. The two runs used the same application with the immediate mode branch disabled or enabled. The stock queue code matched v0.1.60. Inserted Chinese text directly, waited for Insert to settle, then pressed the indicated keys without deliberate pauses. Measured from editor notification to the stubbed plugin_post_events IPC handler using performance.now(). The editor path matched in each call.

| Sequence | Original ms | Patched ms |
| --- | ---: | ---: |
| Esc dd | 500.2 | 1.8 |
| Esc yy | 500.5 | 1.6 |
| Esc i Esc i | 500.4 / 482.8 / 462.8 / 443.4 | 1.8 / 2.5 / 1.9 / 2.9 |
| Esc hjkl | 500.3 | 1.7 |

One run per sequence per version. The original posted zero mode notifications by the end of each sequence. The patch posted all of them. The dd probe also checked the resulting text. An independent Node run of the extracted queue with a recording backend measured 499.87–500.84 ms on stock and 0.008–0.148 ms after the patch. Neither run used a native IME.

### Helper

`cargo test --release --locked -p openidea-vim-ime --test session` starts a private bus, mock Niri socket and Fcitx service. Thirty alternating writes (including real process launches) took 1.38 ms median and 1.73 ms p95 on a lighter run. Under concurrent builds another run measured 12.83 ms median and 19.97 ms p95. These short samples are load-sensitive. A separate 30-iteration release probe used only the real bus read path. Connection and owner lookup measured 0.312 ms median and 0.895 ms p95. The three method reads together measured 0.311 ms median and 0.549 ms p95. No write to the desktop input method was attempted.

### Native host with the packaged component

Five paired trials used the real Rust PluginHost, the upstream integration fixture with temporary trusted projects, compiled WASM and the installed release helper. A private D-Bus service and mock Niri socket supplied the desktop endpoints. The temporary harness ran under the desktop executable name. Rust test builds used four jobs, dependency optimization level 0 and debug information off for memory use. Each trial installed a fresh component, posted six alternating Normal/Insert events with a matching PluginEditor and waited for each handler. After event three, a 100 ms idle timeout and a 150 ms pause followed by tick forced actual reclamation. The instance count reached zero.

| Stage, ms | Stock median (range) | Patch median (range) |
| --- | ---: | ---: |
| First event, 5 samples | 2025.69 (2024.35–2028.76) | 22.98 (22.25–24.04) |
| Warm, 20 samples | 266.25 (266.04–268.11) | 16.01 (15.84–31.21) |
| First after idle, 5 samples | 2025.28 (2024.78–2027.11) | 22.81 (21.12–36.98) |
| Activation alone, first | 7.33 (5.91–8.09) | 6.69 (6.15–7.42) |
| Activation alone, after idle | 6.39 (5.75–7.52) | 6.63 (5.02–7.79) |

Wall times start at post_window_events, include event_wake().wait(250 ms) and flush_events until activation, and end at wait_events (5 ms polling resolution). Posting just before the wait models the long end of the 250 ms pump cycle. A running desktop may be at any phase of that cycle. Activation statistics are a subset of wall time. One earlier patched run under concurrent compilation reached 61.90 ms on first use. Do not add these values to frontend timings as an end-to-end measurement. Native IPC was not timed.

Each trial then posted Normal, Insert, Normal, Insert 4 ms apart with a forced host flush per event to expose overlap independently of frontend batching. Both hosts dispatched ten calls total. The original finished in ASCII after just one of the four expected writes in four of five trials. The patch produced all four writes in order and finished in Chinese in five of five. The stock cancellation path can interrupt run_process while it is waiting for completion. The experiment isolates the scheduling difference but does not trace each cancellation. On the stock desktop the frontend can coalesce this sequence before the host sees it.

The independent patch follows the project-tree immediate flush path, signals EventWake only for subscribers with mode events, skips IDLE_BATCH for those queues and exempts mode transitions from same-kind cancellation. Pending ordinary events can travel in the same batch. Existing filesystem debounce remains in place.

### Isolated desktop comparison

These runs used the installed Arch binary and a locally built release of the separate patch with embedded WebKit assets (optimization level 1, LTO off). Each ran under a nested Niri compositor on headless Weston with its own Wayland socket, HOME, project, session bus and Fcitx5. GTK used the Fcitx module and software rendering. The focused Niri window had app ID `openidea` and the actual desktop PID. Both versions used the same pinned helper. Keep test logs outside the linked plugin checkout. Its recursive watcher can reload the component while a trial is running.

The UI, IME, WASM and D-Bus were real. Keys came from wtype on the private compositor. These are not physical-key timings. For the warm run we selected Wanxiang in a private profile with a synthetic custom phrase and no personal history. After entering Insert and choosing Chinese, we alternated Escape and i 20 times, allowing 850 ms for each to settle. For each transition we timestamped immediately before starting wtype, matched the helper's SetAsciiMode call and reply in a private dbus-monitor profile by unique destination and serial, then checked IsAsciiMode. All 20 readbacks per build matched. The timings include launching wtype. The reply bounds the service operation, not the repaint of an indicator. The storage file modification time approximates persistence after the helper returned.

| Warm measurements in ms, median / nearest-rank p95 / maximum | Stock | Patch |
| --- | ---: | ---: |
| Key injection start to SetAsciiMode request | 630.34 / 737.53 / 748.95 | 11.48 / 19.16 / 60.85 |
| Key injection start to reply | 630.42 / 737.59 / 749.03 | 11.57 / 19.29 / 60.94 |
| GetCurrentSchema request to SetAsciiMode request | 0.26 / 0.31 / 0.35 | 0.28 / 1.33 / 15.81 |
| SetAsciiMode request to storage update | 7.65 / 8.15 / 8.35 | 7.40 / 8.13 / 8.29 |

For a separate patched run with Luna Pinyin and strace on process creation and waiting, 20 transitions took 12.73 / 15.32 / 66.06 ms to helper exec, 4.98 / 5.82 / 6.11 ms from exec to the write request and 5.56 / 5.98 / 6.02 ms from request to successful wait4. Tracing adds overhead. Native frontend, IPC and activation were not individually timed in this run. See the separate browser and plugin host tests above. The 10 ms exit polling loop can delay the next event but changing it cannot bring forward the first write. No process API change or daemon was needed for the measured 25 ms case.

With Wanxiang we typed ni and Space to commit 你 in a three-line document. With 25 ms requested between Escape and the next key, stock showed dd and yy in the candidate popup in separate runs. The patch deleted the first line, yanked and pasted the next line, then ended Esc i Esc i in Chinese Insert on three runs at 25 ms and one each at 10 and 40 ms. With no intentional pause, dd still reached Rime. Intervals are requested delays, not precise inter-key timestamps. These short tests cannot guarantee a safe minimum gap.

With Luna Pinyin, switching from Chinese Insert in A to B produced ASCII in Normal and Insert. Returning to A restored Chinese. The a and o commands restored Chinese, a manually selected ASCII state survived a round trip and Hangul remained selected across Escape. After unlinking and restarting the isolated app, Escape left Chinese untouched. Reinstalling restored switching. The tests did not verify every split, window, non-editor widget, sudden focus loss, in-place disable or the user's everyday session. A fresh Fcitx context can report an empty schema until initialized. The helper skips that transition.


For first file open, each run started the application with a new profile and a trusted empty editor area, selected Luna Pinyin in Chinese mode, then opened the first text file via a second invocation. All five per build ended in ASCII. From starting the second invocation to the write, stock measured 752.25 / 797.99 / 797.99 ms and the patch 248.26 / 271.37 / 271.37 ms. This includes the second process, forwarding and opening the editor. It cannot isolate WASM activation. Reusing previous project windows instead gave inconsistent focus, so restored-window trials are excluded. Stock and patched applications were also run concurrently on the same private bus and Niri reported separate PIDs for both executable paths.

Burst detail matters. In 20 more Wanxiang runs, one wtype invocation per Esc i Esc i with a requested 25 ms delay gave four helper writes per burst, with final Chinese readback every time. From starting each burst to the first write the median / p95 / max were 11.03 / 16.27 / 32.29 ms and to the fourth 273.08 / 277.23 / 281.98 ms. The injection process itself took a median of 258.45 ms. A separate sendmsg timing trace without payloads showed roughly 42–83 ms between successive press requests at this setting. A traced run requesting 10 ms ended in ASCII with only three writes. A 2 ms dd attempt also reached Rime. In a different run launching a fresh wtype process per key, 80 writes followed 80 commands, but the actual median launch interval was 50 ms and matching by order gave 64.68 / 110.96 / 113.63 ms from launch to write. The software-rendered environment and input generator affect these figures. No lossless typing guarantee follows from the warm median.

A separate 100-transition Wanxiang run on the patch with 150 ms settling time gave 100 matching readbacks. Request latency measured 10.42 / 13.24 / 28.45 ms and reply latency 10.51 / 13.40 / 28.55 ms. The local validation folder under `target/desktop` holds per-sample times and screenshots from synthetic documents. These local files are excluded from Git and distribution.

After 308 seconds with Chinese Insert idle, one Escape per version triggered an ASCII write after 2596.57 ms on stock and 38.62 ms on the patch, with successful readback on both. The patched log confirmed actual reclamation at 301.26 seconds. The stock log did not expose that internal transition. These are single observations with Luna Pinyin, without percentile estimates. An earlier interrupted compositor session was discarded. Niri sometimes returned EOF to the final quit request after the screenshots and readbacks. The private processes exited.

## Local checks

- Plugin workspace with Rust 1.100.0 and the release CLI. Formatting, Clippy with warnings denied, six SDK Mock tests, two helper integration tests, WASI and native release builds, CLI build/check/pack/check, checksums and isolated link/unlink passed. The installed link and executable resolved on the desktop PATH. The unsigned component archive contains only the manifest, WASM, README and MIT license. The helper archive contains the executable and license. The local helper imports symbols through GLIBC_2.39.
- The new frontend regression in runtimeUi.events.test.ts failed on unmodified queue behavior (58 passed, 1 failed). All 59 passed with the patch. Typecheck, lint (warnings), format:check, knip and build passed. The full two-worker Vitest run reported 23,804 passed, 68 skipped and 2 failed. The Markdown preview could not find the document and a VCS graph equivalence test timed out. Both files passed separately on the patch and v0.1.60 (7 and 24 tests). The full run remains a failure.
- Of 55 Chromium plugin and Vim tests, 53 passed initially. Both agentPluginsLayout cases timed out waiting for the Project tree and passed separately with one worker. Playwright exercised browser fixtures, not Tauri or Wayland.
- Host cargo fmt and workspace Clippy passed after removing a temporary probe and rerunning discovery. The plugins integration binary passed all 221 tests with two threads and a private session bus, including the modified activation and wake regression. Debug information and dependency optimization were disabled to fit local resources. Tests requiring Subversion, a JDK, Maven or optional profiling environments may not exercise those paths locally.

- The full Rust workspace run with nextest, five test threads and --no-fail-fast completed 9,233 tests. 9,229 passed, four failed and 296 additional tests were skipped. The two default-terminal tests (restricted input and virtual environment activation) failed again with Fish 4.9.3 and passed with Bash in isolated Bubblewrap environments. A separate PTY outside OpenIDEA reproduced the Fish/Bash difference. The MCP discovery cleanup assertion passed in an isolated network namespace. The local SSH proxy fixture passed with an isolated checksum-verified Arch openbsd-netcat package after the initial run lacked nc. None of these reruns changed the test assertions. The original workspace run remains red.
- Local host patch commit `3e15e25` was built from `385c083`. A later comparison against upstream `37a2cb2` showed no changes in the inspected event path, SDK or plugin guide. Registry rules and the PR template were unchanged at `bc0122a`. The original desktop executable was left intact. The later desktop run used scripts/desktop, the existing linked-plugin approval and a private Wayland session. The build, two Python launcher tests, release packaging, checksum checks and isolated link/unlink passed. No physical keyboard or manual approval dialog was tested.

## Manual desktop acceptance

Use disposable local files with several lines. Review the linked plugin and helper in Settings → Plugins. Enable Vim and select Rime. Note the starting flag with the read-only commands below. For stock, first wait three seconds after a transition to establish behavior, then repeat without a pause. Use the same sequence on the isolated patched desktop build.

```sh
busctl --user --auto-start=no call org.fcitx.Fcitx5 /controller org.fcitx.Fcitx.Controller1 CurrentInputMethod
busctl --user --auto-start=no call org.fcitx.Fcitx5 /rime org.fcitx.Fcitx.Rime1 IsAsciiMode
```

1. Begin with Chinese selected. Focus file A in Normal. Confirm English and press i. Commit Chinese text, press Esc and immediately use hjkl, dd, then yy and p. Check cursor movement, deletion and paste, with no candidate UI.
2. Re-enter with i, a, o and R. Verify Chinese. Switch manually to English in Insert and repeat. Try Visual, line and block selections. Alternate Esc and i four times. Repeat after five minutes idle.
3. Leave A in Chinese Insert, open B, verify English and return to A. Repeat across splits and windows. Close and reopen B. Verify shortcuts and independent state.
4. Repeat with Hangul. Switch immediately to terminal, chat, search, Settings and another application after Esc. Verify no unwanted change. Record focus failures separately.
5. Restart and confirm the plugin loads again. Disable it, verify automatic switching stops, then restore the desired plugin setting and the original Rime flag.

Observe the IME indicator in the editor. Focusing a terminal to query D-Bus changes the context being measured. Neither the browser tests nor the isolated host tests establish physical-key correctness, end-to-end Wayland latency or reliable focus isolation.
