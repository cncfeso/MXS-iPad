# MXS ·《妹相随》iPad 离线版

**[下载 MXS.ipa](https://github.com/cncfeso/MXS-iPad/releases/latest/download/MXS.ipa)**　·　[下载 1.6.1 工程 ZIP](https://github.com/cncfeso/MXS-iPad/archive/refs/tags/v1.6.1.zip)　·　[版本说明与 SHA-256](https://github.com/cncfeso/MXS-iPad/releases/tag/v1.6.1)

**1.6.1　｜　iPadOS 15 及以上　｜　arm64　｜　全新开局**

首次安装后从标题页开始新游戏。安装包和工程都不含预置进度、系统存档、存档截图或备份。游戏过程中仍可正常存档、读档和手动导入导出。

## 在 iPad 上安装

1. 在电脑上登录有权访问本仓库的 GitHub 账号，下载 **MXS.ipa**，保留原文件后缀。只想游玩时无需下载工程。
2. 连接并解锁 iPad，通过 Sideloadly 或爱思助手使用自己的账号签名并安装。IPA 还需要设备签名。
3. 在主屏幕打开「妹相随」，进入新游戏。以后要保存进度，先在游戏内存档，再从「游戏设置 → 导出存档」把 ZIP 另存到 iCloud 云盘或电脑。

本版使用独立的应用标识 `app.mxs.pocket.fresh`。如果 iPad 上已有旧版，请确认签名工具给两版使用了不同的实际标识，这样两版的进度互相独立。以后为本版续签时，沿用本版的签名账号和实际标识，覆盖安装即可。不要为了续签先卸载。

## 常用操作

| 操作 | 手势 |
| --- | --- |
| 选择与查看说明 | 轻点选择，滑动查看。开启「悬停」后，第一次轻点只预览 |
| 连续加点 | 按住技能。开启「悬停」时先点选，再长按技能或「确认」 |
| 返回 | 双指轻点或点底栏「返回」。退出回忆相册时按住「EXIT」或「返回」 |
| 存读档翻页 | 单指上滑到下一页，下滑到上一页，共 8 页，每页 4 栏 |
| 缩放与还原 | 双指捏合缩放，放大后双指平移，三指轻点还原 |
| 导入存档 | 在「游戏设置 → 导入存档」中选择存档 ZIP。如果已有存档，会先备份再更新同名栏位 |

## 工程结构

| 路径 | 内容 |
| --- | --- |
| [ios/](ios) | UIKit 窗口、横屏布局、触摸与手势、声音输出 |
| [src/](src) | Rust 游戏线程、渲染桥接、输入、路径兼容与存档管理 |
| [vendor/](vendor) | 随工程提供的 EasyWolf 运行库和许可说明 |
| [resources.json](resources.json) | 33 个本地资源的相对路径及 SHA-256，不含游戏素材原文件 |
| [qa/](qa) | 包完整性、冷启动、空档开局、翻页和存读档测试 |
| [BUILD.md](BUILD.md) | Windows 重建及测试步骤 |

重建时可直接使用本版 IPA 提供资源。构建脚本只提取资源清单中的文件，跳过输入归档中可能存在的存档和其他文件。构建不需要任何人的游戏进度。

本仓库仅供个人使用。运行库基于 [EasyWolf](https://github.com/Mysterken/EasyWolf/tree/32bda6f18cc5005782feaaa236f1889e46141be3)，详见 [MIT](vendor/LICENSE-MIT)、[Apache-2.0](vendor/LICENSE-APACHE)、[致谢](vendor/CREDITS.md) 和 [项目说明](vendor/LEGAL.md)。游戏资源随个人安装包保存，请保持仓库私有。
