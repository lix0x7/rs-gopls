use super::*;

#[test]
fn mixed_product_points_only_at_the_operator_in_utf16() {
    let text = "package sample\r\nfunc reproduce() {\r\n    var f float32 = 1\r\n    var i = 10\r\n    var r int\r\n    /*🙂*/ r = i * (10 - f)\r\n    println(r)\r\n}\r\n";
    let report = single_file(text);
    assert_eq!(report.items.len(), 1, "{:#?}", report.items);
    let item = &report.items[0];
    assert_eq!(item.code.as_str(), "type.invalid_operation");
    assert_eq!(
        item.range,
        Range::new(Position::new(5, 17), Position::new(5, 18))
    );
    assert!(
        item.message.contains("int") && item.message.contains("float32"),
        "{}",
        item.message
    );
}

fn assert_clean(text: &str) {
    let report = single_file(text);
    assert!(report.items.is_empty(), "{:#?}", report.items);
}

#[test]
fn invalid_children_do_not_cascade_across_value_contexts() {
    let text = r#"package sample
func want(i int) {}
func check(i int, f float32) int {
    var r int
    r = i * (10 - f)
    _ = i * (10 - f)
    z := i * (10 - f)
    var w = i * (10 - f)
    println(i * (10 - f))
    if !(i * (10 - f) > 0) {}
    want(((i * (10 - f))))
    r += -(i * (10 - f))
    _, _, _ = z, w, r
    return 1 + (i * (10 - f))
}
"#;
    let report = single_file(text);
    assert_eq!(report.items.len(), 9, "{:#?}", report.items);
    for (item, context) in report
        .items
        .iter()
        .zip(text.lines().filter(|line| line.contains('*')))
    {
        assert_eq!(item.code, TypeInvalidOperation);
        assert_eq!(item.range, occurrence(text, context, "*"));
    }
}

#[test]
fn valid_operations_are_checked_against_destinations() {
    let text = r#"package sample
type MyBool bool
func want(i int) {}
func check(i int, f float32) int {
    var r int
    r = 10 - f
    r = -f
    r = ((+f))
    x := 10 - f
    r = x
    want(f + 10)
    if 10 + f {}
    for ; -i; {}
    var _ MyBool = i == 10
    var _ MyBool = bool(true) && true
    println(r)
    return (f / 2)
}
"#;
    let report = single_file(text);
    let expected = [
        (TypeMismatch, "r = 10 - f", "10 - f"),
        (TypeMismatch, "r = -f", "-f"),
        (TypeMismatch, "r = ((+f))", "((+f))"),
        (TypeMismatch, "r = x", "x"),
        (TypeMismatch, "want(f + 10)", "f + 10"),
        (ConditionNotBool, "if 10 + f", "10 + f"),
        (ConditionNotBool, "; -i;", "-i"),
        (TypeMismatch, "= bool(true) && true", "bool(true) && true"),
        (TypeMismatch, "return (f / 2)", "(f / 2)"),
    ];
    assert_eq!(report.items.len(), expected.len(), "{:#?}", report.items);
    for (code, context, spelling) in expected {
        item_at(&report, text, code, context, spelling);
    }
}

#[test]
fn legal_operations_preserve_types_aliases_and_untyped_constants() {
    assert_clean(
        r#"package sample
type A = int
type MyInt int
type MyBool bool
type Text string
const C = 10
func check(i int, n uint, ch <-chan int) {
    var f float32 = 1
    var r int
    r = i * (10 - int(f))
    const c = 10
    const d = (((c + 'a') / 2))
    const t = int32(10)
    const a MyInt = 2
    f += 1
    f += C
    f += c
    f += d
    var _ int = 1.0
    var _ int32 = t + 'a'
    var _ MyInt = ^(a | 3) & (a &^ 2)
    var _ int = A(1) + i
    var _ uint8 = byte(1) + uint8(2)
    var _ int32 = rune(1) + int32(2)
    var _ complex64 = 1 + 'a' + 2.0 + 3i
    var _ Text = "a" + Text("b")
    var _ MyBool = MyBool(true) && true
    var _ MyBool = false || !MyBool(false)
    var _ MyBool = (i == 10)
    var _ MyBool = (1 < i) && (f >= 10)
    var _ uint64 = 1 << n
    var _ int32 = (1 << n) + 2
    var _ float32 = 1 << 3
    var p *int = &i
    r = *p + <-ch
    i += 1
    i -= 1
    i *= 2
    i /= 2
    i %= 3
    i &= 1
    i |= 2
    i ^= 3
    i &^= 4
    i <<= n
    i >>= n
    _ = +i - (i * i / 2) + i%2
    _ = i & i | i ^ i &^ i
    _ = r > i || r <= i || i != 1
    _ = "a" < "b" && "a" >= "a"
}
"#,
    );
}

#[test]
fn all_operator_families_anchor_failures_at_the_token() {
    let mut text = String::from(
        r#"package sample
type MyBool bool
type MyInt int
const T int32 = 1
func check(f float32, i int, b bool, z complex64) {
    const t = int32(10)
    var v = 10
    w := 10
"#,
    );
    let cases = [
        ("_ = (f + t)", "+"),
        ("_ = f + T", "+"),
        ("_ = f + v", "+"),
        ("_ = f + w", "+"),
        ("_ = MyInt(1) + i", "+"),
        ("_ = i * f", "*"),
        ("_ = i / f", "/"),
        (r#"_ = "a" - "b""#, "-"),
        ("_ = f % 2", "%"),
        ("_ = f & 1", "&"),
        ("_ = f | 1", "|"),
        ("_ = f ^ 1", "^"),
        ("_ = f &^ 1", "&^"),
        ("_ = i << f", "<<"),
        ("_ = f >> i", ">>"),
        ("_ = MyBool(true) && bool(true)", "&&"),
        ("_ = b || i", "||"),
        ("_ = i == f", "=="),
        (r#"_ = i == "a""#, "=="),
        ("_ = nil == nil", "=="),
        ("_ = nil != i", "!="),
        ("_ = b < b", "<"),
        ("_ = z > z", ">"),
        ("_ = i <= f", "<="),
        ("_ = b >= b", ">="),
        ("_ = !i", "!"),
        ("_ = ^f", "^"),
        ("_ = +b", "+"),
        ("_ = -b", "-"),
        ("i += f", "+="),
        ("i -= f", "-="),
        ("i *= f", "*="),
        ("i /= f", "/="),
        ("f %= 1", "%="),
        ("f &= 1", "&="),
        ("f |= 1", "|="),
        ("f ^= 1", "^="),
        ("f &^= 1", "&^="),
        ("i <<= f", "<<="),
        ("f >>= i", ">>="),
    ];
    for (statement, _) in cases {
        text.push_str(statement);
        text.push('\n');
    }
    text.push_str("}\n");
    let report = single_file(&text);
    assert_eq!(report.items.len(), cases.len(), "{:#?}", report.items);
    for (statement, token) in cases {
        item_at(&report, &text, TypeInvalidOperation, statement, token);
    }
}

#[test]
fn shifts_resolve_in_the_nearest_typed_context() {
    let text = r#"package sample
type Word uint64
func word(v Word) {}
func real32(v float32) {}
func shifts(n uint, f float32, w Word) float32 {
    const bits = uint(4)
    var _ float32 = (1 << bits) + 2
    var _ float32 = 1 << uint(1)
    var _ float32 = 1 << (1+0i)
    var _ float32 = 1 << 0i
    var _ float32 = 1 << -0.0
    var _ float32 = 1 << len("abc")
    var _ uint64 = (1 << n) + (2 >> n)
    var _ Word = -(1 << n)
    var _ int = 1.0 << n
    var _ float32 = float32(w << n)
    _ = (1 << n) == w
    _ = 1 << n == 0
    word((1 << n) | w)
    word(1 << n)
    f = ((1 << n))
    f += 2 << n
    _ = f * (3 >> n)
    _ = 4 << n == f
    _ = float32(5 << n)
    _ = 6 << -1
    _ = 7 << 1.5
    _ = 8 << "x"
    _ = 1.0 << n
    f = 12 << len([]byte{})
    f = 13 << cap([]int{})
    println(14.0 << n)
    _ = 15 << -1.0
    _ = 16 << 2i
    _ = 2i >> n
    real32(9 >> n)
    var _ float32 = 10 << n
    return (11 << n) + 1
}
"#;
    let report = single_file(text);
    let cases = [
        ("f = ((1 << n))", "<<"),
        ("f += 2 << n", "<<"),
        ("f * (3 >> n)", ">>"),
        ("4 << n == f", "<<"),
        ("float32(5 << n)", "<<"),
        ("6 << -1", "<<"),
        ("7 << 1.5", "<<"),
        ("8 << \"x\"", "<<"),
        ("_ = 1.0 << n", "<<"),
        ("12 << len", "<<"),
        ("13 << cap", "<<"),
        ("14.0 << n", "<<"),
        ("15 << -1.0", "<<"),
        ("16 << 2i", "<<"),
        ("2i >> n", ">>"),
        ("real32(9 >> n)", ">>"),
        ("float32 = 10 << n", "<<"),
        ("return (11 << n)", "<<"),
    ];
    assert_eq!(report.items.len(), cases.len(), "{:#?}", report.items);
    for (statement, token) in cases {
        item_at(&report, text, TypeInvalidOperation, statement, token);
    }
}

#[test]
fn comparisons_check_nil_and_comparability_before_identity() {
    let text = r#"package sample
type Bag struct{ items []int }
type Err struct{}
func (Err) Error() string { return "" }
func compare(a any, e error, s []int, m map[int]int, fn func(), p *int, c chan int, r <-chan int, bag Bag, arr [2][]int) {
    _ = a == 1
    _ = a == nil
    _ = e == Err{}
    _ = nil != e
    _ = nil == s
    _ = m != nil
    _ = fn == nil
    _ = p == nil
    _ = nil != c
    _ = c == r
    _ = a == p
    _ = s == s
    _ = m != m
    _ = fn == fn
    _ = a == s
    _ = m == a
    _ = e == 1
    _ = int(1) != e
    _ = p < p
    _ = bag == bag
    _ = arr != arr
}
"#;
    let report = single_file(text);
    let cases = [
        ("s == s", "=="),
        ("m != m", "!="),
        ("fn == fn", "=="),
        ("a == s", "=="),
        ("m == a", "=="),
        ("e == 1", "=="),
        ("int(1) != e", "!="),
        ("p < p", "<"),
        ("bag == bag", "=="),
        ("arr != arr", "!="),
    ];
    assert_eq!(report.items.len(), cases.len(), "{:#?}", report.items);
    for (expr, op) in cases {
        item_at(&report, text, TypeInvalidOperation, expr, op);
    }
}

#[test]
fn unresolved_or_constrained_operands_do_not_mask_independent_errors() {
    let text = r#"package sample
type Number interface{ ~int | ~float32 }
func add[T ~int | ~float32](x, y T) T { return x + y }
func sum[T Number](x, y T) T { x += y; return -x + y }
func viaLocal[T Number](x T) T { y := x; return y + 1 }
type Vec[T Number] []T
func (v Vec[T]) plus(x T) T { return x + x }
func test(i int, f float32) {
    _ = missing + (i * f)
    _ = undefined == f
    const c = 10
    { var c = 10; _ = f + c }
    _ = c + f
}
"#;
    let report = single_file(text);
    for (code, context, token) in [
        (NameUnresolved, "missing +", "missing"),
        (TypeInvalidOperation, "(i * f)", "*"),
        (NameUnresolved, "undefined ==", "undefined"),
        (TypeInvalidOperation, "f + c", "+"),
    ] {
        item_at(&report, text, code, context, token);
    }
    assert_eq!(report.items.len(), 4, "{:#?}", report.items);
}

#[test]
fn package_constants_do_not_acquire_variable_default_types() {
    let project = TestProject::new();
    project.write("go.mod", "module example.test/sample\n\ngo 1.24\n");
    project.write("const.go", "package sample\nconst C = 10\n");
    let text = r#"package sample
import "math"
import "unsafe"
func use(f float32) {
    f += math.Pi
    f += C
    var _ float32 = math.Pi + f
    var _ float32 = C * f
    var _ float32 = 1 << unsafe.Sizeof(f)
    _ = f + int32(10)
}
"#;
    let path = project.write("sample.go", text);
    let mut engine = Engine::new(project.root.clone());
    let graph = Workspace::load(&project.root, false).unwrap();
    assert!(graph.package("math").is_some());
    assert!(engine.install_workspace(engine.workspace_load(), graph));
    let report = analyze_file(&mut engine, &path);
    item_at(&report, text, TypeInvalidOperation, "f + int32", "+");
    assert_eq!(report.items.len(), 1, "{:#?}", report.items);
}

#[test]
fn expression_results_follow_edits_with_and_without_inference_memo() {
    use crate::semantic::inference_memo::without_memo;

    let project = TestProject::new();
    let text = r#"package sample

func reproduce() {
    var f float32 = 1
    var i = 10
    var r int
    r = i * (10 - f)
    println(r)
}
"#;
    let path = project.write("sample.go", text);
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(
        engine.workspace_load(),
        project.workspace(&["sample.go"], false)
    ));
    engine.open(path.clone(), text.into(), 1).unwrap();
    let original = analyze_file(&mut engine, &path);
    assert_eq!(original.items.len(), 1, "{:#?}", original.items);
    assert_eq!(
        original.items[0].range,
        Range::new(Position::new(6, 10), Position::new(6, 11))
    );
    assert_eq!(original, analyze_file(&mut engine, &path));
    assert_eq!(original, without_memo(|| analyze_file(&mut engine, &path)));
    replace(
        &mut engine,
        &path,
        &text.replace("10 - f", "10 - int(f)"),
        2,
    );
    assert!(analyze_file(&mut engine, &path).items.is_empty());
    replace(&mut engine, &path, text, 3);
    assert_eq!(original.items, analyze_file(&mut engine, &path).items);
}

#[test]
fn operator_walk_revisits_deep_subtrees_and_skips_broken_expressions() {
    let text = format!(
        "package sample\nfunc broken() {{ _ = 1 + ) }}\nfunc deep(i int, f float32) {{ _ = (i * f){} }}\n",
        " + 1".repeat(64)
    );
    let report = single_file(&text);
    item_at(&report, &text, SyntaxError, "+ )", ")");
    item_at(&report, &text, TypeInvalidOperation, "i * f", "*");
    assert_eq!(report.items.len(), 2, "{:#?}", report.items);
}
