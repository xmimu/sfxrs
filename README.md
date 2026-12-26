# sfxrs

基于 Rust 的跨平台 sfxr 音效生成器。它使用 `eframe/egui` 提供桌面界面，支持四种波形、原版 24 项合成参数、七类随机预设、实时预览，以及可选格式的单声道 PCM WAV 导出。

## 下载预构建版本

无需自行编译，可在 [Releases](../../releases) 页面下载 Windows / Linux / macOS 三平台的应用压缩包。每个版本还提供三种平台对应的 `sfxrs-skill-<version>-<platform>.zip`，其中包含 `SKILL.md` 和该平台的独立 `sfxrs-cli`。将 skill 压缩包解压到 agent 的 skills 目录即可安装。

## 运行

需要稳定版 Rust 工具链，以及操作系统可用的默认音频输出设备（没有音频设备时仍可导出 WAV）。

```sh
cargo run --release --bin sfxrs
```

使用左侧按钮生成、随机化或变异音效；按 Space/Enter 或点击“播放”预览。顶部右侧可在中文与 English 之间切换，选择在本次运行中保持。音量滑块以百分比显示，且同时影响实时预览和导出的 WAV。

实时预览会按当前选择的导出采样率和位深处理音频，再转换到音频设备的采样率播放，以保持正确的播放速度和时长。

主界面显示当前参数生成的完整离线波形，并会在修改参数、选择预设、随机化、变异、重置或加载工程后刷新。低通、高通及其扫描参数仅在“启用滤波器”选中时生效；预设和随机化在生成非默认滤波器参数时会自动启用它。

## 命令行

同一个 `sfxrs` 可执行文件也提供 CLI。默认构建保留 GUI；纯 CLI 构建可用 `cargo build --release --no-default-features`，无需音频输出设备或桌面依赖。没有子命令时，默认构建启动桌面界面。预构建发布包同时包含独立控制台程序 `sfxrs-cli`（Windows 为 `sfxrs-cli.exe`）。

```sh
# 生成带固定 seed 的激光音效
sfxrs render --preset laser-shoot --seed 42 --output laser.wav

# 生成随机音效并同时保存工程，方便后续复现或修改
sfxrs render --random --seed 42 --output random.wav --save-project random.json

# 根据工程渲染，覆盖导出格式
sfxrs render --project random.json --sample-rate 48000 --bit-depth 24 --output final.wav

# 变异工程中的参数；预设列表和工程查看
sfxrs render --mutate random.json --seed 9 --output variant.wav
sfxrs preset list
sfxrs project show random.json
```

`render` 必须且只能选择 `--project`、`--preset`、`--random`、`--mutate` 之一。支持的预设 ID 为 `pickup-coin`、`laser-shoot`、`explosion`、`powerup`、`hit-hurt`、`jump`、`blip-select`。支持的采样率为 8000、11025、16000、22050、24000、32000、44100、48000 Hz，位深为 8、16、24-bit PCM。未指定 seed 时使用随机 seed；指定后可在相同版本中复现生成参数。错误信息写入 stderr，出错时返回非零退出码。

可移植的 agent skill 源文件位于 [`skills/sfxrs/SKILL.md`](skills/sfxrs/SKILL.md)。发布版 skill 压缩包还附带无需 Rust 工具链的对应平台 CLI。

## 工程与导出

工程文件是带 `version` 字段的 JSON，可从“加载工程”和“保存工程”操作，保存合成参数及导出格式。只支持当前版本 `1` 的工程；首版有意不兼容原版二进制 `.sfs` 文件。

WAV 导出可选择 8 / 11.025 / 16 / 22.05 / 24 / 32 / 44.1 / 48 kHz 采样率，以及 8 / 16 / 24-bit PCM 位深；所选格式会随 JSON 工程保存和恢复。

## 授权和归属

本项目使用 MIT License。合成算法与预设配方移植自 Tomas Pettersson 的 2007 年 MIT 授权项目 sfxr；完整版权与许可证声明见 [LICENSE](LICENSE)。
