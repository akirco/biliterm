# biliterm

一个使用 Rust、[OpenTUI](https://github.com/anomalyco/opentui) 和
[`bili`](https://github.com/akirco/bili) API 库（在 `Cargo.toml` 中固定到某个 rev）构建的
Bilibili 终端界面。


## 环境要求

- Rust 1.88+
- 对应平台的 OpenTUI 原生库。运行：
  ```sh
  scripts/fetch-opentui.sh
  ```
  脚本会将其解压到 `vendor/opentui-native`；`.cargo/config.toml` 会把 `OPENTUI_LIB_DIR`
  指向该目录。请从 Unix shell 运行；Windows 上使用 Git Bash。脚本会在 Linux、macOS 和
  Windows 上选择宿主平台的压缩包；设置 `OPENTUI_TARGET`（例如 `windows-x64`）可以下载其他
  目标的压缩包。
- 可选：为底部图标安装 Nerd Font。

## 运行

```sh
cargo run
```

## 开发

`scripts/check.sh` 会运行每次改动都应通过的检查：`cargo fmt --check`、
`cargo clippy --all-targets -- -D warnings`、`cargo test` 以及依赖边界检查
（`python3 scripts/check-boundaries.py`）。CI 会在每次 push 和 pull request 时运行同一脚本
（`.github/workflows/ci.yml`）。


## 快捷键

| 按键 | 操作 |
| --- | --- |
| `Tab` / `Shift+Tab` | 切换到下一个 / 上一个侧边栏页面 |
| `↑` / `↓` / `←` / `→` | 在卡片网格中移动选中项；`↑` / `↓` 也会滚动视频详情页 |
| `j` / `k` | 在子列表中移动；在视频详情页滚动详情 |
| `n` / `p`、`l` / `h` | 下一页 / 上一页（`热门` / `搜索` / `关注列表` / `收藏内容`）；下载列表按视口翻页；切换热搜列表页 |
| `Shift+n` / `Shift+p` | 在选中的用户投稿（`关注`）中翻下一页 / 上一页 |
| `g` / `Shift+G` | 滚动到顶部 / 底部 |
| `r` | 刷新当前页；在 `已下载` 标签页删除选中的已下载项 |
| `Shift+R` | 删除选中项（历史 / 收藏夹 / 下载） |
| `d` | 下载选中的视频 |
| `Shift+D` | 下载当前列表中的全部视频 |
| `t` | 切换主题 |
| `b` | 切换边框模式 / 填充背景模式 |
| `z` | 本次运行中按左、上、右、下轮换侧边栏位置（横条模式使用 4 列卡片） |
| `/` | 跳到搜索页 |
| `Enter` | 打开选中的视频详情（主网格和侧边面板中都可用）；在热搜列表中搜索选中的词 |
| `Space` | 不打开详情，直接用 mpv 播放选中的卡片；在详情页播放 / 暂停 |
| `Ctrl+Space` | 把当前列表（页面或侧边面板）中的所有视频加入 mpv 播放列表 |
| `Esc` | 优先离开获得焦点的输入框；在搜索页清空结果并回到热搜列表；否则从视频详情或用户主页返回，或聚焦侧边栏 |
| `?` | 显示 / 隐藏快捷键弹窗（`Esc` 也可关闭） |
| `q` | 退出（若输入框获得焦点，先用 `Esc` 离开） |
| 鼠标 | 点击侧边栏项、卡片、按钮、标签页或迷你播放器栏；双击卡片打开 |

搜索框、评论框和消息框都支持普通文本编辑；按 Enter 提交。登录弹窗中，`Esc` 关闭，`r` 重试。

所有卡片网格都由键盘驱动：主页面、搜索页输入的结果、已关注用户的视频以及收藏夹内容，都可以用
`Enter` 或双击打开选中的卡片。

在视频详情页，点击 `播放` 按钮会在终端内播放视频。播放器只能打开已下载完成的文件，所以视频会
下载成一个不断增长的文件，当预下载量（文件的十分之一，在 4 到 12 MB 之间）到达后立即打开播放器。
播放会领先于下载；如果播放追上下载，播放器会在下一个 MB 到达后从同一位置重新打开，因此慢连接
下只会出现短暂缓冲，而不会长时间等待。再次点击 `播放` 可暂停或继续。

播放器行从页面打开时就显示为进度条：总时长来自视频信息（卡片的 `MM:SS` 覆盖第一帧），所以在
播放前就显示 `00:00 / 12:34`。

下载可断点续传：字节写入 `$XDG_CACHE_HOME/biliterm/videos` 下的
`<bvid>-q<quality>.mp4`（私有 `0700` 目录，而不是共享临时目录），只有完整读取响应体后才会
写入 `.done` 标记，没有该标记的文件会通过 `Range` 请求继续下载，而不是重新获取。离开页面会
停止下载但保留文件；下次访问会继续。只保留最近播放的八个视频。每个清晰度使用独立文件，所以
切换清晰度会重新下载，而不会混用两个清晰度。

`mpv` 按钮、`Space` 和 `Ctrl+Space` 都使用同一个外部播放器：mpv 在启动时以 `--idle=yes`
在后台启动，IPC socket 位于 `$XDG_RUNTIME_DIR/biliterm/`，程序只通过该 socket 向它发送命令。
详情页按钮会把所选清晰度解析出的 CDN URL 交给 mpv；`Space` 和 `Ctrl+Space` 会交出视频页面
URL，由 mpv 通过 yt-dlp 解析。因为复用同一个实例，播放另一个视频会替换当前流；`Ctrl+Space`
会把列表写入 m3u，由 mpv 通过 `loadlist ... replace` 加载，而不是再开第二个窗口。

主题：default、terminal、dracula、nord、gruvbox、solarized、tokyo-night、catppuccin、
one-dark、monokai、rose-pine、kanagawa、github-light、gruvbox-light、one-light、
catppuccin-latte、solarized-light、cyberpunk-volt、cyberpunk-fury、cyberpunk-hot。

## 分页

`n` / `p` 仅在 API 提供页码分页的地方开启：

- 热门：`popular(pn, ps)`
- 搜索：`search(page, page_size)`
- 关注列表：`followings(pn, ps)`
- 收藏内容：`fav().resource_list(..., pn, ps, ...)`
- 关注页右侧用户投稿：`user().videos(mid, pn, ps)`（`Shift+n` / `Shift+p`）

推荐是推荐流，没有页码；历史使用 cursor 而不是 `pn`；稍后再看没有分页大小。
