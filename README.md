# Translate · 自带拼音标注的 Windows 翻译词典

**免费、轻量、省电，按快捷键就能迅速查词。** 查英文单词时，Translate 会在英式和美式音标旁自动标上带调拼音。看不懂音标也能先试着读一遍，再点小喇叭听原声、跟着读。

**[下载 Translate.exe · Windows x64](https://github.com/qcbf/Translate/releases/latest/download/Translate.exe)**　·　[版本记录与校验文件](https://github.com/qcbf/Translate/releases)　·　[快捷键](#快捷键)

![查询 water，英式音标旁显示 wò te，美式音标旁显示 wò te er](./demo.png)

## 用拼音跟读

试着查 **water**，分别听两次原声，注意美式读音末尾的 /r/。

| 发音 | 有道音标 | 拼音跟读提示 |
| --- | --- | --- |
| 英式 | /ˈwɔːtə(r)/ | wò te |
| 美式 | /ˈwɔːtər/ | wò te er |

遇到 **read** 这样有多种读音的词，拼音也会按顺序分开显示。比如 `lì de / rè de` 分别提示原形 /riːd/ 和过去式 /red/。

**调号帮你找重音。** 四声提示主重音，一声提示次重音，其余部分轻读。音标没有重音符号时，默认突出第一个元音。比如读 `wò te` 时，把开头读得突出些就好，不必刻意降调。拼音只提供近似读法，实际发音请以原声为准。

## 适合常驻托盘

- **免费**　直接使用[有道词典网页版](https://dict.youdao.com/)，无需配置 API 密钥。拼音由本机根据音标生成，无需额外的网络请求。
- **轻量**　单个约 330 KB 的 EXE，免安装，无需 .NET。WebView2 运行时和网页缓存另占空间。
- **省电**　开机自启时只驻留托盘，首次唤出才加载网页。隐藏窗口后请求挂起网页，减少后台活动。
- **迅速**　首次加载时就能输入并按 Enter 查询。再次唤出会复用页面并选中上次的搜索词，直接打字就能换词。

## 开始使用

1. 下载 [Translate.exe](https://github.com/qcbf/Translate/releases/latest/download/Translate.exe)，放到固定目录，双击运行。
2. 输入单词并按 Enter。点击英式或美式音标旁的喇叭，听原声并跟读。
3. 按 Esc 隐藏窗口，继续刚才的工作。下次按 **Ctrl + Shift + Win + T** 直接查新词。

查词和播放发音需要联网，查询内容会发送给有道。若提示缺少运行时，请安装 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。网页数据保存在 `%LOCALAPPDATA%\Translate\WebView2`。

**更新时**，右键托盘图标选择「退出」，用新下载的 `Translate.exe` 替换旧文件，再双击运行。

## 快捷键

| 操作 | 快捷键 |
| --- | --- |
| 显示、置前或隐藏 | Ctrl + Shift + Win + T |
| 隐藏到托盘 | Esc |
| 选中搜索词 | Ctrl + L |
| 移动窗口，长按加速 | Alt + 方向键 |
| 刷新网页或重试加载 | F5 |
| 快捷键说明 | F1 |

主快捷键被占用时，程序会尝试 **Ctrl + Shift + Alt + T**。鼠标悬停在托盘图标上即可查看当前快捷键。

关闭或最小化窗口会隐藏到托盘。双击托盘图标可唤出窗口，右键菜单可返回词典首页、切换开机自启或退出程序。

## 开发与发布

<details>
<summary>本地构建和测试</summary>

项目使用 Rust、Win32 和 WebView2。准备好 Windows x64、稳定版 Rust MSVC 工具链、Visual Studio C++ 桌面开发工具和 Windows SDK 后，在仓库根目录运行 `.\build.cmd`。生成的单文件程序位于 `bin\Publish\Translate.exe`。

```powershell
node scripts/test_pinyin.cjs
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
```

在有桌面和网络的 Windows 上，可运行 `cargo test --locked --release webview_roundtrip -- --ignored --nocapture`，检查真实网页的查词、拼音、挂起和恢复。

</details>

<details>
<summary>发布到 GitHub Releases</summary>

发布脚本还需要 Git、Python 3.11+ 和 Node.js。普通推送不会发版。

- **预演**　运行 `python scripts/release.py`，在临时目录试编译下一版，不修改项目版本或推送。
- **正式发布**　在 `main` 提交本次改动后，运行 `python scripts/release.py --publish`。默认取项目及本地、远端标签中的最高稳定版本，补丁号加一。也可用 `--version X.Y.Z` 指定更高版本。

脚本验证测试和 EXE 版本后，同步更新 `Cargo.toml` 和 `Cargo.lock`，提交并一起推送分支和版本标签。[GitHub Actions](https://github.com/qcbf/Translate/actions/workflows/release.yml) 会从标签重新构建，在 [Releases](https://github.com/qcbf/Translate/releases) 发布 `Translate.exe` 和 `Translate.exe.sha256`。

若标签已推送但没有触发构建，可在 Windows Release 页面选择 **Run workflow**，保留 `main` 分支并填入已有标签。工作流会检出标签对应的源码，无需再次递增版本。

</details>
