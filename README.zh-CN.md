<p align="center">
  <img src="doc/images/banner.png" alt="DiDaWork —— 驻留菜单栏的轻量工作计时器" width="100%">
</p>

<p align="center">
  <img alt="平台" src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-5c7a45">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/Rust-1.85%2B-000000?logo=rust">
  <img alt="许可证" src="https://img.shields.io/badge/license-Apache--2.0-4c7d2f">
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong>
</p>

**DiDaWork** 是一个驻留在菜单栏的桌面计时器。它每分钟采样一次键鼠活动，把一天的工作还原成
几块图表；同时提供成对的上下班闹钟，到点用系统通知和铃声提醒你——该开工了，或者，真的该走了。

不需要账号，不联网，不截屏，记录只留在应用数据目录的本地 JSON 里。

> **它是给自己的工具，不是给老板的工具。**
> DiDaWork 每分钟只记录一个布尔值：*这一分钟里有没有键鼠输入*。没有窗口标题、没有应用名、
> 没有网址、没有按键内容、没有截图，也不会上传。它存在的意义是帮你观察自己：今天到底干了多久，
> 是不是该收工了。用它去监控、排名或施压别人，不是它被做出来的目的。如果你是管理者，
> 也请不要把它变成团队的考核表。

## 同一天，两种读法

两种模式读的是同一份记录。切换模式不会迁移或改写任何数据，只是换一个问题来问它。

<table>
<tr>
<td width="50%"><img width="100%" src="doc/images/work-mode.png" alt="工作模式：今日总计、近半月趋势、近 7 天时间段与年热力图"></td>
<td width="50%"><img width="100%" src="doc/images/slacking-mode.png" alt="摸鱼模式：同样的图表换成蓝调，统计上班时间内没有活动的时间"></td>
</tr>
<tr>
<td align="center"><sub><b>工作</b>——真正在键鼠前的时间。</sub></td>
<td align="center"><sub><b>摸鱼</b>——上班时间段里没在干活的时间。</sub></td>
</tr>
</table>

摸鱼 = *上班时间段 − 活跃时段*。上班时间段来自「当天启用且今天重复」的闹钟，午休空档不算；
每一段空闲从最后一次检测到输入的时刻开始算；今天的窗口只统计到此刻；还在最长静止时间内、
状态机仍认为你在工作时，那段时间不会提前算成摸鱼。整天一条活跃记录都没有（应用没在跑、还没装）
时按「没有数据」处理，不会把整个班次算成摸鱼。

配色也跟着模式换：工作模式是苔绿，摸鱼模式换成 ayu-light / acrylic-dark 的蓝调。

## 功能

- **今日概览**：今天活跃了多久、最早开始、最晚结束、最长连续一段、共几段。
- **近半月趋势**：带一条虚线日均。今天不计入（还在增长），没有任何记录的天也不计入。
- **近 7 天时间段**：横轴 06:00 → 次日 06:00，设定的上下班时间在活动条后面垫一层底色。
- **年热力图**：方格随窗口大小缩放；点任意方格或整行可以打开那一天的详情。
- **成对闹钟**：可建多组，按星期重复，每组单独选铃声，时间段重叠会被后端拒绝。
- **哪里都能关的响铃**：系统通知（macOS / Linux 带「关闭闹钟」按钮）、托盘菜单、应用内横幅，
  或者同时按下左右 Shift。
- **跳过规则**：上班前已经在工作就不响，下班前本来就没在工作也不响。
- **知道什么时候闭嘴的加班提醒**：到下一组上班时间就停，停手超过阈值当天就结束。
- **铃声库**：一个文件夹就是一首铃声，可以在闹钟编辑里添加自己的音乐。
- **数据留在本机**：纯 JSON，零网络请求。

## 安装

### 直接下载

到 [Releases](https://github.com/Z2Z-GuGu/DiDaWork/releases) 取最新构建。macOS 是 `.app` / `.dmg`，
Windows 和 Linux 用同一套 Tauri 配置在各自平台上构建。

> macOS 是主力开发与日常使用的平台。Windows / Linux 的平台层已经实现、也能构建，但实际使用
> 覆盖得少一些，欢迎提 issue。

### 从源码构建

需要 Node.js 20+、Rust 1.85+，以及对应系统的
[Tauri 2 依赖](https://tauri.app/start/prerequisites/)（Linux 还需 WebKitGTK、`libx11`、
`libxss` 和 app-indicator 相关包）。

```bash
npm install
npm run tauri dev      # 开发模式（热更新）
npm run tauri build    # 打包，产物在 src-tauri/target/release/bundle
```

测试与类型检查：

```bash
cargo test --manifest-path src-tauri/Cargo.toml
npm run typecheck
```

### 第一次运行

1. 应用出现在菜单栏 / 托盘；关窗口只是收起来，退出请用托盘菜单。
2. 打开「闹钟」，添加一组上下班时间，选铃声和重复的星期。
3. 让它跑着就行。一分钟内出现第一个采样点，有意义的图表需要积累一天。

macOS 首次启动会申请通知权限；拒绝后闹钟照样响，但不会弹横幅。通知依赖已签名的 `.app`，
`tauri dev` 跑的是裸二进制，会退回旧通道，所以**测通知请用打包后的应用**。

## 平台支持

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| 活动检测 | `CGEventSource` 事件计数器 | `GetLastInputInfo` | XScreenSaver 空闲时间（X11） |
| 键鼠区分 | 支持 | 不支持（聚合信号） | 不支持（聚合信号） |
| 关闭快捷键 | 左右 Shift / Control / Alt | 同左 | 同左 |
| 通知按钮 | 支持 | 不支持，用托盘菜单或快捷键 | 通知守护进程支持 actions 时可用 |
| 托盘图标 | Template 图，跟随菜单栏明暗 | 白底图标 | 白底图标 |

X11 不可用（例如 Wayland）时，检测降级为「不采集」，应用不会崩溃，闹钟仍然工作。

## 原理简述

最小单位是一分钟。每次采样只回答「距上次采样之间有没有输入」，一个状态机负责把稀疏的采样点
还原成连续时段。短于「最长静止时间」的空隙不会断开时段；时段真正结束时，结束点是**最后一次
检测到输入**的时刻，而不是判定时刻——静止阈值不会把工时撑大。

一天是 **06:00 → 次日 06:00**，凌晨干的活算在前一天头上。存储、日汇总、趋势、时间段、热力图
共用这一个边界。

闹钟不会自建窗口：它循环播放铃声，再发一条系统通知。完整设计见
[架构说明](doc/architecture.md)（技术文档为英文）。

## 数据在哪

所有数据都在 `com.bugu.didawork` 的应用数据目录下：

| 系统 | 路径 |
| --- | --- |
| macOS | `~/Library/Application Support/com.bugu.didawork/` |
| Windows | `%APPDATA%\com.bugu.didawork\` |
| Linux | `~/.local/share/com.bugu.didawork/` |

```
settings.json            设置
alarms.json              闹钟组
activity/2026-12.json    按月归档的活跃时段
ringtones/<名字>/        一个文件夹一首铃声（音频 + 可选 license.txt）
```

写入采用临时文件 + 改名；进行中的时段每 5 分钟打一次检查点，所以强制结束进程最多丢 5 分钟。
设置页会显示当前路径，并能直接在文件管理器里打开。

## 文档

技术文档默认英文，入口在 [doc/README.md](doc/README.md)：

| 文档 | 内容 |
| --- | --- |
| [架构](doc/architecture.md) | 分层、依赖方向、命令、事件、共享状态 |
| [活动检测](doc/activity-tracking.md) | 采样模型、状态机、各平台实现、存储格式 |
| [统计](doc/statistics.md) | 06:00 日界、四块图表、日均、热力图分级、摸鱼算法 |
| [闹钟与通知](doc/alarms-and-notifications.md) | 校验、调度、加班生命周期、响铃、签名 |
| [铃声](doc/ringtones.md) | 文件夹格式、内置铃声、自定义导入、播放后端 |
| [开发](doc/development.md) | 构建、测试、打包、图标、主题、发布清单 |
| [FAQ](doc/faq.md) | 常见问题与排查 |

## 技术栈

后端 Tauri 2 + Rust，前端 React 19 + TypeScript + Tailwind CSS v4，组件是 shadcn 风格。
Rust 侧分为 `commands` / `service` / `domain` / `infra` / `platform` 五层，`domain` 不做任何 IO，
所以真正有意思的规则都能用普通单测覆盖。

## 参与

欢迎 issue 和 PR。两条底线：

- 业务规则放在 `domain/`，并且带单元测试；
- 不新增任何网络请求。这个应用在设计上就是纯本地的。

## 许可证

[Apache-2.0](LICENSE)。内置的三首铃声为 CC0，版权说明随音频放在
`src-tauri/resources/ringtones/` 里。
