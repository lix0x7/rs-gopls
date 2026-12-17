<h1 align="center">rs-gopls</h1>

<p align="center">用 Rust 编写的高性能 Go 语言服务器，支持代码导航与编辑。</p>

<p align="center"><a href="README.md">English</a> | 简体中文</p>

<p align="center">
  <a href="https://github.com/o0olele/rs-gopls/actions/workflows/ci.yml"><img src="https://github.com/o0olele/rs-gopls/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/o0olele/rs-gopls/releases"><img src="https://img.shields.io/github/v/release/o0olele/rs-gopls?sort=semver" alt="Release"></a>
</p>

<p align="center">
  <a href="#安装">安装</a> | <a href="#与-goland-的功能对比">与 GoLand 的功能对比</a> | <a href="#性能基准">性能基准</a> | <a href="#intellij-idea">IntelliJ IDEA</a> | <a href="#ide-配置">IDE 配置</a> | <a href="#待实现功能">待实现功能</a>
</p>

## 安装

运行服务端需要 Go SDK。安装启动器需要 Go 1.22 或更新版本，从源码构建需要 Rust 工具链和 C 编译器。

```sh
go install github.com/o0olele/rs-gopls/cmd/rs-gopls@latest
rs-gopls version
```

将 Go 的 bin 目录加入 `PATH`。轻量启动器按 tag 和平台下载对应的 Release，校验 `SHA256SUMS` 后缓存可执行文件。使用 `@vX.Y.Z` 固定版本。版本探测支持离线运行。

**预编译归档。** [GitHub Releases](https://github.com/o0olele/rs-gopls/releases) 提供 Linux（GNU，x64 和 ARM64）、macOS（Apple Silicon，ARM64）及 Windows（MSVC，x64 和 ARM64）归档。核对 `SHA256SUMS` 后解压 `rs-gopls-<target>-<tag>.tar.gz`，Windows 使用 `.zip`。

**Cargo。** 在仓库检出中运行 `cargo install --locked --path .`。也可从已发布的 tag 安装，运行 `cargo install --locked --git https://github.com/o0olele/rs-gopls --tag vX.Y.Z rs-gopls`。Intel Mac 可用上述命令从源码构建。首个 Release 发布前可用本地检出安装。

<details>
<summary>启动器环境变量</summary>

| 变量 | 用途 |
| --- | --- |
| `RS_GOPLS_BIN` | 直接运行指定的本地服务端。 |
| `RS_GOPLS_VERSION` | 覆盖选定的 tag，例如 `v0.1.1`。 |
| `RS_GOPLS_CACHE_DIR` | 覆盖系统用户缓存下的 `rs-gopls` 目录。 |
| `RS_GOPLS_RELEASE_BASE_URL` | 设置镜像基础地址，启动器会追加 `<tag>/<asset>`。 |
| `RS_GOPLS_DOWNLOAD_ONLY` | 设为 `1` 可预下载并校验，缓存路径输出到 stderr。 |
| `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` | 配置 Release 下载代理。 |
| `GITHUB_TOKEN` | 凭据仅发往 GitHub 官方 HTTPS 域。跨源重定向会移除认证头。 |

</details>

## 与 GoLand 的功能对比

✅ 支持　🟡 部分支持或验证有限　❌ 当前对比范围内未提供

[GoLand](https://www.jetbrains.com/go/) 按完整 IDE 统计。[gopls](https://go.dev/gopls/features/) 按 Go 官方语言服务器配合兼容编辑器的能力统计，依据本机 v0.21.1 的 LSP 能力声明、`gopls api-json` 和官方文档。rs-gopls 按本分支及其 IDEA 插件统计，✅ 表示已有验证样例。语法高亮由编辑器提供，两个服务端均提供语义高亮。

### 代码编辑与导航

| 功能 | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| 语法高亮（编辑器提供） | ✅ | ✅ | ✅ |
| 语义高亮 | ✅ | ✅ | ✅ |
| 代码自动补全 | ✅ | ✅ | 🟡 |
| 自动导入 | ✅ | ✅ | 🟡 |
| 定义跳转 | ✅ | ✅ | ✅ |
| 跨包定义跳转 | ✅ | ✅ | ✅ |
| 类型定义跳转 | ✅ | ✅ | ✅ |
| 查找接口实现 | ✅ | ✅ | ✅ |
| 查找引用 | ✅ | ✅ | ✅ |
| 悬停文档 | ✅ | ✅ | ✅ |
| 参数提示 | ✅ | ✅ | ✅ |
| 文件结构 | ✅ | ✅ | ✅ |
| 工作区符号搜索 | ✅ | ✅ | ✅ |
| 调用层级 | ✅ | ✅ | 🟡 |
| 类型层级 | ✅ | ✅ | 🟡 |
| 当前文件符号高亮 | ✅ | ✅ | ✅ |
| 内联提示 | ✅ | ✅ | ✅ |
| 代码折叠 | ✅ | ✅ | ✅ |
| 增量编辑 | ✅ | ✅ | ✅ |
| 整文件格式化 | ✅ | ✅ | ✅ |
| 选区格式化 | ✅ | ❌ | ❌ |
| 整理导入 | ✅ | ✅ | ✅ |

### Go 语义与代码检查

| 功能 | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Go 1.25 标准库与语言特性 | ✅ | ✅ | 🟡 |
| 泛型推导与类型约束 | ✅ | ✅ | 🟡 |
| 嵌入字段与方法集解析 | ✅ | ✅ | 🟡 |
| 当前文件诊断 | ✅ | ✅ | 🟡 |
| 快速修复 | ✅ | ✅ | 🟡 |
| 全项目静态检查 | ✅ | 🟡 | ❌ |
| 跨函数空指针分析 | ✅ | ❌ | ❌ |
| 资源泄漏检查 | ✅ | 🟡 | ❌ |

### 重构与代码生成

| 功能 | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| 跨文件重命名与冲突检查 | ✅ | ✅ | 🟡 |
| 提取函数或变量 | ✅ | ✅ | ❌ |
| 内联函数或变量 | ✅ | ✅ | ❌ |
| 修改函数签名 | ✅ | 🟡 | ❌ |
| 移动符号 | ✅ | 🟡 | ❌ |
| 安全删除 | ✅ | ❌ | ❌ |
| 生成接口方法 | ✅ | ✅ | ❌ |
| 补全结构体字段 | ✅ | ✅ | ❌ |

### 项目管理与依赖

| 功能 | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Go Modules 包加载 | ✅ | ✅ | ✅ |
| go.work 多模块工作区 | ✅ | ✅ | 🟡 |
| GOPATH 项目 | ✅ | ✅ | 🟡 |
| 构建标签 | ✅ | ✅ | 🟡 |
| cgo 支持 | ✅ | 🟡 | 🟡 |
| 生成代码导航（含 Kitex） | ✅ | 🟡 | 🟡 |
| Go SDK 图形化选择 | ✅ | ❌ | ❌ |
| go.mod 和 go.work 专用编辑支持 | ✅ | ✅ | ❌ |

### 运行、测试与调试

| 功能 | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Go 构建与运行配置 | ✅ | ❌ | ❌ |
| 单测与子测试运行 | ✅ | 🟡 | ❌ |
| 基准测试运行 | ✅ | ✅ | ❌ |
| 测试覆盖率展示 | ✅ | ❌ | ❌ |
| 本地断点调试与变量查看 | ✅ | ❌ | ❌ |
| 远程调试 | ✅ | ❌ | ❌ |
| 性能剖析 | ✅ | ❌ | ❌ |

**gopls 对比说明**

- 本机服务端声明支持调用层级和类型层级，格式化仅支持整文件。具体入口取决于编辑器。[重构](https://go.dev/gopls/features/transformation)支持提取和内联，修改签名及移动声明仅覆盖部分场景。
- [分析器](https://go.dev/gopls/analyzers)各有检查范围。`nilness` 分析单个函数，`lostcancel` 检查遗漏的上下文取消调用。[工作区](https://go.dev/gopls/workspace)和构建配置会影响诊断及导航范围。尚未用 gopls 专项验证 Kitex 生成代码。
- [测试 CodeLens](https://go.dev/gopls/codelenses#test) 默认关闭，启用后可按函数运行单测和基准测试。单独选择子测试、展示覆盖率和调试可能需要额外的编辑器工具。

**验证范围**

- [编辑器回归](docs/goland-editor-baseline.md)、[符号搜索](docs/goland-symbols-baseline.md)和[格式化与导入](docs/goland-actions-baseline.md)覆盖服务端请求。IDEA 2026.3.1 中实测了同包、标准库及 Kitex 生成代码的定义跳转。各项 UI 操作尚未逐一复测。
- [补全](docs/goland-completion-baseline.md)的候选与排序仍有差异。[层级对照](docs/goland-hierarchy-baseline.md)中 12 项一致，8 项有已知差异。[重命名](docs/goland-rename-baseline.md)覆盖部分冲突场景。
- [当前文件诊断](src/dispatch.rs)会考虑跨文件依赖。插件未集成 go vet、Staticcheck 或 golangci-lint。运行和调试工具仍可在终端单独使用。

## 性能基准

### 结果一致的查询对照

合成 Go 项目的归档实测，单位为**毫秒（P50 / P95）**。每行只比较结果一致的样本。首查在索引就绪后执行，复查在预热后执行，编辑后查询使用未保存内容。

| 查询 | 场景 | 每端样本数 | rs-gopls | GoLand |
| --- | --- | ---: | ---: | ---: |
| 补全 | 首查 | 58 | **1.2855 / 4.6605** | 78.7436 / 139.6909 |
| 补全 | 复查 | 1,740 | **0.5360 / 2.6349** | 31.3772 / 95.6739 |
| 补全 | 编辑后 | 58 | **0.6852 / 2.4879** | 32.4451 / 106.7794 |
| 工作区符号 | 首查 | 27 | **0.0946 / 0.1398** | 79.1728 / 152.3131 |
| 工作区符号 | 复查 | 810 | **0.0903 / 0.1543** | 60.5495 / 125.1907 |
| 工作区符号 | 编辑后 | 27 | **0.4729 / 0.8037** | 74.4624 / 133.5104 |
| 实现 / 超类型跳转 | 首查 | 6 | 0.7198 / 973.9047 | 10.6565 / 665.7074 |
| 实现 / 超类型跳转 | 复查 | 180 | **0.2069 / 0.3177** | 3.5610 / 7.5607 |
| 实现 / 超类型跳转 | 编辑后 | 6 | **0.2596 / 0.4091** | 7.6169 / 21.1977 |
| 调用与类型层级 | 首查 | 12 | **1.6411 / 70.6945** | 2.2250 / 225.4815 |
| 调用与类型层级 | 复查 | 360 | 0.2987 / 0.6628 | 0.2310 / 53.5711 |
| 调用与类型层级 | 编辑后 | 360 | 4.9546 / 9.4070 | 2.7195 / 76.5874 |

成对计时覆盖补全 58/126 项、工作区符号搜索 27/36 项、实现跳转计时归档中的 6 项，以及层级 12/20 项。基线另行记录已知差异。归档环境为 Windows x64、GoLand 2026.3.0.1 和 Go 1.27.4，实现跳转使用 Go 1.27.0。GoLand 计入 IDE 操作与结果收集，rs-gopls 统计 stdio 往返。 [补全](docs/goland-completion-baseline.md#共同样本延迟) · [工作区符号](docs/goland-symbols-baseline.md#索引就绪后的延迟) · [实现跳转基线](docs/goland-implementation-baseline.md)及[计时归档](tools/fixtures/rename/goland-implementation-timings.json) · [层级](docs/goland-hierarchy-baseline.md#同-sdk-层级计时)

### 服务端编辑请求与启动

发布版在 Windows x64、Go 1.26.3 环境下的 stdio 延迟，单位为**毫秒（P50 / P95）**。 [诊断](docs/goland-diagnostics-baseline.md#性能实测发布版) · [格式化与代码操作](docs/goland-actions-baseline.md#性能实测发布版)

| 查询 | 样本数（首查 / 复查 / 编辑后） | 首查 | 复查 | 编辑后 |
| --- | ---: | ---: | ---: | ---: |
| 拉取诊断 | 11 / 330 / 330 | 0.3256 / 26.8146 | 0.1588 / 0.2048 | 0.4134 / 0.9804 |
| 文档格式化 | 2 / 60 / 60 | 27.0987 / 127.6176 | 25.8410 / 29.0452 | 24.8124 / 27.8888 |
| 整理导入 | 2 / 60 / 60 | 2.7014 / 37.2133 | 0.1972 / 0.2480 | 0.5032 / 0.6109 |
| 快速修复 | 5 / 150 / 150 | 0.4956 / 1.1497 | 0.3924 / 0.4956 | 0.7895 / 1.0168 |

另一组独立层级实验使用 Go 1.24.3、120 包图，采样 30 次。从进程启动到就绪探针为 **448.7054 / 493.2175 ms**，就绪后首次展开 `Reader` 子类型为 **29.6240 / 35.3380 ms**，较早期 rs-gopls 构建提速 **31.82× / 27.79×**。进程树采样峰值工作集为 **46.47 MiB**。 [启动与子类型实验](docs/goland-hierarchy-baseline.md#reader-子类型独立进程首查)

### 结果校验

| 套件 | 校验结果 |
| --- | --- |
| [定义](docs/goland-definition-baseline.md) | 124/124 个声明落点符合预期。 |
| [类型定义](docs/goland-type-definition-baseline.md) | 24/24 个落点与 GoLand 归档一致。 |
| [引用](docs/goland-references-baseline.md) | 5/5 项工作区回归通过。 |
| [实现跳转](docs/goland-implementation-baseline.md) | 29/29 项与归档结果集一致，共 95 个目标。 |
| [悬停与签名帮助](docs/goland-hover-signature-baseline.md) | 14 项悬停与 19 项签名检查通过。 |
| [诊断](docs/goland-diagnostics-baseline.md) | 11/11 项夹具检查通过，57 个正常标准库文件均无诊断。 |
| [重命名](docs/goland-rename-baseline.md) | 9 组编辑通过逐字节核对和 Go 测试，3 个冲突用例被拒绝。 |
| [编辑器能力](docs/goland-editor-baseline.md) | 85/85 项语义标记、文档高亮、内联提示和折叠检查通过。 |

<details>
<summary>本地复现</summary>

从仓库根目录运行，需 Python 3.10 或更新版本。构建后，将 `$server` 指向 Cargo 配置产物目录中的 Rust 发布版可执行文件。使用归档记录的 Go SDK 时，层级重放才会配对归档数据。 [测量口径](docs/PLANS.md#导航性能对照)

```sh
cargo build -p rs-gopls --release --locked
python -B tools/compare_definitions.py "$server" --iterations 60
python -B tools/compare_hierarchy.py "$server" --workspace tools/fixtures/hierarchy --fixture tools/fixtures/hierarchy/goland-hierarchy.json
python -B tools/compare_diagnostics.py "$server"
```

</details>

## IDE 配置

### IntelliJ IDEA

本分支的 **Go via rs-gopls** 插件内置 Rust 可执行文件。已验证 macOS Apple Silicon、[IntelliJ IDEA 开源版 2026.3.1](https://github.com/JetBrains/intellij-community/releases/tag/idea%2F2026.3.1) 和 [LSP4IJ 0.30.3](https://plugins.jetbrains.com/plugin/23257-lsp4ij/versions/stable/1233534)。当前插件限定 IDEA 263.*，与 JetBrains 官方 Go 插件互斥。

#### 安装和验证

1. 在要使用的 IDEA 配置中安装并启用 **LSP4IJ**。已有本分支构建的 `rs-gopls-idea.zip` 可跳到第 3 步。无需单独安装全局 rs-gopls。
2. 从源码打包时，准备 Rust、C 编译器、带 `jar` 的 JDK 和 Go SDK。将上面的 LSP4IJ ZIP 下载到 `~/Downloads`，按实际应用路径设置 `IDEA_HOME`，在仓库根目录运行以下命令。构建脚本使用 IDEA 随附的 `javac` 和解压后的 LSP4IJ 类库。

```sh
export IDEA_HOME="/Applications/IntelliJ IDEA Community 2026.3.app/Contents"
deps="$(mktemp -d)"
unzip -q "$HOME/Downloads/lsp4ij-0.30.3.zip" -d "$deps"
cargo build -p rs-gopls --release --locked
./integrations/idea/build.sh "$deps/lsp4ij"
```

3. 在 **Settings → Plugins → ⚙ → Install Plugin from Disk** 中选择 `target/idea/rs-gopls-idea.zip`，重启 IDEA。让 IDEA 进程的 `PATH` 包含 `go` 和 `gofmt`。插件会自动关联 `*.go`，无需再配置自定义服务器。
4. 打开包含 `go.mod` 的目录。可用 Go 1.25 或更新版本打开 [示例项目](tools/fixtures/go125)，在 `main.go` 的 `wg.Go` 中对 `Go` 执行 **Go to Declaration**（macOS 默认 ⌘B），应跳到标准库 `sync` 包的 `WaitGroup.Go`。再对 `users` 中的 `u.Name` 执行相同操作，应跳到 `User.Name` 字段。

**可选的 Go IDEA Lite** 使用 [独立启动脚本](integrations/idea/go-lite.command)。先核对脚本中的 `app` 路径，再运行 `./integrations/idea/go-lite.command`，在该实例内完成插件安装。它使用独立的 `IdeaGoLite263` 配置、插件和缓存目录，设置 G1GC、2 GiB 最大堆和 4 个 JVM 可见处理器，并禁用部分 JVM 生态插件。普通 IDEA 配置中的插件不会自动同步。

#### 整体架构与 LSP4IJ 的作用

```mermaid
flowchart LR
    subgraph JVM["IntelliJ IDEA"]
        UI["Editor / Project View"]
        Client["LSP4IJ"]
        Plugin["Go via rs-gopls"]
        Plugin -->|"*.go → go"| Client
        UI <--> Client
    end
    subgraph Rust["rs-gopls"]
        Server["LSP server"]
        Engine["Tree-sitter / Go resolver"]
        Server <--> Engine
    end
    Client <-->|"JSON-RPC / stdio"| Server
    Engine --> List["go list"]
    Server --> Format["gofmt"]
```

- **IDEA** 管理项目树、编辑器和快捷键，展示补全列表、诊断和跳转结果。
- **Go via rs-gopls** 通过 [plugin.xml](integrations/idea/META-INF/plugin.xml) 注册 Go 文件映射。[GoServerFactory](integrations/idea/GoServerFactory.java) 指定插件内的 `bin/rs-gopls` 和项目工作目录，默认通过 `RS_GOPLS_PREWARM_TESTS=0` 延迟测试包图加载。
- **[LSP4IJ](https://github.com/redhat-developer/lsp4ij)** 是 JVM 内的 LSP 客户端。它管理服务器连接、协商能力，以 `didOpen` 和 `didChange` 同步未保存的文本，并把 IDEA 操作转换为 LSP 请求。
- **rs-gopls** 是独立的 Rust 进程。它用 Tree-sitter 解析源码，按需通过 `go list` 获取包依赖，自行解析符号和类型，调用 `gofmt` 格式化文件。

以 ⌘B 为例，LSP4IJ 通过标准输入输出发送包含文件 URI 和光标位置的 `textDocument/definition`。rs-gopls 返回声明所在的文件与范围。LSP4IJ 将结果交给 IDEA 打开目标文件并定位光标。直接运行 `go install` 更新的全局程序不会替换插件内的二进制，更新服务端后需要重新打包并安装 ZIP。

**排查** 如果 Project 栏只有 External Libraries，先到 **File → Project Structure → Modules** 检查模块和 Content Root 是否指向仓库根目录。如果源码可见但跳转无响应，检查当前配置中两个插件是否启用，在 **Language Servers** 工具窗口查看 rs-gopls 状态，并确认 IDEA 可以找到 Go SDK。

### 其他编辑器的路径设置

将 `<RS_GOPLS_EXECUTABLE>` 替换为可执行文件路径。Windows 上需包含 `.exe`，JSON 路径可用正斜杠或转义后的反斜杠。

### VS Code

使用官方 Go 扩展，在 VS Code 中加入下列设置，再运行 **Go: Restart Language Server**。Windows 上的 `golang.go` 0.58.0 可能在 Go 输出窗口将版本字段显示为 `undefined/undefined`。可运行 `rs-gopls version` 核对。

```json
{
  "go.alternateTools": { "gopls": "<RS_GOPLS_EXECUTABLE>" }
}
```

### Zed

添加到 `.zed/settings.json`。

```json
{
  "languages": { "Go": { "language_servers": ["gopls"] } },
  "lsp": { "gopls": { "binary": { "path": "<RS_GOPLS_EXECUTABLE>" } } }
}
```

### Neovim

在 Neovim 0.11 或更新版本中使用下列配置，并停用已为 Go 缓冲区启用的其他语言服务器。

```lua
vim.lsp.config('rs_gopls', {
  cmd = { 'rs-gopls' },
  filetypes = { 'go' },
  root_markers = { 'go.work', 'go.mod', '.git' },
})
vim.lsp.enable('rs_gopls')
```

### Helix

添加到 `.helix/languages.toml`。

```toml
[language-server.rs-gopls]
command = "rs-gopls"

[[language]]
name = "go"
language-servers = ["rs-gopls"]
```

**其他客户端。** 通过 stdio 无参启动 `rs-gopls`。工作区根目录可使用 Go 模块、`go.work` 所在目录或 GOPATH 项目。

**日志。** 在服务端启动环境中将 `RS_GOPLS_LOG_FILE` 指向可写路径。设置 `RS_GOPLS_LOG_VERBOSE=1` 可增加日志详情。

**大文件内存。** 在服务端启动环境中设置 `RS_GOPLS_LARGE_FILE_MEMORY_OPT=1`。默认关闭，只有 `1` 会启用。该选项可减少处理至少 512 KiB 的 Go 文件时的内存占用，例如省略符合条件且主体至少 256 KiB 的标量数组或切片字面量内部的语法节点，适合生成的字节表等数据。

## 待实现功能

以下清单跟踪与 GoLand 的功能差距。已有能力也列出仍需完善或验证的场景。语言分析由 rs-gopls 负责，运行、调试和项目管理由 IntelliJ IDEA 插件集成。

### P0 日常开发与正确性

- [ ] 完善 Go 1.25 泛型推导、类型约束、嵌入字段、指针和值接收者的方法集解析。
- [ ] 验证跨包定义、引用和接口实现查找，覆盖测试包、同名遮蔽和生成代码。重命名前检查冲突，验证修改范围。
- [ ] 改进补全排序、自动导入和快速修复，支持生成接口方法、补全结构体字段。
- [ ] 在 IDEA 中支持运行程序、单个测试和子测试，接入 Delve 本地调试、断点和变量查看。
- [ ] 建立可重复的 GoLand 对照测试，用 Go 编译器和类型检查器核验语义结果，记录引用召回率、补全前十命中率和诊断误报率。

### P1 重构、检查与项目管理

- [ ] 支持提取函数和变量、内联、修改签名、移动符号和安全删除，提供跨文件变更预览。
- [ ] 增加空指针、资源泄漏和数据流检查，集成 go vet、Staticcheck 和 golangci-lint，合并重复诊断。
- [ ] 在 IDEA 中支持 Go SDK 选择、go.mod 和 go.work 编辑及依赖同步，验证多模块、构建标签和 cgo 场景。

### P2 大型项目与进阶工具

- [ ] 集成测试覆盖率、性能剖析和远程调试。
- [ ] 完善 Kitex、Thrift 和 Overpass 生成代码导航，支持从生成符号跳转到 IDL 定义。
- [ ] 评估生成代码声明摘要、跨项目依赖索引复用和内存映射索引，验证源码或构建条件改变后的缓存失效。
- [ ] 在结果一致的前提下，对比冷启动、首次全局引用搜索、接口实现查找和持续编辑的延迟、CPU 时间与峰值内存，分别统计服务端和整个 IDE 进程树。
