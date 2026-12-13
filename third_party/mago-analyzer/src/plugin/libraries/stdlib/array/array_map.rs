//! `array_map()` return type provider.
//!
//! Preserves array shape (known items/elements) through `array_map` calls
//! by invoking the callback with the input values through the ordinary call
//! engine. This resolves selected acceptors, templates and conditional returns.

use std::collections::BTreeMap;
use std::sync::Arc;

use mago_syntax::cst::Expression;
use mago_syntax::cst::Variable;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::KnownItems;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::CallbackInvocation;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::array::array_map", "array_map", "Preserves array shape through array_map");

#[derive(Default)]
pub struct ArrayMapProvider;

impl Provider for ArrayMapProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayMapProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_map")
    }

    fn callback_invocations<'ast, 'arena>(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, 'ast, 'arena>,
    ) -> Vec<CallbackInvocation<'ast, 'arena>> {
        let Some(callback) = invocation.get_argument(0, &[b"callback"]) else {
            return Vec::new();
        };
        let Some(array) = invocation
            .get_argument(1, &[b"array"])
            .and_then(|argument| context.get_expression_type(argument))
            .and_then(TUnion::get_single_array)
        else {
            return Vec::new();
        };
        if invocation.argument_count() != 2 || context.get_expression_type(callback).is_none_or(TUnion::is_null) {
            return Vec::new();
        }
        let values: Vec<_> = match array {
            TArray::Keyed(array) => array
                .known_items
                .iter()
                .flat_map(|items| items.values())
                .map(|(_, value)| value.clone())
                .chain(array.parameters.iter().map(|(_, value)| (**value).clone()))
                .collect(),
            TArray::List(array) => array
                .known_elements
                .iter()
                .flat_map(|items| items.values())
                .map(|(_, value)| value.clone())
                .chain((!array.element_type.is_never()).then(|| (*array.element_type).clone()))
                .collect(),
        };
        values
            .into_iter()
            .map(|value| CallbackInvocation {
                callback,
                arguments: vec![value],
            })
            .collect()
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        // array_map(?callable $callback, array $array, array ...$arrays)
        let argument_count = invocation.argument_count();
        if argument_count < 2 {
            return None;
        }

        let callback_arg = invocation.get_argument(0, &[b"callback"])?;
        let callback_type = context.get_expression_type(callback_arg)?;
        let callback_is_null = callback_type.is_null();

        if callback_is_null && argument_count == 2 {
            let array_arg = invocation.get_argument(1, &[b"array"])?;
            return context.get_expression_type(array_arg).cloned();
        }

        if callback_is_null && argument_count > 2 {
            return zip_input_arrays(context, invocation, argument_count);
        }

        let callback_metadata = context.get_callable_metadata(callback_arg);
        if argument_count > 2 {
            let return_type = match callback_type.types.as_ref() {
                [TAtomic::Callable(callable)] => {
                    callable.get_signature().and_then(|signature| signature.get_return_type().cloned())
                }
                _ => None,
            }
            .or_else(|| {
                callback_metadata
                    .and_then(|metadata| metadata.return_type_metadata.as_ref())
                    .map(|return_type| return_type.type_union.clone())
            })?;

            if return_type.has_template_types() {
                return None;
            }

            return Some(wrap_atomic(TAtomic::Array(TArray::List(TList::new(Arc::new(return_type))))));
        }

        let array_arg = invocation.get_argument(1, &[b"array"])?;
        let array_type = context.get_expression_type(array_arg)?;

        let resolve_for = |element: &TUnion| -> Option<TUnion> {
            context
                .get_callback_return_type(callback_arg, std::slice::from_ref(element))
                .cloned()
        };

        let map_array = |array: &TArray| match array {
            _ if array.is_empty() => Some(TAtomic::Array(array.clone())),
            TArray::Keyed(keyed) if keyed.has_known_items() => {
                let known_items = keyed.get_known_items()?;
                let new_items: KnownItems = known_items
                    .iter()
                    .map(|(key, (optional, value))| Some((*key, (*optional, resolve_for(value)?))))
                    .collect::<Option<_>>()?;

                let mut result = TKeyedArray::new()
                    .with_known_items(new_items)
                    .with_non_empty(keyed.is_non_empty());

                if let Some((key_type, value_type)) = keyed.parameters.as_ref() {
                    result = result.with_parameters(Arc::clone(key_type), Arc::new(resolve_for(value_type)?));
                }

                Some(TAtomic::Array(TArray::Keyed(result)))
            }
            TArray::List(list) if list.known_elements.is_some() => {
                let known_elements = list.known_elements.as_deref()?;
                let new_elements: BTreeMap<_, _> = known_elements
                    .iter()
                    .map(|(idx, (optional, value))| Some((*idx, (*optional, resolve_for(value)?))))
                    .collect::<Option<_>>()?;

                let result = TList {
                    callable: None,
                    element_type: if list.element_type.is_never() {
                        Arc::clone(&list.element_type)
                    } else {
                        Arc::new(resolve_for(&list.element_type)?)
                    },
                    known_elements: Some(new_elements.into()),
                    known_count: list.known_count,
                    non_empty: list.non_empty,
                };

                Some(TAtomic::Array(TArray::List(result)))
            }
            // Pun: ArrayMapFunctionReturnTypeExtension prices a callback whose return names its own templates
            // (`$basket->get(...)`, `@return Apple|TDefault`) with the array's value type, so an omitted
            // parameter's default resolves them; the declared `array_map()` signature would leave them open
            _ if matches!(
                callback_type.types.as_ref(),
                [TAtomic::Callable(callable)]
                    if callable.get_signature().and_then(|s| s.get_return_type()).is_some_and(|t| t.has_template_types())
            ) =>
            {
                match array {
                    TArray::List(list) if !list.element_type.is_never() => {
                        let mut result = TList::new(Arc::new(resolve_for(&list.element_type)?));
                        result.non_empty = list.non_empty;
                        Some(TAtomic::Array(TArray::List(result)))
                    }
                    TArray::Keyed(keyed) => {
                        let (key_type, value_type) = keyed.parameters.as_ref()?;
                        let result = TKeyedArray::new()
                            .with_parameters(Arc::clone(key_type), Arc::new(resolve_for(value_type)?))
                            .with_non_empty(keyed.is_non_empty());
                        Some(TAtomic::Array(TArray::Keyed(result)))
                    }
                    TArray::List(_) => None,
                }
            }
            _ => None,
        };

        let mapped = array_type
            .types
            .iter()
            .map(|atomic| match atomic {
                TAtomic::Array(array) => map_array(array),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;

        Some(TUnion::from_vec(mapped))
    }
}

fn zip_input_arrays(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    argument_count: usize,
) -> Option<TUnion> {
    let codebase = context.codebase();
    let mut tuple_items: BTreeMap<usize, (bool, TUnion)> = BTreeMap::new();
    let mut any_input_non_empty = false;
    let (mut first_variable, mut same_variable) = (None, true);
    let (mut first_size, mut same_size) = (None, true);

    for offset in 0..argument_count - 1 {
        let argument = invocation.get_argument(offset + 1, &[])?;
        let array_type = context.get_expression_type(argument)?;

        let variable = match argument {
            Expression::Variable(Variable::Direct(variable)) => Some(variable.name),
            _ => None,
        };
        let size = exact_size(array_type);
        if offset == 0 {
            (first_variable, first_size) = (variable, size);
        }
        same_variable &= variable.is_some() && variable == first_variable;
        same_size &= size.is_some() && size == first_size;

        let mut value_type: Option<TUnion> = None;
        let mut input_non_empty = true;
        for atomic in array_type.types.as_ref() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };

            let value = get_array_parameters(array, codebase).1;
            value_type = Some(match value_type {
                Some(existing) => add_union_type(existing, &value, codebase, CombinerOptions::default()),
                None => value,
            });
            input_non_empty &= array.is_truthy();
        }

        any_input_non_empty |= input_non_empty;
        tuple_items.insert(offset, (false, value_type?));
    }

    if !same_variable && !same_size {
        tuple_items = tuple_items
            .into_iter()
            .map(|(offset, (optional, value_type))| (offset, (optional, value_type.as_nullable())))
            .collect();
    }

    Some(wrap_atomic(TAtomic::Array(TArray::List(TList {
        callable: None,
        element_type: Arc::new(wrap_atomic(TAtomic::Array(TArray::List(TList::from_known_elements(tuple_items))))),
        known_elements: None,
        known_count: None,
        non_empty: any_input_non_empty,
    }))))
}

fn exact_size(array_type: &TUnion) -> Option<usize> {
    let [TAtomic::Array(array)] = array_type.types.as_ref() else {
        return None;
    };

    match array {
        _ if array.is_empty() => Some(0),
        TArray::List(list) if list.element_type.is_never() => list
            .known_elements
            .as_ref()
            .filter(|elements| elements.values().all(|(optional, _)| !optional))
            .map(|elements| elements.len()),
        TArray::Keyed(keyed) if keyed.parameters.is_none() => keyed
            .known_items
            .as_ref()
            .filter(|items| items.values().all(|(optional, _)| !optional))
            .map(|items| items.len()),
        _ => None,
    }
}
