# 不完整控制语句头部成员补全修复

| 项目 | 内容 |
| --- | --- |
| 状态 | 已完成 |
| 创建日期 | 2026-12-16 |
| 用户确认 | 已确认（2026-12-16） |
| 更新日期 | 2026-12-16 |
| 完成日期 | 2026-12-16 |

## 目标与范围

在函数内键入 `if flag.` 或 `if flag.In` 时，编辑器应立即列出 `Int`、`IntVar` 等包成员，无需先写出 `{`。对局部变量也应能补全字段和方法。补全只编辑原文中的成员名，保留已有代码和正常的函数调用插入行为。

本次一并处理三个会让候选消失的场景。

1. `if`、`else if`、`for` 的条件、`switch` 表达式或 `range` 右侧尚未接语句体，点号右侧被识别为类型名。
2. 短声明初始化右侧尚未写完，如 `if x := flag.In` 和 `if x := flag.In {`。已有的语句体左花括号可能被解析为复合字面量的开头。
3. 已写完初始化语句，如 `if x := mk(); x.In`。残缺语法树丢失了控制语句所引入的作用域，接收者 `x` 无法按 `mk()` 的返回类型补全。

**变更边界。** 仅在补全请求的临时语法树中恢复有证据的控制语句头部。保留正常选择器、真实类型位置、类型开关、`select`、复合字面量和非点号补全的既有行为。沿用候选匹配、排序、导入、可见性和方法集规则。保持第三方文法、共享文档树、诊断及导航逻辑不变。

## 验收标准

以下 `¦` 标记光标，发请求前移除。以包图就绪、已导入 `flag` 为前提。

- [x] 在 `if flag.¦`、`if true {} else if flag.¦`、`switch flag.¦`、`for flag.¦` 中输入点号，再逐字输入 `I`、`n` 并请求普通补全。各步均包含函数 `Int` 和 `IntVar`，无须补写 `{`，也不因条件期望布尔值而隐藏这两个函数。
- [x] 同一组头部使用 `s.¦`、`s.In¦` 时可见字段 `Index`、`Inputs` 和方法 `Inspect`。在 `for range s.In¦`、`for _, v := range s.In¦` 中能补全 `Inputs`，新声明的迭代变量不遮蔽右侧的外层同名变量。
- [x] `if x := flag.In¦`、`if x := flag.In¦ {`、`if x := flag.In¦ {}` 及对应的 `else if`、`switch`、`for` 初始化右侧均出现上述函数。已有语句体及其内容保持原样，带括号的真实复合字面量仍按类型补全。
- [x] `if x := mk(); x.In¦`、`if true {} else if x := mk(); x.In¦`、`switch x := mk(); x.In¦`、`for x := mk(); x.In¦` 均能找到 `State` 的字段和方法。初始化右侧仍按外层绑定解析，分号后内层绑定优先，离开控制语句后不泄漏。局部同名变量遮蔽导入包时只给出该变量的成员。
- [x] 对下文真实类型位置，`flag.In¦` 不出现 `Int`、`IntVar`，换成 `flag.¦` 后能看到 `Flag`、`FlagSet` 等类型且没有包函数或变量。类型开关的 `(type)`、`type` 提示和 `select` 的分支提示通过既有回归。
- [x] 覆盖函数末尾 `}`、文件末尾、行尾注释、后续独立语句、LF 和 CRLF。原接收者不变，下一条语句不成为选择器或合成语句体的一部分。光标在注释或字符串内仍抑制补全。
- [x] 在原文含非 BMP 字符、光标居于单词中间、点号后无前缀等场景，实际应用 `textEdit` 只替换原成员词或在光标处插入。保留原有括号、注释、换行和后续语句，无临时占位符、合成分号、条件或语句体，无重复导入。原文偏移映射通过单测。
- [x] 完整合法头部和普通选择器相对现有路径不增加解析次数。仅可疑位置做有限次试探，无法验证时保留原有结果，取消请求及时退出。单元测试、真实 stdio LSP 及下述 GoLand 可见行为对照均已记录结果。

## 实现依据

### 1. Go 语言规范与本机解析器

- [限定标识符](https://go.dev/ref/spec#Qualified_identifiers)可以引用导入包的导出声明。[选择器](https://go.dev/ref/spec#Selectors)按接收者查找字段和方法。仅凭 `名字.名字` 的外形无法判定光标处只能输入类型。
- [if 语句](https://go.dev/ref/spec#If_statements)有可选的初始化语句和必需的布尔条件，`else if` 嵌套另一个 `if`。[表达式开关](https://go.dev/ref/spec#Expression_switches)可省略标签表达式。[for 语句](https://go.dev/ref/spec#For_statements)允许单条件、含两个分号的三段式和 `range` 子句。条件最终应满足的类型约束与用户正在输入的子表达式可见候选分开处理。
- [块](https://go.dev/ref/spec#Blocks)与[声明和作用域](https://go.dev/ref/spec#Declarations_and_scope)规定每个 `if`、`switch`、`for` 有独立的隐式块。短声明变量从声明结束处起可见，`range` 新变量的作用域在循环体内。[类型开关](https://go.dev/ref/spec#Type_switches)有专门的 `.(type)` 守卫，类型分支中的包限定名属于类型位置。[select](https://go.dev/ref/spec#Select_statements)直接接通信分支块，没有普通条件头部。
- [复合字面量](https://go.dev/ref/spec#Composite_literals)说明控制关键字和语句体之间未被括号等包围的具名类型字面量与块起始符存在歧义。本机 `go1.24.3 windows/amd64` 的 `src/go/parser/parser.go`（相对 `go env GOROOT`）在 2087–2088、2225–2227、2350–2352 行设置 `exprLev = -1`，1740–1755 行限制标识符、选择器或实例化表达式继续消费 `{`。[分号插入](https://go.dev/ref/spec#Semicolons)还要求区分标识符后换行与点号后换行。

### 2. LSP 3.17 与编辑器可见行为

按 [Completion](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_completion)、[Position](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#position) 和 [Range](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#range) 核对当前未保存版本。服务端已声明 `.` 触发和 resolve 支持（`src/dispatch.rs:229-235`）。分别验证输入点号的 `triggerKind = 2`、`triggerCharacter = "."` 和手动调用的 `triggerKind = 1`，恢复逻辑依据光标附近原文，不能依赖客户端一定发送触发字符。

成员主编辑沿用单行 `TextEdit`，范围包含请求位置，按原文零基 UTF-16 坐标和右开区间核对。空前缀为零宽，词中补全替换整个词。按客户端能力保留普通调用括号或 snippet。若候选可 resolve，解析前后主编辑一致。协议不规定具体候选集合，候选取舍以下述编辑器对照和用例为准。

### 3. 可复现的合成用例

在独立模块 `example.test/controlheader`（`go 1.24`）的 `sample.go` 中使用下列文本，缩进为四个空格。先用完整函数和已保存的 `_ = flag.Int` 建立包图，再在内存中替换该行，逐例只保留一个光标。原例 `In` 的替换范围为 `[14:12, 14:14)`，删去 `In` 后为 `[14:12, 14:12)`。

```go
package sample

import "flag"

type State struct {
    Index bool
    Inputs []int
}

func (State) Inspect() bool { return true }
func mk() State { return State{} }
func F[T any]() bool { return true }

func use(s State, v any) {
    if flag.In¦
}
```

| 用例 | 替换方式与核对点 |
| --- | --- |
| 残缺与完整对照 | 逐一替换为验收列表中的头部。对照 `if s.Index¦ {}`、`switch s.Index¦ {}`、`for s.Index¦ {}`、`for x := mk(); x.Index¦; {}` 和 `_ = flag.In¦`。对合法结构比较候选、编辑和解析次数。 |
| 头部边界 | 光标后分别保留换行和函数 `}`、直接截到 EOF、接 ` // keep` 或 ` /* keep */`、另起一行写 `println(s.Index)` 或 `next := mk()`。已有 `{` 分别测试未闭合、空块和带语句的块。 |
| 绑定和遮蔽 | 在函数内先写 `x := struct{ Inner int }{}`，分别查询 `if x := x.In¦`、`if x := mk(); x.In¦` 及完整语句后的 `_ = x.In¦`，预期依次命中外层、内层、外层。另测 `if flag := mk(); flag.In¦`、`for _, s := range s.In¦`。 |
| 真实类型位置 | 分别测试 `var x flag.In¦`、`type T flag.In¦`、函数参数与返回类型、`v.(flag.In¦)`、`switch v.(type) { case flag.In¦: }`。在控制头部嵌入 `v.(flag.In¦)`、`make(flag.In¦)`、`new(flag.In¦)`、`F[flag.In¦]()`、`func(flag.In¦) {}`，配对测试空前缀。用 `if x := (flag.Flag¦{}); x.Name != "" {}` 保护真实字面量。 |
| 词中编辑与抑制 | 用 `/*🙂*/ if s.In¦dex` 选中 `Index`，不得残留第二个 `dex`。用 `if flag.In¦t()` 验证不重复插入括号。对 `// if flag.¦`、`_ = "if flag.¦"` 及普通语句中的独立错误做反例。 |

### 4. GoLand GO-263.7307.354 兼容行为与对照

本机构建号与[补全查询清单](../../tools/fixtures/completion/completion-queries.json)和[已归档结果](../../tools/fixtures/completion/goland-completion.json)一致。清单使用 BASIC，已有 `selector-eof`、`selector-next-statement`、`qualified-type-recovery`、`keyword-type-switch` 等样本，未覆盖本次完整矩阵。历史归档的 SDK 为 Go 1.27.4，归档回放仅用于检查原有样本是否出现回归。

- **解析依据。** 按本次提供的 GoLand 解析分析，`GoParser` 在 `IfStatement`、`SwitchStatement`、`ForStatement` 的关键字处建立 pin，缺少块时仍可保留语句、表达式引用（`REFERENCE_EXPRESSION`）与初始化作用域。`Condition`、`ForStatement` 的 `BLOCK?` 模式限制头部的具名复合字面量解析。`TypeSwitchStatement` 借助 `GoParserUtil.typeGuard` 识别 `.(type) {`，不能凭 `switch` 关键字将普通选择器当作类型位置。
- **编辑器对照。** 用户实测 GoLand 在未写 `{` 时可补全成员。以此为参照，在 rs-gopls 中逐步输入 `.`、`I`、`n`，检查包函数、局部字段和方法是否可见，并核对补上块、撤销和接受候选后的文本。保留[原补全基线](../goland-completion-baseline.md)。本次验证的覆盖范围见完成记录。

### 5. Rust 模块与根因

以下行号基于 `90e07b0`。按 [Cargo.lock](../../Cargo.lock#L531-L546) 锁定的 `tree-sitter 0.25.10` 和 `tree-sitter-go 0.25.0` 核对。[Go 文法](https://github.com/tree-sitter/tree-sitter-go/blob/v0.25.0/grammar.js) 在 `grammar.js:90` 声明 `qualified_type` 与 `_expression` 冲突，556–603 行定义相关头部，729–733、786–796、854–858 行分别定义选择器、复合字面量和限定类型。本次复现报告中的典型错误树为 `(ERROR (qualified_type ...))`，带 `{` 的短声明还可能出现 `composite_literal`。逐例记录实际树形，避免依赖唯一错误形态。

| 环节 | 当前行为及影响 |
| --- | --- |
| [探测入口](../../src/semantic/completion/cursor.rs#L95-L156) | `cursor.rs:127-144` 计算 `after_dot`。非空替换词与叶节点范围相同且祖先链无 `is_error()` 时，`Probe::new()` 直接使用原树。看似合法的限定类型可能绕过修复，不能只在错误节点下处理。 |
| [临时修复](../../src/semantic/completion/cursor.rs#L515-L610) | `repair()` 是模块级函数。515–557 行替换 `__rs_gopls_completion__`、按需加换行分隔符并尝试增量解析，558–575 行处理未闭合字面量吞入后续赋值，576–594 行按需调用 `missing_closers()`（629–655 行）。后者只为已打开的定界符补右侧，不能推导缺失的头部块或分号。 |
| [分类](../../src/semantic/completion/cursor.rs#L211-L249) | `selector()`（678–688 行）将 `selector_expression.field` 判为值侧，将 `qualified_type.name` 判为类型侧。`classify_site()` 在 221–237 行直接返回 `Site::Selector`，先于 247 行的 `type_position()`。仅调整后者无法纠正 `types_only`。 |
| [收集候选](../../src/semantic/completion/candidates.rs#L571-L722) | `Collector::selector()` 在 605–628 行处理遮蔽与导入，629–656 行按 `types_only` 排除非类型导出。660–689 行在类型模式下跳过 `resolver.infer_type()`，无法枚举实例成员，最终可能为空。保留 581–585 行的守卫候选和 1175–1208 行的期望类型评分。 |
| [绑定](../../src/scope.rs#L138-L181)与[推导](../../src/semantic/resolver.rs#L1842-L1856) | `completion/mod.rs:211-225,297-301` 把探测树和锚点传给候选收集。`candidates.rs:122-130` 从该树取可见绑定。`src/scope.rs:150-180,242-246,507-539` 依赖控制节点或 `for_clause` 的 `initializer`。`scope.rs:879-884,916-919` 关联短声明右值，`resolver.rs:1842-1852,2027-2036` 查词法绑定并推导初始化式。丢失控制节点时，单独放宽候选过滤无法恢复 `x`。 |
| [范围回映](../../src/semantic/completion/cursor.rs#L158-L174)与[编辑](../../src/semantic/completion/render.rs#L342-L368) | `Probe::original_range()` 用 `repaired_end` 映射替换区后的范围，拒绝跨越合成区的选择。`candidates.rs:941-948` 用它定位绑定目标。主编辑另由 `render.rs:342-368,471-530` 依据原文和 `Edit` 构造，两条路径都需测试。 |

### 6. 定向修复方案与验证边界

1. **限定入口。** 在 `cursor.rs` 增加小范围识别辅助函数，供 `Probe::new()` 和 `repair()` 共用。保留注释、字符串等早退及可靠原树的快速路径。仅在 `after_dot` 且原树或基础修复树的光标局部有错误恢复、可疑 `qualified_type` 或初始化尾部被当成具名复合字面量时试探。对原树可复用但可疑的情况保留原树作为回退。文件其他位置有错不构成触发依据。
2. **确认头部角色。** 优先看节点、字段及关键字 token。缺少控制节点时限于同一语句检查邻近 token，区分嵌套层级、顶层分号、`:=`、`range`、已有块和后续语句。排除 `select`、已进入的语句体、类型开关守卫与分支，以及上表的真实类型位置。保留 `switch_header()`（697–710 行）和 `type_position()`（712–794 行）的现有语义，不以行内关键词或 `ERROR` 单独判定。
3. **只补缺少的结构。** 在临时副本的占位符后、行尾注释和既有换行分隔符之前，按下表选取最小后缀。已有分号、条件或块时复用原文，避免重复插入。沿用 `parse_probe()` 的取消处理，在额外重解析前按 `repair()` 的惯例调用 `trace.parse()`。按已识别角色限制重试，首个验证通过的候选即停止。

   | 占位符所在位置 | 尚无语句体时的候选 | 已有语句体起始符时 |
   | --- | --- | --- |
   | 普通条件、表达式开关的值、`if` 或 `switch` 的初始化后表达式、`range` 右侧 | ` {}` | 保留原块，正常解析时不再试探 |
   | `if` 或 `else if` 的短声明右侧 | `; true {}` | 仅补 `; true` |
   | `switch` 的短声明右侧 | `; {}` | 仅补 `;` |
   | 三段式 `for` 的初始化右侧、第一处分号后的条件 | 分别尝试 `;; {}`、`; {}` | 仅补缺少的分号 |

4. **验证后采纳。** 占位符必须完整落在原接收者的 `selector_expression.field`，并处于预期控制节点的相应表达式或初始化右值中。若接收者来自初始化声明，检查声明与使用同属该控制结构。核对既有块归属、原函数右花括号、下一条语句边界及其原文范围。无可靠依据时退回原树或已有基础修复结果，禁止全局放宽 `ERROR` 下的 `types_only`。
5. **偏移与作用域。** 新增内容尽量集中为一段连续替换，`repaired_end` 包含占位符及紧随的全部合成字符，独立的 EOF 闭合符不计入该段。验证替换前范围不变、替换后范围可逆、交叠范围被拒绝。优先复用恢复后的控制节点及现有作用域逻辑。仅当树已正确且绑定测试仍失败时，定位 `scope.rs` 对应分支并评估最小配套调整。

**边界检查。** 对照原树、基础修复树和候选树，确认短声明带 `{` 时是否走 `usable`，以及 EOF、注释、已有右花括号和增量输入是否改变错误节点归属。检查三段式 `for` 的第二个分号与原分隔符是否冲突。泛型实参和索引表达式可能形似，`make`、`new` 也可能被遮蔽，须以明确的类型上下文和配对反例验证，不能一律按方括号或函数拼写分类。

## 实施步骤

1. 2026-12-16 用户确认范围后，用合成输入记录修复前的光标节点链、站点分类、绑定、候选和主编辑，并对照用户反馈的 GoLand 补全行为。
2. 在 [补全单元测试](../../src/semantic/completion/tests.rs) 中补充正反例和词中编辑断言，在 [stdio 检查](../../tools/workspace_checks/completion.py) 中注册独立用例 `completion_incomplete_control_header`。确认测试能区分错误分类、缺失绑定和偏移错误。
3. 在 `cursor.rs` 实现触发判定、最小后缀、重解析校验及安全回退。逐项核对作用域和候选收集，按证据决定是否需要局部配套调整。
4. 运行下述检查并对照完整输入与增量编辑，逐项记录结果。

## 验证计划

使用环境配置的 Cargo 产物目录，遵循项目默认工具链、profile、features 和 target。禁止传入 `--target-dir`、覆盖 `CARGO_TARGET_DIR` 或 `CARGO_BUILD_BUILD_DIR`，失败重试仍使用原目录。

### Rust 检查与单元测试

```powershell
cargo check -p rs-gopls
cargo test -p rs-gopls semantic::completion::tests::
cargo test -p rs-gopls scope::tests::
```

- 复用 `tests.rs:192-248,310-368,1000-1041,1683-1759` 的未完成选择器、UTF-16、限定类型和类型开关测试方式。单测可用 `tests.rs:370-384` 的 `listing`、`pkg` 构造包含类型、函数和变量的已导入包，真实 LSP 验证使用标准库 `flag`。
- 分别断言 `Site::Selector` 的接收者和 `types_only`、可见绑定、候选种类、应用编辑后的完整文本及 `original_range()`。用测试计数覆盖实际 `parse_probe()` 调用，比较改动前后的正常路径。不能只看 `Trace::parse()`，基础增量解析不一定计入该计数。

### 真实 stdio LSP 与 GoLand 对照

下列第一项 `--case` 为本次新增的用例。使用默认开发构建，按 Cargo 元数据取得本机可执行文件。

```powershell
cargo build -p rs-gopls
$target = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
$server = Join-Path $target 'debug/rs-gopls.exe'
python -B tools/check_workspace_updates.py $server --case completion_incomplete_control_header --case completion_unsaved_edits_and_incremental_typing --case completion_capability_negotiation
```

1. `initialize` 后检查点号触发能力，等合成模块包图就绪。通过 `didOpen` 和逐版本 `didChange` 重放点号、前缀、加块、撤销、换行及追加下一条语句。分别发送触发字符与手动 `textDocument/completion`，同时测试直接打开同一残缺文本。
2. 断言必需和禁止的候选、种类、UTF-16 范围以及选中后的全文。按能力检查 `completionItem/resolve`，关闭后验证磁盘内容不变。结合用户实测、GoLand 字节码分析和归档回放核对结果。本次验证补全正确性及解析次数，不涉及导航性能。

## 完成记录

| 项目 | 结果 |
| --- | --- |
| 实际交付内容 | `cursor.rs` 仅在补全临时树中恢复 `if`、`else if`、`switch`、三段式及普通 `for`、`range`，覆盖短声明、初始化作用域、复合与多行条件、调用参数、已有块、后续语句及 `switch`、`select` 的同级分支。支持两处独立插入和 EOF 闭合符的原文回映。`candidates.rs` 处理未保存导入、局部及跨文件遮蔽、内建 `make`、`new`、真实类型位置与类型开关守卫，区分跨包泛型和字段、方法结果等复杂索引。`tests.rs` 与 `completion.py` 覆盖增量输入、注释和字符串抑制、UTF-16 编辑、词中补全与 resolve。 |
| 检查命令、测试结果与验收证据 | 最终一轮 `cargo check`、`cargo build`、`rustfmt --check`、`git diff --check` 均通过。Rust 补全测试 76 项通过、2 个既有发布版基准忽略，作用域测试 8 项通过，均无失败。stdio 工作区检查 3/3 通过。完整路径无额外解析，可疑头部最多额外试探 1 次，扫描上限、回退与取消测试通过。三轮独立代码审查最终结论为 **PASS**，独立 stdio LSP 复验 42/42 通过，34 组 UTF-16 与 resolve 检查全部通过，4,096 条连续注释耗时 33.75–34.19 ms。 |
| GoLand 与 LSP 对照结果 | 用户实测 GoLand 支持未写 `{` 时补全。GoLand `GO-263.7307.354` 字节码分析说明了缺块时如何保留表达式和初始化作用域。历史归档回放与修改前发布版结果一致，核心通过 124/126，另 2 项为既有测试包隔离差异，无新增回归。新增样本已通过 rs-gopls stdio 验证。 |
| 用户实测与验收结论 | 2026-12-16，用户实测修复后反馈“测试没啥问题”，确认通过。桌面自动化桥接不可用（`native pipe unavailable`，os error 2），未逐例自动核对 GoLand BASIC 弹窗和接受结果。结合用户实测、既有字节码分析、归档回放和 stdio 验证，第 8 项验收通过，全部 8 项已完成。 |
| 提交前复验 | `cargo check -p rs-gopls` 通过，`cargo test -p rs-gopls semantic::completion::tests::incomplete_control_header` 专项测试 17 项全部通过。 |

### 实施复核记录（2026-12-16）

- 修复前用合成文件检查了原树、基础探测树、可见绑定、候选与主编辑。`if flag.In` 落入 `ERROR` 下的 `qualified_type`，`if x := mk(); x.In` 还缺失了 `x`。`if x := flag.In {` 截至 EOF 时原树含 `ERROR`，基础修复补齐右括号后出现 `composite_literal`。保留函数右括号、空块和带语句的块时也有错误祖先。这组短声明没有命中 `usable`，对可复用的可疑限定名仍检查头部证据，验证失败保留原树。
- 实测缺块会把 `F[flag.In]()` 解析成索引调用、把普通索引解析成泛型类型。恢复外围表达式后结合可见声明区分泛型实参、索引和被遮蔽的 `make`、`new`。对块内直接写语句的 `switch`，仅补分号仍丢失开关节点，临时在原左花括号后插入 `default:`。已有分隔符后的插入单独回映，原括号、块、注释与下一条语句的范围已核对。
- 直接计数 `parse_probe()`。完整合法头部和普通选择器有成员词时为 0 次，空前缀样本为 1 次。保留函数右括号的 `if flag.In`、`if x := mk(); x.In` 各 2 次，含基础修复。每个可疑头部最多额外试探 1 次。
- 额外执行历史回放命令 `python -B tools/check_goland_completion.py $server --workspace tools/fixtures/completion --fixture tools/fixtures/completion/goland-completion.json`。本次开发版和修改前已有的发布版均为 56 项完全匹配、124/126 项核心通过、68 项有已记录差异、2 项失败。两份失败详情一致。`external-qualified-production` 缺少 `InternalTestOnly`、`TestInternal`，`external-qualified-internal-test` 缺少 `InternalTestOnly`。两处均为外部测试通过包别名访问内部测试导出名，符合[此前记录的测试包隔离差异](2026-12-15-expression-type-diagnostics.md#export_testgo-核查与已知差异)。本次未改变测试包可见性或历史归档。该回放未覆盖新样本的实机对照。

### 独立复审后的修复与复验（2026-12-16）

- 在候选收集阶段复用词法绑定，按当前文档与同包符号索引核对方括号前的名称和被遮蔽的 `make`、`new`。未找到方括号前的声明时保留原分类。显式导入且未被遮蔽的包名不提供 `(type)`，导入只存在于未保存文本时仍可搜索 SDK。值接收者的类型开关提示继续保留。未修改 `scope.rs`。
- 临时树沿表达式祖先及同层节点恢复复合条件、多行条件和三段式 `for`。检查原函数右花括号、语句体及下一条语句的归属。同层已有分支且前面有裸语句时，只补临时 `case false:` 来承接裸语句。反向映射按顺序撤销两个独立插入区，拒绝合成文本、越界、反向和无效 UTF-8 边界。
- 定向单测共 14 组，覆盖跨文件泛型、变量、遮蔽、复合条件、双插入区与文件末尾闭合符等。恢复扫描限制为 256 步，局部窗口 8192 字节。4096 条连续注释的完整泛型条件未执行头部扫描或探测解析。512 条注释的残缺样本在 256 步回退，注入取消的样本在第 12 步停止。
- 按上方命令顺序复验。`cargo check`、`cargo build` 均成功。补全测试 73 通过、0 失败、2 个既有发布版性能基准忽略、716 过滤，作用域测试 8 通过、0 失败、0 忽略、783 过滤。指定 3 个 stdio 用例全部通过，含新建无磁盘依赖的独立模块后仅在未保存文档中加入 `flag` 导入。三个改动的 Rust 文件通过 `rustfmt --edition 2024 --config skip_children=true --check`，`git diff --check` 通过。

### 第二轮独立复审后的修复与复验（2026-12-16）

- 对方括号前的选择器、调用及括号表达式，复用 Resolver 推导导出泛型、字段及方法结果。已知泛型保留类型候选，已知可索引值允许值候选，缺少证据时沿用原分类。跨包样本覆盖 `cmp.Or`、`slices.Clone`、`atomic.Pointer`，字段和方法样本覆盖直接声明的 map 及其别名。
- 允许沿普通调用的参数列表向上查找头部。二元表达式把下一条语句卷入错误节点时，在行末尝试修复并重新检查条件及后续语句。后续 `case` 或 `default` 必须与当前分支同属一个开关或选择语句。单测还核对了临时 `case false:` 下裸语句与原分支的归属、原文范围及合成区不可回映。
- 增加 3 组 Rust 测试，控制头部专项共 17 组通过。stdio 在缺块和已有块时分别检查候选、主编辑、接受全文及 resolve。泛型实参的空前缀要求包含 `Flag` 和 `FlagSet`，`In` 前缀要求包含 `ErrorHandling`，两个前缀均只允许类型，选中 `Flag` 不附带复合字面量。
- 按计划顺序执行，命令退出码均为 0。`cargo check` 2.16s，补全测试 76 通过、0 失败、2 个既有发布版性能基准忽略、716 过滤，测试耗时 11.88s。作用域测试 8 通过、0 失败、0 忽略、786 过滤，测试耗时 0.00s。`cargo build` 0.12s。指定 3 个 stdio 用例均通过。三个改动的 Rust 文件通过 `rustfmt --edition 2024 --config skip_children=true --check`，`git diff --check` 通过。
- 该轮复验后完成最终独立复审，结论为 **PASS**。
