# 大白的岛-灵动胶囊

**V3.0.2（正式版）** · XUAN-JI · Windows x64

**[下载 Windows 安装包（.exe）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.0.2/Dabai-Island-v3.0.2-windows-x64-Setup.exe)** · [V3.0.2 发布说明与校验文件](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/tag/v3.0.2)

按住胶囊拖向其他屏幕边缘，松手会就近停靠。在「设置 → 位置」可以选择需要避让的前台应用。鼠标停在歌词上即可控制音乐，移到时间上可打开专注，停在某个额度上能查看该账户。点击消息圆点直达未读，也可以把文件拖进中转站。胶囊在本机运行，无需部署服务器。

[![观看大白的岛 30 秒功能演示，含普通话配音和中文字幕](docs/images/v302-demo-cover.jpg)](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.0.2/Dabai-Island-v3.0.2-demo-30s.mp4)

[观看或下载 30 秒功能演示（MP4）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.0.2/Dabai-Island-v3.0.2-demo-30s.mp4) · [查看小条唤醒动图](docs/images/v21-wake.webp)

小条恢复后可以先看时间和额度。指针继续停留会打开对应卡片，移开就取消这次展开。需要阅读消息时，点新提醒可以直接进入。

## 下载与启动

双击 Windows x64 安装程序，按向导完成安装。从桌面或开始菜单即可打开胶囊。安装程序包含 Codex 适配器和使用说明。卸载入口位于 Windows「设置 → 应用 → 已安装的应用」。

习惯手动解压的用户也可以下载 [Windows ZIP 便携包](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.0.2/Dabai-Island-v3.0.2-windows-x64.zip)。ZIP 解压后可直接运行，适合希望自行管理程序文件夹的用户。两种下载的 SHA-256 校验值见发布页。

V3.0.1 用户可以在「设置 → 关于」检查更新，再点「下载并安装」。如果旧版显示「更新服务暂时限流」，或仍在使用 V3.0，请先从托盘退出，再运行上面的安装包覆盖升级。两种方式都会保留本机设置和记录。V3.0.2 会优先查询 GitHub 官方发布页，开启自动检查后，胶囊运行期间每 3 小时检查一次。

如果已经装过 V3.0.2，而短歌词仍靠左，请退出胶囊，再运行本页的安装包覆盖安装。本次歌词居中修订沿用 V3.0.2，应用内只提示更高版本。

## 岛上有哪些功能

| 功能 | 使用方式 |
| --- | --- |
| 主页 | 把鼠标停在常驻栏的大白表情上，近看、轻点或按住与大白互动。下方一排快捷方式可以添加、改名、移除或调整顺序。 |
| 系统控制 | 在同一页调节音量与支持的显示器亮度，切换 WLAN 和蓝牙。检测到 Clash Verge 时可切换规则、全局、直连模式。 |
| AI 会话 | Codex、Claude Code 和 WorkBuddy 的主对话完成后，胶囊可展开最终答复。同一对话的多轮答复归在一行。点标题打开原会话，点回复数在岛上阅读，双勾可全部标为已读，垃圾桶可清空提醒。Codex、Claude Code 支持岛内回复，接入工具钩子后可处理单次审批。 |
| 消息与邮箱 | 开启的应用会出现在消息栏，图标旁显示未读数。微信、QQ、企业微信、飞书、钉钉、邮箱、Teams、Slack、Telegram、WhatsApp 和 Discord 可分别开关。提醒横幅可一键标为已读，消息列表可全部清除。消息横幅和列表始终只显示来源和时间，点击后前往来源应用阅读。 |
| 额度与即梦 | 收起时以圆环查看 Codex 额度，积分最多显示一位小数，整数省略小数点。展开可查看各周期、重置时间或完整积分。在「设置 → AI 额度」管理账户和连接即梦。 |
| 日程与文件 | 查看月历和当日安排，添加日程。拖入文件送进中转站，剪贴板历史可按需开启。 |
| 实时工资 | 在「设置 → 实时工资」填写月薪与班次，查看当天已赚、上下班倒计时和发薪日，也可以把其中一项放到常驻栏。 |
| 无线设备 | 蓝牙与 2.4 GHz 接收器共用一个页面。内置名单覆盖 199 组硬件 ID，设备支持上报时可显示电量。 |
| 大白与系统提示 | 在桌面移动鼠标，胶囊和主页上的大白都会朝指针看。轻点打招呼，双击比心。切换输入语言、键盘锁定或调节音量时会出现对应表情，提示结束后恢复之前的状态。 |
| 岛上歌词 | 短句居中，长句在封面与播放指示之间循环滚动。换句时，封面、时钟和胶囊边缘保持原位。 |
| 实时状态 | 查看媒体、专注、健康提醒和 CPU、显卡、内存、磁盘、网络。Windows 上报的摄像头、麦克风和定位活动会点亮边缘指示灯。 |

## 界面实录

以下截图来自 Windows 版实际界面。积分、控制状态、会话、工资和天气为演示数据。

![大白主页，轻点打招呼，双击比心，下方是可自定义的常用应用](docs/images/v301-home.png)

![V3.0 系统控制，支持音量、亮度、无线电与 Clash Verge 模式](docs/images/v3-controls.png)

![即梦积分为 994 时的常驻胶囊](docs/images/v3-points.png)

![V2.1 的会话、额度、日历、工资和天气界面](docs/images/v21-capsule.png)

![实时工资卡，绿色进度条接到小大白身体中央，右上角显示班次状态](docs/images/v301-payroll.png)

| 想做什么 | 在哪里操作 |
| --- | --- |
| 找到刚刚回复的 AI | 展开 AI 页，按软件图标和会话标题辨认。点回复数在岛内阅读，点会话行交给来源客户端打开。命令行会话在可用的终端恢复。 |
| 决定哪些消息出现在岛上 | 在「设置 → 消息提醒」开启来源。横幅提供查看和已读操作，内容始终隐藏。 |
| 固定时钟位置 | 在「设置 → 页面管理」顶部拖动常驻组件。水平停靠对应从左到右，侧边停靠对应从上到下。 |
| 查看日出时间和白昼进度 | 在天气卡片点「日出 / 日落」，再点「返回天气」回到温度和预报。 |

![V3.0 深色设置窗口的导航、搜索与专注健康选项](docs/images/v3-settings.png)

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

感谢 [Wisland](https://github.com/AsamiAkito/wisland)、[岛仔 Daozai](https://github.com/Renly1994/xiaotang-daozai)、[Fly Island](https://github.com/flyl1u/fly-island)、[Token Monitor](https://github.com/Javis603/token-monitor) 和 [Lucide](https://lucide.dev) 的作者与贡献者。

[MIT 许可](LICENSE) · [第三方致谢与许可](THIRD_PARTY_NOTICES.txt)
