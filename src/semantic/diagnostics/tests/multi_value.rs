use super::*;

const ORIGINAL: &str = "package sample

func f() {
	a := ReturnTwo()
	_ = a
	a[0] = 1
}

func ReturnTwo() (uint32, uint32) {
	return 0, 0
}
";

const HELPERS: &str = r#"package sample
func two() (uint32, uint32) { return 0, 0 }
func one() uint32 { return 1 }
func none() {}
func foo(a, b uint32) {}
func generic[T any](x T) (T, T) { return x, x }
func variadic(xs ...uint32) (uint32, uint32) { return two() }
func take(xs ...uint32) {}
"#;

fn checked_report(text: &str) -> DiagnosticReport {
    let report = single_file(text);
    let uncached = crate::semantic::inference_memo::without_memo(|| single_file(text));
    assert_eq!(report.items, uncached.items, "{text}");
    report
}

fn verify(text: &str, expected: &[(DiagnosticCode, &str, &str)]) {
    let report = checked_report(text);
    assert_eq!(
        report.items.len(),
        expected.len(),
        "{text}\n{:#?}",
        report.items
    );
    for &(code, context, token) in expected {
        let item = item_at(&report, text, code, context, token);
        if code == MultiValueInSingleContext {
            assert_eq!(
                item.message,
                format!("Multiple-value {token} (uint32, uint32) in single-value context")
            );
        }
    }
}

#[test]
fn counts_all_assignment_forms_and_preserves_the_var_spec_range() {
    for (statement, count, read) in [
        ("a := two()", "1 = 2", "_ = a"),
        ("a := (two())", "1 = 2", "_ = a"),
        ("a, b, c := two()", "3 = 2", "_, _, _ = a, b, c"),
        ("a, b := one()", "2 = 1", "_, _ = a, b"),
        ("a, b := 1", "2 = 1", "_, _ = a, b"),
        ("a := 1, 2", "1 = 2", "_ = a"),
        ("var a = two()", "1 = 2", "_ = a"),
        ("var a uint32 = two()", "1 = 2", "_ = a"),
        ("var a, b, c = two()", "3 = 2", "_, _, _ = a, b, c"),
        ("var a, b, c uint32 = two()", "3 = 2", "_, _, _ = a, b, c"),
        ("_ = two()", "1 = 2", ""),
        ("a = two()", "1 = 2", ""),
        ("a, b, c = two()", "3 = 2", ""),
        ("a := generic[int](1)", "1 = 2", "_ = a"),
        ("a := variadic(1, 2)", "1 = 2", "_ = a"),
    ] {
        let params = if read.is_empty() {
            "a, b, c uint32"
        } else {
            ""
        };
        let text = format!("{HELPERS}func f({params}) {{ {statement}; {read} }}\n");
        let report = checked_report(&text);
        assert_eq!(report.items.len(), 1, "{text}\n{:#?}", report.items);
        let item = item_at(
            &report,
            &text,
            AssignmentCountMismatch,
            statement,
            statement.trim_start_matches("var "),
        );
        assert_eq!(item.message, format!("Assignment count mismatch: {count}"));
    }
    verify(
        &format!("{HELPERS}var a = two()\nvar (\n b, c, d uint32 = two()\n)\n"),
        &[
            (AssignmentCountMismatch, "var a = two()", "a = two()"),
            (
                AssignmentCountMismatch,
                "b, c, d uint32 = two()",
                "b, c, d uint32 = two()",
            ),
        ],
    );
}

#[test]
fn valid_forwarding_bindings_and_existing_diagnostics() {
    let text = format!(
        "{HELPERS}{}",
        r#"
var a, b = two()
var c, d uint32 = (two())
func forward() (uint32, uint32) { return two() }
func f() {
    x, y := two()
    x, z := (two())
    x, _ = two()
    _, _, _ = x, y, z
    _, _ = generic(1)
    _, _ = generic[uint32](1)
    _, _ = variadic(1, 2)
    foo(two())
    take(two())
    none()
    defer none()
    go none()
}
"#
    );
    verify(&text, &[]);
    let invalid = format!(
        "{HELPERS}{}",
        r#"
func bad() uint32 { return two() }
func check(n int) {
    foo(one())
    n := 1
    n, x := two()
    _ = x
    q := nil
    _ = q
    const fixed = 1
    fixed = 2
    a, b := Missing()
    _, _ = a, b
}
"#
    );
    verify(
        &invalid,
        &[
            (ReturnArity, "return two() }\nfunc check", "return two()"),
            (CallArity, "foo(one())", "(one())"),
            (ShortVarNoNewVars, "n := 1", ":="),
            (TypeMismatch, "n, x := two()", "two()"),
            (NilWithoutType, "q := nil", "nil"),
            (ConstReassign, "fixed = 2", "fixed"),
            (NameUnresolved, "Missing()", "Missing"),
        ],
    );
}

#[test]
fn single_value_consumers_report_only_the_offending_call() {
    for (statement, code, token) in [
        ("_ = two() + 1", MultiValueInSingleContext, "two()"),
        ("_ = two() + true", MultiValueInSingleContext, "two()"),
        ("_ = (two())[0]", MultiValueInSingleContext, "two()"),
        ("two()[0] = 1", MultiValueInSingleContext, "two()"),
        ("foo(1, two())", MultiValueInSingleContext, "two()"),
        ("foo(two() + 1)", MultiValueInSingleContext, "two()"),
        ("_, _ = two() + 1", MultiValueInSingleContext, "two()"),
        ("_ = uint32(two())", MultiValueInSingleContext, "two()"),
        (
            "a, b := two(), 1; _, _ = a, b",
            MultiValueInSingleContext,
            "two()",
        ),
        ("a := none(); _ = a", NoValue, "none()"),
        ("var a = none(); _ = a", NoValue, "none()"),
        ("var a int; a = none(); _ = a", NoValue, "none()"),
        ("foo(none())", NoValue, "none()"),
        ("_, _ = none() + 1", NoValue, "none()"),
        ("_ = (none()) + 2", NoValue, "none()"),
        ("_ = none()[0]", NoValue, "none()"),
        ("_ = println(1)", NoValue, "println(1)"),
    ] {
        let text = format!("{HELPERS}func test() {{ {statement} }}\n");
        verify(&text, &[(code, statement, token)]);
    }
}

#[test]
fn invalid_scalar_results_propagate_through_conversions_and_indices() {
    for (call, code) in [("two()", MultiValueInSingleContext), ("none()", NoValue)] {
        for statement in [
            format!("_ = int({call}) + true"),
            format!("foo({call}[0])"),
            format!("foo(({call}+1)[0])"),
            format!("foo((+{call})[0])"),
            format!("foo(s[{call}])"),
            format!("s[{call}] = 1"),
            format!("_ = s[{call}][0]"),
            format!("foo(int({call}))"),
            format!("foo(int(int({call})))"),
            format!("_ = s[int({call})][0]"),
        ] {
            let text = format!("{HELPERS}func test(s []int) {{ {statement} }}\n");
            verify(&text, &[(code, &statement, call)]);
        }
    }
}

#[test]
fn invalid_or_unknown_slots_keep_sibling_type_checks() {
    for (call, code, token) in [
        ("Missing()", NameUnresolved, "Missing"),
        ("none()", NoValue, "none()"),
        ("two()", MultiValueInSingleContext, "two()"),
    ] {
        for statement in [
            format!(r#"foo("x", {call})"#),
            format!(r#"foo({call}, "x")"#),
            format!(r#"a, b = "x", {call}"#),
            format!(r#"var c, d int = "x", {call}; _, _ = c, d"#),
            format!(r#"return "x", {call}"#),
        ] {
            let tail = if statement.starts_with("return") {
                ""
            } else {
                "; return a, b"
            };
            let text = format!("{HELPERS}func test(a, b int) (int, int) {{ {statement}{tail} }}\n");
            verify(
                &text,
                &[
                    (TypeMismatch, &statement, "\"x\""),
                    (code, &statement, token),
                ],
            );
        }
    }
    verify(
        &format!("{HELPERS}func f() {{ _ = 1, Missing() }}\n"),
        &[
            (
                AssignmentCountMismatch,
                "_ = 1, Missing()",
                "_ = 1, Missing()",
            ),
            (NameUnresolved, "Missing()", "Missing"),
        ],
    );
}

#[test]
fn comma_ok_is_contextual_and_supplies_a_bool() {
    for expr in ["m[k]", "x.(int)", "<-ch"] {
        let text = format!(
            r#"package sample
var m map[string]int
var k string
var x any
var ch chan int
var global, found = (({expr}))
var _ int = found
func f() {{
    v, ok := (({expr}))
    v, ok = {expr}
    var w, other = ({expr})
    _, _, _, _ = v, w, ok, other
    _ = {expr}
    var _ string = v
    var _ int = ok
    var _ int = other
    _, _, _ = {expr}
}}
"#
        );
        verify(
            &text,
            &[
                (TypeMismatch, "int = found", "found"),
                (TypeMismatch, "string = v", "v"),
                (TypeMismatch, "int = ok", "ok"),
                (TypeMismatch, "int = other", "other"),
                (
                    AssignmentCountMismatch,
                    &format!("_, _, _ = {expr}"),
                    &format!("_, _, _ = {expr}"),
                ),
            ],
        );
    }
    verify(
        r#"package sample
func f(xs []int, arr [2]int, s string, m map[string]int) {
    _, _ = xs[0]
    _, _ = arr[0]
    _, _ = s[0]
    var n int
    _, n = m["k"]
    _ = n
}
"#,
        &[
            (AssignmentCountMismatch, "_, _ = xs[0]", "_, _ = xs[0]"),
            (AssignmentCountMismatch, "_, _ = arr[0]", "_, _ = arr[0]"),
            (AssignmentCountMismatch, "_, _ = s[0]", "_, _ = s[0]"),
            (TypeMismatch, "n = m[\"k\"]", "m[\"k\"]"),
        ],
    );
}

#[test]
fn mismatched_declaration_keeps_first_type_and_reports_both_index_errors() {
    for text in [
        ORIGINAL.to_owned(),
        ORIGINAL.replace("\ta", "\t/*🙂*/ a").replace('\n', "\r\n"),
    ] {
        let report = checked_report(&text);
        assert_eq!(report.items.len(), 3, "{:#?}", report.items);
        for (code, context, token, message) in [
            (
                AssignmentCountMismatch,
                "a := ReturnTwo()",
                "a := ReturnTwo()",
                "Assignment count mismatch: 1 = 2",
            ),
            (
                InvalidIndex,
                "a[0] = 1",
                "a",
                "Invalid operation: 'a[0]' (type 'uint32' does not support indexing)",
            ),
            (NotAssignable, "a[0] = 1", "a[0]", "Cannot assign to a[0]"),
        ] {
            let item = item_at(&report, &text, code, context, token);
            assert_eq!(item.message, message);
            assert_eq!(item.severity, DiagnosticSeverity::Error);
        }
    }
}

#[test]
fn rejects_known_non_indexable_operands_without_skipping_sibling_checks() {
    for ty in ["uint32", "struct{ Field int }", "chan int", "*[]int", "T"] {
        let text = format!("package sample\nfunc f[T any](x {ty}) {{ _ = x[0]; x[1] = 1 }}\n");
        verify(
            &text,
            &[
                (InvalidIndex, "x[0]", "x"),
                (InvalidIndex, "x[1]", "x"),
                (NotAssignable, "x[1]", "x[1]"),
            ],
        );
    }
    verify(
        r#"package sample
func f(x uint32, n int) {
    x[0], n = 1
    x[1], n = 1, "bad"
    _ = n
}
"#,
        &[
            (AssignmentCountMismatch, "x[0], n = 1", "x[0], n = 1"),
            (InvalidIndex, "x[0]", "x"),
            (NotAssignable, "x[0]", "x[0]"),
            (InvalidIndex, "x[1]", "x"),
            (NotAssignable, "x[1]", "x[1]"),
            (TypeMismatch, "1, \"bad\"", "\"bad\""),
        ],
    );
}

#[test]
fn distinguishes_addressability_map_keys_and_string_bytes() {
    let text = r#"package sample
type MyStr string
type List []int
func f(s string, t MyStr, xs List, a [2]int, p *[2]int, m map[string]int) {
    xs[0] = 1
    a[0] += 1
    p[0] = 1
    m["k"] += 2
    m["a"] = "bad"
    _ = m[1]
    m[2] = 3
    var _ byte = s[0]
    var _ uint8 = t[0]
    var _ string = s[1]
    var _ string = t[1]
    var _ string = "hi"[0]
    _ = [2]int{}[1]
    s[0] = 'a'
    t[2] += 1
    [2]int{}[0] = 1
    []int{0}[0] = 1
    _ = a[-1]
    _ = s[1:]
}
"#;
    verify(
        text,
        &[
            (TypeMismatch, "m[\"a\"] = \"bad\"", "\"bad\""),
            (TypeMismatch, "m[1]", "1"),
            (TypeMismatch, "m[2]", "2"),
            (TypeMismatch, "string = s[1]", "s[1]"),
            (TypeMismatch, "string = t[1]", "t[1]"),
            (TypeMismatch, "string = \"hi\"[0]", "\"hi\"[0]"),
            (NotAssignable, "s[0] = 'a'", "s[0]"),
            (NotAssignable, "t[2] +=", "t[2]"),
            (NotAssignable, "[2]int{}[0] = 1", "[2]int{}[0]"),
        ],
    );
}

#[test]
fn generic_indices_separate_instantiation_constraints_and_unknowns() {
    let text = r#"package sample
type Box[T any] struct{ Item T }
func F[T any](n T) T { return n }
func use(callbacks []func(int), i, x int) {
    _ = F[int]
    _ = F[int](1)
    _ = Box[int]{Item: 1}
    callbacks[i](x)
}
func both[T ~[]byte | ~string](x T) {
    var _ byte = x[0]
    var _ string = x[1]
    x[2] = 1
}
func slice[T ~[]byte](x T) { x[0] = 1; var _ byte = x[1] }
func dict[T ~map[string]int](x T) {
    x["k"] = 1
    v, ok := (x["k"])
    var _ int = v
    var _ bool = ok
    var _ int = ok
    _ = x[42]
}
type Sequence interface { ~[]int | ~[3]int }
func complex[T Sequence](x T) { _ = x[0] }
func missing() { _ = unresolved[0]; u, v := unknown[1]; _, _ = u, v }
"#;
    verify(
        text,
        &[
            (TypeMismatch, "string = x[1]", "x[1]"),
            (NotAssignable, "x[2] = 1", "x[2]"),
            (TypeMismatch, "int = ok", "ok"),
            (TypeMismatch, "x[42]", "42"),
            (NameUnresolved, "unresolved[0]", "unresolved"),
            (NameUnresolved, "unknown[1]", "unknown"),
        ],
    );
}

#[test]
fn dereferenced_conversions_are_assignable_but_plain_calls_are_not() {
    let text = r#"package sample
func get() int { return 1 }
func f(p *[]byte, q *[]rune, s []byte, r []rune) {
    *(*[]byte)(p) = s
    *(*[]rune)(q) = r
    get() = 2
}
"#;
    verify(text, &[(NotAssignable, "get() = 2", "get()")]);
}

#[test]
fn constraint_interfaces_survive_generic_calls() {
    verify(
        r#"package sample
type Seq interface{ ~[]int }
type Embedded interface{ Seq }
func id[X any](v X) X { return v }
func a[T Seq](x T) { id(x)[0] = 1 }
func b[T interface{ ~[]int }](x T) { id(x)[0] = 1 }
func c[T interface{ ~[]int; M() }](x T) { id(x)[0] = 1 }
func d[T interface{ ~map[int]int }](x T) { id(x)[0] = 1 }
func e[T Embedded](x T) { id(x)[0] = 1 }
func f[T interface{ Seq }](x T) { id(x)[0] = 1 }
func g[T interface{ ~[]int | ~[3]int }](x T) { _ = id(x)[0] }
"#,
        &[],
    );
    verify(
        "package sample\nfunc f(x interface{ M() }) { _ = x[0] }\n",
        &[(InvalidIndex, "x[0]", "x")],
    );
}

#[test]
fn container_parameters_shadow_package_types() {
    verify(
        r#"package sample
type K int
type T int
func a[K ~string](m map[K]int) { _ = m["a"] }
func b[T ~[]byte](s []T) { s[0][0] = 1 }
func c[T ~[]byte](m map[int]T) { m[0][0] = 1 }
func d[K ~string, T ~map[K]int](m T) { _ = m["a"] }
"#,
        &[],
    );
    verify(
        r#"package sample
type K int
func f[K ~string](m map[K]int) {
    v, ok := m["a"]
    var _ string = v
    var _ int = ok
}
"#,
        &[
            (TypeMismatch, "string = v", "v"),
            (TypeMismatch, "int = ok", "ok"),
        ],
    );
}

#[test]
fn local_type_declarations_and_aliases_shadow_package_types() {
    verify(
        r#"package sample
type K int
type S int
func key() {
    type K string
    var m map[K]int
    _ = m["a"]
}
func alias() {
    type K = string
    var m map[K]int
    _ = m["a"]
}
func slice() {
    type S []int
    var s S
    s[0] = 1
}
func nested() {
    type K string
    type S []int
    var xs []S
    var m map[K]S
    xs[0][0] = 1
    m["a"][0] = 1
}
func aliases() {
    type K = string
    type S = []int
    var xs []S
    var m map[K]S
    xs[0][0] = 1
    m["a"][0] = 1
}
func declaredOutside() {
    type K = string
    type S []int
    type Dict map[K]S
    {
        type K int
        var d Dict
        d["a"][0] = 1
        var k K
        _ = k
    }
}
func recursive() {
    type S []S
    var s S
    s[0][0] = nil
}
"#,
        &[],
    );
}

#[test]
fn local_container_types_keep_known_checks_and_respect_block_scope() {
    verify(
        r#"package sample
type K int
type S int
func f() {
    var before map[K]int
    _ = before["before"]
    {
        type K = string
        type S []int
        var m map[K]S
        var s S
        _ = m[1]
        s[0] = "bad"
        m["ok"][0] = "bad value"
    }
    var after map[K]int
    _ = after["after"]
}
"#,
        &[
            (TypeMismatch, r#"before["before"]"#, r#""before""#),
            (TypeMismatch, "m[1]", "1"),
            (TypeMismatch, r#"s[0] = "bad""#, r#""bad""#),
            (
                TypeMismatch,
                r#"m["ok"][0] = "bad value""#,
                r#""bad value""#,
            ),
            (TypeMismatch, r#"after["after"]"#, r#""after""#),
        ],
    );
}

#[test]
fn nested_types_capture_lexical_parameters_before_package_names() {
    verify(
        r#"package sample
type K int
type T int
func param[K ~string](get func() map[K]int) { _ = get()["x"] }
func field[T ~[]byte](x struct{ s []T }) { x.s[0][0] = 1 }
func closure[K ~string](m map[K]int) {
    get := func() map[K]int { return m }
    _ = get()["x"]
}
func method[K ~string](x interface{ Get() map[K]int }) { _ = x.Get()["x"] }
func nested[K ~string](x struct{ get func() map[K]int }) { _ = x.get()["x"] }
func local[K ~string]() {
    type Getter func() map[K]int
    var get Getter
    _ = get()["x"]
}
"#,
        &[],
    );
    // Retaining an opaque key must not discard the known map value type.
    verify(
        r#"package sample
type K int
func f[K ~string](get func() map[K]int) { var _ string = get()["x"] }
"#,
        &[(TypeMismatch, r#"string = get()["x"]"#, r#"get()["x"]"#)],
    );
}

#[test]
fn shadowed_byte_and_uint8_preserve_read_only_string_indices() {
    verify(
        r#"package sample
type byte int
type uint8 int
type Text string
func f(s string, t Text) {
    _ = s[0]
    s[0] = 1
    t[1] += 1
    _, _ = s[2]
}
func generic[T ~string](x T) { _ = x[0]; x[1] = 1 }
"#,
        &[
            (NotAssignable, "s[0] = 1", "s[0]"),
            (NotAssignable, "t[1] += 1", "t[1]"),
            (AssignmentCountMismatch, "_, _ = s[2]", "_, _ = s[2]"),
            (NotAssignable, "x[1] = 1", "x[1]"),
        ],
    );
}

#[test]
fn synthetic_index_and_comma_ok_types_ignore_package_shadowing() {
    verify(
        r#"package sample
type byte string
type bool int
var m map[int]int
var _, found = m[0]
func f(s string) {
    var _ uint8 = s[0]
    if _, ok := m[0]; ok {}
    if found {}
}
"#,
        &[],
    );
    verify(
        "package sample\ntype byte string\ntype uint8 int\nfunc f(s string) { _ = s[0] }\n",
        &[],
    );
}

#[test]
fn indexed_callees_check_keys_and_containers_after_disambiguation() {
    verify(
        r#"package sample
type Box[T any] struct{}
func F[T any](x T) T { return x }
func f(m map[string]func(int), callbacks []func(int), n, i int) {
    m[i](1)
    n[i](1)
    callbacks[i](1)
    _ = F[int](1)
    _ = Box[int]{}
    _ = Box[int](Box[int]{})
}
"#,
        &[(TypeMismatch, "m[i]", "i"), (InvalidIndex, "n[i]", "n")],
    );
}

#[test]
fn cgo_results_do_not_invent_count_or_index_errors() {
    let text = r#"package sample
import "C"
func f() {
    value, err := C.unknown()
    _, _ = value, err
    _ = value[0]
    value[1] = 7
    _ = 1 + true
}
"#;
    verify(text, &[(TypeInvalidOperation, "1 + true", "+")]);
}

#[test]
fn unknown_pointer_types_skip_index_checks_in_intact_code() {
    let text = r#"package sample
func f() {
    var x *Missing
    _ = x[0]
    x[1] = 7
    _ = 1 + true
}
"#;
    verify(
        text,
        &[
            (TypeUnresolved, "*Missing", "Missing"),
            (TypeInvalidOperation, "1 + true", "+"),
        ],
    );
}

#[test]
fn damaged_statements_do_not_create_count_or_index_errors() {
    let text = r#"package sample
func f() {
    x, y := missing()
    _ = x[0]
    y[1] = 7
    _ = (1 + )
}
"#;
    let report = checked_report(text);
    assert!(report.items.iter().any(|item| item.code == SyntaxError));
    assert!(
        report.items.iter().all(|item| !matches!(
            item.code,
            AssignmentCountMismatch
                | InvalidIndex
                | NotAssignable
                | MultiValueInSingleContext
                | NoValue
        )),
        "{:#?}",
        report.items
    );
}
