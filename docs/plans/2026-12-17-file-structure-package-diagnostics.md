# 重复 package 声明与文件顶层结构语法诊断

| 项目 | 内容 |
| --- | --- |
| 状态 | 已完成 |
| 创建日期 | 2026-12-17 |
| 用户确认 | 已确认（2026-12-17；采用默认方案 A 与方案 1，高亮多余完整 package_clause 并逐处报告，空文件与纯注释文件报告缺少包声明，沿用 syntax.error，保持公开夹具、基线和共享缓存不变） |
| 更新日期 | 2026-12-18 |
| 完成日期 | 2026-12-18 |

## 目标与范围

同一份 Go 源文件中写入两个包声明，当前基线 `cf2e9e4` 对下列代码报告 **0 条诊断**。按已确认方案，打开文件后应在第 3 行的 `package ugc` 看到 **1 条 Error**。删除该行后错误立即消失，撤销删除后恢复。

```go
package main

package ugc
```

[tree-sitter-go 0.25.0](../../Cargo.lock#L545) 的 `source_file` 允许任意数量和顺序的 `package_clause`、`import_declaration` 与顶层声明。原例的两个包声明都能完整解析，`root.has_error()` 为 `false`，基线中的 `collect_syntax_diagnostics` 在 `syntax.rs:83–85` 直接返回空数组。现由[共享入口](../../src/semantic/diagnostics/syntax.rs#L223)先检查文件结构。

本轮只检查单文件顶层结构，Stage 1 快速预览和 Stage 2 完整分析共享以下规则。

1. **重复包声明。** 标记第二个及后续完整的 `package_clause`，覆盖同名、异名、连续重复、导入后重复和函数或其他声明后重复。保留首个有效包名作为文件归属，继续解析和检查后续声明。
2. **错位或缺失包声明。** 若第一个非注释顶层节点是函数、导入等其他结构，在首次偏离文件语法的位置报告缺少 `package`。同一文件稍后出现的首个包声明用于恢复，避免为同一处错位连报两次。空文件与纯注释文件的策略见已确认事项。
3. **空白包名。** `package _` 在 `_` 上报告 `Invalid package name`。跳过包声明内部的注释，准确识别 `package /*comment*/ main` 中的 `main`。
4. **迟到的导入。** 在函数、方法、类型、变量或常量声明之后出现 `import` 时提示导入顺序错误。紧跟包声明的多组导入合法。
5. **编辑与恢复。** 结构诊断无需等待包图或保存。两阶段对相同版本给出相同的结构错误，修复和撤销均重算。保留现有包作用域可靠性判断、缓存失效和独立语义错误检查。

### 变更边界与非目标

- 同目录 `a.go` 为 `package main`、`b.go` 为 `package ugc` 的跨文件冲突对应 GoLand `GoMultiplePackagesInspection`。该问题涉及包图、构建标签和 `_test` 变体，另立计划。
- **零误报底线。** 包声明前的合法构建约束、普通注释、包名间的块注释和连续多组导入均应通过。已有 tree-sitter 错误覆盖的残缺语法只报原错误。保留合法函数体和后续独立错误的恢复能力。
- 新增独立 Rust 单元测试和真实 stdio LSP 集成测试。保持[公开夹具及查询清单](../../tools/fixtures/diagnostics/)、[GoLand 诊断基线](../goland-diagnostics-baseline.md)和[共享推断缓存](../../src/semantic/inference_memo.rs)不变。

### 已确认事项（2026-12-17）

**1. 重复包声明的高亮范围、文案和数量。** 已采用方案 A。编辑器可直接选中待删除的声明，连续重复时每处都能单独修正。沿用 `syntax.error`、Error 和英文消息。

| 方案 | 原例定位与消息 | 多次重复及恢复 |
| --- | --- | --- |
| A（已采用） | 高亮完整的第二个 `package ugc`，零基 LSP 范围 `[2:0, 2:11)`，消息为 `Expected declaration, found 'package'` | 每个多余的完整声明各报 1 条。在导入或函数之后也直接标记该声明 |
| B（贴合 GoLand Parser） | 在其他顶层声明之前重复时，定位前一有效结构的末尾。原例为第 1 行末尾，绝对偏移 `[12,12)`，即 `[0:12, 0:12)`，消息为 `const, func, import, type or var expected, got 'package'` | 合并连续重复声明为 1 条。函数之后按 GoLand 高亮 `package`，消息为 `'package' unexpected` |

其他结构错误采用下表。

| 场景 | 消息 | 高亮范围 |
| --- | --- | --- |
| 首个节点为 `func` 或 `import` | `Expected 'package', found '<token>'`，代入实际词元 | 首个违规关键字 |
| `package _` | `Invalid package name` | 仅 `_`，原样输入为 `[0:8, 0:9)` |
| 迟到的 `import` | `Imports must appear before other declarations` | 仅 `import`，示例为 `[2:0, 2:6)` |

**2. 空文件及纯注释文件。** 已采用方案 1。只读核查 `src/` 与 `tests/` 中的诊断、调度和 stdio 测试，未发现将空串、仅空白、纯注释或无 `package` 的片段作为完整 Go 文档并断言 0 条诊断的用例。现有断言与方案 1 兼容，Go 和 GoLand 也都报告缺少包声明。

| 方案 | 打开空文件、仅空白、纯注释或仅含构建标签的文件 |
| --- | --- |
| 1（已采用） | 在文件开头报 1 条 `Expected 'package', found 'EOF'`。空串取 `[0:0, 0:0)`，以 `//` 开头的注释取 `[0:0, 0:1)`。新建空白 `.go` 也会提示，补上合法包声明后清空 |
| 2（编辑宽容） | 以上输入保持 0 条结构诊断。出现首个非注释顶层节点后再检查包声明，避免新建空白草稿立即出现错误 |

核查中特别区分了以下情况。

- [调度测试的 EMPTY](../../src/scheduler/diagnostics/tests/preemption.rs#L3) 实为 `"package sample\n"`。[依赖文件的空字符串](../../src/semantic/diagnostics/tests.rs#L932)在[写入时](../../src/semantic/diagnostics/tests.rs#L956)补了包头，[函数片段](../../tests/expression_type_diagnostics.rs#L79)也先补包头再打开。
- [空白缓冲区](../../src/semantic/actions/tests.rs#L138)断言格式化无编辑。[无包名片段](../../src/semantic/actions/imports.rs#L1558)断言拒绝导入编辑。[声明摘要测试](../../src/semantic/index/declaration_summary.rs#L292)要求对缺失或重复包声明返回 `None`。这些用例均未要求诊断为空。
- [关闭后重查](../../tests/multi_value_assignment_and_index_diagnostics.rs#L115)要求未落盘草稿返回空报告。此时[文件已不存在](../../src/scheduler/diagnostics.rs#L964)，应继续清空诊断。该约定与已打开的零字节文件分开验证。

## 验收标准

下列数量按已确认的方案 A 与方案 1 验收。除原例和明确要求零诊断的合法输入外，结构错误单独按 `syntax.error` 计数，另核对独立语义错误和 `package.load`。

### 包声明和导入顺序

- [x] 原例恰有 1 条 Error，码、英文消息、完整范围符合方案 A。首个 `package main` 无标记。
- [x] `package main\npackage main` 报 1 条。`package main\npackage a\npackage b` 在 `package a` 和 `package b` 各报 1 条，修复其中一个后只保留另一条。
- [x] 在 `package main` 和 `package ugc` 之间分别插入 `import "fmt"`、`func f() {}`、`var v int`，各在后一个包声明报 1 条结构错误。单独核对未使用导入，不将其算作包声明错误。
- [x] `func f() {}\npackage main`、`func f() {}` 和 `import "fmt"` 各报 1 条缺包声明错误，分别高亮开头的 `func`、`func`、`import`。补齐或移正包声明后结构错误消失。
- [x] 空串、仅空白、`// comment\n`、`/* comment */` 和 `//go:build linux\n\n` 均按确认策略处理，范围不越界。补上 `package main` 后清空，撤销恢复。
- [x] `package _` 仅在 `_` 上报 `Invalid package name`。`package /*comment*/ main` 的包名识别为 `main`，结构诊断为 0 条。
- [x] `package main\nfunc f() {}\nimport "fmt"` 只在 `import` 处报导入顺序错误。将导入移回包声明之后并正常使用后为 0 条。
- [x] 下文的合法样本含前置构建标签、普通注释、包内注释和多组导入，报告共 0 条。注释或字符串内出现 `package ugc` 不触发检查。

### 恢复、两阶段和协议

- [x] `package main\npackage` 保留 tree-sitter 的原始语法错误，不叠加重复或缺失包声明错误。补成 `package ugc` 后只剩重复声明错误。另一处函数体语法错误不会掩盖完整的重复声明。
- [x] `package main\npackage ugc\nfunc f() {}` 保留 `f` 且仅报重复声明。换成下文的恢复样本后，Stage 2 仍能检出独立的 `name.unresolved`。已有文件和新草稿均不因第二个声明切换到 `ugc`。
- [x] 无包图时的 Stage 1 和包图就绪后的 Stage 1、Stage 2 对原例的结构诊断一致。修复后首份可用预览清空旧错误，撤销后恢复。重复声明仍令 `has_reliable_package_scope` 返回 `false`，编辑和重开不复用过期报告。
- [x] 真实 stdio Pull 和 Push 分别覆盖磁盘文件及未保存草稿，打开、修复、撤销得到 `1 → 0 → 1`。验证关闭、重复拉取、同版本预览替换、旧版本丢弃及 UTF-16 范围。
- [x] 10 个标准库包合计 0 条诊断。11 个公开夹具的诊断码、范围、数量均符合原断言，两个干净样本仍为 0 条。

## 实现依据

### 1. Go 规范与 Go 1.24.3 对照

[Source file organization](https://go.dev/ref/spec#Source_file_organization) 要求源文件以一个包声明开头，随后为零组或多组[导入声明](https://go.dev/ref/spec#Import_declarations)，再接其他顶层声明。[Package clause](https://go.dev/ref/spec#Package_clause) 明确禁止空白标识符作为包名。

```ebnf
SourceFile = PackageClause ";" { ImportDecl ";" } { TopLevelDecl ";" } .
```

Go 1.24.3 的实测位置使用一基行列。`go/parser` 和 `go build` 对同一位置可给出不同消息。

| 输入 | 实测结果 |
| --- | --- |
| 原例 | `go/parser` 报 `3:1: expected declaration, found 'package'`。`go build` 报 `3:1: syntax error: non-declaration statement outside function body` |
| `func f() {}\npackage main` 或 `func f() {}` | `1:1: expected 'package', found 'func'` |
| `package _` | `go build` 报 `1:9: invalid package name _` |
| `package main\nfunc f() {}\nimport "fmt"` | `3:1: imports must appear before other declarations` |
| 空文件、纯注释文件 | `expected 'package', found 'EOF'` |

### 2. GoLand 2026.3.0.1 对照

对照构建为 `GO-263.7307.354`。以下结果来自 30 组合成用例的插件无头实测和反编译，核对了 Parser、HighlightInfo 和 Annotator。**未启动完整 GoLand GUI**，零宽位置如何绘制、相邻下划线如何合并仍待界面核对。

| 输入或操作 | 插件检查结果 |
| --- | --- |
| 打开原例，继续追加重复包声明 | 第 1 行行尾 `[12,12)` 报 `const, func, import, type or var expected, got 'package'`。连续重复声明合并为 1 条 |
| 将 `package ugc` 移到函数之后 | 高亮 `package`，报 `'package' unexpected` |
| 以 `func` 开头，包声明错位或缺失 | 高亮 `func`，报 `package expected, got 'func'` |
| 将导入移到函数之后 | 高亮 `import`，报 `'import' unexpected` |
| 打开空文件或纯注释文件 | 分别在 `[0,0)` 和 `[0,1)` 报 `package expected` |
| 输入 `package _` | `GoAnnotator$BasicErrorsChecker.visitPackageClause` 高亮 `_`，报 `Invalid package name` |

`GoParser.File()` 依次解析 `PackageClause`、`ImportList`、`TopLevelDeclaration`。`TopLevelDeclarationRecover_0` 的同步点包含 `func`、`type`、`var`、`const` 和 `;`，不含 `package` 或 `import`。重复声明之后的 `func f()` 仍可恢复，函数体内位于循环外的 `continue` 仍会被检查。此例用于比较恢复行为，本轮用 rs-gopls 已支持的未解析名称验证后续检查。

GoLand 的 `GoFile.getPackage()` 取首个包名，`GoFilePropertiesParser` 取头部最后一个包名。rs-gopls 统一保留首个有效包名，与 Go `ast.File.Name` 的单包归属一致，后续重复声明仅作错误定位。

### 3. LSP 3.17 与可复现合成用例

按 [Diagnostic](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#diagnostic) 和 [Position](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#position) 使用 `source = rs-gopls`、`code = syntax.error`、`severity = 1` 和零基 UTF-16 半开范围。原例改用 CRLF，并将第 3 行改为 `/*🙂*/ package ugc` 时，方案 A 应标记 `[2:7, 2:18)`。

在独立的 `go 1.24` 合成模块中逐例替换目标文件。先原样打开复现代码，再用以下样本验证合法结构和错误恢复。合法样本按 Windows 环境选取构建标签。

```go
//go:build windows

// Package main demonstrates imports.
package /*comment*/ main

import "fmt"
import (
    "strings"
)

func f() { fmt.Println(strings.TrimSpace("package ugc")) }
```

```go
package main
package ugc

func f() { _ = missing }
func g() { f() }
```

恢复样本应能找到 `f`，只在 `missing` 上报告独立的名称错误。删去第二个包声明后仍保留该名称错误，再将 `missing` 改成 `1` 后报告清空。

### 4. Rust 实现与取舍

- **共享入口。** [Stage 1](../../src/semantic/diagnostics/mod.rs#L165) 和 [Stage 2](../../src/semantic/diagnostics/mod.rs#L75) 均在读取包图前调用[语法收集器](../../src/semantic/diagnostics/syntax.rs#L223)。在 `!root.has_error()` 早退前增加一次可取消的顶层扫描。对无解析错误的树直接返回结构诊断，有解析错误时继续原有恢复流程。沿用 [SyntaxError](../../src/semantic/diagnostics/model.rs#L116)。
- **扫描与去重。** 只遍历根节点的直接命名子节点，记录首个有效词元、已出现的包声明和是否进入其他声明区。跳过注释，单独识别 `ERROR`、`MISSING` 和损坏的包头，避免把它们误判成空文件。结构诊断与已有解析错误按位置和原因协调，保留其他位置的独立错误。方案 A 使用 [visible_range](../../src/semantic/diagnostics/syntax.rs#L326) 按文档的 UTF-16 行列转换范围。
- **包名与归属。** 分开记录是否见过包声明和首个有效包名。按节点种类查找非 extra、非 missing 的 `package_identifier`，排除 `_`。[包名提取](../../src/semantic/completion/render.rs#L211)、[草稿归属](../../src/semantic/index.rs#L730)、[文件大纲](../../src/symbols.rs#L581)和[包文档](../../src/semantic/hover.rs#L474)共用[包名读取函数](../../src/symbols.rs#L1641)，忽略包头内的注释。保留[已有文件按路径匹配](../../src/semantic/index.rs#L630)和草稿的构建条件过滤。
- **恢复与缓存。** 保留[包作用域可靠性检查](../../src/semantic/diagnostics/syntax.rs#L60)及其对[快速名称分析](../../src/semantic/diagnostics/declarations.rs#L428)的限制。重复声明本身不改变 AST 的 `has_error()`。包名匹配且声明可靠时，[Stage 2](../../src/semantic/diagnostics/mod.rs#L93) 继续通过 [WalkMode::Intact](../../src/semantic/diagnostics/mod.rs#L459) 检查后续节点。沿用[声明摘要失效](../../src/semantic.rs#L532)和[每版重算语法错误](../../src/semantic/diagnostics/retention.rs#L125)的机制。
- **包加载错误。** [保留解析器错误和结构诊断的来源](../../src/semantic/diagnostics/syntax.rs#L86)。对已打开文档，Stage 1 和 Stage 2 [共用位置核对](../../src/semantic/diagnostics/package_errors.rs#L121)。仅在当前解析器错误和旧磁盘解析错误的[半开范围相交](../../src/semantic/diagnostics/model.rs#L252)时保留该 `package.load`，结构错误不参与。无当前位置的独立依赖加载错误按原规则保留。
- **持久化包名。** [读取文件缓存](../../src/semantic/shared_disk/persistent/codec.rs#L283)时核对 `FileIndex.package_name` 与 `DiagnosticOutline.package` 是否一致，并[校验非空白 Go 标识符](../../src/semantic/completion/render.rs#L217)。保留 v5 格式，异常记录走[原有缓存修复](../../src/semantic/shared_disk/persistent/store.rs#L205)和[源码重解析](../../src/semantic/shared_disk.rs#L1700)路径。

## 实施步骤

1. 用户明确确认后，在本计划记录两项选择并将状态改为「进行中」。在[诊断单元测试](../../src/semantic/diagnostics/tests.rs)旁新增独立的 `tests/file_structure_package.rs`，固定复现、合法对照和精确范围断言。
2. 在 `diagnostics/syntax.rs` 实现共享扫描，覆盖重复、错位、缺失、空白包名和导入顺序。合并原解析错误，分别验证空文件、残缺包头和独立函数体错误。
3. 统一取首个有效包名的规则，核对夹杂注释、包图匹配及草稿归属。通过 [first_stage](../../src/semantic/diagnostics/tests.rs#L1068) 和完整报告对照结构错误，复核修复、撤销和缓存失效。
4. 新增 `tests/file_structure_package_diagnostics.rs`，复用[真实 stdio 客户端](../../tests/support/mod.rs#L62)验证 Pull、Push。完成回归和编辑器核对，再逐项回填结果、差异及日期。

## 验证计划

### Rust 检查与回归

按[协作规则](../../AGENTS.md)复用环境中配置的 Cargo 产物目录，沿用项目的工具链、profile、features 和 target。禁止传入 `--target-dir`、覆盖 `CARGO_TARGET_DIR` 或 `CARGO_BUILD_BUILD_DIR`，不另建目录重试。以下命令已按顺序执行，`file_structure_package` 和 `file_structure_package_diagnostics` 为本次新增目标。

```powershell
cargo check -p rs-gopls
cargo test -p rs-gopls semantic::diagnostics::tests::file_structure_package
cargo test -p rs-gopls semantic::diagnostics::
cargo test -p rs-gopls semantic::index::declaration_summary::tests::
cargo test -p rs-gopls semantic::completion::tests::
cargo test -p rs-gopls scheduler::tests::diagnostic_protocol
cargo test -p rs-gopls scheduler::diagnostics::tests::
cargo test -p rs-gopls --test file_structure_package_diagnostics
cargo test -p rs-gopls --test expression_type_diagnostics
cargo test -p rs-gopls --test multi_value_assignment_and_index_diagnostics
cargo test -p rs-gopls clean_standard_library_sources_from_the_installed_graph
cargo test -p rs-gopls real_workspace_matches_every_diagnostics_fixture
cargo fmt --check
git diff --check
```

每个过滤器须命中预期测试且无失败。按[标准库测试](../../src/semantic/diagnostics/tests.rs#L988)记录实际 SDK 版本及入选文件数，`errors`、`io`、`strings`、`fmt`、`bytes`、`bufio`、`strconv`、`slices`、`reflect`、`sync` 共 10 包合计 0 条。按[公开夹具测试](../../src/semantic/diagnostics/tests.rs#L71)核对 11 项的诊断码、范围和数量，`clean.go`、`clean_test.go` 均为 0 条。

### 真实 stdio 与编辑器对照

使用 `CARGO_BIN_EXE_rs-gopls` 启动独立会话。将[测试项目默认的 base.go](../../tests/support/mod.rs#L18)设为同包的 `package main`，避免同目录包名不一致。分别以原例已落盘和仅存在于编辑器中的草稿测试 `didOpen`、两次 `didChange` 和 `didClose`。另以含 CRLF、非 BMP 字符的样本重复范围检查。

- **[Pull](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_pullDiagnostics)。** 原例、修复、撤销各取得当前版本的完整报告。同一版本携带 `previousResultId` 重查得到 `unchanged`，修复和撤销各更新 `resultId`。关闭后重新拉取，已保存文件恢复磁盘结果，未保存草稿返回空报告。确认无重复推送。
- **[Push](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_publishDiagnostics)。** 核对 URI、版本、码、消息及范围。允许同版本完整报告替换预览，旧版本不得覆盖新结果。修复后收到当前版本空数组，关闭后收到[清空通知](../../src/main.rs#L1151)。
- **预览与编辑器。** 在支持预览的客户端和[调度测试](../../src/scheduler/tests/diagnostic_protocol.rs#L507)中分开核对快慢阶段。若 Stage 2 在预算内完成，允许合并交付。用相同样本检查问题列表、下划线及撤销恢复，记录客户端、GoLand 构建号、SDK、服务端修订和定位差异。完整 GUI 的验证情况单独注明。

## 完成记录

### 实施与验收（2026-12-17）

用户确认方案 A 和方案 1。完成实现及 13 项验收后，提交独立评审。

- [文件结构检查](../../src/semantic/diagnostics/syntax.rs#L125)在两个阶段共用。原例从 0 条变为 1 条 `syntax.error`，消息为 `Expected declaration, found 'package'`，高亮 `[2:0, 2:11)`。连续重复逐条定位，注释、BOM 和空文件的范围均通过断言。
- [单元测试](../../src/semantic/diagnostics/tests/file_structure_package.rs#L35)对照无包图预览、已加载包图的预览和完整结果。首次测试发现无末尾换行时，tree-sitter 会把开头的 `var x int`、`type T int` 整体包在 `ERROR` 中。仅当该节点恰好包住单个完整声明时，改在首个关键字报告缺少包声明，避免重复。残缺包头继续使用原解析错误。
- [导入与恢复](../../src/semantic/diagnostics/tests/file_structure_package.rs#L187)确认合法导入组为 0 条，重复包声明或迟到导入与 `import.unused` 各自保留。修复顺序并使用导入后清空。[函数恢复](../../src/semantic/diagnostics/tests/file_structure_package.rs#L348)保留 `missing` 的名称错误，`f` 可解析。关闭包索引及推断缓存后结果相同。
- [包加载回归](../../src/semantic/diagnostics/tests/file_structure_package.rs#L440)用合成包图复现旧磁盘位置与新重复声明重合的情况。即使另有函数体解析错误，两个阶段均过滤旧解析错误，保留两条独立的依赖错误。
- [真实 stdio 测试](../../tests/file_structure_package_diagnostics.rs)覆盖 Pull、Push，已保存文件、未落盘草稿，以及 LF 原例、CRLF 加 `/*🙂*/` 共 8 种组合。打开、修复、撤销均为 `1 → 0 → 1`，带前缀时范围为 `[2:7, 2:18)`。Pull 重查返回 `unchanged`，关闭后磁盘文件恢复 1 条、草稿清空。Push 逐版本核对，关闭时清空。[同版本替换](../../src/scheduler/tests/diagnostic_protocol.rs#L580)与[旧版本丢弃](../../src/scheduler/tests/diagnostic_protocol.rs#L771)由调度协议测试覆盖。

### 验证结果

两轮验证均使用基线 `cf2e9e4` 和 Go 1.24.3（`windows/amd64`，`CGO_ENABLED=1`）。两次均依次执行上方 14 条命令，评审修订后增跑第 15 条，全部退出 0。各测试过滤器覆盖范围有交集，按命令分别记录。

| 顺序 | 命令 | 12 月 17 日首轮 | 12 月 18 日修订后 |
| --- | --- | --- | --- |
| 1 | `cargo check -p rs-gopls` | 通过 | 通过 |
| 2 | `cargo test -p rs-gopls semantic::diagnostics::tests::file_structure_package` | 11 通过 | 13 通过 |
| 3 | `cargo test -p rs-gopls semantic::diagnostics::` | 109 通过，1 忽略 | 111 通过，1 忽略 |
| 4 | `cargo test -p rs-gopls semantic::index::declaration_summary::tests::` | 4 通过 | 4 通过 |
| 5 | `cargo test -p rs-gopls semantic::completion::tests::` | 77 通过，2 忽略 | 77 通过，2 忽略 |
| 6 | `cargo test -p rs-gopls scheduler::tests::diagnostic_protocol` | 14 通过 | 14 通过 |
| 7 | `cargo test -p rs-gopls scheduler::diagnostics::tests::` | 30 通过 | 30 通过 |
| 8 | `cargo test -p rs-gopls --test file_structure_package_diagnostics` | 2 通过 | 2 通过 |
| 9 | `cargo test -p rs-gopls --test expression_type_diagnostics` | 4 通过 | 4 通过 |
| 10 | `cargo test -p rs-gopls --test multi_value_assignment_and_index_diagnostics` | 2 通过 | 2 通过 |
| 11 | `cargo test -p rs-gopls clean_standard_library_sources_from_the_installed_graph` | 1 通过 | 1 通过 |
| 12 | `cargo test -p rs-gopls real_workspace_matches_every_diagnostics_fixture` | 1 通过 | 1 通过 |
| 13 | `cargo fmt --check` | 通过 | 通过 |
| 14 | `git diff --check` | 通过 | 通过 |
| 15 | `cargo test -p rs-gopls semantic::shared_disk::` | 未执行 | 102 通过，含 40 项 `persistent` 测试 |

按夹具工作区 `go list -e -deps -test` 的 `GoFiles` 和 `CgoFiles` 核对生产包文件数。`errors` 3、`io` 3、`strings` 8、`fmt` 5、`bytes` 4、`bufio` 2、`strconv` 14、`slices` 5、`reflect` 11、`sync` 11，合计 66 个文件，标准库测试共 0 条诊断。11 个公开夹具全部符合原断言。忽略项均为既有性能测试。Git 只提示工作副本换行符转换，未报告空白错误。

### 独立评审修订（2026-12-18）

首轮独立评审结论为 Request Changes。修复前用回归测试复现以下前三项问题，第四项补足 Stage 2 的语义断言。

1. **旧磁盘错误回流（High 1）。** [中间态测试](../../src/semantic/diagnostics/tests/file_structure_package.rs#L440)只删除第二个包声明，保留 `func f() { var x = }`。预览与完整分析均保留函数体错误及两条独立依赖错误，均不再显示旧的 `expected identifier, found 123`。[既有工作线程测试](../../src/semantic/diagnostics/worker.rs#L753)的模拟位置改为实际右括号所在的 `3:20`，核对当前位置匹配时仍保留加载错误，修复后再在另一函数引入错误不会使旧报告回流。
2. **相邻范围（Medium 1）。** [相邻位置测试](../../src/semantic/diagnostics/tests/file_structure_package.rs#L504)将磁盘上的 `package 123` 替换为草稿 `package _@`。两阶段均只报 `_` 与 `@` 的两条语法错误。`[0:8, 0:9)` 与 `[0:9, 0:10)` 不相交。零宽位置按[现有半开范围测试](../../src/semantic/diagnostics/model.rs#L600)核对起点、内部、排除的终点及同点。
3. **持久化包名（Medium 2）。** [解码测试](../../src/semantic/shared_disk/persistent/codec/tests.rs#L222)覆盖注释、非法标识符、关键字、包名与大纲不一致及合法 Unicode 包名。[重启测试](../../src/semantic/shared_disk/persistent/codec/tests.rs#L261)先确认实际写入包含 `/*comment*/` 包名的记录，再重建缓存实例。首次读取拒绝该记录，从源码解析并写回 `main`。再次重启可直接读取正确包名。
4. **损坏函数恢复（Low 1）。** [组合测试](../../src/semantic/diagnostics/tests/file_structure_package.rs#L277)使用匹配的 `main` 工作区。重复声明和损坏函数体各报一条语法错误。完整分析只额外报告 `missing` 的 `name.unresolved`，正常的 `f()` 调用无级联错误。

### 最终独立复审与完成（2026-12-18）

独立复审结论为 **Approve**。首轮评审提出的 4 项修订均已落实，13 项验收标准全部通过，修订后的 15 条验证命令均成功执行。本计划于 2026-12-18 完成。

本次核对了 GoLand 插件无头实测结果和真实 stdio LSP 诊断。未启动完整 GoLand 桌面 GUI，零宽位置的绘制和相邻下划线的合并效果尚未验证。公开夹具、诊断基线和共享推断缓存均未修改。

**后续增量候选**

- 同目录跨文件的多包冲突，需考虑包图、构建标签和 `_test` 变体。
- 合法包头之后的非法顶层语句（Low 2），如 `package main\nx := 1`。
