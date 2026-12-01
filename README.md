# 大白的岛-灵动胶囊

**V2.1.1（正式版）** · XUAN-JI · Windows x64

**[下载 Windows 版（.exe）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v2.1.1/Dabai-Island-v2.1.1-windows-x64-Setup.exe)** · [查看全部下载](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/tag/v2.1.1)

鼠标停在歌词上即可控制音乐，移到时间上可打开专注，停在某个额度上能查看该账户。点击消息圆点直达未读，也可以把文件拖进中转站。胶囊在本机运行，无需部署服务器。

![小条恢复常驻时钟胶囊，持续悬停在时间上后展开专注卡片](docs/images/v21-wake.webp)

小条恢复后可以先看时间和额度。指针继续停留会打开对应卡片，移开就取消这次展开。需要阅读消息时，点新提醒可以直接进入。

## 下载与启动

双击 Windows x64 安装程序，按向导完成安装。从桌面或开始菜单即可打开胶囊。安装程序包含 Codex 适配器和使用说明。卸载入口位于 Windows「设置 → 应用 → 已安装的应用」。

习惯手动解压的用户也可以下载 [Windows ZIP 便携包](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v2.1.1/Dabai-Island-v2.1.1-windows-x64.zip)。ZIP 解压后可直接运行，适合希望自行管理程序文件夹的用户。两种下载的 SHA-256 校验值见发布页。

## 岛上有哪些功能

| 功能 | 使用方式 |
| --- | --- |
| AI 会话 | Codex、Claude Code、WorkBuddy 的本地会话有新回复时，胶囊自动展开。点会话行打开来源软件的对应会话，点右侧回复数可在岛内回看正文。内容隐身时点「查看本条回复」临时显示。点回复可向已接入的 Codex 或 Claude Code 原会话发送消息。左滑可移除一条回复或整段会话。Claude 和 Codex 的单次审批仍需接入工具钩子。 |
| 消息与邮箱 | 开启的应用会出现在消息栏，图标旁显示未读数。微信、QQ、企业微信、飞书、钉钉、邮箱、Teams、Slack、Telegram、WhatsApp 和 Discord 可分别开关。提醒横幅可一键标为已读，消息列表可全部清除。在通知设置中可以配置邮箱账户和内容隐身。 |
| 额度与即梦 | 收起时以圆环查看 Codex 额度，积分读数保留一位小数。展开可查看各周期、重置时间或完整积分。在「设置 → AI 额度」管理账户和连接即梦。 |
| 日程与文件 | 查看月历和当日安排，添加日程。拖入文件送进中转站，剪贴板历史可按需开启。 |
| 实时工资 | 在「设置 → 实时工资」填写月薪与班次，查看当天已赚、上下班倒计时和发薪日，也可以把其中一项放到常驻栏。 |
| 无线设备 | 蓝牙与 2.4 GHz 接收器共用一个页面。内置名单覆盖 199 组硬件 ID，设备支持上报时可显示电量。 |
| 大白与键盘 | 轻点大白打招呼，双击抱心，轻点叫醒。大小写锁定、小键盘锁定和输入语言切换时，胶囊以常驻栏高度提示。 |
| 实时状态 | 查看媒体、专注、健康提醒和 CPU、显卡、内存、磁盘、网络。Windows 上报的摄像头、麦克风和定位活动会点亮边缘指示灯。 |

## 界面实录

图中会话、消息、工资和天气均为演示数据，使用 Windows 版的实际界面渲染。

![AI 会话与额度、消息正文与隐身、日历、实时工资、天气和日出日落](docs/images/v21-capsule.png)

![新版实时工资卡，大白标记当前班次进度，工资按位滚动](docs/images/v211-payroll.png)

| 想做什么 | 在哪里操作 |
| --- | --- |
| 找到刚刚回复的 AI | 展开 AI 页，按软件图标和会话标题辨认。点回复数在岛内阅读，点会话行交给来源客户端打开。命令行会话在可用的终端恢复。 |
| 决定哪些消息出现在岛上 | 在「设置 → 消息提醒」开启来源。只想看到提醒时打开「消息内容隐身」。微信只给任务栏信号时会显示「应用未提供正文」，后续匹配到公开预览会补到同一条。 |
| 固定时钟位置 | 在「设置 → 页面管理」顶部拖动常驻组件。水平停靠对应从左到右，侧边停靠对应从上到下。 |
| 查看日出时间和白昼进度 | 在天气卡片点「日出 / 日落」，再点「返回天气」回到温度和预报。 |

![Windows 设置侧栏、系统强调色与常驻顺序](docs/images/v21-settings.png)

![关于页中的版本、更新入口和更新日志](docs/images/v211-about.png)

## 外观与资源开销

经典使用纯色，磨砂玻璃使用 Windows 背景模糊，液态玻璃额外绘制光学边缘与弹性动效。在「设置 → 外观」切换会立即生效。液态玻璃内置岛仔插件 cayww.liquid-glass 1.0.2，由 Direct3D 12 对胶囊下方的桌面进行折射。运行时胶囊会暂时从系统截图和录屏中隐藏，切换主题后恢复原设置。

材质与参数来源见[岛仔液态玻璃插件](https://github.com/Renly1994/xiaotang-daozai-plugins/tree/cd695e0d28b774d0549b852e32383ed99d09fc49/plugins/cayww.liquid-glass)。

## 从源码构建

在 Windows x64 上安装稳定版 Rust、Visual Studio C++ 生成工具及 Windows SDK，然后运行：

~~~powershell
./scripts/build-capsule.ps1
~~~

构建产物位于 `dist/大白的岛-灵动胶囊`。GCC 和 windres 环境也可用 `-Target x86_64-pc-windows-gnu`。发行构建仅启用内置材质功能 `sdk-material`。回归测试命令为 `cargo test --locked --release --lib --features sdk-material capsule_desk -- --test-threads=1`。

生成单文件下载包时，安装 [NSIS 3](https://nsis.sourceforge.io/Download) 后运行 `./scripts/build-capsule.ps1 -MakeNsis 'C:\Program Files (x86)\NSIS\makensis.exe'`。安装包、便携 ZIP 和 SHA-256 清单位于 `dist`。发布者可传入 `-CertificateThumbprint` 和 `-SignTool`，为主程序、适配器、安装器和卸载器签名并加时间戳。

[使用说明](使用说明.md) · [会话与消息](会话与消息.md) · [更新日志](CHANGELOG.md) · [隐私说明](PRIVACY.md) · [反馈与贡献](CONTRIBUTING.md) · [安全问题](SECURITY.md)

## 致谢

感谢 [岛仔 Daozai](https://github.com/Renly1994/xiaotang-daozai)、[Fly Island](https://github.com/flyl1u/fly-island)、[Token Monitor](https://github.com/Javis603/token-monitor) 和 [Lucide](https://lucide.dev) 的作者与贡献者。

[MIT 许可](LICENSE) · [第三方致谢与许可](THIRD_PARTY_NOTICES.txt)
