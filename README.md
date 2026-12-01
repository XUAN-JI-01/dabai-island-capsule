# 大白的岛-灵动胶囊

**V2.0（正式版）** · XUAN-JI · Windows x64

**[下载 Windows 版（.exe）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v2.0.0/Dabai-Island-v2.0.0-windows-x64-Setup.exe)** · [查看全部下载](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/tag/v2.0.0)

鼠标停在歌词上即可控制音乐，移到时间上可打开专注，停在某个额度上能查看该账户。点击消息圆点直达未读，也可以把文件拖进中转站。胶囊在本机运行，无需部署服务器。

![黑色、灰色和蓝色窗口上的液态玻璃实拍](docs/images/liquid-glass-windows.png)

这是 V1.2.1 在 Windows 上的实拍，胶囊后方依次是纯黑、灰色和蓝色的测试窗口，会话使用示例数据。[逐张查看三种背景](docs/images/liquid-glass-windows.webp)

## 下载与启动

双击 Windows x64 安装程序，按向导完成安装。从桌面或开始菜单即可打开胶囊。安装程序包含 Codex 适配器和使用说明。卸载入口位于 Windows「设置 → 应用 → 已安装的应用」。

习惯手动解压的用户也可以下载 [Windows ZIP 便携包](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v2.0.0/Dabai-Island-v2.0.0-windows-x64.zip)。ZIP 解压后可直接运行，适合希望自行管理程序文件夹的用户。两种下载的 SHA-256 校验值见发布页。

## 岛上有哪些功能

| 功能 | 使用方式 |
| --- | --- |
| AI 会话 | Codex、Claude Code、WorkBuddy 的本地会话有新回复时，胶囊自动展开。点会话可回看正文，长回复可滚动阅读。内容隐身时点「查看本条回复」临时显示。Claude 和 Codex 的单次审批仍需接入工具钩子。 |
| 消息与邮箱 | 微信、QQ、飞书等应用分别占用一个未读圆点。点击某个来源读其最新未读，列表可以按来源标为已读。通知设置内可以配置邮箱账户和内容隐身。 |
| 额度与即梦 | 收起时以圆环查看 Codex 额度，积分读数保留一位小数。展开可查看各周期、重置时间或完整积分。在「设置 → AI 额度」管理账户和连接即梦。 |
| 日程与文件 | 查看月历和当日安排，添加日程。拖入文件送进中转站，剪贴板历史可按需开启。 |
| 实时工资 | 在「设置 → 实时工资」填写月薪与班次，查看当天已赚、上下班倒计时和发薪日，也可以把其中一项放到常驻栏。 |
| 无线设备 | 蓝牙与 2.4 GHz 接收器共用一个页面。内置名单覆盖 199 组硬件 ID，设备支持上报时可显示电量。 |
| 大白与键盘 | 轻点大白打招呼，双击抱心，轻点叫醒。大小写锁定、小键盘锁定和输入语言切换时，胶囊以常驻栏高度提示。 |
| 实时状态 | 查看媒体、专注、健康提醒和 CPU、显卡、内存、磁盘、网络。Windows 上报的摄像头、麦克风和定位活动会点亮边缘指示灯。 |

<details>
<summary>查看常驻栏、实时工资、键盘提示和额度页</summary>

![V2.0 原生界面，使用示例工资、积分与会话](docs/images/v20-capsule.png)

</details>

## 外观与资源开销

在「设置 → 外观 → 主题」选择材质。经典的图形开销最低，磨砂玻璃使用 Windows 原生模糊，液态玻璃需要支持 Direct3D 12 的显卡。允许截图时，胶囊透出下方窗口的原色，边缘带有无色高光。开启截图隐藏后，玻璃会直接采样并折射桌面窗口。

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
