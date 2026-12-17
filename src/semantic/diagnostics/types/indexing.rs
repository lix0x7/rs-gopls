//! Classify the base separately from checking the key and the assignment
//! target. A map element is writable even though it is not addressable.
use super::*;

pub(super) enum Index<'w> {
    Element { ty: Ty<'w>, key: Option<Ty<'w>> },
    // Both byte and uint8 are shadowed. We still know that indexing a
    // string yields one value and that this value cannot be assigned to.
    ReadOnlyString,
    Invalid(String),
    Instantiation,
    Unknown,
}

// Tree-sitter can parse m[i](x) as a conversion with a generic_type.
// Share the same value/type disambiguation and key checks in either tree.
fn index_parts(node: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    if node.kind() == "generic_type" {
        let args = explicit_type_arguments(node.child_by_field_name("type_arguments")?);
        let [key] = args.as_slice() else { return None };
        Some((node.child_by_field_name("type")?, *key))
    } else {
        Some((
            node.child_by_field_name("operand")?,
            node.child_by_field_name("index")?,
        ))
    }
}

impl<'s, 'w> Analysis<'s, 'w, '_> {
    pub(super) fn index_info(&mut self, node: Node<'_>, depth: usize) -> Result<Index<'w>> {
        let Some((base, key)) = index_parts(node) else {
            return Ok(Index::Unknown);
        };
        if !clean_inference_node(node) || depth >= MAX_TYPE_DEPTH {
            return Ok(Index::Unknown);
        }
        if self.invalid_operand(key, depth + 1)? {
            self.operations.invalid_values.insert(node.id());
            return Ok(Index::Unknown);
        }
        if let Some((name, constraint)) = self.index_constraint(unparen(base)) {
            return self.constrained_index(name, constraint);
        }
        let raw = unparen(base);
        let inferred = if matches!(raw.kind(), "binary_expression" | "unary_expression")
            || declarations::is_identifier(raw)
                && self
                    .locals
                    .lookup(raw, self.text(raw))
                    .is_some_and(|b| b.kind == "const_spec")
        {
            self.variable_type(base, depth + 1)?
        } else {
            self.inferred_at(base, depth + 1)?
        };
        let Some(ty) = inferred else {
            if self.operations.invalid_values.contains(&raw.id()) {
                self.operations.invalid_values.insert(node.id());
            }
            return Ok(Index::Unknown);
        };
        if ty.type_expression
            || matches!(&ty.kind, TypeKind::Function { signature, .. } if !signature.type_parameters.is_empty())
        {
            return Ok(Index::Instantiation);
        }
        if ty.type_parameter_name.is_some() || sdk_placeholder(&ty) {
            return Ok(Index::Unknown);
        }
        if let Some((ty, key)) = self.resolver.index_types(ty.clone())? {
            return Ok(Index::Element { ty, key });
        }
        // An unresolved *A may still point to a named array.
        let mut known = ty.clone();
        known.pointers = 0;
        match shape(&mut self.resolver, &known)? {
            None => return Ok(Index::Unknown),
            Some(Shape::String) if ty.pointers == 0 => return Ok(Index::ReadOnlyString),
            Some(Shape::Interface) => {
                // Generic calls can project T to its constraint interface.
                // Embedded interfaces may themselves contain type terms.
                let Some(base) = self.resolver.underlying_type(known)? else {
                    return Ok(Index::Unknown);
                };
                if let Some((_, details, _)) = self.resolver.type_context(&base)?
                    && (details.has_type_terms || !details.embedded.is_empty())
                {
                    return Ok(Index::Unknown);
                }
            }
            _ => {}
        }
        let name = self
            .resolver
            .type_text(self.package, self.source, &ty)?
            .unwrap_or_else(|| type_name(&ty));
        Ok(Index::Invalid(name))
    }

    // The resolver may project a type parameter to its method constraint.
    // Retain the declaration here so that T any and an unknown T differ.
    fn index_constraint(&self, base: Node<'_>) -> Option<(String, Node<'s>)> {
        if !declarations::is_identifier(base) {
            return None;
        }
        let binding = self.locals.lookup(base, self.text(base))?;
        if binding.recovered
            || binding.is_type()
            || binding.kind == "variadic_parameter_declaration"
        {
            return None;
        }
        let name = unparen(binding.explicit_type?);
        if !declarations::is_identifier(name) {
            return None;
        }
        let param = self.locals.lookup(name, self.text(name))?;
        if param.kind != "type_parameter_declaration" || param.recovered {
            return None;
        }
        Some((self.text(name).into(), param.explicit_type?))
    }

    fn constrained_index(&mut self, name: String, constraint: Node<'_>) -> Result<Index<'w>> {
        let terms = symbols::type_constraint(
            constraint,
            &self.source.text,
            &|n| self.source.range(n),
            self.cancelled,
        )
        .terms;
        let substitutions =
            self.resolver
                .lexical_type_arguments(self.package, self.source, constraint)?;
        let mut result: Option<(Ty<'w>, Option<Ty<'w>>)> = None;
        let single_term = terms.len() == 1;
        for term in terms {
            checkpoint(self.cancelled)?;
            let Some(mut ty) = materialize_type(
                self.resolver.workspace,
                self.package,
                &self.source.path,
                &self.source.imports,
                term.reference,
                &substitutions,
            ) else {
                return Ok(Index::Unknown);
            };
            if let TypeKind::Named { name: n, .. } = &ty.kind {
                if !is_predeclared_type(n) || self.locals.globals.contains_key(n) {
                    return Ok(Index::Unknown);
                }
            }
            ty.addressable = true;
            let Some((element, key)) = self.resolver.index_types(ty.clone())? else {
                return Ok(match shape(&mut self.resolver, &ty)? {
                    Some(Shape::String) if single_term => Index::ReadOnlyString,
                    Some(Shape::String) | None => Index::Unknown,
                    _ if matches!(ty.kind, TypeKind::Inline { .. }) => Index::Unknown,
                    _ => Index::Invalid(name),
                });
            };
            if let Some((previous, previous_key)) = &mut result {
                // Require proof of a common element and, for maps, key type.
                if previous.pointers != element.pointers
                    || !operations::same_scalar(&mut self.resolver, previous, &element)?
                    || !match (previous_key, &key) {
                        (None, None) => true,
                        (Some(a), Some(b)) if a.pointers == b.pointers => {
                            operations::same_scalar(&mut self.resolver, a, b)?
                        }
                        _ => false,
                    }
                {
                    return Ok(Index::Unknown);
                }
                previous.addressable &= element.addressable;
            } else {
                result = Some((element, key));
            }
        }
        Ok(match result {
            Some((ty, key)) => Index::Element { ty, key },
            None => Index::Unknown,
        })
    }

    pub(super) fn comma_ok(&mut self, expr: Node<'_>, depth: usize) -> Result<Option<bool>> {
        Ok(match expr.kind() {
            "type_assertion_expression" => Some(true),
            "unary_expression" => Some(
                expr.child_by_field_name("operator")
                    .is_some_and(|op| op.kind() == "<-"),
            ),
            "index_expression" => match self.index_info(expr, depth)? {
                Index::Element { key, .. } => Some(key.is_some()),
                Index::Instantiation | Index::ReadOnlyString => Some(false),
                _ => None,
            },
            _ => Some(false),
        })
    }

    pub(super) fn check_index(&mut self, node: Node<'_>) -> Result<()> {
        let Some((base, index)) = index_parts(node) else {
            return Ok(());
        };
        match self.index_info(node, 0)? {
            Index::Invalid(name) => {
                self.error(
                    DiagnosticCode::InvalidIndex,
                    base,
                    format!(
                        "Invalid operation: '{}' (type '{name}' does not support indexing)",
                        self.text(node)
                    ),
                );
            }
            Index::Element { key: Some(key), .. } => {
                check_value(self, &key, index)?;
            }
            _ => {}
        }
        Ok(())
    }

    pub(in crate::semantic::diagnostics) fn unwritable_index(
        &mut self,
        node: Node<'_>,
    ) -> Result<bool> {
        Ok(match self.index_info(node, 0)? {
            Index::Invalid(_) | Index::ReadOnlyString => true,
            Index::Element { ty, key } => key.is_none() && !ty.addressable,
            _ => false,
        })
    }
}
