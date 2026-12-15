# 表达式类型诊断与未保存测试文件支持

| 项目 | 内容 |
| --- | --- |
| 状态 | 已完成 |
| 创建日期 | 2026-12-15 |
| 用户确认 | 已确认（2026-12-16；沿用默认约定：新增 type.invalid_operation 且范围锚定操作符 token，仅新增独立 Rust 测试、不修改公开夹具与 GoLand 基准） |
| 更新日期 | 2026-12-16 |
| 完成日期 | 2026-12-16 |

## 目标与范围

用户反馈“测试时有时没有提示错误”。在函数内输入 `var f float32 = 1; var i = 10; var r int; r = i * (10 - f); println(r)`，编辑器应只标记乘号。`1` 可赋给 `float32`，`10 - f` 的结果是 `float32`，而变量 `i` 已取得默认类型 `int`。两种有类型的数值不能直接相乘。修复以下两个独立原因。

1. **表达式类型推导与运算符检查缺失，导致确定性漏报。** 在语义诊断层检查操作数并推导结果类型，覆盖二元算术 `+ - * / %`、位运算 `& | ^ &^`、移位 `<< >>`、逻辑 `&& ||`、比较 `== != < <= > >=`，一元 `+ - ^ !` 与既有 `& * <-`，以及括号表达式和复合赋值 `+= -= *= /= %= &= |= ^= &^= <<= >>=`。操作数保留无类型种类、常量属性、依赖上下文的移位及未知或失效状态。非法子表达式只在错误源头报告一次。
2. **新建且未保存的 `_test.go` 无法归属包，导致整文件语义漏报。** 支持已有测试包和目录中首次新建的内部测试 `package foo`、外部测试 `package foo_test`。按包变体隔离声明、诊断输入和缓存，保持生产文件的可见符号与报告稳定。继续排除隐藏文件、含构建标签的草稿、cgo 草稿和受平台后缀限制的草稿，先剥离文件名末尾的 `_test` 再检查平台后缀。

### 变更边界与非目标

- **以零误报为底线。** 未知类型、未明确的泛型约束、未求值的包级或跨包无类型常量（如 `math.Pi`）保留不确定性。接口与具体类型、`nil`、非常量移位及其非常量左操作数按各自规则处理，证据不足时跳过相关判断，继续检查独立子表达式。
- 本轮不实现全量任意精度常量求值和溢出检查。`var b uint8 = 256`、`var n int = 1.5` 留待后续增量，避免误报 `var n int = 1.0` 等合法写法。
- 操作数模型封装在诊断分析层。必要时仅提取轻量公共辅助函数，保持 `src/semantic/resolver.rs` 共享 `inference_memo` 不含预期类型的缓存契约，保护泛型推导和 Hover。
- 新增独立 Rust 合成单元测试与集成测试。保持[公开类型夹具](../../tools/fixtures/diagnostics/semantic_errors/types.go)、查询清单、GoLand 采集结果和[诊断基线](../goland-diagnostics-baseline.md)不变。

### 已确认事项（2026-12-16）

1. 新增独立 Rust 测试，保留公开夹具和 GoLand 基线。
2. 运算本身非法时新增 `type.invalid_operation`，范围仅覆盖操作符 token（含复合赋值的整个 token）。

## 验收标准

### 表达式与错误定位

- [x] 同一复现在已有 `.go`、已有 `_test.go`、未保存新 `.go`、未保存新 `_test.go` 四类文件中，打开、重复查询和修复后回退均稳定得到 1 条 `type.invalid_operation`，范围仅为 `*`，消息指出 `int` 与 `float32` 不匹配。外层 `r = ...` 无重复 `type.mismatch`。
- [x] `var f float32 = 1`、`10 - f`（结果为 `float32`）、`r = i * (10 - int(f))`、`f += 1`、`f += math.Pi`、`var n int = 1.0`、合法常量、类型别名和泛型表达式均为 0 诊断。
- [x] 对 `type MyBool bool` 和整数变量 `n`，`MyBool(true) && true`、`var b MyBool = (i == 10)`、`var u uint64 = 1 << n`、`var x float32 = 1 << 3`、`var a any; _ = a == 1; _ = a == nil` 均为 0 诊断。
- [x] `r = 10 - f`、`r = -f` 各在完整右值报 1 条 `type.mismatch`。`r += f` 在 `+=` 报 1 条 `type.invalid_operation`。合法运算结果用于非布尔条件时沿用 `type.condition_not_bool`。
- [x] `_ = i * (10 - f)`、`z := i * (10 - f)`（随后读取 `z`）、`println(i * (10 - f))` 各只标记 `*`。`f % 2`、`!i`、`"a" - "b"`、`MyBool(true) && bool(true)`、`var x float32 = 1 << n`、`nil == nil`、`i == f` 各在相应操作符报 1 条 `type.invalid_operation`，外层无级联诊断。
- [x] 运算符各类合法与非法样例、嵌套括号、赋值、传参和返回值均按预期检查。含非 BMP 字符和 CRLF 的用例在 Pull 与 Push 中得到相同的 UTF-16 范围。

### 草稿归属与协议回归

- [x] 同目录有测试变体和首次创建测试文件两种条件下，未落盘的 `package foo` 与 `package foo_test` 均能报告类型错误。内部测试能访问生产包私有声明，外部测试仅通过导入访问被测包导出声明。两类测试的同包草稿各自可见。
- [x] 打开、编辑、切换包名、关闭和重开测试草稿后，生产包符号、诊断和生产报告 `result_id` 保持不变。普通草稿仍对生产包和内部测试可见。保存并重载包图后无重复声明或过期诊断。
- [x] 在本机 Windows 上，`foo_linux_test.go`、`foo_linux_amd64_test.go` 仍被排除。隐藏文件、构建标签和 `import "C"` 的保护不回退。
- [x] `clean_standard_library_sources_from_the_installed_graph` 的 10 个标准库包全部为 0 诊断。`real_workspace_matches_every_diagnostics_fixture` 的 11 个公开夹具全部符合既有预期，诊断、调度和协议测试全部通过。
- [x] 真实 stdio LSP 的四类文件分别通过 Pull 与 Push 回归。包图就绪后得到完整语义报告，修复后清空，回退后恢复，关闭后无残留。Pull 无重复推送，Push 无过期版本覆盖。

## 实现依据

### 1. Go 语言规范与本机实现

本机 `go version` 为 `go1.24.3 windows/amd64`。以下 Go 源码路径相对 `go env GOROOT`，以 Go 1.24.3 的实现及随附测试核对规范。

- **运算与常量。** [运算符](https://go.dev/ref/spec#Operators)、[常量表达式](https://go.dev/ref/spec#Constant_expressions)和[可表示性](https://go.dev/ref/spec#Representability)规定，除移位与比较外，有类型操作数须具备相同类型身份。单侧无类型常量按另一侧类型转换，两个无类型数值按整数、rune、浮点、复数的顺序提升。变量取得默认类型后不再沿用初始化值的无类型属性。`+` 允许字符串连接，`%` 和位运算要求整数。一元 `+ -` 要求数值，`^` 要求整数，`!` 要求布尔。参见 `src/go/types/expr.go:65-69,129-206,734-805,847-894`。
- **逻辑与比较。** [逻辑运算](https://go.dev/ref/spec#Logical_operators)保留布尔操作数的类型，`MyBool` 与 `bool` 是不同的定义类型。[比较](https://go.dev/ref/spec#Comparison_operators)产生无类型布尔值，操作数至少存在一个可赋值方向。相等比较还需可比较，排序比较要求有序。具体类型与接口相等比较要求具体类型可比较且实现该接口。切片、映射、函数可与 `nil` 比较，`nil == nil` 非法。参见 `src/go/types/expr.go:452-546`、`src/go/types/operand.go:312-369`。
- **移位。** [移位规则](https://go.dev/ref/spec#Operators)要求右侧为整数类型或可由 `uint` 表示的无类型常量。非常量移位中，左侧若为无类型常量，先按用左侧替换整个移位表达式时的上下文确定类型，最终须为整数。`1 << n` 默认得到 `int`，赋给 `uint64` 合法，赋给 `float32` 非法。常量移位 `1 << 3` 的结果可赋给 `float32`。参见 `src/go/types/expr.go:285-337,591-728`、`src/internal/types/testdata/check/shifts.go:73-103`。
- **复合赋值与错误抑制。** [赋值规则](https://go.dev/ref/spec#Assignments)将 `x op= y` 按 `x = x op (y)` 检查，左侧只求值一次，两侧各为单值。操作数失效时终止依赖该结果的检查。参见 `src/go/types/stmt.go:528-545`、`src/go/types/expr.go:753-780`、`src/go/types/assignments.go:24-30`。
- **测试包与平台。** `src/cmd/go/internal/load/test.go:176-187,225-240` 表明 `go list -test` 不保证目录中已有内外测试变体。`src/go/build/build.go:2007-2016,2036-2051` 先去掉最后的 `test` 段，再匹配 GOOS、GOARCH 或组合后缀。

### 2. LSP 3.17 与编辑器可见行为

- 按 [Diagnostic](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#diagnostic) 和 [Position](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#position) 保持 `source = rs-gopls`、严重性 Error 和 UTF-16 起止位置，终点不含在范围内。项目使用字符串诊断码。新增 `type.invalid_operation` 标记非法运算符，合法结果与目标不兼容沿用 `type.mismatch`，合法结果作非布尔条件沿用 `type.condition_not_bool`。
- 保持现有 Stage 1 快速预览 → Stage 2 完整语义诊断。包图尚未就绪时允许按客户端能力提供预览，图就绪后须补齐语义结果。按 [Pull](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_pullDiagnostics) 和 [Push](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_publishDiagnostics) 核对刷新、替换和清空，遵循[现有协议测试](../../src/scheduler/tests/diagnostic_protocol.rs)的能力协商。
- **编辑器对照。** 记录实际编辑器及版本、Go SDK 和服务端修订。在四类文件中打开原例、将 `f` 改为 `int(f)`、撤销并关闭，核对问题列表和下划线的数量、位置、消息与清除时机。记录实际差异，不改写已有 GoLand 采集结果。

### 3. 可复现合成用例

在独立的 `go 1.24` 模块中保留 `base.go`（`package foo`），每次仅放入一个目标文件。外部测试将首行替换为 `package foo_test`。下例使用四个空格缩进，按 LSP 零基坐标，`*` 的范围为 `[6:10, 6:11)`。

```go
package foo

func reproduce() {
    var f float32 = 1
    var i = 10
    var r int
    r = i * (10 - f)
    println(r)
}
```

- 逐条替换运算语句，覆盖验收列表中的合法与非法表达式。按需增加 `type MyBool bool`、`var n uint`、`import "math"`，按需移除或读取无关局部变量，避免未使用诊断干扰计数。
- 增补 `const c = 10`、`const C = 10`、`const t = int32(10)`、`type A = int`、`type MyInt int`，对比 `f + c`、`f + C`、`f + t`、`A(1) + i` 和 `MyInt(1) + i`。以 `func add[T ~int | ~float32](x, y T) T { return x + y }` 覆盖合法泛型运算。用 `var p *int = &i`、`_ = *p`、`_ = <-ch`（`ch` 为可接收通道）核对已有一元行为。
- 将运算分别置于条件、实参、返回值和嵌套表达式中。加入 `/*🙂*/` 前缀、不同换行符、未解析标识符与残缺表达式，核对准确范围和错误抑制。

### 4. Rust 模块、实现取舍与风险

- **诊断入口。** `src/semantic/diagnostics/model.rs` 增加诊断码与序列化映射。`src/semantic/diagnostics/mod.rs`、`src/semantic/diagnostics/types.rs` 在 Stage 2 遍历中独立检查一元、二元表达式，补齐 `check_assignment` 对复合赋值的分支。推导与报错分离，保证 `_ = ...`、新 `:=`、无显式类型的声明和内建函数实参均能触发检查。继续复用 `declarations.rs` 的常量重赋值检查。
- **操作数模型。** 在 `Analysis` 内区分已知类型、无类型种类、待定移位、未知和已失效，另记是否为常量。括号透明传递，保留显式转换和定义类型身份。复用 `resolve_alias` 判断身份，按 `underlying_type` 细分整数、浮点、复数等运算能力。`Shape::Numeric` 不能直接判断整数运算，`distinct_types` 未证明不同也不能证明相同。局部常量结合绑定与初始化式判断，无法确定的跨文件常量保守处理。
- **缓存与上下文。** `src/semantic/inference_memo.rs` 的表达式键不含预期类型。仅在诊断层结合赋值、调用、返回和外层运算确定移位类型，避免把默认化结果写入共享缓存。保留深度上限、取消检查及语法恢复保护。`src/semantic/hover/values.rs` 的数值提升顺序可参考，显示字符串不能用作类型身份。
- **草稿归属。** `src/semantic/index.rs`、`src/semantic/snapshot.rs`、`src/workspace.rs` 优先沿用包图中的文件归属。对符合条件的新测试草稿，按目录、包名、构建组和被测包选择唯一测试变体。首次无变体时构造隔离的诊断视图，内部测试以生产文件为基础追加同包测试草稿，外部测试使用独立包身份、声明集合和导入上下文。保留含测试包图的就绪检查，归属有歧义时不猜测。
- **可见性与失效。** 当前 `draft_files` 按目录和包名分组，内部测试与生产包会共用键。统一 `src/semantic/diagnostics/declarations.rs` 的 Stage 1 摘要、Stage 2 声明收集、`src/semantic/diagnostics/inputs.rs` 的输入指纹和 `src/semantic/index.rs` 的文件选择。核对 `src/semantic.rs`、`src/semantic/diagnostics/cache.rs`、`src/semantic/shared_disk/package_views.rs` 和 `src/semantic/references/candidates.rs` 的草稿变更与缓存失效，防止测试声明进入生产索引或改变生产报告。

### 5. 验证要点

- [历史基线](../goland-diagnostics-baseline.md)的 57 个标准库文件来自 Go 1.26.3。本机 Go 1.24.3 实际入选 66 个文件，各包数量见完成记录。
- 检查新增推导是否暴露泛型约束、常量继承、嵌套移位、接口比较或 `nil` 的边界误报。核对首次测试草稿缺少现成测试变体时的导入解析、包图切换和缓存复用。

## 实施步骤

1. **固定复现与基线。** 确认计划后，建立独立合成用例、四类文件及内外测试包场景。记录修复前的漏报、生产报告标识和标准库实际文件数，区分运算检查缺失与包归属缺失。
2. **实现诊断层操作数推导。** 接入常量、括号、一元与二元结果推导和移位上下文。用单元测试验证 `10 - f`、定义类型、无类型布尔值、未知和失效状态，核对共享缓存契约不变。
3. **接入运算检查与报告。** 注册 `type.invalid_operation`，覆盖独立表达式、复合赋值和各类外层上下文。逐例断言码、消息、UTF-16 范围、单条报错和合法样例零诊断。
4. **隔离测试草稿与包视图。** 贯通首次和已有测试变体的归属、声明、索引、输入指纹与失效路径。验证内外测试可见性、平台过滤、关闭重开、保存重载和生产 `result_id` 稳定性。
5. **完成真实协议与回归验证。** 运行下列检查和四类文件的 Pull、Push 集成测试，对照编辑器可见结果。记录实际结果、差异和遗留项，按验收结果更新本计划。

## 验证计划

### Rust 检查与回归

沿用环境配置的 Cargo 产物目录和项目默认工具链、profile、features、target。每轮代码改动先检查受影响包，再运行对应测试。最后一项为本计划新增的独立[集成测试](../../tests/expression_type_diagnostics.rs)。

```powershell
cargo check -p rs-gopls
cargo test -p rs-gopls semantic::diagnostics::
cargo test -p rs-gopls clean_standard_library_sources_from_the_installed_graph
cargo test -p rs-gopls real_workspace_matches_every_diagnostics_fixture
cargo test -p rs-gopls scheduler::tests::diagnostic_protocol
cargo test -p rs-gopls scheduler
cargo test -p rs-gopls protocol
cargo test -p rs-gopls test_variants_and_new_draft_paths_have_distinct_complete_candidates
cargo test -p rs-gopls ordinary_in_package_tests_and_external_tests_have_distinct_package_scopes
cargo test -p rs-gopls reference_scope_follows_draft_build_constraints_and_test_graph_membership
cargo test -p rs-gopls package_index
cargo test -p rs-gopls completion::tests
cargo test -p rs-gopls workspace::drafts::
cargo test -p rs-gopls semantic::references::tests::
cargo test -p rs-gopls resolver
cargo test -p rs-gopls hover
cargo test -p rs-gopls --test expression_type_diagnostics
cargo fmt --check
git diff --check
```

按[标准库测试](../../src/semantic/diagnostics/tests.rs#L986)逐文件检查 `errors`、`io`、`strings`、`fmt`、`bytes`、`bufio`、`strconv`、`slices`、`reflect`、`sync`，所有诊断合计为 0。按[公开夹具测试](../../src/semantic/diagnostics/tests.rs#L69)核对 11 项的诊断码、范围和数量，`clean.go`、`clean_test.go` 均为 0 诊断。确认每条过滤命令命中目标测试，所有目标测试通过。

### 真实 stdio LSP 矩阵

集成测试通过 `CARGO_BIN_EXE_rs-gopls` 启动实际服务进程，参照[现有 stdio 检查](../../tools/workspace_checks/diagnostics.py)分别初始化 Pull 和仅 Push 客户端。每格独立运行原例、修复和撤销，以当前版本的完整报告计数。

| 文件场景 | 准备条件 | Pull | Push |
| --- | --- | --- | --- |
| 已有 `.go` | `sample.go` 已在生产包图 | 1 → 0 → 1 | 1 → 0 → 1 |
| 已有 `_test.go` | `sample_test.go` 已落盘，内外测试分别验证 | 1 → 0 → 1 | 1 → 0 → 1 |
| 未保存新 `.go` | `draft.go` 仅发送 `didOpen`，磁盘无该文件 | 1 → 0 → 1 | 1 → 0 → 1 |
| 未保存新 `_test.go` | `draft_test.go` 仅发送 `didOpen`，分别覆盖已有与首次创建的内外测试包 | 1 → 0 → 1 | 1 → 0 → 1 |

- **Pull。** `textDocument/diagnostic` 返回的完整报告须包含正确 `resultId`。携带相同 `previousResultId` 重查得到 `unchanged`，修复后用旧标识重查得到空的完整报告。支持刷新时核对预览到完整报告的切换，客户端不接收重复 `publishDiagnostics`。
- **Push。** 观察 `textDocument/publishDiagnostics`，核对 URI、版本、诊断码和范围。允许按能力协商替换同版本预览，旧版本结果不能覆盖新版本。`didClose` 后收到空数组清理。
- **隔离。** 先拉取生产文件报告，再打开、改写、关闭测试草稿。复查生产文件仍为 `unchanged`，符号集合一致，测试草稿中的错误不出现在生产文件中。

## 完成记录

### 最终交付（2026-12-16）

基于 `ab3f51e` 的工作区，rs-gopls 0.1.1，Go 1.24.3 windows/amd64。以下项目均已验收。公开夹具、查询清单、GoLand 采集结果和基线未改动。

| 交付内容 | 文件与结果 |
| --- | --- |
| 表达式检查 | [操作数与运算符](../../src/semantic/diagnostics/types/operations.rs)、`diagnostics/{mod,types,model}.rs` 和 [合成测试](../../src/semantic/diagnostics/tests/operations.rs) 覆盖类型推导、结果上下文及错误抑制。共享 `inference_memo` 契约保持不变。 |
| 测试包与草稿 | [工作区变体](../../src/workspace/drafts.rs)、[索引](../../src/semantic/index.rs)、声明、缓存、引用候选和补全按包 ID 选择文件。缺少测试变体时按需建立隔离视图。[草稿测试](../../src/semantic/diagnostics/tests/drafts.rs) 覆盖已有与首次创建的内外测试、变更失效和保存重载。 |
| LSP 交付 | [调度器](../../src/scheduler/diagnostics.rs) 修复关闭草稿后重拉的文件缺失错误。[真实 stdio 测试](../../tests/expression_type_diagnostics.rs) 通过 `CARGO_BIN_EXE_rs-gopls` 启动二进制，覆盖矩阵、预览替换和生产隔离。 |

#### 最终验证命令

`cargo check -p rs-gopls`、`cargo fmt --check`、`git diff --check` 通过。Git 提示部分文件以后会转换为 CRLF。下表各项前缀均为 `cargo test -p rs-gopls`，逐条命中目标，全部 0 失败。过滤器有重叠，不累加。忽略项是原有的 1 项诊断计时和 2 项补全性能测试。

| 参数 | 通过 | 忽略 |
| --- | ---: | ---: |
| `semantic::diagnostics::` | 76 | 1 |
| `clean_standard_library_sources_from_the_installed_graph` | 1 | 0 |
| `real_workspace_matches_every_diagnostics_fixture` | 1 | 0 |
| `scheduler::tests::diagnostic_protocol` | 14 | 0 |
| `scheduler` | 118 | 0 |
| `protocol` | 14 | 0 |
| `test_variants_and_new_draft_paths_have_distinct_complete_candidates` | 1 | 0 |
| `ordinary_in_package_tests_and_external_tests_have_distinct_package_scopes` | 1 | 0 |
| `reference_scope_follows_draft_build_constraints_and_test_graph_membership` | 1 | 0 |
| `package_index` | 13 | 0 |
| `completion::tests` | 59 | 2 |
| `workspace::drafts::` | 2 | 0 |
| `semantic::references::tests::` | 24 | 0 |
| `resolver` | 12 | 0 |
| `hover` | 12 | 0 |
| `--test expression_type_diagnostics` | 4 | 0 |

- **标准库。** 本机 SDK 的 10 个生产包共 66 个文件，逐文件分析合计 0 诊断。按包复核为 `errors` 3、`io` 3、`strings` 8、`fmt` 5、`bytes` 4、`bufio` 2、`strconv` 14、`slices` 5、`reflect` 11、`sync` 11。该样本不含标准库测试文件。
- **公开夹具。** 11/11 的诊断码、范围和数量符合原断言。按既有测试排除附带的 `package.load` 后，`clean.go`、`clean_test.go` 各 0 条，`missing_paren.go`、`missing_expression.go`、`imports.go`、`invalid.go`、`self.go` 各 1 条，`names.go`、`declarations.go` 各 4 条，`calls.go` 3 条，`types.go` 5 条。两份 clean 文件连同包加载诊断在内均为空。

#### 真实 stdio 与编辑器结果

| 已验证场景 | 子场景数 | Pull 打开、修复、撤销 | Push 打开、修复、撤销 |
| --- | ---: | --- | --- |
| 已落盘 `sample.go`，含 `/*🙂*/` 和 CRLF | 1 | 1 → 0 → 1 | 1 → 0 → 1 |
| 已落盘 `sample_test.go`，内、外测试 | 2 | 均为 1 → 0 → 1 | 均为 1 → 0 → 1 |
| 未落盘 `draft.go` | 1 | 1 → 0 → 1 | 1 → 0 → 1 |
| 未落盘 `draft_test.go`，已有测试变体或首次创建，各含内、外测试 | 4 | 均为 1 → 0 → 1 | 均为 1 → 0 → 1 |

16 个组合均使用独立模块和进程。唯一错误来自 `rs-gopls`，严重性为 Error，代码为 `type.invalid_operation`。两种方式的 UTF-16 范围一致，普通样例为 `[6:10, 6:11)`，在同一行加上 `/*🙂*/ ` 且使用 CRLF 后为 `[6:17, 6:18)`。

- **Pull。** 客户端同时声明推送能力，全程没有收到 `publishDiagnostics`。每次完整报告都有非空 `resultId`，用该标识重查得到 `unchanged`。修复后用旧标识收到空的完整报告，撤销后重新得到单条错误。暂停真实 `go list` 时先收到空预览，释放后收到 `workspace/diagnostic/refresh`，同版本重拉得到语义错误。
- **Push。** 核对 URI 和版本 1、2、3。图就绪后同版本语义结果替换预览。修复时补发旧版本编辑，版本 2 仍为空。通过空上下文的 quickfix 请求等待语义分析完成后再撤销。关闭后收到无版本的空数组。
- **生产隔离。** 先取得 `base.go` 的完整空报告，再分别打开、编辑和关闭未保存的内外测试草稿。每一步用原标识重拉均为 `unchanged`，`Pro` 前缀下的 `Production` 仍在，测试声明及错误均未泄漏。最后重新拉取的完整报告仍为空且标识相同。
- **关闭后的重拉。** VS Code 实测发现丢弃草稿后客户端还会拉取原 URI，原实现返回文件不存在的 `-32603`。独立 stdio 测试先复现，再验证修复。仅在 Pull 目标未打开且读取文件元数据返回 `NotFound` 时返回空报告，标识为 `missing`。同标识重复请求得到 `unchanged`，重新打开可再次诊断。磁盘文件仍按实际内容分析，其他 I/O 错误继续上报。

**编辑器复核。** 使用 VS Code 1.148.0 x64（`661626d0e7`）隔离扩展测试宿主和 `vscode-languageclient`，分别启用 Pull 和仅 Push。每种模式验证落盘普通文件、落盘内外测试、普通草稿及首次创建的内外测试草稿，共 12 组。先显示文档，再启动客户端。为未保存缓冲区关联目标文件路径，客户端将 `untitled:` 与对应的 `file:` URI 双向映射。通过 VS Code 诊断 API 核对问题项及标记范围，12 组均为 1 → 0 → 1。未做界面截图或 GoLand 重采集。

1. 在含 `base.go` 的模块中打开或新建对应文件，输入上方合成示例。外部测试用 `package foo_test`。等待包图就绪，问题列表应仅显示 `Invalid operation: operator * cannot be applied to int and float32`，定位到第 7 行乘号。
2. 将 `10 - f` 改为 `10 - int(f)`，问题项消失。撤销后同一位置恢复 1 条，外层赋值没有重复错误。
3. 丢弃草稿并关闭，诊断清空。关闭标签后 VS Code 可能暂时保留文档模型。测试对仍保留的已落盘文档切换语言模式以触发 Go 的 `didClose`。此时 Push 清空，Pull 客户端重新查询磁盘时仍能看到磁盘上未修复的错误。

#### `export_test.go` 核查与已知差异

- 本机 Go 1.24.3 的合成模块中，`package foo` 在 `export_test.go` 定义 `var X = private`，`package foo_test` 显式导入并访问 `foo.X`，`go test -v .` 的 `TestExport` 通过。`go list -test` 将外部测试的被测包导入指向包含 `export_test.go` 的内部变体。标准库的 [strings/export_test.go](https://go.dev/src/strings/export_test.go) 和 [strings/search_test.go](https://go.dev/src/strings/search_test.go) 也展示了这种用法。
- [原补全测试](../../src/semantic/completion/tests.rs#L815) 排除外部包的未限定内部名及未显式导入时 `p.Int` 的 `Internal` 提议。它本身没有检验显式导入后的选择器。[阶段 2 包图断言](../../src/workspace.rs#L1680) 明确要求保留构建图重映射、源码导入解析到生产包，[草稿断言](../../src/semantic/diagnostics/tests/drafts.rs#L111) 也明确要求 `foo.Internal` 未解析。补跑 `workspace::tests::` 14 项通过，包图断言与草稿断言另各自单跑 1 项通过。
- 按隔离要求保留阶段 2 行为。以上合成模块中的两处 `foo.X` 在真实 Pull 中各报 `name.unresolved`，这是与 Go 的已知兼容差异。未放宽包作用域，未改动原有隔离测试。完整常量求值和溢出检查仍在本轮范围外。无阻塞。

### 阶段 1（Track A，2026-12-16）

| 项目 | 实际结果 |
| --- | --- |
| 交付内容与修订 | 2026-12-16 阶段 1（Track A），基于 `ab3f51e` 的工作区改动。Stage 2 检查一元、二元和复合赋值，在单次分析内按节点缓存操作数，保留待定移位和失效结果。未改共享推导缓存、公开夹具及 GoLand 基线。 |
| 验证命令与测试结果 | `cargo check -p rs-gopls` 通过。按上方 `cargo test -p rs-gopls` 命令逐项执行，`clean_standard_library_sources_from_the_installed_graph` 和 `real_workspace_matches_every_diagnostics_fixture` 各 1 项通过，`semantic::diagnostics::` 71 项通过（含 11 项新增用例），1 项既有计时测试忽略，`resolver` 与 `hover` 各 12 项通过，均为 0 失败。改动的 Rust 文件通过 rustfmt 检查。 |
| Go SDK、标准库文件数与公开夹具结果 | Go 1.24.3 windows/amd64，按测试包图的 `package_files` 实测 `errors` 3、`io` 3、`strings` 8、`fmt` 5、`bytes` 4、`bufio` 2、`strconv` 14、`slices` 5、`reflect` 11、`sync` 11，共 66 个文件，改动前后均为 0 诊断。11 个公开夹具全部符合原预期。 |
| stdio 矩阵、编辑器版本与可见结果 | 阶段 1 验证了语义层。修复前混合乘法复现为 0 条，修复后已有 `.go` 原例重复查询、修复、撤销分别为 1、0、1 条，乘号范围为 `[6:10, 6:11)`。独立 CRLF 与非 BMP 用例为 `[5:17, 5:18)`。四类文件、真实 Pull/Push 和编辑器对照待后续阶段验证。 |
| 遗留项与差异 | 命名泛型约束一度被当作具体接口而误报，已保留类型参数身份并通过回归。无可靠初始化式的包级或跨包常量、不能判定常量性的移位计数及不明确的泛型约束保守跳过。完整常量求值和溢出检查仍在范围外。未保存测试草稿的包归属留至阶段 2。 |
| 阻塞原因与恢复条件（如有） | 阶段 1 无阻塞，转入阶段 2。 |

### 阶段 2（Track B，2026-12-16）

- **修复前复现。** 新增的 [草稿语义测试](../../src/semantic/diagnostics/tests/drafts.rs) 确认首次创建的内部测试草稿返回了完整但为空的 Stage 2 报告。外部测试里的 5 处错误名称访问也全部漏报。
- **包归属。** 测试图就绪后按目录、构建组、包名和被测包 ID 选择唯一变体。有歧义时不选。缺少对应变体时，在当前包图中按需创建独立视图。内部测试沿用生产文件和私有名称归属，外部测试使用独立包名和导入上下文。保留 Go 构建图的原始导入边，外部测试从源码导入被测包时查询生产声明。
- **隔离。** 草稿按所属包 ID 分组，内部测试额外读取生产草稿。Stage 1 摘要、Stage 2 声明、输入指纹和索引共用同一文件选择。引用候选按实际归属验证。编辑、切换内外包名、关闭、重开和首次保存重载均通过，生产报告及其 `result_id` 稳定。Windows 测试覆盖平台后缀、隐藏文件、两类构建标签与 cgo。
- **语义结果。** 使用 Go 1.24.3 windows/amd64 的真实包图，已有和首次创建两种场景中的内外测试草稿均在打开、修复、回退时得到 1 → 0 → 1 条诊断，重复查询一致。唯一错误为 `type.invalid_operation`，范围只覆盖 `*`，消息包含 `int` 与 `float32`。
- **验证。** `cargo check -p rs-gopls` 和所改 Rust 文件的 rustfmt 检查通过。按上方 `cargo test -p rs-gopls` 过滤执行，`semantic::diagnostics::` 76 项通过、1 项既有计时测试忽略，`scheduler::tests::diagnostic_protocol` 14 项通过，`package_index` 13 项通过，`completion::tests` 59 项通过、2 项既有性能测试忽略，`semantic::references::tests::` 24 项通过，`workspace::drafts::` 2 项通过。标准库、公开夹具和 3 条既有隔离测试各自单独命中 1 项并通过。10 个标准库包合计 0 诊断，11 个公开夹具符合预期。
- **补充回归。** `workspace::tests::` 14 项通过，`resolver` 与 `hover` 各 12 项通过。测试图升级、过期索引发布拦截和后台分批索引测试也分别单跑通过。各过滤器存在重叠，未合计用例数。
- **交接。** 阶段 2 无阻塞。真实 stdio Pull/Push 矩阵、调度与协议回归以及编辑器对照已在阶段 3 完成，结果见上方最终交付。
