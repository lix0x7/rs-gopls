<h1 align="center">rs-gopls</h1>

<p align="center">A fast Rust language server for navigating and editing Go.</p>

<p align="center">English | <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <a href="https://github.com/o0olele/rs-gopls/actions/workflows/ci.yml"><img src="https://github.com/o0olele/rs-gopls/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/o0olele/rs-gopls/releases"><img src="https://img.shields.io/github/v/release/o0olele/rs-gopls?sort=semver" alt="Release"></a>
</p>

<p align="center">
  <a href="#installation">Installation</a> | <a href="#goland-feature-comparison">GoLand feature comparison</a> | <a href="#benchmarks">Benchmarks</a> | <a href="#intellij-idea">IntelliJ IDEA</a> | <a href="#ide-setup">IDE setup</a> | <a href="#planned-features">Planned features</a>
</p>

## Installation

The server needs a Go SDK. The launcher installs with Go 1.22 or newer. Source builds need a Rust toolchain and a C compiler.

```sh
go install github.com/o0olele/rs-gopls/cmd/rs-gopls@latest
rs-gopls version
```

Put the Go bin directory on `PATH`. The lightweight launcher downloads the exact Release for its tag and platform, verifies `SHA256SUMS`, and caches the executable. Use `@vX.Y.Z` to pin a version. Version probes work offline.

**Prebuilt.** [GitHub Releases](https://github.com/o0olele/rs-gopls/releases) provide archives for Linux (GNU, x64 and ARM64), macOS (Apple Silicon, ARM64), and Windows (MSVC, x64 and ARM64). Compare the archive's digest with `SHA256SUMS` before extracting `rs-gopls-<target>-<tag>.tar.gz`, or `.zip` on Windows.

**Cargo.** Run `cargo install --locked --path .` from a checkout. To install from a published tag, run `cargo install --locked --git https://github.com/o0olele/rs-gopls --tag vX.Y.Z rs-gopls`. These commands build from source and can be used on Intel Macs. Before the first Release, use the local checkout.

<details>
<summary>Launcher environment</summary>

| Variable | Purpose |
| --- | --- |
| `RS_GOPLS_BIN` | Run this local server directly. |
| `RS_GOPLS_VERSION` | Override the selected tag, for example `v0.1.1`. |
| `RS_GOPLS_CACHE_DIR` | Override the OS user cache directory for `rs-gopls`. |
| `RS_GOPLS_RELEASE_BASE_URL` | Set the mirror base URL. The launcher appends `<tag>/<asset>`. |
| `RS_GOPLS_DOWNLOAD_ONLY` | Set to `1` to prefetch, verify, and print the cached path to stderr. |
| `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` | Configure proxies for Release downloads. |
| `GITHUB_TOKEN` | Send credentials only to GitHub's official HTTPS hosts. Authorization is removed on cross-origin redirects. |

</details>

## GoLand feature comparison

✅ Supported　🟡 Partial support or limited verification　❌ No built-in support in the compared setup

[GoLand](https://www.jetbrains.com/go/) covers the IDE. [gopls](https://go.dev/gopls/features/) covers the official Go language server with a compatible editor. The comparison uses the local v0.21.1 LSP capabilities, `gopls api-json` and Go documentation. The rs-gopls column covers this branch and its IDEA plugin. Check marks for rs-gopls refer to verified examples. Syntax coloring comes from the editor. Both servers provide semantic tokens.

### Editing and navigation

| Feature | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Syntax highlighting (editor grammar) | ✅ | ✅ | ✅ |
| Semantic highlighting | ✅ | ✅ | ✅ |
| Code completion | ✅ | ✅ | 🟡 |
| Automatic imports | ✅ | ✅ | 🟡 |
| Go to definition | ✅ | ✅ | ✅ |
| Cross-package definition navigation | ✅ | ✅ | ✅ |
| Go to type definition | ✅ | ✅ | ✅ |
| Go to implementation | ✅ | ✅ | ✅ |
| Find usages | ✅ | ✅ | ✅ |
| Hover documentation | ✅ | ✅ | ✅ |
| Signature help | ✅ | ✅ | ✅ |
| Document outline | ✅ | ✅ | ✅ |
| Workspace symbol search | ✅ | ✅ | ✅ |
| Call hierarchy | ✅ | ✅ | 🟡 |
| Type hierarchy | ✅ | ✅ | 🟡 |
| Highlight occurrences | ✅ | ✅ | ✅ |
| Inlay hints | ✅ | ✅ | ✅ |
| Code folding | ✅ | ✅ | ✅ |
| Incremental edits | ✅ | ✅ | ✅ |
| Whole-file formatting | ✅ | ✅ | ✅ |
| Range formatting | ✅ | ❌ | ❌ |
| Organize imports | ✅ | ✅ | ✅ |

### Go semantics and inspections

| Feature | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Go 1.25 standard library and language features | ✅ | ✅ | 🟡 |
| Generic inference and constraints | ✅ | ✅ | 🟡 |
| Embedded fields and method sets | ✅ | ✅ | 🟡 |
| Current-file diagnostics | ✅ | ✅ | 🟡 |
| Quick fixes | ✅ | ✅ | 🟡 |
| Project-wide inspections | ✅ | 🟡 | ❌ |
| Interprocedural nil analysis | ✅ | ❌ | ❌ |
| Resource leak inspections | ✅ | 🟡 | ❌ |

### Refactoring and code generation

| Feature | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Cross-file rename and conflict checks | ✅ | ✅ | 🟡 |
| Extract function or variable | ✅ | ✅ | ❌ |
| Inline function or variable | ✅ | ✅ | ❌ |
| Change signature | ✅ | 🟡 | ❌ |
| Move symbols | ✅ | 🟡 | ❌ |
| Safe delete | ✅ | ❌ | ❌ |
| Generate interface methods | ✅ | ✅ | ❌ |
| Fill struct fields | ✅ | ✅ | ❌ |

### Projects and dependencies

| Feature | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Go module loading | ✅ | ✅ | ✅ |
| Multi-module go.work workspaces | ✅ | ✅ | 🟡 |
| GOPATH projects | ✅ | ✅ | 🟡 |
| Build tags | ✅ | ✅ | 🟡 |
| cgo support | ✅ | 🟡 | 🟡 |
| Generated code navigation including Kitex | ✅ | 🟡 | 🟡 |
| Go SDK selector | ✅ | ❌ | ❌ |
| Dedicated go.mod and go.work editing | ✅ | ✅ | ❌ |

### Running, testing and debugging

| Feature | GoLand | gopls | rs-gopls |
| --- | :---: | :---: | :---: |
| Go build and run configurations | ✅ | ❌ | ❌ |
| Run tests and subtests | ✅ | 🟡 | ❌ |
| Run benchmarks | ✅ | ✅ | ❌ |
| Coverage display | ✅ | ❌ | ❌ |
| Local debugging and variable inspection | ✅ | ❌ | ❌ |
| Remote debugging | ✅ | ❌ | ❌ |
| Profiling | ✅ | ❌ | ❌ |

**How to read the gopls column**

- The local server advertises both call and type hierarchy and only whole-file formatting. Editor support determines which actions appear. [Refactoring](https://go.dev/gopls/features/transformation) includes extraction and inlining. Signature changes and moving declarations cover selected cases.
- [Analyzers](https://go.dev/gopls/analyzers) vary in scope. `nilness` examines individual functions and `lostcancel` detects missed context cancellation. The [workspace](https://go.dev/gopls/workspace) and build configuration affect diagnostics and navigation. Kitex-specific cases have not been verified with gopls.
- The [test code lens](https://go.dev/gopls/codelenses#test) runs individual test and benchmark functions when enabled. It defaults to off. Selecting individual subtests, displaying coverage and debugging can require separate editor tools.

**Verification scope**

- [Editor tests](docs/goland-editor-baseline.md), [symbol search](docs/goland-symbols-baseline.md) and [formatting and imports](docs/goland-actions-baseline.md) cover server requests. IDEA 2026.3.1 checks confirmed definition navigation within a package, into the standard library and into Kitex-generated code. Other UI actions still need individual verification.
- [Completion](docs/goland-completion-baseline.md) candidates and ranking can differ. The [hierarchy comparison](docs/goland-hierarchy-baseline.md) records 12 matches and 8 known differences. [Rename tests](docs/goland-rename-baseline.md) cover selected conflicts.
- [Document diagnostics](src/dispatch.rs) account for cross-file dependencies. The plugin does not integrate go vet, Staticcheck or golangci-lint. Standalone run and debug tools remain available in the terminal.

## Benchmarks

### Queries with matching results

Archived measurements on synthetic Go projects, in **P50 / P95 milliseconds**. Each row compares matching results. First queries run after indexing, repeats follow warm-up, and post-edit queries follow an unsaved edit.

| Query | Phase | Samples per tool | rs-gopls | GoLand |
| --- | --- | ---: | ---: | ---: |
| Completion | First | 58 | **1.2855 / 4.6605** | 78.7436 / 139.6909 |
| Completion | Repeat | 1,740 | **0.5360 / 2.6349** | 31.3772 / 95.6739 |
| Completion | After edit | 58 | **0.6852 / 2.4879** | 32.4451 / 106.7794 |
| Workspace symbols | First | 27 | **0.0946 / 0.1398** | 79.1728 / 152.3131 |
| Workspace symbols | Repeat | 810 | **0.0903 / 0.1543** | 60.5495 / 125.1907 |
| Workspace symbols | After edit | 27 | **0.4729 / 0.8037** | 74.4624 / 133.5104 |
| Implementation / Go to Super | First | 6 | 0.7198 / 973.9047 | 10.6565 / 665.7074 |
| Implementation / Go to Super | Repeat | 180 | **0.2069 / 0.3177** | 3.5610 / 7.5607 |
| Implementation / Go to Super | After edit | 6 | **0.2596 / 0.4091** | 7.6169 / 21.1977 |
| Call and type hierarchy | First | 12 | **1.6411 / 70.6945** | 2.2250 / 225.4815 |
| Call and type hierarchy | Repeat | 360 | 0.2987 / 0.6628 | 0.2310 / 53.5711 |
| Call and type hierarchy | After edit | 360 | 4.9546 / 9.4070 | 2.7195 / 76.5874 |

The timed subsets cover 58/126 completion cases, 27/36 workspace symbol searches, 6 cases in the implementation timing archive, and 12/20 hierarchy cases. The baselines record expected differences separately. The archives use Windows x64, GoLand 2026.3.0.1 and Go 1.27.4 (Go 1.27.0 for implementation). GoLand timings cover IDE actions and result collection. rs-gopls timings cover stdio round trips. [Completion](docs/goland-completion-baseline.md#共同样本延迟) · [Workspace symbols](docs/goland-symbols-baseline.md#索引就绪后的延迟) · [Implementation baseline](docs/goland-implementation-baseline.md) and [timing archive](tools/fixtures/rename/goland-implementation-timings.json) · [Hierarchy](docs/goland-hierarchy-baseline.md#同-sdk-层级计时)

### Server-side editing and startup

Release-build stdio latency on Windows x64 with Go 1.26.3. Times are **P50 / P95 milliseconds**. [Diagnostics](docs/goland-diagnostics-baseline.md#性能实测发布版) · [Formatting and code actions](docs/goland-actions-baseline.md#性能实测发布版)

| Query | Samples (first / repeat / edit) | First | Repeat | After edit |
| --- | ---: | ---: | ---: | ---: |
| Pull diagnostics | 11 / 330 / 330 | 0.3256 / 26.8146 | 0.1588 / 0.2048 | 0.4134 / 0.9804 |
| Document formatting | 2 / 60 / 60 | 27.0987 / 127.6176 | 25.8410 / 29.0452 | 24.8124 / 27.8888 |
| Organize imports | 2 / 60 / 60 | 2.7014 / 37.2133 | 0.1972 / 0.2480 | 0.5032 / 0.6109 |
| Quick fixes | 5 / 150 / 150 | 0.4956 / 1.1497 | 0.3924 / 0.4956 | 0.7895 / 1.0168 |

In a separate hierarchy experiment with Go 1.24.3 and a 120-package graph, 30 runs put process start to the ready probe at **448.7054 / 493.2175 ms**. The first `Reader` subtype query after readiness took **29.6240 / 35.3380 ms**, a **31.82× / 27.79×** speedup over the earlier rs-gopls build. Peak sampled process-tree working set was **46.47 MiB**. [Startup and subtype experiment](docs/goland-hierarchy-baseline.md#reader-子类型独立进程首查)

### Result checks

| Suite | Verified result |
| --- | --- |
| [Definition](docs/goland-definition-baseline.md) | 124/124 expected declaration locations. |
| [Type definition](docs/goland-type-definition-baseline.md) | 24/24 archived GoLand locations matched. |
| [References](docs/goland-references-baseline.md) | 5/5 workspace regression cases passed. |
| [Implementation](docs/goland-implementation-baseline.md) | 29/29 archived result sets matched, with 95 targets in total. |
| [Hover and signature help](docs/goland-hover-signature-baseline.md) | 14 hover and 19 signature checks passed. |
| [Diagnostics](docs/goland-diagnostics-baseline.md) | 11/11 fixture checks passed, with zero reports on 57 clean standard library files. |
| [Rename](docs/goland-rename-baseline.md) | 9 applied edits passed byte-for-byte checks and Go tests. 3 conflict cases were rejected. |
| [Editor features](docs/goland-editor-baseline.md) | 85/85 semantic token, highlight, hint and folding checks passed. |

<details>
<summary>Reproduce locally</summary>

Run from the repository root with Python 3.10+. After building, set `$server` to the Rust release executable in Cargo's configured output directory. The hierarchy replay pairs with the archive when the recorded Go SDK is active. [Measurement protocol](docs/PLANS.md#导航性能对照)

```sh
cargo build -p rs-gopls --release --locked
python -B tools/compare_definitions.py "$server" --iterations 60
python -B tools/compare_hierarchy.py "$server" --workspace tools/fixtures/hierarchy --fixture tools/fixtures/hierarchy/goland-hierarchy.json
python -B tools/compare_diagnostics.py "$server"
```

</details>

## IDE setup

### IntelliJ IDEA

This branch’s **Go via rs-gopls** plugin bundles the Rust executable. The tested setup uses macOS on Apple Silicon, [IntelliJ IDEA OSS 2026.3.1](https://github.com/JetBrains/intellij-community/releases/tag/idea%2F2026.3.1) and [LSP4IJ 0.30.3](https://plugins.jetbrains.com/plugin/23257-lsp4ij/versions/stable/1233534). The plugin targets IDEA 263.* and conflicts with the JetBrains Go plugin.

#### Install and verify

1. Install and enable **LSP4IJ** in the IDEA profile you intend to use. If you already have `rs-gopls-idea.zip` built from this branch, skip to step 3. A global rs-gopls installation is optional.
2. To build from source, install Rust, a C compiler, a JDK with `jar` and a Go SDK. Download the LSP4IJ ZIP linked above to `~/Downloads`. Adjust `IDEA_HOME` to match the app location and run these commands from the repository root. The build uses IDEA’s bundled `javac` and the unpacked LSP4IJ libraries.

```sh
export IDEA_HOME="/Applications/IntelliJ IDEA Community 2026.3.app/Contents"
deps="$(mktemp -d)"
unzip -q "$HOME/Downloads/lsp4ij-0.30.3.zip" -d "$deps"
cargo build -p rs-gopls --release --locked
./integrations/idea/build.sh "$deps/lsp4ij"
```

3. In **Settings → Plugins → ⚙ → Install Plugin from Disk**, select `target/idea/rs-gopls-idea.zip` and restart IDEA. Make sure the IDEA process can find `go` and `gofmt` on its `PATH`. The plugin maps `*.go` automatically. No custom server entry is needed.
4. Open a directory containing `go.mod`. To try the [sample project](tools/fixtures/go125), use Go 1.25 or later. In `main.go`, invoke **Go to Declaration** (⌘B on the default macOS keymap) on `Go` in `wg.Go`. Expect the standard library’s `sync.WaitGroup.Go`. Repeat on `Name` in `u.Name` inside `users` to reach the `User.Name` field.

**Optional Go IDEA Lite profile.** Check the `app` path in the [launcher](integrations/idea/go-lite.command), run `./integrations/idea/go-lite.command` and install both plugins in that instance. It uses separate `IdeaGoLite263` settings, plugins and caches, G1GC, a 2 GiB maximum heap and four processors visible to the JVM. It disables selected JVM ecosystem plugins. Plugins from the regular IDEA profile do not sync automatically.

#### Architecture and the role of LSP4IJ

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

- **IDEA** owns the project tree, editor and key bindings. It displays completion lists, diagnostics and navigation results.
- **Go via rs-gopls** registers the Go file mapping in [plugin.xml](integrations/idea/META-INF/plugin.xml). [GoServerFactory](integrations/idea/GoServerFactory.java) selects the bundled `bin/rs-gopls`, sets the working directory to the project root and defaults to `RS_GOPLS_PREWARM_TESTS=0` to defer loading the test package graph.
- **[LSP4IJ](https://github.com/redhat-developer/lsp4ij)** is the LSP client inside the JVM. It manages the connection, negotiates capabilities, synchronizes unsaved text through `didOpen` and `didChange`, and translates editor actions into LSP requests.
- **rs-gopls** runs in a separate Rust process. It parses source with Tree-sitter, loads package metadata on demand through `go list`, resolves symbols and types, and calls `gofmt` for formatting.

For example, pressing ⌘B sends a `textDocument/definition` request through LSP4IJ over standard input and output. The request carries the file URI and cursor position. rs-gopls returns the declaration’s file and range. LSP4IJ passes the result to IDEA to open the file and position the caret. Rebuild and reinstall the ZIP to update the bundled server. Running `go install` only updates a separate executable.

**Troubleshooting.** If the Project pane shows only External Libraries, check the module and its content root under **File → Project Structure → Modules**. The content root should point to the repository. If files are visible but navigation fails, check both plugins in the active profile, inspect rs-gopls in the **Language Servers** tool window and verify that IDEA can find the Go SDK.

### Executable paths for other editors

Replace `<RS_GOPLS_EXECUTABLE>` with your executable path. On Windows include `.exe` and use forward slashes or escaped backslashes in JSON.

### VS Code

Set this in VS Code with the official Go extension, then run **Go: Restart Language Server**. With `golang.go` 0.58.0 on Windows, the Go output can display `undefined/undefined` in the version fields. Use `rs-gopls version` to check.

```json
{
  "go.alternateTools": { "gopls": "<RS_GOPLS_EXECUTABLE>" }
}
```

### Zed

Add this to `.zed/settings.json`.

```json
{
  "languages": { "Go": { "language_servers": ["gopls"] } },
  "lsp": { "gopls": { "binary": { "path": "<RS_GOPLS_EXECUTABLE>" } } }
}
```

### Neovim

For Neovim 0.11+, enable this configuration for Go buffers and disable any other Go language server already enabled for them.

```lua
vim.lsp.config('rs_gopls', {
  cmd = { 'rs-gopls' },
  filetypes = { 'go' },
  root_markers = { 'go.work', 'go.mod', '.git' },
})
vim.lsp.enable('rs_gopls')
```

### Helix

Add this to `.helix/languages.toml`.

```toml
[language-server.rs-gopls]
command = "rs-gopls"

[[language]]
name = "go"
language-servers = ["rs-gopls"]
```

**Other clients.** Run `rs-gopls` over stdio with no arguments. Use a Go module, `go.work` directory or GOPATH project as the workspace root.

**Logs.** Set `RS_GOPLS_LOG_FILE` to a writable path in the server's launch environment. Set `RS_GOPLS_LOG_VERBOSE=1` for more detail.

**Large-file memory.** Set `RS_GOPLS_LARGE_FILE_MEMORY_OPT=1` in the server's launch environment. The option is off by default and only `1` enables it. It reduces memory use for Go files of at least 512 KiB, including by omitting syntax nodes inside eligible scalar array or slice literals with bodies of at least 256 KiB, such as generated byte tables.

## Planned features

This checklist tracks gaps with GoLand, including scenarios that still need work or verification in existing features. rs-gopls handles language analysis. The IntelliJ IDEA plugin integrates execution, debugging and project management.

### P0 Everyday development and correctness

- [ ] Improve Go 1.25 generic inference, type constraints, embedded field resolution and method sets for pointer and value receivers.
- [ ] Verify cross-package definitions, references and implementations across test packages, shadowed names and generated code. Check rename conflicts and verify the scope of edits.
- [ ] Improve completion ranking, automatic imports and quick fixes. Generate interface methods and fill missing struct fields.
- [ ] Run programs, individual tests and subtests in IDEA. Integrate local Delve debugging with breakpoints and variable inspection.
- [ ] Build repeatable GoLand comparisons. Verify semantic results with the Go compiler and type checker, and track reference recall, top-10 completion hit rate and diagnostic false positives.

### P1 Refactoring, inspections and project management

- [ ] Support extracting functions and variables, inlining, changing signatures, moving symbols and safe deletion with cross-file previews.
- [ ] Add nil pointer, resource leak and data flow inspections. Integrate go vet, Staticcheck and golangci-lint and deduplicate diagnostics.
- [ ] Support Go SDK selection, go.mod and go.work editing and dependency synchronization in IDEA. Verify multi-module workspaces, build tags and cgo.

### P2 Large projects and advanced tools

- [ ] Integrate test coverage, profiling and remote debugging.
- [ ] Improve navigation in Kitex, Thrift and Overpass generated code and link generated symbols to IDL definitions.
- [ ] Evaluate declaration summaries for generated code, shared dependency indexes across projects and memory-mapped indexes. Verify invalidation after source or build configuration changes.
- [ ] Check result parity before comparing latency, CPU time and peak memory for cold starts, first reference searches, implementation lookups and sustained editing. Measure the server and the full IDE process tree separately.
