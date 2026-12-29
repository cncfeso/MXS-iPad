# MXS 1.6.1 构建与校验

本工程在 Windows 上编译 iOS arm64 应用，最低系统版本为 iOS / iPadOS 15。随附的运行库已经完成适配，无需运行 `prepare.py`。游戏资源从本机指定的 IPA 或原版资源 ZIP 中选取，工程不下载游戏，也不读取 iPad 备份。

## 重建安装包

使用支持 x64 的 Visual Studio 开发者 PowerShell。构建使用以下工具。

| 工具 | 使用的配置 |
| --- | --- |
| Rust 与 Cargo | 1.101.0，主机 `x86_64-pc-windows-msvc`，已安装 `aarch64-apple-ios` 标准库 |
| MSVC 与 Windows SDK | x64 C++ 工具和 Windows 平台链接库 |
| Zig | 0.14.1，可从 PATH 调用 `zig.exe`，也可安装等版本的 ziglang Python 包 |
| Python | 3.12，另需 `lief==1.0.0`、`resvg-py==0.6.0` |
| FFmpeg | 9.1，用于输出应用图标，需要能从 PATH 调用 |
| apple-codesign | 0.29.0，使用 PATH 中的 `rcodesign.exe` 或设置 `MXS_RCODESIGN` 指向它 |

在工程根目录运行以下命令。示例假设签名前的 [MXS.ipa](https://github.com/cncfeso/MXS-iPad/releases/download/v1.6.1/MXS.ipa) 放在工程上一级目录。输出文件必须尚不存在。

```powershell
python -m pip install lief==1.0.0 resvg-py==0.6.0
python -B .\rebuild.py ..\MXS.ipa ..\MXS-local.ipa
```

脚本使用锁定的 Cargo 依赖编译并链接应用。首次运行可能需要下载 Rust 依赖。通过本地校验后才写入输出文件。IPA 中的本地完整性签名不包含 Apple 设备描述文件，安装前仍需用自己的账号签名。

### 资源与存档的边界

- `assets.py` 只提取 `resources.json` 指定的 23 个 WOLF 数据文件、9 个字体和 1 个静态数据文件，逐个核对 SHA-256。输入归档中其他文件不会进入应用。
- `pack.py` 要求全新的打包目录，拒绝额外文件。校验脚本再检查归档结构、资源清单、可执行文件和签名。不使用 Python 的 `-O` 选项。
- `src/saves.rs` 在应用的可写目录中创建空的 `Save`。开始游玩后，游戏自行生成系统数据和进度。导入 ZIP 时先验证，再备份现有资料并替换同名栏位。空目录可以直接导入。
- 启动时只恢复同一应用容器中中断的导入，不从应用资源或其他 App 恢复进度。

## 校验原始发行文件

对未重新签名的发行文件运行以下命令。包内的 33 个游戏资源必须与清单完全一致。

```powershell
python -B .\qa\verify.py ..\MXS.ipa
python -B .\qa\test_packaging.py -v
```

签名前的 1.6.1 发行文件为 791,703,029 字节，SHA-256 为 `bd2c405fb8d1754701e98173c9bd29d736030aef6aa505da03ca253dd324119a`。自行重建或设备签名后的整个文件校验值可能不同。

## 运行回归测试

下列 PowerShell 命令在新的临时目录中解出游戏资源并生成测试数据。测试目录与 iPad、Steam 和日常存档分开，测试不会改写输入 IPA。

```powershell
$qa = Join-Path $env:TEMP ("MXS-QA-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $qa | Out-Null
$env:CARGO_HOME = Join-Path $qa 'cargo'
$env:CARGO_TARGET_DIR = Join-Path $qa 'target'
$env:PYTHONUTF8 = '1'
$game = Join-Path $qa 'actual'
python -B .\qa\verify.py ..\MXS.ipa --game-out $game
cargo test --release --locked --lib
cargo build --release --locked --bin tester --bin audit
cargo rustc --release --locked --lib --crate-type cdylib
python -B .\qa\upgrade.py $game
python -B .\qa\pages.py $game
python -B .\qa\live.py $game
python -B .\qa\audit.py $game
python -B .\qa\picture_paths.py $game
python -B .\qa\path_runs.py $game
```

`pages.py` 从空白目录检查 32 个栏位，按游戏内流程开始新游戏，在第 1 天写入第 32 栏，然后重启、读档、导出、导入，并检查异常输入与备份。`live.py` 使用同一套游戏线程接口，测试首次导入、暂停和恢复、画质及音频混合。`weekend.py` 是可选的后期菜单测试，需要单独提供符合该场景条件的测试进度，发行版不提供此文件。

使用 PATH 中的 Zig 测试布局与手势。

```powershell
zig cc -target x86_64-windows-gnu -O2 .\qa\layout.c -o "$qa\layout.exe"
& "$qa\layout.exe"
zig cc -target x86_64-windows-gnu -O2 -shared .\qa\hold.c -o "$qa\hold.dll"
python -B .\qa\hold.py checks
python -B .\qa\hold.py pages $game freshPages 2
```

这些测试在 Windows 上运行。iPad 设备签名、UIKit 真机交互、实际扬声器输出和长时间游玩需要在设备上另行验证。
