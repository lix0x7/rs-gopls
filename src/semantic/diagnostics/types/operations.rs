//! Expression results for one diagnostics walk. The shared resolver has no
//! expected type in its keys, so keep untyped values and unresolved shifts here.
use std::collections::HashMap;

use super::*;

#[derive(Default)]
pub(in crate::semantic::diagnostics) struct Operations<'w> {
    // A tree-sitter node id is unique within this document's tree. Cache
    // the raw result, including failures, before applying a destination type.
    expressions: HashMap<usize, (usize, Operand<'w>)>,
    pub(super) invalid_values: HashSet<usize>,
    reported_shifts: HashSet<usize>,
}

impl<'w> Operations<'w> {
    fn cached(&self, node: Node<'_>, depth: usize) -> Option<&Operand<'w>> {
        let (at_depth, result) = self.expressions.get(&node.id())?;
        // A depth-limited parent must not prevent checking its subtree
        // with a larger remaining budget when the walk reaches it.
        (depth >= *at_depth || !matches!(result, Unknown)).then_some(result)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Constness {
    Constant,
    Runtime,
    Unknown,
}

impl Constness {
    fn both(self, other: Self) -> Self {
        match (self, other) {
            (Self::Runtime, _) | (_, Self::Runtime) => Self::Runtime,
            (Self::Constant, Self::Constant) => Self::Constant,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum UntypedKind {
    Bool,
    // Numeric constants are promoted in this order.
    Int,
    Rune,
    Float,
    Complex,
    String,
    Nil,
}

impl UntypedKind {
    fn shape(self) -> Shape {
        match self {
            Self::Bool => Shape::Bool,
            Self::Int | Self::Rune => Shape::Integer,
            Self::Float => Shape::Float,
            Self::Complex => Shape::Complex,
            Self::String => Shape::String,
            Self::Nil => Shape::Nil,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Int => "int",
            Self::Rune => "rune",
            Self::Float => "float64",
            Self::Complex => "complex128",
            Self::String => "string",
            Self::Nil => "nil",
        }
    }
}

#[derive(Clone)]
enum Operand<'w> {
    Typed(Ty<'w>, Constness),
    Untyped(UntypedKind),
    // Untyped arithmetic around a shift also depends on the enclosing
    // context. Keep the source tokens through parentheses, signs and sums.
    PendingShift {
        kind: UntypedKind,
        operators: Vec<Bytes<usize>>,
    },
    Unknown,
    Invalid,
}

use Operand::{Invalid, PendingShift, Typed, Unknown, Untyped};

impl<'w> Operand<'w> {
    fn shape(&self, resolver: &mut Resolver<'w, '_>) -> Result<Option<Shape>> {
        match self {
            Typed(ty, _) => shape(resolver, ty),
            Untyped(kind) | PendingShift { kind, .. } => Ok(Some(kind.shape())),
            Unknown | Invalid => Ok(None),
        }
    }

    fn name(&self) -> String {
        match self {
            Typed(ty, _) => type_name(ty),
            Untyped(UntypedKind::Nil) => "nil".into(),
            Untyped(kind) | PendingShift { kind, .. } => format!("untyped {}", kind.name()),
            Unknown | Invalid => unreachable!(),
        }
    }

    fn constness(&self) -> Constness {
        match self {
            Typed(_, constant) => *constant,
            Untyped(UntypedKind::Nil) | PendingShift { .. } => Constness::Runtime,
            Untyped(_) => Constness::Constant,
            Unknown | Invalid => Constness::Unknown,
        }
    }

    fn default_type(self, analysis: &Analysis<'_, 'w, '_>) -> Option<Ty<'w>> {
        match self {
            Typed(ty, _) => Some(ty),
            Untyped(UntypedKind::Nil) | Invalid | Unknown => None,
            Untyped(kind) | PendingShift { kind, .. } => {
                (!analysis.locals.globals.contains_key(kind.name()))
                    .then(|| Ty::named(analysis.package, kind.name()))
            }
        }
    }

    fn promote(left: &Self, right: &Self) -> (Self, Shape) {
        let mut operators = Vec::new();
        let mut kind_of = |value: &Self| match value {
            PendingShift {
                kind,
                operators: pending,
            } => {
                operators.extend_from_slice(pending);
                *kind
            }
            Untyped(kind) => *kind,
            _ => unreachable!(),
        };
        let kind = kind_of(left).max(kind_of(right));
        let result = if operators.is_empty() {
            Untyped(kind)
        } else {
            PendingShift { kind, operators }
        };
        (result, kind.shape())
    }
}

impl<'w> Analysis<'_, 'w, '_> {
    // When a value is already invalid, an outer count mismatch would
    // describe a consequence of the error rather than an independent fault.
    pub(super) fn invalid_operation_in(&mut self, values: &[Node<'_>]) -> Result<bool> {
        for expr in values {
            if self.invalid_operand(*expr, 0)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn invalid_operand(&mut self, expr: Node<'_>, depth: usize) -> Result<bool> {
        let node = unparen(expr);
        if is_call(node) || node.kind() == "index_expression" {
            // Inference propagates invalidity through conversions and indices.
            // Re-evaluating the atom here would revisit each conversion input.
            self.inferred_at(node, depth)?;
            return Ok(self.operations.invalid_values.contains(&node.id()));
        }
        Ok(
            matches!(node.kind(), "binary_expression" | "unary_expression")
                && matches!(self.operand(node, depth)?, Invalid),
        )
    }

    pub(super) fn check_operation(&mut self, node: Node<'_>) -> Result<()> {
        if self.operations.cached(node, 0).is_none() {
            self.operand(node, 0)?;
        }
        Ok(())
    }

    pub(super) fn check_compound(
        &mut self,
        left: Node<'_>,
        op: Node<'_>,
        right: Node<'_>,
    ) -> Result<()> {
        // x op= y has exactly the operator and result type of x op (y).
        // Keep the whole assignment token for the diagnostic.
        self.binary(left, op, right, 0)?;
        Ok(())
    }

    pub(super) fn variable_type(&mut self, node: Node<'_>, depth: usize) -> Result<Option<Ty<'w>>> {
        let result = self.operand(node, depth)?;
        if self.invalid_shift_context(&result, None)? {
            return Ok(None);
        }
        Ok(result.default_type(self))
    }

    pub(super) fn check_default(&mut self, value: Node<'_>) -> Result<()> {
        if matches!(
            unparen(value).kind(),
            "unary_expression" | "binary_expression"
        ) {
            let result = self.operand(value, 0)?;
            self.invalid_shift_context(&result, None)?;
        }
        Ok(())
    }

    pub(super) fn condition_shape(&mut self, node: Node<'_>) -> Result<Option<Shape>> {
        let result = self.operand(node, 0)?;
        if self.invalid_shift_context(&result, None)? {
            return Ok(None);
        }
        result.shape(&mut self.resolver)
    }

    pub(super) fn value_type(
        &mut self,
        node: Node<'_>,
        expected: &Ty<'w>,
    ) -> Result<Option<(Ty<'w>, bool)>> {
        let result = self.operand(node, 0)?;
        if self.invalid_shift_context(&result, Some(expected))? {
            return Ok(None);
        }
        let untyped = !matches!(result, Typed(..));
        Ok(result.default_type(self).map(|ty| (ty, untyped)))
    }

    fn invalid_shift_context(
        &mut self,
        value: &Operand<'w>,
        expected: Option<&Ty<'w>>,
    ) -> Result<bool> {
        let PendingShift { kind, operators } = value else {
            return Ok(false);
        };
        let target = match expected {
            Some(ty) if ty.type_parameter_name.is_some() => return Ok(false),
            Some(ty) => match shape(&mut self.resolver, ty)? {
                Some(Shape::Interface) => kind.shape(),
                Some(target) => target,
                None => return Ok(false),
            },
            None => kind.shape(),
        };
        if target == Shape::Integer {
            return Ok(false);
        }
        for range in operators {
            if self.operations.reported_shifts.insert(range.start) {
                self.error_bytes(
                    DiagnosticCode::TypeInvalidOperation,
                    range.clone(),
                    "Shifted operand must have integer type",
                );
            }
        }
        Ok(true)
    }

    fn operand(&mut self, node: Node<'_>, depth: usize) -> Result<Operand<'w>> {
        checkpoint(self.cancelled)?;
        if depth >= MAX_TYPE_DEPTH
            || !clean_inference_node(node)
            || self.locals.may_have_recovered_binding(node)
        {
            self.resolver.inference_memo.transient();
            return Ok(Unknown);
        }
        let node = unparen(node);
        if !matches!(node.kind(), "unary_expression" | "binary_expression") {
            return self.atom(node, depth);
        }
        if let Some(result) = self.operations.cached(node, depth) {
            return Ok(result.clone());
        }
        let Some(op) = node.child_by_field_name("operator") else {
            return Ok(Unknown);
        };
        let result = match (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
            node.child_by_field_name("operand"),
        ) {
            (Some(left), Some(right), _) => self.binary(left, op, right, depth)?,
            (_, _, Some(operand)) if matches!(op.kind(), "+" | "-" | "^" | "!") => {
                self.unary(op, operand, depth)?
            }
            // Address, dereference, and receive stay with the resolver.
            _ => self.atom(node, depth)?,
        };
        if matches!(result, Invalid) {
            self.operations.invalid_values.insert(node.id());
        }
        self.operations
            .expressions
            .insert(node.id(), (depth, result.clone()));
        Ok(result)
    }

    fn atom(&mut self, node: Node<'_>, depth: usize) -> Result<Operand<'w>> {
        use UntypedKind as U;
        let mut constant = Constness::Runtime;
        match node.kind() {
            "int_literal" => return Ok(Untyped(U::Int)),
            "rune_literal" => return Ok(Untyped(U::Rune)),
            "float_literal" => return Ok(Untyped(U::Float)),
            "imaginary_literal" => return Ok(Untyped(U::Complex)),
            "raw_string_literal" | "interpreted_string_literal" => return Ok(Untyped(U::String)),
            "true" | "false" if self.universe(node) => return Ok(Untyped(U::Bool)),
            "nil" if self.universe(node) => return Ok(Untyped(U::Nil)),
            "iota" if self.universe(node) => return Ok(Untyped(U::Int)),
            _ if declarations::is_identifier(node) => {
                let name = self.text(node);
                if let Some(binding) = self.locals.lookup(node, name) {
                    if binding.recovered || binding.is_type() {
                        return Ok(Unknown);
                    }
                    if binding.kind == "const_spec" {
                        if binding.explicit_type.is_none() {
                            return match binding.initializer {
                                Some(init) if binding.result_index == 0 => {
                                    self.operand(init, depth + 1)
                                }
                                _ => Ok(Unknown),
                            };
                        }
                        constant = Constness::Constant;
                    }
                } else {
                    // The symbol index stores Value(None) for constants
                    // without a declared type. Never guess their default type.
                    constant = match self.locals.globals.get(name) {
                        Some(OutlineKind::Constant) => Constness::Constant,
                        Some(_) => Constness::Runtime,
                        None => Constness::Unknown, // possibly a dot import
                    };
                }
            }
            "selector_expression" if self.is_imported_callee(node) => {
                // Imported variables are addressable, constants are not.
                // InferredValue/Value(None) still go through the index below.
                constant = Constness::Constant;
            }
            _ => {}
        }
        let Some(ty) = self.inferred_at(node, depth)? else {
            return Ok(if self.operations.invalid_values.contains(&node.id()) {
                Invalid
            } else {
                Unknown
            });
        };
        if ty.type_expression
            || ty.type_parameter_name.is_some()
            || matches!(ty.kind, TypeKind::Parameter(_))
            || sdk_placeholder(&ty)
        {
            return Ok(Unknown);
        }
        if matches!(
            node.kind(),
            "call_expression" | "type_conversion_expression"
        ) {
            let conversion = match node.child_by_field_name("function").map(unparen) {
                Some(callee) if callee.kind() == "identifier" && self.universe(callee) => {
                    if matches!(self.text(callee), "len" | "cap") {
                        constant = self.length_constness(node, depth)?;
                    }
                    is_predeclared_type(self.text(callee))
                }
                Some(callee) => {
                    let target = self.inferred_at(callee, depth + 1)?;
                    if target.as_ref().is_some_and(|t| t.package.id() == "unsafe") {
                        // Sizeof, Offsetof and Alignof can be constants.
                        constant = Constness::Unknown;
                    }
                    target.is_some_and(|t| t.type_expression)
                }
                None => node
                    .child_by_field_name("type")
                    .is_some_and(|n| unparen(n).kind() != "generic_type"),
            };
            if conversion && let [arg] = argument_nodes(node).as_slice() {
                let input = self.operand(*arg, depth + 1)?;
                if matches!(input, Invalid) || self.invalid_shift_context(&input, Some(&ty))? {
                    return Ok(Invalid);
                }
                constant = input.constness();
            }
        } else if ty.addressable {
            constant = Constness::Runtime;
        }
        Ok(Typed(ty, constant))
    }

    fn length_constness(&mut self, call: Node<'_>, depth: usize) -> Result<Constness> {
        let args = argument_nodes(call);
        let [arg] = args.as_slice() else {
            return Ok(Constness::Unknown);
        };
        let value = self.operand(*arg, depth + 1)?;
        Ok(match value.shape(&mut self.resolver)? {
            Some(Shape::Map | Shape::Slice | Shape::Channel) => Constness::Runtime,
            Some(Shape::String) => value.constness(),
            // Arrays and pointers to arrays require checking for function
            // calls and receives, even if the argument is a variable.
            _ => Constness::Unknown,
        })
    }

    fn invalid_operation(
        &mut self,
        op: Node<'_>,
        left: &Operand<'w>,
        right: Option<&Operand<'w>>,
    ) -> Operand<'w> {
        let types = match right {
            Some(right) => format!("{} and {}", left.name(), right.name()),
            None => left.name(),
        };
        self.error(
            DiagnosticCode::TypeInvalidOperation,
            op,
            format!(
                "Invalid operation: operator {} cannot be applied to {types}",
                op.kind()
            ),
        );
        Invalid
    }

    fn unary(&mut self, op: Node<'_>, node: Node<'_>, depth: usize) -> Result<Operand<'w>> {
        let value = self.operand(node, depth + 1)?;
        let Some(kind) = value.shape(&mut self.resolver)? else {
            return Ok(value);
        };
        let valid = match op.kind() {
            "+" | "-" => kind.numeric(),
            "^" => kind == Shape::Integer,
            "!" => kind == Shape::Bool,
            _ => unreachable!(),
        };
        if !valid {
            return Ok(self.invalid_operation(op, &value, None));
        }
        Ok(value)
    }

    fn binary(
        &mut self,
        lhs: Node<'_>,
        token: Node<'_>,
        rhs: Node<'_>,
        depth: usize,
    ) -> Result<Operand<'w>> {
        let left = self.operand(lhs, depth + 1)?;
        let right = self.operand(rhs, depth + 1)?;
        if matches!(left, Invalid) || matches!(right, Invalid) {
            return Ok(Invalid);
        }
        let (Some(l), Some(r)) = (
            left.shape(&mut self.resolver)?,
            right.shape(&mut self.resolver)?,
        ) else {
            return Ok(Unknown);
        };
        let op = match token.kind() {
            "==" | "!=" | "<=" | ">=" => token.kind(),
            kind => kind.trim_end_matches('='),
        };
        if matches!(op, "<<" | ">>") {
            if !shift_operand(&left, l, self.text(unparen(lhs)), false)
                || !shift_operand(&right, r, self.text(unparen(rhs)), true)
            {
                return Ok(self.invalid_operation(token, &left, Some(&right)));
            }
            return Ok(match left {
                Typed(ty, constant) => Typed(ty, constant.both(right.constness())),
                Untyped(kind) => match right.constness() {
                    Constness::Constant => Untyped(if kind == UntypedKind::Rune {
                        kind
                    } else {
                        UntypedKind::Int
                    }),
                    Constness::Runtime => PendingShift {
                        kind,
                        operators: vec![token.byte_range()],
                    },
                    Constness::Unknown => Unknown,
                },
                pending @ PendingShift { .. } => pending,
                _ => unreachable!(),
            });
        }

        let equality = matches!(op, "==" | "!=");
        let ordered = matches!(op, "<" | "<=" | ">" | ">=");
        let boolean = Untyped(UntypedKind::Bool);
        if equality && (l == Shape::Nil || r == Shape::Nil) {
            let other = if l == Shape::Nil { r } else { l };
            return Ok(
                if matches!(
                    other,
                    Shape::Pointer
                        | Shape::Slice
                        | Shape::Map
                        | Shape::Function
                        | Shape::Channel
                        | Shape::Interface
                ) {
                    boolean
                } else {
                    self.invalid_operation(token, &left, Some(&right))
                },
            );
        }
        // A typed peer supplies the context even for a shift nested inside
        // untyped arithmetic. Comparisons default two untyped peers together.
        if let Typed(ty, _) = &left
            && self.invalid_shift_context(&right, Some(ty))?
        {
            return Ok(Invalid);
        }
        if let Typed(ty, _) = &right
            && self.invalid_shift_context(&left, Some(ty))?
        {
            return Ok(Invalid);
        }
        if equality {
            if self.incomparable(&left, l)? || self.incomparable(&right, r)? {
                return Ok(self.invalid_operation(token, &left, Some(&right)));
            }
            if l == Shape::Interface || r == Shape::Interface {
                // An untyped peer acquires its default type when assigned
                // to an interface. Only reject a proven missing method.
                let (interface, peer) = if l == Shape::Interface {
                    (&left, &right)
                } else {
                    (&right, &left)
                };
                if l != r
                    && let Typed(ty, _) = interface
                    && let Some(concrete) = peer.clone().default_type(self)
                    && missing_method(self, ty, &concrete)?.is_some()
                {
                    return Ok(self.invalid_operation(token, &left, Some(&right)));
                }
                return Ok(boolean);
            }
        }

        let constant = left.constness().both(right.constness());
        let (mut result, common) = match (&left, &right) {
            (Typed(a, _), Typed(b, _)) => {
                if l != r || distinct_types(&mut self.resolver, a, b, 0)? {
                    return Ok(self.invalid_operation(token, &left, Some(&right)));
                }
                if equality {
                    return Ok(boolean);
                }
                if (l.numeric() || matches!(l, Shape::Bool | Shape::String))
                    && !same_scalar(&mut self.resolver, a, b)?
                {
                    return Ok(Unknown);
                }
                (Typed(a.clone(), constant), l)
            }
            _ if l != r && !(l.numeric() && r.numeric()) => {
                return Ok(self.invalid_operation(token, &left, Some(&right)));
            }
            (Typed(ty, _), _) => (Typed(ty.clone(), constant), l),
            (_, Typed(ty, _)) => (Typed(ty.clone(), constant), r),
            _ => Operand::promote(&left, &right),
        };
        let valid = match op {
            "+" => common.numeric() || common == Shape::String,
            "-" | "*" | "/" => common.numeric(),
            "%" | "&" | "|" | "^" | "&^" => common == Shape::Integer,
            "&&" | "||" => common == Shape::Bool,
            "==" | "!=" => true,
            "<" | "<=" | ">" | ">=" => {
                matches!(common, Shape::Integer | Shape::Float | Shape::String)
            }
            _ => return Ok(Unknown),
        };
        if !valid {
            return Ok(self.invalid_operation(token, &left, Some(&right)));
        }
        if ordered || equality {
            if self.invalid_shift_context(&result, None)? {
                return Ok(Invalid);
            }
            result = boolean;
        }
        Ok(result)
    }

    fn incomparable(&mut self, value: &Operand<'w>, kind: Shape) -> Result<bool> {
        match kind {
            Shape::Function | Shape::Slice | Shape::Map => Ok(true),
            Shape::Array | Shape::Struct => {
                let Typed(ty, _) = value else {
                    return Ok(false);
                };
                let mut budget = MAX_TYPE_DEPTH;
                self.incomparable_field(ty, &mut budget)
            }
            _ => Ok(false),
        }
    }

    // A struct/array containing a slice, map or function is not comparable.
    // Only report a failure if an actual offending field can be resolved.
    fn incomparable_field(&mut self, ty: &Ty<'w>, budget: &mut usize) -> Result<bool> {
        if *budget == 0 || ty.pointers > 0 {
            return Ok(false);
        }
        *budget -= 1;
        let Some(base) = self.resolver.underlying_type(ty.clone())? else {
            return Ok(false);
        };
        if base.pointers > 0 {
            return Ok(false);
        }
        match &base.kind {
            TypeKind::Function { .. } => return Ok(true),
            TypeKind::Container(c, _) => {
                return match &**c {
                    Container::Slice(_) | Container::Map { .. } => Ok(true),
                    Container::Array { element, .. } => self.incomparable_field(element, budget),
                    Container::Channel { .. } => Ok(false),
                };
            }
            _ => {}
        }
        let Some((file, details, substitutions)) = self.resolver.type_context(&base)? else {
            return Ok(false);
        };
        if !details.structure {
            return Ok(false);
        }
        let index = self.resolver.indexes.file_index(&file)?;
        let fields: Vec<_> = match &base.kind {
            TypeKind::Named { name, .. } => {
                // Hash iteration order must not decide which field is checked
                // before the recursion budget is exhausted.
                let mut fields: Vec<_> = index
                    .symbols
                    .members_of(name)
                    .filter_map(|(_, symbol)| match &symbol.kind {
                        SymbolKind::Value(Some(ty)) => Some((symbol.range.start, ty)),
                        _ => None,
                    })
                    .take(*budget + 1)
                    .collect();
                if fields.len() > *budget {
                    return Ok(false);
                }
                fields.sort_unstable_by_key(|(pos, _)| *pos);
                fields.into_iter().map(|(_, ty)| ty.clone()).collect()
            }
            TypeKind::Inline { shape, .. } => shape
                .fields
                .iter()
                .filter_map(|f| f.ty.clone())
                .take(*budget)
                .collect(),
            _ => return Ok(false),
        };
        for field in fields {
            let imports = &self.resolver.indexes.file_index(&file)?.imports;
            if let Some(ty) = materialize_type(
                self.resolver.workspace,
                base.package,
                &file,
                imports,
                field,
                &substitutions,
            ) && self.incomparable_field(&ty, budget)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

// distinct_types is intentionally a one-sided proof. For arithmetic we
// additionally need a positive identity check before propagating a type.
pub(super) fn same_scalar<'w>(
    resolver: &mut Resolver<'w, '_>,
    a: &Ty<'w>,
    b: &Ty<'w>,
) -> Result<bool> {
    let (Some(a), Some(b)) = (
        resolver.resolve_alias(a.clone())?,
        resolver.resolve_alias(b.clone())?,
    ) else {
        return Ok(false);
    };
    let (
        TypeKind::Named {
            name: l,
            arguments: la,
        },
        TypeKind::Named {
            name: r,
            arguments: ra,
        },
    ) = (&a.kind, &b.kind)
    else {
        return Ok(false);
    };
    if !la.is_empty() || !ra.is_empty() {
        return Ok(false);
    }
    Ok(
        if is_predeclared_type(l) && resolver.type_info(a.package, l)?.is_none() {
            universe_name(l) == universe_name(r) && resolver.type_info(b.package, r)?.is_none()
        } else {
            l == r && a.package.directory_and_name() == b.package.directory_and_name()
        },
    )
}

fn shift_operand(value: &Operand<'_>, kind: Shape, spelling: &str, count: bool) -> bool {
    if !kind.numeric() || (matches!(value, Typed(..)) && kind != Shape::Integer) {
        return false;
    }
    // Decide simple decimal literals exactly. Compound expressions such as
    // 1+0i need constant evaluation before we can reject them.
    let magnitude = spelling.strip_prefix(['+', '-']).unwrap_or(spelling);
    let digits = magnitude.strip_suffix('i').unwrap_or(magnitude);
    if !digits
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'_' | b'.'))
    {
        return true;
    }
    let nonzero = |s: &str| s.bytes().any(|c| matches!(c, b'1'..=b'9'));
    if (magnitude.ends_with('i') || count && spelling.starts_with('-')) && nonzero(digits) {
        return false;
    }
    !digits
        .split_once('.')
        .is_some_and(|(_, fraction)| nonzero(fraction))
}
