use std::sync::Arc;

use foldhash::HashMap;
use foldhash::HashSet;

use mago_word::Word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::misc::GenericParent;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::with_properties::TObjectWithProperties;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::combine_union_types;
use crate::ttype::combiner;
use crate::ttype::get_mixed;
use crate::ttype::get_never;
use crate::ttype::intersect_union_types;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::bounds::get_most_specific_type_from_bounds;
use crate::ttype::template::bounds::get_root_template_type;
use crate::ttype::template::variance::Variance;
use crate::ttype::union::TUnion;
use crate::ttype::wrap_atomic;

#[must_use]
pub fn replace(union: &TUnion, template_result: &TemplateResult, codebase: &CodebaseMetadata) -> TUnion {
    replace_with_polarity(union, template_result, codebase, Variance::Covariant)
}

fn projected_bound(
    parameter_name: Word,
    constraint: &TUnion,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> TUnion {
    if constraint.is_mixed() {
        return get_mixed();
    }

    let mut without_projection = template_result.clone();
    without_projection.projections.remove(&parameter_name);

    replace_with_polarity(constraint, &without_projection, codebase, polarity)
}

#[must_use]
pub fn replace_with_polarity(
    union: &TUnion,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> TUnion {
    if let [
        TAtomic::GenericParameter(TGenericParameter {
            parameter_name,
            defining_entity,
            constraint,
            intersection_types,
        }),
    ] = union.types.as_ref()
    {
        if let Some(projection) = template_result.projections.get(parameter_name).copied() {
            match projection.project(polarity) {
                Some(true) => {}
                Some(false) => {
                    let bound = projected_bound(*parameter_name, constraint, template_result, codebase, polarity);
                    return union.clone_with_types(bound.types.into_owned());
                }
                None => return union.clone_with_types(get_never().types.into_owned()),
            }
        }

        return replace_template_parameter(
            *parameter_name,
            defining_entity,
            codebase,
            constraint,
            intersection_types.as_ref(),
            template_result,
            polarity,
        )
        .map_or_else(
            || union.clone(),
            |replacement| {
                // Pun: a template replaced by a benevolent union (Pun's two ignore flags) stays benevolent, as
                // TemplateTypeHelper::resolveTemplateTypes() returns the BenevolentUnionType itself
                let benevolent = replacement.ignore_nullable_issues() && replacement.ignore_falsable_issues();
                let mut replaced = union.clone_with_union(replacement);
                if benevolent {
                    replaced.set_ignore_nullable_issues(true);
                    replaced.set_ignore_falsable_issues(true);
                }
                replaced
            },
        );
    }

    let mut new_types = Vec::with_capacity(union.types.len());
    let mut never_kind = union.never_kind().unwrap_or_default();
    // Pun: a template replaced by a benevolent union (Pun's two ignore flags, `array-key`)
    let mut benevolent: Option<TUnion> = None;

    for atomic_type in union.types.as_ref() {
        let mut atomic_type = atomic_type.clone();
        atomic_type = replace_atomic(atomic_type, template_result, codebase, polarity);

        // a `collection-of<TModel>` whose template is now resolved
        if let TAtomic::Object(TObject::Named(named)) = &mut atomic_type
            && named.name.as_bytes() == crate::ttype::expander::COLLECTION_OF
            && let Some(resolved) = crate::ttype::expander::collection_of(codebase, named, &Default::default())
        {
            new_types.extend(resolved.types.into_owned());
            continue;
        }
        if let TAtomic::Object(TObject::Named(named)) = &mut atomic_type
            && matches!(named.name.as_bytes(), crate::ttype::expander::BUILDER_OF | crate::ttype::expander::RELATION_OF)
            && let Some(resolved) = crate::ttype::expander::builder_of(codebase, named, &Default::default())
        {
            new_types.extend(resolved.types.into_owned());
            continue;
        }

        match &atomic_type {
            TAtomic::GenericParameter(TGenericParameter {
                parameter_name,
                defining_entity,
                constraint,
                intersection_types,
            }) => {
                if let Some(projection) = template_result.projections.get(parameter_name).copied() {
                    match projection.project(polarity) {
                        Some(true) => {}
                        Some(false) => {
                            let bound =
                                projected_bound(*parameter_name, constraint, template_result, codebase, polarity);
                            new_types.extend(bound.types.into_owned());
                            continue;
                        }
                        None => {
                            new_types.extend(get_never().types.into_owned());
                            continue;
                        }
                    }
                }

                let template_type = replace_template_parameter(
                    *parameter_name,
                    defining_entity,
                    codebase,
                    constraint,
                    intersection_types.as_ref(),
                    template_result,
                    polarity,
                );

                if let Some(template_type) = template_type {
                    never_kind = never_kind.max(template_type.never_kind().unwrap_or_default());
                    if template_type.ignore_nullable_issues() && template_type.ignore_falsable_issues() {
                        benevolent = Some(template_type.clone());
                    }
                    new_types.extend(template_type.types.into_owned());
                } else {
                    new_types.push(atomic_type);
                }
            }
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
                kind,
                parameter_name,
                defining_entity,
                ..
            })) => {
                if let Some(bounds) =
                    template_result.lower_bounds.get(parameter_name).unwrap_or(&HashMap::default()).get(defining_entity)
                {
                    let template_type = get_most_specific_type_from_bounds(bounds, codebase);

                    let mut class_template_types = Vec::new();
                    for template_type_part in template_type.types.as_ref() {
                        if template_type_part.is_mixed() || matches!(template_type_part, TAtomic::Object(TObject::Any))
                        {
                            class_template_types
                                .push(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Any { kind: *kind })));
                        } else if let TAtomic::Object(TObject::Named(_)) = template_type_part {
                            class_template_types.push(TAtomic::Scalar(TScalar::ClassLikeString(
                                TClassLikeString::OfType {
                                    kind: *kind,
                                    constraint: Arc::new(template_type_part.clone()),
                                },
                            )));
                        } else if let TAtomic::Object(TObject::Enum(enum_object)) = template_type_part {
                            class_template_types.push(TAtomic::Scalar(TScalar::ClassLikeString(
                                TClassLikeString::OfType {
                                    kind: *kind,
                                    constraint: Arc::new(TAtomic::Object(TObject::new_enum(enum_object.name))),
                                },
                            )));
                        } else if let TAtomic::GenericParameter(TGenericParameter {
                            constraint,
                            parameter_name,
                            defining_entity,
                            ..
                        }) = template_type_part
                        {
                            let first_atomic_type = constraint.get_single();

                            class_template_types.push(TAtomic::Scalar(TScalar::ClassLikeString(
                                TClassLikeString::Generic {
                                    kind: *kind,
                                    parameter_name: *parameter_name,
                                    constraint: Arc::new(first_atomic_type.clone()),
                                    defining_entity: *defining_entity,
                                },
                            )));
                        }
                    }

                    if !class_template_types.is_empty() {
                        new_types.extend(class_template_types);
                    } else {
                        new_types.push(atomic_type);
                    }
                } else {
                    new_types.push(atomic_type);
                }
            }
            _ => {
                new_types.push(atomic_type);
            }
        }
    }

    if new_types.is_empty() {
        return get_never();
    }

    let mut replaced = union
        .clone_with_types(combiner::combine_preserving_array_shapes(
            new_types,
            codebase,
            combiner::CombinerOptions::default(),
        ))
        .with_never_kind(never_kind);
    // Pun: TypeCombinator::union() keeps a BenevolentUnionType that absorbs the other members (`TKey|int`)
    if let Some(benevolent) = benevolent
        && replaced.types.len() == benevolent.types.len()
        && replaced.types.iter().all(|t| benevolent.types.contains(t))
    {
        replaced.set_ignore_nullable_issues(true);
        replaced.set_ignore_falsable_issues(true);
    }
    replaced
}

fn replace_template_parameter(
    parameter_name: Word,
    defining_entity: &GenericParent,
    codebase: &CodebaseMetadata,
    constraint: &TUnion,
    intersection_types: Option<&Vec<TAtomic>>,
    template_result: &TemplateResult,
    polarity: Variance,
) -> Option<TUnion> {
    let inferred_lower_bounds = &template_result.lower_bounds;
    let mut template_type = None;
    let traversed_type =
        get_root_template_type(inferred_lower_bounds, parameter_name, defining_entity, HashSet::default(), codebase);

    if let Some(traversed_type) = traversed_type {
        let mut template_type_inner = if !constraint.is_mixed()
            && (traversed_type.is_mixed() || (polarity == Variance::Contravariant && traversed_type.is_placeholder()))
        {
            if constraint.is_array_key() { wrap_atomic(TAtomic::Scalar(TScalar::ArrayKey)) } else { constraint.clone() }
        } else {
            traversed_type
        };

        if let Some(intersection_types) = intersection_types {
            if template_type_inner.types.iter().any(TType::can_be_intersected) {
                for part in intersection_types {
                    let replaced_part = match part {
                        TAtomic::GenericParameter(_) => replace(&wrap_atomic(part.clone()), template_result, codebase),
                        _ => wrap_atomic(replace_atomic(part.clone(), template_result, codebase, Variance::Covariant)),
                    };

                    // Distribute a union part over its members, so `T&(A|B)` becomes `(T&A)|(T&B)`.
                    let mut distributed_types = Vec::with_capacity(template_type_inner.types.len());
                    for atomic_template_type in template_type_inner.types.iter() {
                        if !matches!(
                            atomic_template_type,
                            TAtomic::Object(TObject::Named(_)) | TAtomic::Iterable(_) | TAtomic::GenericParameter(_)
                        ) {
                            distributed_types.push(atomic_template_type.clone());
                            continue;
                        }

                        for part_member in replaced_part.types.iter() {
                            let mut intersected_type = atomic_template_type.clone();
                            intersected_type.add_intersection_type(part_member.clone());
                            distributed_types.push(intersected_type);
                        }
                    }

                    template_type_inner = template_type_inner.clone_with_types(distributed_types);
                }
            } else {
                for part in intersection_types {
                    let part_type = replace(&wrap_atomic(part.clone()), template_result, codebase);
                    template_type_inner = intersect_union_types(&template_type_inner, &part_type, codebase)
                        .unwrap_or_else(|| if part_type.is_objecty() { part_type } else { get_never() });
                }
            }
        }

        template_type = Some(template_type_inner);
    } else {
        for lower_bounds_by_source in inferred_lower_bounds.values() {
            for defining_entity in lower_bounds_by_source.keys() {
                if let GenericParent::ClassLike(classlike_name) = defining_entity
                    && let Some(metadata) = codebase.get_class_like(classlike_name.as_bytes())
                    && let Some(extended_parameter_map) = metadata.template_extended_parameters.get(&metadata.name)
                    && let Some(param) = extended_parameter_map.get(&parameter_name)
                    && let TAtomic::GenericParameter(TGenericParameter { parameter_name, .. }) = param.get_single()
                    && let Some(bounds_map) = inferred_lower_bounds.get(parameter_name)
                    && let Some(bounds) = bounds_map.get(defining_entity)
                {
                    template_type = Some(get_most_specific_type_from_bounds(bounds, codebase));
                }
            }
        }
    }

    template_type
}

/// TypeNodeResolver's `array<TKey, V>` key is `intersect(TKey->toArrayKey(), int|string)->toArrayKey()`: once the
/// template is replaced, a scalar, bool, float or null key is the array key PHP casts it to.
fn to_array_key(key: &TUnion) -> TUnion {
    use crate::ttype::atomic::scalar::TScalar;
    // Pun: ArrayType::__construct() turns a benevolent `(int|string)` key into the array-key alias it stands for
    if key.ignore_nullable_issues()
        && key.ignore_falsable_issues()
        && key.types.len() == 2
        && key.types.contains(&TAtomic::Scalar(TScalar::int()))
        && key.types.contains(&TAtomic::Scalar(TScalar::string()))
    {
        return key.clone_with_types(vec![TAtomic::Scalar(TScalar::ArrayKey)]);
    }
    if !key.types.iter().any(|t| matches!(t, TAtomic::Null | TAtomic::Scalar(TScalar::Generic | TScalar::Bool(_) | TScalar::Float(_)))) {
        return key.clone();
    }
    let types: Vec<TAtomic> = key
        .types
        .iter()
        .flat_map(|t| match t {
            TAtomic::Scalar(TScalar::Generic) => vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::string())],
            TAtomic::Scalar(TScalar::Bool(b)) if b.is_true() => vec![TAtomic::Scalar(TScalar::literal_int(1))],
            TAtomic::Scalar(TScalar::Bool(b)) if b.is_false() => vec![TAtomic::Scalar(TScalar::literal_int(0))],
            TAtomic::Scalar(TScalar::Bool(_)) => {
                vec![TAtomic::Scalar(TScalar::literal_int(0)), TAtomic::Scalar(TScalar::literal_int(1))]
            }
            TAtomic::Scalar(TScalar::Float(_)) => vec![TAtomic::Scalar(TScalar::int())],
            TAtomic::Null => vec![TAtomic::Scalar(TScalar::literal_string(mago_word::word("")))],
            t => vec![t.clone()],
        })
        .collect();
    key.clone_with_types(types)
}

fn replace_atomic(
    mut atomic: TAtomic,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> TAtomic {
    if let TAtomic::Array(array) = &mut atomic
        && let Some(callable) = array.callable_mut()
    {
        *callable = replace_atomic(callable.clone(), template_result, codebase, polarity);
    }
    match &mut atomic {
        TAtomic::Conditional(conditional) => {
            *Arc::make_mut(&mut conditional.subject) =
                replace_with_polarity(&conditional.subject, template_result, codebase, polarity);
            *Arc::make_mut(&mut conditional.target) =
                replace_with_polarity(&conditional.target, template_result, codebase, polarity);
            *Arc::make_mut(&mut conditional.then) =
                replace_with_polarity(&conditional.then, template_result, codebase, polarity);
            *Arc::make_mut(&mut conditional.otherwise) =
                replace_with_polarity(&conditional.otherwise, template_result, codebase, polarity);
        }
        TAtomic::Array(array_type) => match array_type {
            TArray::List(list_data) => {
                *Arc::make_mut(&mut list_data.element_type) =
                    replace_with_polarity(&list_data.element_type, template_result, codebase, polarity);

                if let Some(known_elements) = list_data.known_elements.as_mut().map(Arc::make_mut) {
                    for (_, element_type) in known_elements.values_mut() {
                        *element_type = replace_with_polarity(element_type, template_result, codebase, polarity);
                    }
                }
            }
            TArray::Keyed(keyed_data) => {
                if let Some((key_parameter, value_parameter)) = &mut keyed_data.parameters {
                    let templated = key_parameter.has_template_types();
                    *Arc::make_mut(key_parameter) =
                        replace_with_polarity(key_parameter, template_result, codebase, polarity);
                    if templated {
                        *Arc::make_mut(key_parameter) = to_array_key(key_parameter);
                    }
                    *Arc::make_mut(value_parameter) =
                        replace_with_polarity(value_parameter, template_result, codebase, polarity);
                }

                if let Some(known_items) = keyed_data.known_items.as_mut().map(Arc::make_mut) {
                    for (_, item_type) in known_items.values_mut() {
                        *item_type = replace_with_polarity(item_type, template_result, codebase, polarity);
                    }
                }
            }
        },
        TAtomic::Iterable(iterable) => {
            let key_type = iterable.get_key_type_mut();
            *key_type = replace_with_polarity(key_type, template_result, codebase, polarity);

            let value_type = iterable.get_value_type_mut();
            *value_type = replace_with_polarity(value_type, template_result, codebase, polarity);

            if let Some(intersection_types) = iterable.get_intersection_types_mut() {
                let old_intersection_types = TUnion::from_vec(intersection_types.clone());

                *intersection_types =
                    replace_with_polarity(&old_intersection_types, template_result, codebase, polarity)
                        .types
                        .into_owned();
            }
        }
        TAtomic::Reference(TReference::Symbol { parameters: Some(parameters), .. }) => {
            for parameter in parameters {
                *parameter = replace_with_polarity(parameter, template_result, codebase, polarity);
            }
        }
        TAtomic::Object(TObject::Named(named_object)) => {
            // An argument that is a projected template (`Box<T>` read through `Collection<*>`)
            // keeps the projection: `*` and `covariant` take no writes, `contravariant` no reads.
            let mut projected = vec![];
            if let Some(type_parameters) = named_object.get_type_parameters_mut() {
                for (offset, parameter) in type_parameters.iter_mut().enumerate() {
                    if let [TAtomic::GenericParameter(generic)] = parameter.types.as_ref()
                        && let Some(projection) = template_result.projections.get(&generic.parameter_name).copied()
                        && !projection.is_invariant()
                    {
                        projected
                            .push((offset, if projection.is_bivariant() { Variance::Covariant } else { projection }));
                    }

                    *parameter = replace_with_polarity(parameter, template_result, codebase, polarity);
                }
            }

            if !projected.is_empty() {
                let length = named_object.get_type_parameters().map_or(0, <[TUnion]>::len);
                let mut variances =
                    named_object.variances.as_deref().cloned().unwrap_or_else(|| vec![Variance::Invariant; length]);
                for (offset, variance) in projected {
                    if let Some(slot) = variances.get_mut(offset)
                        && slot.is_invariant()
                    {
                        *slot = variance;
                    }
                }

                named_object.variances = Some(Box::new(variances));
            }

            if let Some(intersection_types) = named_object.get_intersection_types_mut() {
                let old_intersection_types = TUnion::from_vec(intersection_types.clone());

                *intersection_types =
                    replace_with_polarity(&old_intersection_types, template_result, codebase, polarity)
                        .types
                        .into_owned();
            }
        }
        TAtomic::Object(TObject::WithProperties(shape)) => {
            for (_, property) in shape.known_properties.values_mut() {
                *property = replace_with_polarity(property, template_result, codebase, polarity);
            }

            if !shape.template_keys.is_empty() {
                resolve_template_keys(shape, template_result, codebase, polarity);
                // every name was a template resolved to a non-literal string: PHPStan's ObjectWithoutClassType
                if shape.known_properties.is_empty() {
                    return TAtomic::Object(TObject::Any);
                }
            }
        }
        TAtomic::Callable(TCallable::Signature(signature)) => {
            for parameter in signature.get_parameters_mut() {
                if let Some(t) = parameter.get_type_signature_mut() {
                    *t = replace_with_polarity(t, template_result, codebase, polarity.flip());
                }
                if let Some(t) = parameter.get_out_type_mut() {
                    *t = replace_with_polarity(t, template_result, codebase, polarity);
                }
                if let Some(t) = parameter.get_closure_this_type_mut() {
                    *t = replace_with_polarity(t, template_result, codebase, polarity.flip());
                }
            }

            if let Some(return_type) = signature.get_return_type_mut() {
                *return_type = replace_with_polarity(return_type, template_result, codebase, polarity);
            }

            for constraint in Arc::make_mut(&mut signature.constraints).iter_mut() {
                constraint.input_type =
                    Arc::new(replace_with_polarity(&constraint.input_type, template_result, codebase, polarity));
                constraint.parameter_type = Arc::new(replace_with_polarity(
                    &constraint.parameter_type,
                    template_result,
                    codebase,
                    polarity.flip(),
                ));
            }
        }
        TAtomic::Derived(derived) => match derived {
            TDerived::KeyOf(key_of) => {
                let replaced_target_type = replace(key_of.get_target_type(), template_result, codebase);

                *key_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::ValueOf(value_of) => {
                let replaced_target_type = replace(value_of.get_target_type(), template_result, codebase);

                *value_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::PropertiesOf(properties_of) => {
                let replaced_target_type = replace(properties_of.get_target_type(), template_result, codebase);

                *properties_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::IndexAccess(index_access) => {
                let replaced_target_type = replace(index_access.get_target_type(), template_result, codebase);
                *index_access.get_target_type_mut() = replaced_target_type;

                let replaced_index_type = replace(index_access.get_index_type(), template_result, codebase);
                *index_access.get_index_type_mut() = replaced_index_type;
            }
            TDerived::IntMask(int_mask) => {
                for value in int_mask.get_values_mut() {
                    *value = replace(value, template_result, codebase);
                }
            }
            TDerived::IntMaskOf(int_mask_of) => {
                let replaced_target_type = replace(int_mask_of.get_target_type(), template_result, codebase);
                *int_mask_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::New(new_type) => {
                let replaced_target_type = replace(new_type.get_target_type(), template_result, codebase);
                *new_type.get_target_type_mut() = replaced_target_type;
            }
            TDerived::TemplateType(template_type) => {
                let replaced_object = replace(template_type.get_object(), template_result, codebase);
                *template_type.get_object_mut() = replaced_object;

                let replaced_class_name = replace(template_type.get_class_name(), template_result, codebase);
                *template_type.get_class_name_mut() = replaced_class_name;

                let replaced_template_name = replace(template_type.get_template_name(), template_result, codebase);
                *template_type.get_template_name_mut() = replaced_template_name;
            }
            TDerived::Intersection(intersection) => {
                let replaced_base = replace(intersection.get_base_type(), template_result, codebase);
                *intersection.get_base_type_mut() = replaced_base;

                if let Some(intersection_types) = intersection.get_intersection_types_mut() {
                    for intersection_type in intersection_types {
                        *intersection_type =
                            replace_atomic(intersection_type.clone(), template_result, codebase, polarity);
                    }
                }
            }
            TDerived::IterableUnion(iterable_union) => {
                for member in iterable_union.get_members_mut() {
                    *member = replace(member, template_result, codebase);
                }

                let replaced_value_type = replace(iterable_union.get_value_type(), template_result, codebase);
                *iterable_union.get_value_type_mut() = replaced_value_type;
            }
        },
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
            *Arc::make_mut(constraint) = replace_atomic((**constraint).clone(), template_result, codebase, polarity);
        }
        _ => (),
    }

    atomic
}

/// Pun: renames the keys of an object shape that name a template (`object{TKey: int}`) once the template is
/// replaced, like PHPStan's `LateResolvableObjectShapeType::getResult()`. A single literal string names the
/// property; several literal strings each name an optional one; any other string leaves the name unknown, so the
/// property is dropped. A key whose template is not replaced stays as written.
fn resolve_template_keys(
    shape: &mut TObjectWithProperties,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) {
    for (key, key_type) in std::mem::take(&mut shape.template_keys) {
        let key_type = replace_with_polarity(&key_type, template_result, codebase, polarity);
        if key_type.has_template_types() {
            shape.template_keys.insert(key, key_type);
            continue;
        }

        let Some((optional, value_type)) = shape.known_properties.remove(&key) else {
            continue;
        };

        let names: Vec<&[u8]> = key_type.types.iter().filter_map(|atomic| atomic.get_literal_string_value()).collect();
        if let [name] = names.as_slice()
            && key_type.types.len() == 1
        {
            shape.known_properties.insert(word(name), (optional, value_type));
            continue;
        }

        for name in names {
            let name = word(name);
            let merged = match shape.known_properties.remove(&name) {
                Some((_, existing)) => combine_union_types(&existing, &value_type, codebase, Default::default()),
                None => value_type.clone(),
            };
            shape.known_properties.insert(name, (true, merged));
        }
    }
}
