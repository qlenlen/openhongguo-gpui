# openhongguo-gpui

基于 [beilunyang/openhongguo](https://github.com/beilunyang/openhongguo) 与 **Rust GPUI 0.3.0** 开发的原生桌面短剧客户端。

## 架构设计

- **协议桥接层（`bridge/`，Go 1.22+）**：直接封装 `github.com/beilunyang/openhongguo`（v0.4.2），通过 `stdin/stdout` 行级 JSON-RPC 对外提供接口，自动复用官方 SDK 的匿名设备注册/轮换、内置签名、`cenc-aes-ctr` 加密分集内容密钥计算及远程签名器（`OHG_SIGNER_URL`）能力。
- **界面层（`src/`，Rust + GPUI 0.3.0）**：采用 Zed 独立开源的 GPU 加速 UI 框架（`gpui = "=0.3.0"` + `gpui_platform = "=0.3.0"`，已开启 `runtime_shaders`，macOS 下无需完整 Xcode 即可运行）。
- **播放与缓存层**：后台异步下载并磁盘缓存封面海报；点击选集自动解析播放模型，按偏好自动拉起本地 `mpv` / `ffplay` / `IINA` / `VLC`（加密分集自动为 `mpv` / `ffplay` 注入 `decryption_key`）。

## 核心功能

- **发现频道**：支持「推荐 / 短剧 / 漫剧 / 电影 / 经典」频道切换与分页加载。
- **搜索与热榜**：支持关键词搜索（支持回车提交、`Cmd+V` / `Ctrl+V` 粘贴）、内容类型筛选（真人剧 / 漫剧 / AI剧 / 影视剧），以及「猜你想搜」与实时热搜榜。
- **排行榜**：支持多分类与子榜单切换，点击直达短剧详情。
- **短剧详情与播放**：查看剧集信息、选集网格一键播放、精选弹幕预览与相关推荐。
- **本地持久化**：自动保存「我的收藏」、「观看历史」、播放器偏好与画质偏好至系统配置目录（`openhongguo-gpui/state.json`）。
- **匿名设备管理**：侧边栏一键重置并重新注册匿名设备。

## 快速开始（macOS / Linux）

### 1. 环境依赖

- **Rust**：最新 stable 工具链（`rustup update stable`）
- **Go**：1.22 或更高版本
- **视频播放器**（至少安装其一，推荐 `mpv` 或 `ffmpeg` 自带的 `ffplay`）：
  ```bash
  # macOS
  brew install mpv ffmpeg
  ```

### 2. 编译并运行

```bash
make run
```

或分步执行：

```bash
# 1. 编译 Go Bridge
cd bridge && go build -o ohg-bridge . && cd ..

# 2. 启动 Rust GPUI 客户端
cargo run
```

如需构建发布包（产物位于 `dist/` 目录，包含 `openhongguo-gpui` 与 `ohg-bridge`）：

```bash
make build
```

### 3. 可选环境变量

- `OHG_BRIDGE_BIN`：手动指定 `ohg-bridge` 可执行文件路径。
- `OHG_SIGNER_URL` / `OHG_SIGNER_TOKEN`：当内置签名需要切换到 `openhongguo-signer` 服务时设置。

## 云端自动构建

仓库内置 `.github/workflows/build.yml`，推送到 GitHub 后可自动在 `ubuntu-latest` 执行校验，并在 `macos-latest` 构建 Apple Silicon 可执行压缩包。

## 免责声明

本项目基于 Apache-2.0 开源项目 `openhongguo` 开发，**仅供个人学习与技术研究使用**。严禁用于任何商业用途、大规模数据采集或侵犯版权及合法权益的行为。
