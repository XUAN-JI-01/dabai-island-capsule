# 大白的岛-灵动胶囊

**V1.1（尝鲜版）** · XUAN-JI · Windows x64

**[下载 Windows 版（.exe）](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v1.1.0/Dabai-Island-v1.1.0-windows-x64-Setup.exe)** · [查看全部下载](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/tag/v1.1.0)

鼠标移到屏幕边缘的胶囊，可以看正在工作的 AI、读新消息、切歌或把文件拖进中转站。胶囊在本机运行，无需部署服务器。

![桌面胶囊与独立消息入口](docs/images/capsule.png)

图中为原生界面的示例数据。

## 下载与启动

双击 Windows x64 安装程序，按向导完成安装。从桌面或开始菜单即可打开胶囊。安装程序包含 Codex 适配器和使用说明。卸载入口位于 Windows「设置 → 应用 → 已安装的应用」。

习惯手动解压的用户也可以下载 [Windows ZIP 便携包](https://github.com/XUAN-JI-01/dabai-island-capsule/releases/download/v1.1.0/Dabai-Island-v1.1.0-windows-x64.zip)。ZIP 解压后可直接运行，适合希望自行管理程序文件夹的用户。两种下载的 SHA-256 校验值见发布页。

## 岛上有哪些功能

| 功能 | 使用方式 |
| --- | --- |
| AI 会话 | 在「AI Agent → 接入工具」连接 Claude Code、Codex、WorkBuddy 或 Kimi Code。Claude Code 与 Codex 支持由原工具发起的单次审批；WorkBuddy 与 Kimi 显示状态。豆包方舟可由自己的 API 客户端转发生命周期事件。 |
| 消息与邮箱 | 微信、QQ、飞书等应用分别占用一个未读圆点。点击某个来源读其最新未读，列表可以按来源标为已读。通知设置内可以配置邮箱账户和内容隐身。 |
| 额度与即梦 | 会话页的「管理额度」可增删账户、选择显示项。即梦支持从胶囊发起官方网页授权，完成后自动读取积分。 |
| 日程与文件 | 查看月历和当日安排，添加日程。拖入文件送进中转站，剪贴板历史可按需开启。 |
| 实时状态 | 查看媒体、专注、健康提醒和 CPU、显卡、内存、磁盘、网络。Windows 上报的摄像头、麦克风和定位活动会点亮边缘指示灯。 |

## 外观与资源开销

经典主题只绘制基础形状，适合优先考虑续航的设备。磨砂玻璃采用 Windows 原生模糊与静态色层。液态玻璃需要兼容的 Direct3D 12 环境，会取样桌面并增加 GPU 开销。开启截图隐藏时采样桌面窗口；关闭时从桌面壁纸取色，胶囊可以被截图。实际帧率和功耗取决于显卡、缩放比例和桌面内容。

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
