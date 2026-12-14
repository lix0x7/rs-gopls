<h1 align="center">rs-gopls</h1>

<p align="center">A fast Rust language server for navigating and editing Go.</p>

<p align="center">English | <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <a href="https://github.com/o0olele/rs-gopls/actions/workflows/ci.yml"><img src="https://github.com/o0olele/rs-gopls/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/o0olele/rs-gopls/releases"><img src="https://img.shields.io/github/v/release/o0olele/rs-gopls?sort=semver" alt="Release"></a>
</p>

<p align="center">
  <a href="#installation">Installation</a> | <a href="#goland-feature-comparison">GoLand feature comparison</a> | <a href="#benchmarks">Benchmarks</a> | <a href="#ide-setup">IDE setup</a> | <a href="#planned-features">Planned features</a>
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

The first column lists [GoLand workflows](https://www.jetbrains.com/go/). Server status follows the [LSP registrations](src/dispatch.rs) and [quick fixes](src/semantic/actions/code_action.rs). IDEA results cover this branch’s [LSP4IJ integration](integrations/idea/META-INF/plugin.xml) on macOS arm64 with IDEA 2025.2 and 2026.3.1. Definition navigation was retested on 2026.3.1. Other observations include earlier builds.

**Verified cases** means the listed results were checked in IDEA. **Request observed** confirms only that IDEA called the server. **Unverified** means the complete interaction still needs checking. Server support does not guarantee full Go semantic coverage. Standalone CLI tools remain usable without IDE integration.

### Editing and navigation

| GoLand workflow | rs-gopls | IDEA Lite | Scope and limitations |
| --- | --- | --- | --- |
| Incremental edits | Supported | Unverified | Server tests cover successive unsaved edits. |
| Completion and item details | Partial | Request observed | Member and package completion work. [Candidates and ranking](docs/goland-completion-baseline.md) can differ. |
| Auto-import and organize imports | Partial | Unverified | Completion can add imports. The server exposes `source.organizeImports`. |
| Hover and signature help | Supported | Unverified | Provides hover information, signatures and the active parameter. |
| Go to definition | Supported | Verified cases | Three targets matched GoLand across a local package, the standard library and generated dependency code. |
| Go to type definition | Supported | Unverified | Exposes a separate `typeDefinition` request. |
| Go to implementation | Supported | Unverified | Fixtures cover interface implementations. Complex embedding and method sets need broader tests. |
| Find usages | Supported | Unverified | Workspace references are available. Recall across large multi-module projects is unmeasured. |
| Call and type hierarchies | Partial | Unverified | [Archived comparison](docs/goland-hierarchy-baseline.md) records 12 matches and 8 known differences. |
| File structure and workspace symbols | Supported | Unverified | Document symbol requests were observed. Global search UI is unverified. |
| Semantic highlighting, inlay hints and folding | Supported | Request observed | All three requests were observed. Semantic tokens use full-document responses. |
| Symbol highlighting in a file | Supported | Unverified | Exposes `documentHighlight`. |
| Formatting | Partial | Unverified | Uses `gofmt` for whole files. No range formatting provider. |

### Semantics, diagnostics and refactoring

| GoLand workflow | rs-gopls | IDEA Lite | Scope and limitations |
| --- | --- | --- | --- |
| Go 1.25 language and standard library | Partial | Verified cases | Verified navigation for `WaitGroup.Go` and iterator element fields. [Regression tests](tools/check_go125.py) also exercise generic aliases. |
| Current-file diagnostics | Partial | Request observed | Pull diagnostics account for dependencies across files. Rule coverage is limited. |
| Project-wide inspections | Unavailable | Unavailable | `workspaceDiagnostics` is false. No batch inspection report. |
| Interprocedural nil and resource leak analysis | Unavailable | Unavailable | No equivalent data flow inspections. |
| Quick fixes | Partial | Request observed | Handles selected unused imports, local variables and short declarations. |
| Generate interface methods and fill struct fields | Unavailable | Unavailable | No generation actions for these tasks. |
| Rename and conflict checks | Partial | Unverified | Fixtures cover cross-file edits and rejected conflicts. Preview and application in IDEA need verification. |
| Extract, inline and change signature | Unavailable | Unavailable | No semantic refactoring actions for these operations. |
| Move symbols and safe delete | Unavailable | Unavailable | No integrated reference updates or safety checks. |

### Projects and developer tools

| GoLand workflow | rs-gopls | IDEA Lite | Scope and limitations |
| --- | --- | --- | --- |
| Modules, multi-module workspaces and GOPATH | Partial | Unverified | Loads the package graph via `go list`. Module projects were tested. Multi-module UI behavior remains unverified. |
| Go SDK selection and dependency management | Partial | Unavailable | Uses the Go toolchain from the environment. The plugin maps only `*.go`, with no SDK picker or dedicated go.mod or go.work editing. |
| Build tags and cgo | Partial | Unverified | Package selection follows the Go build environment. Conditional builds and cross-language navigation need testing. |
| Navigation in generated Go code | Partial | Verified cases | Verified a Kitex Go definition. Navigation to the original IDL is still pending. |
| [External analyzers](https://www.jetbrains.com/help/go/configuring-third-party-tools.html) | Unavailable | Unavailable | This plugin does not run go vet, Staticcheck or golangci-lint or merge their diagnostics. |
| Run and build | N/A | Unavailable | Go commands work in a terminal. No Go run configurations. |
| Tests, subtests, benchmarks and coverage | N/A | Unavailable | No test tree, gutter actions or coverage display. |
| Local and remote debugging | N/A | Unavailable | No Delve integration for breakpoints or variable inspection. |
| Profiling | N/A | Unavailable | No integrated Go profiling view. |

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
