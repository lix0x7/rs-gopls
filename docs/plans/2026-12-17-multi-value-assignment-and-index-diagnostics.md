# 多返回值赋值与索引表达式语义诊断

| 项目 | 内容 |
| --- | --- |
| 状态 | 已完成 |
| 创建日期 | 2026-12-17 |
| 用户确认 | 已确认（2026-12-17；采用默认方案 A 对齐 GoLand 2026.3.0.1 及 5 个拟新增诊断码、英文文案与高亮范围，保持公开夹具与基线不变） |
| 更新日期 | 2026-12-17 |
| 完成日期 | 2026-12-17 |

## 目标与范围

用户在函数内用一个变量接收两个返回值，又对该变量执行索引赋值。工作区基线 `48d7df8` 对下列代码报告 **0 条诊断**。修复后按方案 A 报告 **3 条 Error**，分别指向赋值语句、索引容器和完整左值。

```go
package p

func f() {
	a := ReturnTwo()
	_ = a
	a[0] = 1
}

func ReturnTwo() (uint32, uint32) {
	return 0, 0
}
```

1. **赋值与声明数量。** 修复 [check_assignment](../../src/semantic/diagnostics/types.rs#L1218) 对无显式类型的 `var`、单个新变量的 `:=` 和左右数量不等时的静默早退。扩展 `supplied`，在双左值、单右值的赋值或初始化中识别带括号的 comma-ok 形式。保留未知结果的跳过逻辑，已知零返回值的调用单独报错。
2. **单值上下文。** 检查运算、索引操作数、混合实参及多表达式右值中出现的多值或无值调用。保留 `Resolver` 按 `result_index` 取值的能力，保护合法多值绑定、Hover 和补全。
3. **索引表达式。** 在 Stage 2 独立检查 `index_expression`，区分 `F[T]`、`Box[T]` 实例化与普通索引。补齐字符串索引结果 `byte`（`uint8`），拒绝确定不可索引的类型，复用 `type.mismatch` 检查 map 键。
4. **左值可写性。** 对索引赋值分别判断容器能否索引、结果能否写入。允许对 map 索引和可寻址元素赋值。字符串索引、不可寻址的数组元素，以及类型集中含字符串的类型参数的索引均不可写。

### 变更边界与非目标

- **以零误报为底线。** 对未知类型、未解析符号、`import "C"` 相关的不确定信息和证据不足的复杂泛型约束，跳过依赖这些信息的判断。保留已有名称诊断，继续检查独立子表达式。
- 常量越界和负索引（如长度为 1 的数组 `arr[1]`、`s[-1]`）留待后续结合常量求值及 GoLand 的 Weak Warning 级别设计。本轮不全面检查 `slice_expression`。
- 保持[共享推断缓存](../../src/semantic/inference_memo.rs)的键和语义不变。新增独立 Rust 单元测试与回归测试，保持[公开夹具及查询清单](../../tools/fixtures/diagnostics/)、GoLand 采集结果和[诊断基线](../goland-diagnostics-baseline.md)不变。

### 已确认事项（2026-12-17）

**1. 错误恢复与原例诊断数量。** 用户确认采用方案 A，复现 GoLand 2026.3.0.1 对原例的检查结果，保留出错后的类型信息，便于继续编辑。

| 方案 | 数量不匹配后的处理 | 原例的 Error |
| --- | --- | --- |
| A（已采用，GoLand） | `a` 仍按位置取得 `uint32`。容器合法性与左值可写性独立检查，保留重叠范围 | 3 条，见下表前三行 |
| B（重叠去重） | `a` 仍为 `uint32`。同一左值已报容器不可索引时，抑制 `Cannot assign to a[0]`。`s[0] = 'a'` 等可读不可写情况仍报左值错误 | 2 条，见下表前两行 |
| C（Go 1.24.3） | 仅在诊断层将此次声明的新绑定标为失效，抑制依赖它的索引及写入错误。已有变量的类型不变，独立的 `var x uint32; x[0] = 1` 仍报非法索引 | 1 条，见下表第一行 |

**2. 诊断码、文案与范围。** 沿用 `分组.snake_case` 字符串码和 GoLand 英文文案。下表前三行给出方案 A 的原例全文，后两行给出独立用例。均为 Error，保持公开夹具与基线不变。

| 新增诊断码 | 消息示例 | 高亮范围 |
| --- | --- | --- |
| `assignment.count_mismatch` | `Assignment count mismatch: 1 = 2` | 整条 `a := ReturnTwo()`。`=` 也取整条语句，`var` 取 `var_spec`，不含 `var` |
| `type.invalid_index` | `Invalid operation: 'a[0]' (type 'uint32' does not support indexing)` | 仅容器 `a` |
| `assign.not_assignable` | `Cannot assign to a[0]` | 完整左值 `a[0]` |
| `type.multi_value_in_single_context` | `Multiple-value ReturnTwo() (uint32, uint32) in single-value context` | 多值调用 `ReturnTwo()` |
| `type.no_value` | `NoResult() used as a value, but it returns nothing` | 无值调用 `NoResult()` |

## 验收标准

### 赋值、声明与值的数量

- [x] 原例按已确认的方案 A 得到 3 条 Error。逐条核对上表的码、文案和范围，`_ = a` 不引入额外诊断。改成 `a, _ := ReturnTwo()` 后只保留独立的索引写入问题，再改成 `a = 1` 后清空。撤销两次恢复原报告。
- [x] 下列矩阵中每个错误用例恰有 1 条 `assignment.count_mismatch`。括号不改变结果数，空白标识符占一个左值位置。局部及包级 `var`、分组 `var (...)` 均以对应的单个 `var_spec` 为范围。

| 形式 | `1 = 2` | `3 = 2` | 合法，0 条 |
| --- | --- | --- | --- |
| 短声明 | `a := ReturnTwo()`、`a := (ReturnTwo())` | `a, b, c := ReturnTwo()` | `a, b := ReturnTwo()` |
| 普通赋值 | `a = ReturnTwo()`、`_ = ReturnTwo()` | `a, b, c = ReturnTwo()` | `a, _ = ReturnTwo()` |
| 推断类型 | `var a = ReturnTwo()` | `var a, b, c = ReturnTwo()` | `var a, b = ReturnTwo()` |
| 显式类型 | `var a uint32 = ReturnTwo()` | `var a, b, c uint32 = ReturnTwo()` | `var a, b uint32 = ReturnTwo()` |

- [x] `a, b := ReturnOne()`、`a, b := 1` 各报 `2 = 1`，`a := 1, 2` 报 `1 = 2`。已有变量参与的合法短声明仍按对应位置检查类型，保留 `shortvar.no_new_vars`、`type.nil_without_type` 和 `const.reassign`。
- [x] `v, ok := m[k]`、`v, ok := x.(T)`、`v, ok := <-ch` 及其 `=`、`var`、外层多重括号变体均无误报。`v` 取得元素或断言类型，`ok` 默认推断为 `bool`，后续赋给 `int` 能检出不兼容。单左值仍合法，`v, ok := xs[0]`（切片）报 `2 = 1`，三左值不享受豁免。
- [x] `_ = ReturnTwo() + 1`、`_ = ReturnTwo()[0]`、`foo(1, ReturnTwo())`、`a, b := ReturnTwo(), 1` 均在非法多值调用处报 `type.multi_value_in_single_context`，避免再报依赖该调用的数量、运算或索引错误。混合右值的文案差异见实现依据。
- [x] `a := NoResult()`、`var a = NoResult()`、`a = NoResult()` 及无值调用作实参均报 `type.no_value`，不出现 `1 = 0`。独立调用语句 `NoResult()` 合法。`a, b := Missing()` 保留名称错误，无数量或无值误报。
- [x] `foo(ReturnTwo())` 和 `return ReturnTwo()` 在两个结果与目标类型匹配时通过。数量不符沿用 `call.arity`、`return.arity`，数量匹配但类型不符沿用 `type.mismatch`。合法的可变参数转发保持 0 条。

### 索引、写入与回归

- [x] 分别以 `uint32`、struct、channel、`*[]T` 和显式 `T any` 为容器测试读写。`_ = x[0]` 在 `x` 报一次 `type.invalid_index`。`var x uint32; x[0] = 1` 独立检出非法索引，按已确认策略核对左值错误。
- [x] `[]T`、可寻址 `[N]T`、`*[N]T` 和 `map[K]V` 的合法读写均为 0 条。`map[string]int` 的 `m[1]` 在键 `1` 报 `type.mismatch`，`m["k"] = "bad"` 在右值报类型错。允许 `_` 和 map 索引作赋值目标。
- [x] `var b byte = s[0]`、`var u uint8 = s[0]` 合法，`var bad string = s[0]` 报类型错。`s[0] = 'a'` 与 `[2]int{}[0] = 1` 仅在完整左值报 `assign.not_assignable`，两者读取均合法。
- [x] `T ~[]byte | ~string` 允许读为 `byte`，写入报不可赋值。`T ~[]byte` 合法读写。`F[int]`、`Box[int]` 及 `callbacks[i](x)` 各按实际绑定处理。未知、损坏语法、cgo 及无法判定的约束不新增推测性诊断。
- [x] 缓存开启和关闭时完整报告一致，合法多结果绑定、Hover、补全无回退。10 个标准库包合计 0 条，11 个公开夹具与既有断言一致。真实 Pull、Push 的完整报告在打开、修复、撤销和关闭时符合验证计划。

## 实现依据

### 1. Go 规范与 Go 1.24.3 对照

- [Assignments](https://go.dev/ref/spec#Assignments) 要求左右数量匹配。单个多值操作可提供多个结果，表达式列表中的每项各提供一个值。左值须可寻址、为 map 索引或允许使用的空白标识符。
- [Calls](https://go.dev/ref/spec#Calls) 和 [Return statements](https://go.dev/ref/spec#Return_statements) 允许单个多值调用按顺序提供参数或返回值。与其他表达式并列时，每项都须满足单值要求。
- [Type assertions](https://go.dev/ref/spec#Type_assertions)、[Receive operator](https://go.dev/ref/spec#Receive_operator) 和 [Index expressions](https://go.dev/ref/spec#Index_expressions) 规定类型断言、通道接收和 map 读取在特定双值赋值或初始化中提供额外的无类型布尔值。新变量默认取得 `bool`，已有目标按可赋值性判断。
- 数组、数组指针、切片、字符串和 map 支持索引。字符串元素类型为 `byte` 且不可写。类型参数要求类型集中所有成员均支持该索引，元素类型相同。若含 map，则须全为 map 且键类型相同。含字符串时不可写。

Go 1.24.3 的 `go/types` 实测结果如下。原例中的 `a` 被置为 `invalid type`，后续 `a[0] = 1` 的检查受抑制。

| 用例 | Go 1.24.3 结果 |
| --- | --- |
| 原例 | 仅 1 条 `assignment mismatch: 1 variable but ReturnTwo returns 2 values` |
| `var x uint32; x[0] = 1` | `invalid operation: cannot index x (variable of type uint32)` |
| `s[0] = 'a'`，`s` 为字符串 | `cannot assign to s[0] (neither addressable nor a map index expression)` |
| `var a = ReturnTwo()` | `multiple-value ReturnTwo() ... in single-value context`。本计划按 GoLand 的 `var_spec` 数量错误验收 |

### 2. GoLand 2026.3.0.1 对照

对照版本为 `GO-263.7307.354`。以下依据来自 47 组合成用例的 JBR 无头测试及 Go 插件类反编译。原例得到方案 A 列出的三条检查结果。**完整 GoLand GUI 对重叠下划线的合并展示尚未核对**，检查结果数量与界面可见标记数量须分别记录。

- **数量检查。** `GoSpecCheckerUtil.checkAssignmentCountMismatch` 调用 `GoInspectionUtil.getExpressionResultCount`，仅单个 RHS 时展开 `GoTypeList`。`leftCount == 2` 时，`GoExpressionUtil.hasSecondBoolValueWhichCanBeOmitted` 识别去括号后的 map 索引、类型断言和 `<-ch`。`rightCount == -1 || rightCount == 0` 时跳过数量错误。无返回值调用用作值时另报 `... used as a value, but it returns nothing`。
- **数量文案与定位。** 模板为 `Assignment count mismatch: {0} = {1}`。`var` 高亮 `GoVarSpec`，`:=` 和 `=` 高亮整条语句。`_ = ReturnTwo()`、`a := (ReturnTwo())` 均报 `1 = 2`，`a, b := Missing()` 跳过数量检查。
- **错误恢复。** `GoVarOrConstDefinitionImpl.getTypeFromCall` 在数量不匹配时仍取 `GoTypeList[index]`，越界回退第 0 项。实测 `pair() (uint32, string)` 下 `a, b, c := pair()` 得到 `a: uint32, b: string, c: uint32`。当前 Rust 的越界结果为 `None`。后续单独核对该差异，避免用恢复猜测触发无依据的诊断。
- **容器检查。** `GoInvalidIndexOrSliceExpressionInspection` 使用 `GoTypeUtil.isIterableAndIndexed`，消息为 `Invalid operation: '{expr}' (type '{ty}' does not support indexing)`，仅高亮容器。支持 `[]T`、`[N]T`、`*[N]T`、`string`（结果 `byte`/`uint8`）、`map[K]V` 和成员均可索引的合法泛型约束。map 键不兼容报 `Cannot use ... as ...`。拒绝 `*[]T`、标量、struct、channel 和 `T any`。
- **写入检查。** `GoSpecCheckerUtil.canBeOnLeftHandSide` 与 `GoExpressionUtil.isAddressable` 允许 `_`、map 索引和可寻址表达式。否则在完整左值报 `Cannot assign to {lhs}`。字符串索引及 `T ~[]byte | ~string` 的索引可读不可写。
- **单值上下文。** `foo(1, ReturnTwo())` 报 `Multiple-value ReturnTwo() (uint32, uint32) in single-value context`。`a, b := ReturnTwo(), 1` 实测报类型兼容错误，本次实现统一在多值调用处使用 `type.multi_value_in_single_context`。`return ReturnTwo()` 与 `foo(ReturnTwo())` 均展开唯一的调用。

### 3. LSP 3.17 与可复现合成用例

按 [Diagnostic](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#diagnostic) 和 [Position](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#position) 使用 `source = rs-gopls`、字符串码、Error 和零基 UTF-16 半开范围。原例函数体内每行缩进为一个制表符。赋值语句、索引容器和完整左值分别为 `[3:1, 3:17)`、`[5:1, 5:2)`、`[5:1, 5:5)`。保留 Stage 1 预览与 Stage 2 完整报告的现有交付方式，按 [Pull](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_pullDiagnostics) 和 [Push](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_publishDiagnostics) 分别复核。

在独立 `go 1.24` 模块中先原样打开复现代码。矩阵用例保留 `package p` 和 `ReturnTwo`，按需加入以下声明，每次只放入一个目标场景。

```go
func ReturnOne() uint32 { return 1 }
func NoResult() {}
func pair() (uint32, string) { return 0, "" }
func foo(a, b uint32) {}
func forward() (uint32, uint32) { return ReturnTwo() }
func F[T any](x T) T { return x }
type Box[T any] struct{ Value T }

func check(m map[string]int, k string, x any, ch <-chan int, xs []int, s string) {
	v, ok := (m[k])
	_, _ = v, ok
}

func read[T ~[]byte | ~string](x T) byte { return x[0] }
func write[T ~[]byte | ~string](x T) { x[0] = 'a' }
```

`read` 应通过，`write` 仅报左值不可赋值。测试其他场景时移除 `write`。普通赋值按需预先声明 `uint32` 变量，短声明仅预置需复用的名字。读取所有新局部变量，隔离 `var.unused`。用 `_ = F[int]`、`_ = Box[int]{Value: 1}` 和 `func invoke(callbacks []func(int), i, x int) { callbacks[i](x) }` 核对实例化与函数切片索引。

### 4. Rust 实现与取舍

- **按上下文展开。** [函数签名](../../src/symbols.rs#L105)保存各结果。[supplied](../../src/semantic/diagnostics/types.rs#L936) 区分结果数量未知、无返回值、单值和多值，仅对唯一右值展开多返回调用。混合表达式逐项检查。[check_assignment](../../src/semantic/diagnostics/types.rs#L1218) 在类型检查前核对数量，只在双左值、单右值的赋值或初始化中启用 [comma-ok](../../src/semantic/diagnostics/types/indexing.rs#L189)。
- **绑定与恢复。** [initializer_at](../../src/scope.rs#L921) 记录结果序号，[result_of_call](../../src/semantic/resolver.rs#L2382) 按序号取值，原例的 `a` 因而取得首项 `uint32`。局部和包级绑定通过 [is_second_ok_slot](../../src/semantic/resolver.rs#L3328) 识别额外的布尔值，[Hover](../../src/semantic/hover/values.rs#L129) 复用推断结果。失效状态限于本次诊断分析，不把赋值目标或预期类型写入共享缓存。
- **索引与左值。** [requires_check](../../src/semantic/diagnostics/types.rs#L532) 注册索引节点。[check_index](../../src/semantic/diagnostics/types/indexing.rs#L205) 与 [check_assignable](../../src/semantic/diagnostics/declarations.rs#L472) 共享容器判定，独立检查可索引性与可写性。[index_types](../../src/semantic/resolver.rs#L2272) 给出元素类型、map 键及可寻址信息。字符串按底层类型识别，保持 [Container](../../src/symbols.rs#L37) 不变。
- **误报控制。** 根据[词法绑定](../../src/semantic/resolver.rs#L3104)及[调用目标](../../src/semantic/diagnostics/types.rs#L826)区分泛型实例化与普通索引。区分明确的 `T any` 和无法取得约束的 `T`。推断失败时保守跳过依赖它的判断。[失效操作数](../../src/semantic/diagnostics/types/operations.rs#L168)沿嵌套表达式传递，保留方案 A 下两项独立检查，沿用取消、深度及语法恢复保护。

## 实施步骤

1. **固定基线。** 用户确认后，先在 [diagnostics 测试](../../src/semantic/diagnostics/tests.rs)旁新增独立合成用例，记录原例、数量矩阵、合法样本和独立索引错误的修复前结果。按已确认方案在 [model.rs](../../src/semantic/diagnostics/model.rs#L79) 注册诊断码。
2. **处理赋值数量及恢复。** 在 `diagnostics/types.rs` 调整 `supplied` 和 `check_assignment`，先判定结果数量和 comma-ok，再逐槽检查。结合 `declarations.rs` 中的绑定序号推导 `ok`，验证复用变量、空白标识符、未知调用与失效绑定。
3. **检查单值上下文。** 在 `types.rs` 与 `types/operations.rs` 接入运算、调用、返回、混合右值和索引操作数检查。保留合法展开和独立调用语句，确保错误调用只报告一次。
4. **检查索引读取。** 在 [Stage 2 遍历](../../src/semantic/diagnostics/mod.rs#L395) 的类型分发中注册 `index_expression`。核对 `resolver.rs`、`symbols.rs` 与 `hover/values.rs` 的字符串结果推断，验证 map 键、命名容器、泛型约束和实例化消歧。
5. **检查左值。** 扩展 `declarations.rs` 的 `check_assignable`，与索引检查共用判定结果。覆盖 map 例外、字符串、数组可寻址性和泛型写入，按确认策略断言重叠范围与错误数量。
6. **回归与交付。** 新增独立 stdio 集成测试，完成下列回归及编辑器对照。记录实际命令、结果、版本、可见差异和遗留项，按验收进度更新本计划。

## 验证计划

### Rust 检查与回归

按[协作规则](../../AGENTS.md)复用环境配置的 Cargo 产物目录，沿用项目工具链、profile、features 和 target。每轮改动先检查受影响包，再运行对应测试。`multi_value_assignment_and_index_diagnostics` 为本次新增的独立集成测试目标。

```powershell
cargo check -p rs-gopls
cargo test -p rs-gopls semantic::diagnostics::
cargo test -p rs-gopls multi_value_types_and_variadic_element_types
cargo test -p rs-gopls clean_standard_library_sources_from_the_installed_graph
cargo test -p rs-gopls real_workspace_matches_every_diagnostics_fixture
cargo test -p rs-gopls scope::tests::
cargo test -p rs-gopls semantic::inference_memo::tests::
cargo test -p rs-gopls resolver
cargo test -p rs-gopls hover
cargo test -p rs-gopls completion::tests
cargo test -p rs-gopls scheduler::tests::diagnostic_protocol
cargo test -p rs-gopls --test expression_type_diagnostics
cargo test -p rs-gopls --test multi_value_assignment_and_index_diagnostics
cargo fmt --check
git diff --check
```

逐条检查过滤器命中目标且无失败。按[标准库测试](../../src/semantic/diagnostics/tests.rs#L986)记录实际 SDK 版本和入选文件数，`errors`、`io`、`strings`、`fmt`、`bytes`、`bufio`、`strconv`、`slices`、`reflect`、`sync` 共 10 包合计 0 条。按[夹具测试](../../src/semantic/diagnostics/tests.rs#L69)核对 11 项的诊断码、范围和数量，`clean.go`、`clean_test.go` 保持 0 条。

### 真实 stdio 与编辑器对照

参照[现有集成测试](../../tests/expression_type_diagnostics.rs#L65)，用 `CARGO_BIN_EXE_rs-gopls` 分别启动 Pull 和仅 Push 客户端。已有及未保存的 `.go`、`_test.go` 均运行原例、修复与撤销，以当前版本的完整报告计数。追加 `/*🙂*/` 前缀和 CRLF 变体，逐条核对 UTF-16 起止范围。

- **Pull。** 首次拿到完整报告，携带相同 `previousResultId` 重查得到 `unchanged`。修复后重查得到空的完整报告，撤销恢复原报告。核对同版本预览刷新及无重复推送。
- **Push。** 核对 URI、版本、码、消息及范围。允许同版本完整结果替换预览，旧版本不得覆盖新结果。修复及关闭后收到空数组。
- **编辑器。** 在同一合成模块打开原例和独立索引样例，分别查看问题列表与下划线，依次修复、撤销、关闭。记录客户端、GoLand 构建号、SDK、服务端修订及实测差异。单独记录完整 GoLand GUI 是否合并 `a` 与 `a[0]` 的标记。

## 完成记录

### 交付结果（2026-12-17）

基于工作区基线 `48d7df8`，使用 Go 1.24.3（`windows/amd64`），对照 GoLand 2026.3.0.1（`GO-263.7307.354`）。用户确认采用方案 A 和上表 5 个新增诊断码。**12 项验收全部通过，独立代码评审最终结论为 Approve。**

原例从 0 条诊断变为 3 条 Error。`assignment.count_mismatch` 标记整条短声明，`type.invalid_index` 标记容器 `a`，`assign.not_assignable` 标记完整左值 `a[0]`。Hover 显示 `var a uint32 = ReturnTwo()`。单值上下文中的多返回值和无返回值调用分别使用 `type.multi_value_in_single_context`、`type.no_value`。

### 交付文件

除本计划外，共交付 14 个 Rust 源码与测试文件，其中 4 个为新增文件。

| 文件 | 实际改动 |
| --- | --- |
| [src/semantic/diagnostics/model.rs](../../src/semantic/diagnostics/model.rs) | 注册 5 个 `DiagnosticCode` 变体及字符串映射。 |
| [src/semantic/diagnostics/types.rs](../../src/semantic/diagnostics/types.rs) | 检查声明、赋值数量和单值上下文，保留合法的调用与返回转发，接入 Stage 2 索引检查。 |
| [src/semantic/diagnostics/types/indexing.rs](../../src/semantic/diagnostics/types/indexing.rs)（新增） | 区分索引与泛型实例化，判断容器、map 键、comma-ok 和索引写入是否合法。 |
| [src/semantic/diagnostics/types/operations.rs](../../src/semantic/diagnostics/types/operations.rs) | 传递失效状态，抑制依赖错误操作数的运算和数量诊断。 |
| [src/semantic/diagnostics/declarations.rs](../../src/semantic/diagnostics/declarations.rs) | 检查普通及复合赋值左值，保留常量、空白标识符及 map 索引的处理。 |
| [src/semantic/resolver.rs](../../src/semantic/resolver.rs) | 按位置恢复结果，推断 comma-ok 布尔值和字符串索引元素，处理词法遮蔽。 |
| [src/semantic/hover/values.rs](../../src/semantic/hover/values.rs) | 复用 Resolver 的第二结果推断，移除重复的 comma-ok 判断。 |
| [src/semantic/diagnostics/tests.rs](../../src/semantic/diagnostics/tests.rs)、[src/semantic/diagnostics/tests/multi_value.rs](../../src/semantic/diagnostics/tests/multi_value.rs)（新增） | 注册并覆盖赋值矩阵、索引读写、错误恢复、UTF-16 范围、遮蔽和缓存开关一致性。 |
| [src/semantic/hover.rs](../../src/semantic/hover.rs)、[src/semantic/completion/tests.rs](../../src/semantic/completion/tests.rs) | 验证结果类型、字符串索引、泛型调用返回的命名类型及方法补全。 |
| [tests/support/mod.rs](../../tests/support/mod.rs)（新增）、[tests/expression_type_diagnostics.rs](../../tests/expression_type_diagnostics.rs) | 提取并复用真实 stdio 客户端和临时项目，保留原有表达式诊断回归。 |
| [tests/multi_value_assignment_and_index_diagnostics.rs](../../tests/multi_value_assignment_and_index_diagnostics.rs)（新增） | 验证 Pull 和 Push 下的文件打开、修复、撤销、关闭及诊断范围。 |

本次未改动[公开夹具](../../tools/fixtures/diagnostics/)、[docs/goland-diagnostics-baseline.md](../goland-diagnostics-baseline.md)、[src/semantic/inference_memo.rs](../../src/semantic/inference_memo.rs)、[Container 枚举](../../src/symbols.rs#L37)及无关未跟踪文件 `rs.jsonl.txt`。

### 最终验证

沿用环境配置的 Cargo 产物目录。下列 15 条命令按顺序执行，退出码均为 `0`，测试失败数均为 0。各过滤器有交集，结果按命令分别记录。

| 序号 | 命令 | 实测结果 |
| --- | --- | --- |
| 1 | `cargo check -p rs-gopls` | 通过 |
| 2 | `cargo test -p rs-gopls semantic::diagnostics::` | 98 通过，1 忽略 |
| 3 | `cargo test -p rs-gopls multi_value_types_and_variadic_element_types` | 1 通过 |
| 4 | `cargo test -p rs-gopls clean_standard_library_sources_from_the_installed_graph` | 1 通过，10 个包共 66 个文件，0 条诊断 |
| 5 | `cargo test -p rs-gopls real_workspace_matches_every_diagnostics_fixture` | 1 通过，公开夹具 11/11 符合基线 |
| 6 | `cargo test -p rs-gopls scope::tests::` | 8 通过 |
| 7 | `cargo test -p rs-gopls semantic::inference_memo::tests::` | 4 通过 |
| 8 | `cargo test -p rs-gopls resolver` | 12 通过 |
| 9 | `cargo test -p rs-gopls hover` | 13 通过 |
| 10 | `cargo test -p rs-gopls completion::tests` | 77 通过，2 忽略 |
| 11 | `cargo test -p rs-gopls scheduler::tests::diagnostic_protocol` | 14 通过 |
| 12 | `cargo test -p rs-gopls --test expression_type_diagnostics` | 4 通过，真实 stdio LSP |
| 13 | `cargo test -p rs-gopls --test multi_value_assignment_and_index_diagnostics` | 2 通过，真实 stdio LSP |
| 14 | `cargo fmt --check` | 通过 |
| 15 | `git diff --check` | 通过，仅有 Git 换行符转换提示 |

标准库各包入选文件数为 `errors` 3、`io` 3、`strings` 8、`fmt` 5、`bytes` 4、`bufio` 2、`strconv` 14、`slices` 5、`reflect` 11、`sync` 11。公开夹具的诊断码、范围和数量均与既有断言一致，`clean.go`、`clean_test.go` 均为 0 条。

真实 `CARGO_BIN_EXE_rs-gopls` 的 Pull、Push 分别覆盖已有和未保存的 `.go`、`_test.go` 文件。**8 种组合的完整报告均为 3 → 2 → 0 → 2 → 3**，依次对应原例、改为 `a, _ := ReturnTwo()`、改为 `a = 1`、撤销写入修复、撤销声明修复。含 `/*🙂*/` 和 CRLF 的用例通过 UTF-16 范围断言。Pull 对相同结果标识返回 `unchanged`，关闭后已有文件恢复磁盘上的 3 条诊断，草稿清空。Push 在关闭后发布空数组。

### 独立评审与复测

- **H1–H4 已修复并复测通过。** 保守处理泛型调用返回的约束接口，优先解析容器内的词法类型参数，避免合成的 `byte`、`bool` 命中同名包级声明。字符串字面量保留无类型常量语义，`id[K]("x")` 与 `pick(k, "x")` 的 Hover 保留 `K`，补全包含 `Label`。
- **M1–M4 已修复并复测通过。** 混合表达式逐项检查，索引后调用复用容器和键检查。转换、索引及运算传递失效状态，避免连带报错。拆分 cgo、未知类型和语法恢复测试，补齐缓存一致性、完整英文消息及 comma-ok 第一项的类型断言。
- **增量复审通过。** 补齐嵌套 `Function`、`Inline` 中的泛型参数捕获，覆盖函数参数、闭包、匿名结构体字段及接口方法。局部 `type` 声明与别名按定义处作用域解析，递归引用无法可靠展开时保守跳过。`byte` 和 `uint8` 同时被遮蔽时，字符串索引仍为单值且只读，读取无误报，写入报告 `assign.not_assignable`。

### 验证边界与后续候选

GoLand 插件的 JBR 无头实测和真实 stdio LSP 已核对原例的三条诊断。尚未在完整 GoLand 桌面 GUI 中人工核对 `a` 与 `a[0]` 两处重叠下划线是否合并展示。

以下项目留作后续增量。

- 检查非 map 容器的索引值类型，例如 `s[bool]`。
- 结合常量求值检查越界和负索引，确定 GoLand Weak Warning 的诊断级别映射。
- 检查不可寻址的结构体字段赋值，例如 `m[0].X = 1`、`get().X = 1`。
- 细化 `interface{ error }` 等普通嵌入接口的判断。当前保守跳过含嵌入项的接口，以避免对嵌入类型集约束的合法索引误报。
