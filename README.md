<div align="center">

# 发现 · faxian

**像刷笔记一样刷开源项目**

刷一刷，看见大家正在解决什么问题。

`Android` · `Windows` · `macOS` · 当前版本 v0.2.0

[下载客户端](https://faxian.yunzhi.dev/#download) · [在线信息流（Web 版）](https://faxian.yunzhi.dev)

</div>

---

## 这是什么

「发现」把 GitHub 上的优质开源项目做成一条可以随手刷的信息流：官方精选、热门、最新、全站搜索，每个项目还配有自动生成的中文解读。献给每天想看看"大家正在解决什么问题"的开发者。

## 功能

- **飙升 / 热门 / 最新**：按 24 小时 Star 增量、热度、发布时间三个榜单刷项目，带语言色点、Star 数与"今日 +N"增量徽标
- **官方精选**：人工挑选的值得一看的项目，支持置顶
- **全站搜索**：关键词直达 GitHub 仓库，精选与已收录项目优先展示
- **中文解读 + 用户痛点**：每个项目自动生成中文介绍，并汇总热门 Issue——看看用户还缺什么
- **收藏**：本地收藏项目，攒自己的选题灵感清单
- **GitHub 风格界面**：Primer 设计语言，浅色 / 深色主题跟随系统

## 下载

| 平台 | 安装包 |
|---|---|
| Android | [faxian.apk](https://faxian.yunzhi.dev/download/faxian.apk) |
| Windows | [faxian-setup.exe](https://faxian.yunzhi.dev/download/faxian-setup.exe) |
| macOS | [faxian.dmg](https://faxian.yunzhi.dev/download/faxian.dmg) |

Android 支持直接覆盖安装升级，无需卸载旧版；旧版本安装包自动留底。

## 技术架构

| 层 | 选型 |
|---|---|
| 客户端 | Tauri 2 + Leptos（Rust → WASM）+ trunk，界面即 HTML/CSS |
| 后端 | Cloudflare Workers + D1（仓库/精选/缓存数据）+ R2（安装包分发） |
| 发布 | GitHub Actions 构建三端安装包，GitHub OIDC 临时令牌免密上传 R2（无任何静态密钥） |
| 版本 | 唯一来源 `src-tauri/tauri.conf.json` 的 `version`，Android versionCode 随之自动递增 |

## 本地开发

依赖：Rust stable、`wasm32-unknown-unknown` target、trunk、tauri-cli。

```bash
cargo binstall -y trunk tauri-cli@^2
rustup target add wasm32-unknown-unknown

trunk serve          # 仅前端热更新调试
cargo tauri dev      # 桌面窗口调试

cargo tauri build    # Windows / macOS 安装包
cargo tauri android init
cargo tauri android build --debug --apk --target aarch64   # Android APK
```

推送 `index.html`、`src/**`、`src-tauri/**`、`Cargo.toml` 到 main 分支即自动构建并发布安装包。

## 仓库结构

```
index.html          trunk 入口 + 全局样式（GitHub Primer 双主题）
src/main.rs         Leptos 界面（四 Tab：发现 / 搜索 / 精选 / 我的）
src-tauri/          Tauri 配置与能力声明
build.rs            从 tauri.conf.json 注入版本号到界面
.github/workflows/  三端构建与 OIDC 免密发布
```

## 相关仓库

- [faxian-web](https://github.com/aibochinese001/faxian-web) — 后端 API + D1 + 落地页

## License

暂未附带开源协议。若你打算复用代码，欢迎先提 Issue 沟通。