# Vim IME

为 OpenIDEA 内置 Vim 模式自动切换中英文输入状态。

[English](README.md) · [验证记录](docs/validation.md) · [发布流程](docs/release.md)

面向 x86-64 Linux、Niri/Wayland、Fcitx5 和 Rime，适配本地 OpenIDEA（插件 API 1.23+）。OpenIDEA 0.1.60 可以加载插件，但前端通常会将模式事件暂存约 500 毫秒，空闲插件还可能再等两秒（见 [Issue #10150](https://github.com/l0ng-ai/openidea/issues/10150)），按 Esc 后立即输入 `dd` 仍可能被输入法拦截。低延迟宿主修复（[PR #10151](https://github.com/l0ng-ai/openidea/pull/10151)，`6f68edcb`）已随 [`v0.1.61-nightly.20261214`](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.61-nightly.20261214) 及后续 `0.1.61+` 发行版提供；建议使用包含该修复的 OpenIDEA 版本以获得良好响应。无法保证所有按键都及时生效。

## 行为

- 首次观察到 Vim 模式时，为首个文件记下 Rime 的英文标志。Normal 和所有 Visual 模式请求英文。Insert 和 Replace 共用同一偏好，离开时记录，返回时恢复。
- 其他文件默认英文。直接切换编辑器时，可在应用新模式的同时保存上一文件的插入状态。关闭文件会清除记录，关闭项目会清理该目录下的记录。
- 同一批次只处理最后的模式，用事件路径与调用上下文中的编辑器路径核对，忽略未知模式。不修改键位、不读取文档、不轮询编辑器、不模拟按键。
- 辅助程序要求父进程名为 `openidea`，并核对 Niri 前台窗口的进程号和应用标识。检查当前输入法与 Rime 方案并读取状态，仅在需要写入时再次核对输入法和焦点。遇到 Hangul 等其他输入法跳过，无法访问 Niri IPC 时不操作。

## 从源码构建和安装

使用 Rust 1.100、Cargo、WASI Preview 2 目标、D-Bus 测试工具，以及位于 PATH 的 [v0.1.60 CLI](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.60)。[CI 配置](.github/workflows/ci.yml) 固定了 CLI 下载校验值。如果项目内已有隔离工具链，先执行 `export RUSTUP_HOME="$PWD/.tools" PATH="$PWD/.tools:$PATH"`。

```sh
rustup target add wasm32-wasip2
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
scripts/build
scripts/local install
```

构建在 `dist/` 中生成 WASM、未签名本地包、Linux 辅助程序压缩包和 SHA256SUMS。安装脚本通过官方 CLI 链接源码目录，并将 release 可执行文件符号链接到 `~/.local/bin`。请保留源码和构建目录。确保 OpenIDEA 继承该 PATH、NIRI_SOCKET 和会话总线。打开设置 → 插件，核对链接的插件并仅批准预期的可执行文件。开启设置 → 编辑器 → Vim，选中 Rime，再次聚焦文件以发送模式。无需修改 vimrc 或 Rime。

如果使用已发布的正式发行版，在下载目录执行 `sha256sum -c SHA256SUMS`，将可信的辅助程序包解压到空目录，把程序安装为 `~/.local/bin/openidea-vim-ime`，权限 755（预编译 Linux x86-64 辅助程序需要 `GLIBC_2.34`，并引用 `GLIBC_2.39` 弱符号）。从磁盘或市场安装配套的已签名 `.oiplugin` 插件。两种安装方式任选一种。

**更新**时重新构建两个组件并刷新插件，或同时更换两个发行文件。核对可执行文件变更后的授权。**卸载**链接版时先执行 `scripts/local uninstall`，再移除源码目录。发行版在插件设置中卸载，仅删除自己安装的辅助程序。刷新插件或重启，必要时手动恢复 Rime 状态。

## 可选高级流程：运行打补丁的 Linux 桌面版

本节仅用于从源码测试**独立 OpenIDEA 源码目录**（例如调试宿主改动）。常规用户可直接安装已包含 [l0ng-ai/openidea#10151](https://github.com/l0ng-ai/openidea/pull/10151)（`6f68edcb`）的 [`v0.1.61-nightly.20261214`](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.61-nightly.20261214) 或更新发行版。OpenIDEA 0.1.60 仍会存在批处理延迟。按宿主的 Linux 构建要求准备环境，用 pnpm 安装锁定的依赖，确认 PATH 包含 Python 3、pnpm 和插件 CLI。按上文安装辅助程序后，将 `OPENIDEA_HOST` 指向包含 `#10151` 的 OpenIDEA 源码目录（默认为 `../openidea-vim-ime-host`），并在插件目录执行以下命令。

```sh
export OPENIDEA_HOST="/path/to/patched-openidea"
scripts/desktop build
scripts/desktop install
~/.local/bin/openidea-vim-ime-dev
```

若已授权同一源码目录及辅助程序，可在**首次安装时**改用 `scripts/desktop install --reuse-grant`，沿用原有授权和二进制哈希。否则请在设置中核对并批准插件。不要授权陌生程序。仅为全新的 WebKit 配置开启 Vim，保留已有设置及授权。

启动器运行内嵌前端的 `target/desktop/openidea`，使用独立应用 ID `ai.l0ng.openidea.vimime`，配置、插件和历史均分开存储。调度服务文件重定向到独立目录，禁用系统服务管理。无需前端服务器。请保留源码目录和辅助程序。两版可以同时运行，避免同时编辑同一文档。执行 `/usr/bin/openidea` 可回到原版。重新构建或执行 `scripts/desktop uninstall` 前请关闭独立版。卸载仅移除独立版的插件链接和本项目创建的启动器，保留配置和本地二进制。原版插件与共用辅助程序按上文单独卸载。

## 权限与限制

| 权限 | 用途 |
| --- | --- |
| `events.input` | 仅订阅 Vim 模式通知 |
| `events` | 编辑器焦点、文件和项目关闭事件 |
| `storage` | 在插件空闲回收前后保留本地文件路径、英文标志及活动状态 |
| `process:openidea-vim-ime` | 启动经批准的原生程序，补足 WASM 沙箱无法直接访问用户会话总线的限制 |

进程权限风险高，请先核对程序。辅助程序只接受一个参数，取值为 `read`、`ascii` 或 `chinese`。不执行 Shell 或任意 D-Bus 调用，不常驻、无遥测、不联网。只访问已经运行的 Fcitx 服务所有者。单次调用超时 50 毫秒，进程等待上限 180 毫秒，失败退避 0.5–5 秒，下一次模式事件触发重试。请勿在远端授权。OpenIDEA 在项目所在机器运行插件，父进程检查会排除常规远端服务器。

Fcitx5 Rime 操作最近的输入上下文。编辑器快照和合成器都无法证明当前焦点控件，也不能使检查与 D-Bus 写入成为原子操作。插件不监听终端、对话框、搜索框或设置界面，但延迟事件、同进程多窗口切换或快速失焦仍可能影响错误的上下文。同路径分屏共用记录。事件没有序列号和窗口标识，丢失事件或 Rime 不可用期间无法重建状态。Normal 中手动切换可能持续到下次模式转换。异常退出可能遗留旧记录。空闲回收和禁用共用停用钩子，关闭项目时缺少编辑器身份，因此退出时不盲目恢复。

MIT · [许可证](LICENSE)
