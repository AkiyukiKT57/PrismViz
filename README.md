# PrismViz — PC 音频可视化与 3D 玻璃立体专辑渲染器

基于 **Rust + wgpu (Vulkan) + Qt 6 / Kirigami 6 + FFmpeg** 构建的高性能 PC 音频可视化渲染器，原生提供 **真 3D 透视玻璃板 / CD / 黑胶 / 复古卡带立体舞台**、封面自动取色流体背景与非匹配比例流光扩图、多格式逐字卡拉 OK 双语歌词、自适应响度均衡与底鼓 Kick 驱动引擎，以及 NVENC 硬编 / SVT-AV1 10-bit 软编 + 源音频流无损直拷与可安全中止导出。

## 核心特性

### 1. 八大内置风格预设
1. **`glass`（悬浮立体玻璃板）**：自定义背景图 / 封面虚化 + 左侧 3D 斜置厚亚克力玻璃专辑板（默认朝右，支持 Snell 折射、透明侧壁、菲涅尔边缘发光、斜向扫光、悬浮呼吸与镜面地板倒影）+ 右侧曲目信息、Hi-Res 规格徽章、胶囊进度条、逐字同步歌词与圆角频谱。
2. **`cd`（CD / 黑胶抽出舞台）**：左侧斜置透明 CD 盒或黑胶封套 + 右侧半抽出匀速旋转的彩虹光盘/纹路黑胶唱片 + 镜面倒影舞台与底部镜像频谱。
3. **`fluid`（流体毛玻璃歌词）**：基于专辑封面自动提取 4 主色生成的实时 Fluid Mesh 流动渐变背景 + 半透明毛玻璃歌词瀑布流。
4. **`pulse`（极光环形脉冲）**：中心圆环频谱 + 3D 旋涡星空粒子 + 节拍驱动 RGB 色散分离与径向运动模糊。
5. **`retro`（复古磁带示波器）**：斜置透明复古卡带（双卷轴旋转）+ 物理阻尼双声道模拟 VU 指针表 + 立体声李萨如荧光示波器 + VFD 频谱。
6. **`minority`（极简雪景底栏 / Minority Showcase）**：全屏高清无模糊壁纸 + 轻盈雪花漂浮粒子 + 紧贴左下角信息标签顶缘的纯白锐利矩形频谱柱 + 高对比度纯白曲目卡片与三柱动态小均衡器底栏。
7. **`sky-halo`（8D 青蓝光环 / Sky Halo 8D）**：通透全景背景 + 居中大型对称青蓝发光径向频谱光环（`CircleHalo`）与 96 颗内圈星点光珠 + 环心透明标题与沿进度条水平滑行的圆形专辑封面球。
8. **`editorial`（编辑部衬线展台 / Editorial Serif OST）**：顶部半透明磨砂通栏（左侧衬线体 `From: 专辑名`，右侧大写歌手名）+ 左侧锐利平面方封面与封面下方迷你实时波形 + 右侧大幅纯白圆顶频谱与巨幅衬线体曲名/歌手排版 + 底鼓触发 RGB 色散分离。

- 支持 **非匹配比例智能背景适配**：可选 **流光扩图（`AmbientGlow`）** / **柔焦扩图（`SoftMirror`）** / **裁切铺满（`FillCrop`）**。当 1:1 方形专辑封面用于 16:9 横屏，或 16:9 壁纸用于 9:16 竖屏时，流光扩图可完整保留原图无裁切，并在两侧/上下外延区以 24 采样 Vogel 柔焦 + 封面极光流场合成丝滑流动的同色系光带（支持调节羽化过渡与流光强度）。

### 2. 全主流逐行 / 逐字歌词与双语渲染
- 原生解析 **Apple Music 增强型 ELRC（`<mm:ss.xxx>`）**、标准 LRC（含 `[offset:]`）、网易云 **YRC**、QQ 音乐 **QRC**、**TTML XML**、**SRT / WebVTT**、**ASS (`\k` / `\kf`)**，自动读取内嵌标签及同目录外挂歌词。
- 相同时间戳自动归组为「主行 + 双语翻译副行」，支持中英文词边界智能换行、像素级水平逐字扫光高亮、前奏/间奏三点呼吸指示与时间偏移微调。

### 3. 自适应响度均衡（AGC）与底鼓 Kick 驱动
- **全曲 P85 基准 RMS + 1.4s 局部滑窗 AGC** + 音墙基底减除 + 三段视觉 EQ（低/中/高频），即使面对 `-3 LUFS` 极密高能音墙曲目也能保持频谱层次清晰不削顶。
- **独立 4 阶时域带通 Kick 引擎（42–120 Hz）**：与人声和中高频完全隔离，支持切换「底鼓 Kick 瞬态 / 纯低频包络 / 自定义频段框选」，并可微调灵敏度与弹性回落阻尼。

### 4. 硬件/软编与无损音频直拷导出
- 视频编码支持 **NVIDIA NVENC（H.264 / HEVC / AV1）**、**AV1 10-bit 软编（SVT-AV1 / libaom）**、**CPU libx264 / libx265**、**Apple ProRes 4444**。
- 码率控制支持 **质量优先（CQ / CRF）** 与 **目标码率（Mbps）** 自由切换。
- 音频流默认支持 **无损直接复制源音频流（`-c:a copy`）**，并可选 AAC 320kbps / FLAC 无损 / Opus 256kbps，兼容 `.mp4` / `.mkv` / `.mov`。
- 支持 **强制终止导出**：导出 `.mp4` 时立即中止并自动清理未完成文件；导出 `.mkv` 时安全结束流封装并保留已导出可播放片段。

## 构建与运行

### 1. KDE Gears 原生界面：Kirigami 6 + FormCard 工作室（Plasma 6 推荐）

基于 **Qt 6 Quick + Kirigami 6 + Kirigami Addons (FormCard) + KF6 (`KColorSchemeManager` / `KIconThemes` / `KAboutData`) + `qqc2-desktop-style`** 构建，自动跟随系统 Plasma 配色方案（支持菜单实时切换亮/暗配色）与图标主题，提供 8 款实景缩略图预设、Elisa 风格波形播控栏与 FormCard 六分类检查器：

```bash
# 先编译 Rust 渲染/音频核心动态库 libprism_ffi.so
cargo build --release -p prism-ffi

# 编译 KDE Gears 前端（构建中间产物放 /tmp）
cmake -S kde-studio -B /tmp/prism-kde-build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build /tmp/prism-kde-build -j$(nproc)

# 启动 KDE Gears 工作室（可选 --audio / --preset / --scheme BreezeDark|BreezeLight）
./bin/prism-kde --audio /path/to/song.flac
```

### 2. 经典 Qt 6 Widgets 工作室（深色专业工作站风格）

```bash
# 编译 Qt 6 C++20 Widgets 工作室前端
cmake -S qt-studio -B /tmp/prism-studio-build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build /tmp/prism-studio-build -j$(nproc)

# 启动 Qt 6 Widgets 工作室（可附加 --audio / --preset 参数）
./bin/prism-studio --audio /path/to/song.flac
```

### 3. 备选轻量 egui 界面与无头 CLI 批量渲染

```bash
# 启动备选 egui 桌面界面
cargo run --release -p prism-app

# 无头 GPU 渲染单帧高清 PNG 预览图（可用 --bg-fit ambient 开启流光扩图）
cargo run --release -p prism-app -- snapshot --preset minority --audio /path/to/song.flac \
  --bg-fit ambient --time 65.5 --width 1920 --height 1080 -o preview.png

# 无头 GPU 离线渲染视频（SVT-AV1 10-bit CRF + 原曲音频流直拷）
cargo run --release -p prism-app -- render --preset glass --audio /path/to/song.flac \
  --width 1920 --height 1080 --fps 60 \
  --codec libsvtav1 --rc quality --crf 26 --av1-preset 6 --audio-mode copy \
  -o output_av1.mp4
```

## 项目结构

```text
├── Cargo.toml
├── crates/
│   ├── prism-audio/    # 音频解码、元数据/封面提取、多格式逐字歌词、AGC/EQ/Kick DSP、实时播放
│   ├── prism-scene/    # 2D+3D 场景配置、8 大内置风格预设
│   ├── prism-render/   # wgpu 30 HDR 渲染引擎、4 套 WGSL 着色器、CJK 逐字扫光排版层
│   ├── prism-export/   # 确定性帧步进渲染器、PNG 快照与 FFmpeg 管道导出
│   ├── prism-ffi/      # C ABI 动态库 (libprism_ffi.so + include/prism_ffi.h)
│   └── prism-app/      # 备选 egui 界面 + CLI 无头渲染入口
├── kde-studio/         # KDE Gears 风格前端 (Kirigami 6 + FormCard + KF6 -> prism-kde)
└── qt-studio/          # 经典 Qt 6 Widgets 专业深色工作室界面 (prism-studio)
```

## AI 辅助开发声明 / AI-Assisted Development Notice

本项目由项目作者负责产品构想、视觉风格定义、功能需求设计与实机测试验收，并广泛借助 AI 编程助手协助完成代码编写、WGSL 着色器实现、界面构建与文档整理。所有功能均已在本机环境中完成编译、测试与视觉验证，但仍可能存在边界缺陷，欢迎审阅与反馈。

*This project was designed, directed, and verified by the author with substantial AI-assisted code generation across its Rust engine, WGSL shaders, Qt/Kirigami UIs, and documentation.*

## 许可协议 / License

本项目采用 **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** 开源许可协议发布，详见 [LICENSE](LICENSE)。
