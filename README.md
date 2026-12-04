# 大白的岛-灵动胶囊

**V3.1.3（正式版）** · XUAN-JI · Windows x64

**[下载 Windows 安装包（.exe）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.1.3/Dabai-Island-v3.1.3-windows-x64-Setup.exe)** · [V3.1.3 发布说明与校验文件](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/tag/v3.1.3)

按住胶囊拖向其他屏幕边缘，松手会就近停靠。在「设置 → 位置」可以选择需要避让的前台应用。鼠标停在歌词上即可控制音乐，移到时间上可打开专注，停在某个额度上能查看该账户。点击消息圆点直达未读，也可以把文件拖进中转站。胶囊在本机运行，无需部署服务器。

[![播放大白的岛 30 秒无声功能短片](docs/images/v302-demo-cover.jpg)](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.0.2/Dabai-Island-v3.0.2-demo-30s.mp4)

[观看或下载 30 秒功能演示（MP4）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.0.2/Dabai-Island-v3.0.2-demo-30s.mp4) · [查看灵动条唤醒动图](docs/images/v21-wake.webp)

从灵动条唤醒后，先在灵动胶囊查看时间和额度。指针继续停留会打开对应的灵动卡片，移开就取消这次展开。需要阅读消息时，点新提醒可以直接进入。

## 下载与启动

双击 Windows x64 安装程序，按向导完成安装。从桌面或开始菜单即可打开胶囊。安装程序包含 Codex 适配器和使用说明。卸载入口位于 Windows「设置 → 应用 → 已安装的应用」。

习惯手动解压的用户也可以下载 [Windows ZIP 便携包](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v3.1.3/Dabai-Island-v3.1.3-windows-x64.zip)。ZIP 解压后可直接运行，适合希望自行管理程序文件夹的用户。两种下载的 SHA-256 校验值见发布页。

已安装 V3.0.2 或更高版本的用户可以在「设置 → 关于」检查更新，再点「下载并安装」。打开自动检查后，胶囊运行期间每 3 小时检查一次。也可以从托盘退出后运行上面的安装包覆盖升级。两种方式都会保留本机设置和记录。

## 午餐与下班

在「设置 → 实时工资 → 全屏提醒」里，可以分别开启午餐提醒和下班烟花。点各自的「预览」可提前体验。午餐时点大白的碗，下班时与它击掌。按 Esc 或点空白处即可回到工作。夜班按开始值班的那一天计算。

<p><img src="docs/images/v310-lunch.png" alt="午餐时大白捧着热碗" width="118">　<img src="docs/images/v310-high-five.png" alt="下班时大白抬手击掌" width="118"></p>

## 系统性能

处理器、显卡和内存各有一块仪表，下面两张小卡片分别显示磁盘读写和网络上下行。点任一张可查看详情。下图使用示例读数。

![V3.1 系统性能卡片，CPU 指针、显卡芯片和内存分层仪表下方是磁盘和网络曲线](docs/images/v310-performance.png)

## 状态点与未读消息

灵动条在左侧显示状态点。灵动胶囊横排、灵动卡片竖排，右侧圆形图标可以直接打开对应来源的未读消息。

![灵动卡片两侧的状态点与消息图标，画面使用测试通知](docs/images/v305-card-indicators.png)

打开「设置 → 隐私指示」可调整各项开关和颜色。默认未读消息为红色，摄像头为橙色，麦克风为绿色，位置为蓝色。关闭权限指示后仍可单独开启未读提醒。

![独立隐私指示设置与四种默认颜色](docs/images/v305-privacy-settings.png)

## 岛上有哪些功能

| 功能 | 使用方式 |
| --- | --- |
| 主页 | 单击大白或把鼠标停在它的表情上可进入主页。在「设置 → 主页」可添加快捷应用、改名、调整顺序或移除。 |
| 系统控制 | 调节音量、WLAN、蓝牙和各显示器的亮度。检测到 Clash Verge、FlClash、Clash Party 或 v2rayN 的本地代理时，可直接开关 Windows 系统代理。 |
| AI 会话 | Codex、Claude Code 和 WorkBuddy 的主对话完成后，胶囊可展开最终答复。同一对话的多轮答复归在一行。点标题打开原会话，点回复数在岛上阅读，双勾可全部标为已读，垃圾桶可清空提醒。Codex、Claude Code 支持岛内回复，接入工具钩子后可处理单次审批。 |
| 消息与邮箱 | 开启的应用会出现在消息栏，图标旁显示未读数。微信、QQ、企业微信、飞书、钉钉、邮箱、Teams、Slack、Telegram、WhatsApp 和 Discord 可分别开关。提醒横幅可一键标为已读，消息列表可全部清除。消息横幅和列表始终只显示来源和时间，点击后前往来源应用阅读。 |
| AI 额度与积分 | 收起时以圆环查看 Codex 额度，积分最多显示一位小数。打开额度卡片可查看各周期、重置时间或完整积分。在「设置 → AI 额度」添加 WorkBuddy 并在腾讯官网授权，返回胶囊查看连接状态。即梦也可在此连接。 |
| 日程与文件 | 查看月历和当日安排，添加日程。拖入文件送进中转站，剪贴板历史可按需开启。 |
| 实时工资 | 在「设置 → 实时工资」填写月薪与班次，查看当天已赚、上下班倒计时和发薪日，也可以把其中一项放到常驻栏。可以分别开启全屏午餐提醒和下班烟花，点大白互动，设置中可提前预览。 |
| 无线设备 | 蓝牙与 2.4 GHz 接收器共用一个页面。内置名单覆盖 199 组硬件 ID，设备支持上报时可显示电量。 |
| 大白与系统提示 | 双眼会跟随指针。轻点问好，双击比心，在眼前快速来回晃动会让它犯晕，连续戳会生气，独处久了会打盹。AI 等你回复时会侧耳倾听，完成后会庆祝。可在「设置 → 外观」查看各款表情的触发方式。 |
| 专注、健康 | 在「设置 → 专注」调整番茄钟和休息时长。在「设置 → 健康」设置饮水和起身提醒、每日饮水目标、提醒时段及午休。 |
| 岛上歌词 | 短句居中，长句在封面与播放指示之间循环滚动。换句时，封面、时钟和胶囊边缘保持原位。 |
| 实时状态 | 查看媒体、专注、健康提醒和 CPU、显卡、内存、磁盘、网络。Windows 上报的摄像头、麦克风和定位活动会点亮边缘指示灯。 |

## 界面实录

以下截图来自 Windows 版实际界面。积分、控制状态、会话、工资和天气为演示数据。

![大白主页，轻点打招呼，双击比心，下方是可自定义的常用应用](docs/images/v301-home.png)

![在系统控制中选择全部屏幕或单台显示器调整亮度](docs/images/v304-brightness-targets.png)

![专注与健康的独立设置页。左图设置番茄钟与休息时长，右图设置喝水、久坐、提醒时段和午休。](docs/images/v303-focus-health.webp)

![即梦积分为 994 时的灵动胶囊](docs/images/v3-points.png)

![V2.1 的会话、额度、日历、工资和天气界面](docs/images/v21-capsule.png)

![实时工资卡，绿色进度条接到小大白身体中央，右上角显示班次状态](docs/images/v301-payroll.png)

| 想做什么 | 在哪里操作 |
| --- | --- |
| 找到刚刚回复的 AI | 展开 AI 页，按软件图标和会话标题辨认。点回复数在岛内阅读，点会话行交给来源客户端打开。命令行会话在可用的终端恢复。 |
| 决定哪些消息出现在岛上 | 在「设置 → 消息提醒」开启来源。横幅提供查看和已读操作，内容始终隐藏。 |
| 固定时钟位置 | 在「设置 → 页面管理」顶部拖动常驻组件。水平停靠对应从左到右，侧边停靠对应从上到下。 |
| 调整岛上排列 | 在桌面胶囊上按住 Alt 拖动图标。普通拖动会移动整座胶囊。 |
| 暂时收起不常看的状态 | 在「设置 → 位置 → 闲置时折叠」选中要保留的内容。其余可用项目可以固定占位轮播，指针移回或有新提醒时恢复完整排列。 |
| 腾讯网页显示已授权，WorkBuddy 仍未连接 | 在「设置 → AI 额度 → WorkBuddy → 详情」重新连接一次，返回胶囊查看结果。如果连接失败，可根据提示区分是授权回传、确认个人账号还是查询积分时遇到问题。 |
| 查看日出时间和白昼进度 | 在天气卡片点「日出 / 日落」，再点「返回天气」回到温度和预报。 |

![V3.0 深色设置窗口的导航、搜索与专注健康选项](docs/images/v3-settings.png)

![V3.0.2 关于页中的版本、更新入口、更新日志、致谢和开源许可](docs/images/v302-about.png)

## 外观与资源开销

在「设置 → 外观」切换主题会立即生效。

| 主题 | 桌面上的效果 | 相对开销 |
| --- | --- | --- |
| 经典 | 纯色胶囊，可选深色、浅色或跟随系统 | 低 |
| 磨砂玻璃 | Windows 将岛后的窗口和壁纸柔化 | 中 |
| 液态玻璃 | 桌面图案在玻璃边缘折射，按压和收展时带有回弹 | 高 |

![同一背景上的三种材质。首行左右并列展示经典主题的深色和浅色，下两行分别为磨砂玻璃和液态玻璃](docs/images/v302-materials.png)

液态玻璃在本机取样，文字随下方背景的亮度切换深浅。Windows 截图和录屏默认会记录胶囊。开启「在截图和录屏中隐藏」可将它从捕获画面中排除。桌面采样中断时，卡片会临时使用可读底色，在采样恢复后自动继续折射。

## 从源码构建

在 Windows x64 上安装稳定版 Rust、Visual Studio C++ 生成工具及 Windows SDK，然后运行：

~~~powershell
./scripts/build-capsule.ps1
~~~

构建产物位于 `dist/大白的岛-灵动胶囊`。GCC 和 windres 环境也可用 `-Target x86_64-pc-windows-gnu`。发行构建仅启用内置材质功能 `sdk-material`。回归测试命令为 `cargo test --locked --release --lib --features sdk-material capsule_desk -- --test-threads=1`。

生成单文件下载包时，安装 [NSIS 3](https://nsis.sourceforge.io/Download) 后运行 `./scripts/build-capsule.ps1 -MakeNsis 'C:\Program Files (x86)\NSIS\makensis.exe'`。安装包、便携 ZIP 和 SHA-256 清单位于 `dist`。发布者可传入 `-CertificateThumbprint` 和 `-SignTool`，为主程序、适配器、安装器和卸载器签名并加时间戳。

[使用说明](使用说明.md) · [会话与消息](会话与消息.md) · [更新日志](CHANGELOG.md) · [隐私说明](PRIVACY.md) · [反馈与贡献](CONTRIBUTING.md) · [安全问题](SECURITY.md)

## 致谢

[小唐的Token](https://github.com/Renly1994)、[轻九九九](https://github.com/cayww)、[AsamiAkito](https://github.com/AsamiAkito)、[flyl1u](https://github.com/flyl1u)、[Javis603](https://github.com/Javis603) 和 [Lucide 贡献者](https://lucide.dev)。

[MIT 许可](LICENSE) · [第三方致谢与许可](THIRD_PARTY_NOTICES.txt)
