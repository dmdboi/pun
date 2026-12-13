use std::rc::Rc;

use mago_allocator::Arena;
use mago_codex::ttype::TType;
use mago_codex::ttype::get_bool;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_true;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::IssetConstruct;
use mago_syntax::cst::Variable;
use mago_word::Word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block_flags::BlockContextFlags;
use crate::error::AnalysisError;
use crate::utils::docblock::docblock_variant;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for IssetConstruct<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let mut all_definitely_set = true;
        let mut any_definitely_unset = false;
        let mut from_docblock = false;
        let mut always_set: Vec<(&Expression<'arena>, Word, bool)> = Vec::new();
        for value in &self.values {
            if !is_valid_isset_expression(value) {
                context.collector.report_with_code(
                    IssueCode::InvalidIssetExpression,
                    Issue::error("Cannot use `isset()` on the result of an expression.")
                        .with_annotation(
                            Annotation::primary(value.span()).with_message("This is not a variable or property"),
                        )
                        .with_note("The `isset()` function is designed to check if a variable, property, or array element is set and not null.")
                        .with_help("Consider using `null !== expression` for this check instead."),
                );
            }

            let was_inside_isset = block_context.flags.inside_isset();
            let was_inside_coalesce = block_context.flags.inside_coalesce();
            block_context.flags.set_inside_isset(true);
            block_context.flags.set_inside_coalesce(false);
            if matches!(value, Expression::Variable(Variable::Indirect(_) | Variable::Nested(_))) {
                block_context.flags.insert(BlockContextFlags::QUIET_VARIABLE_NAME);
            }

            value.analyze(context, block_context, artifacts)?;
            block_context.flags.set_inside_isset(was_inside_isset);
            block_context.flags.set_inside_coalesce(was_inside_coalesce);
            if let Some(value_type) = artifacts.get_expression_type(value) {
                from_docblock |= value_type.from_docblock();
                if value_type.is_never() || value_type.is_null() {
                    any_definitely_unset = true;
                    continue;
                }

                if value_type.possibly_undefined()
                    || value_type.possibly_undefined_from_try()
                    || value_type.can_be_null()
                {
                    all_definitely_set = false;
                } else if self.values.len() > 1 {
                    always_set.push((value, value_type.get_id(), value_type.from_docblock()));
                }
            } else {
                all_definitely_set = false;
            }
        }

        if !all_definitely_set && !any_definitely_unset {
            for (value, value_type, from_docblock) in always_set {
                let (code, issue) = docblock_variant(
                    IssueCode::RedundantIssetCheck,
                    Issue::warning("Redundant `isset()` argument: it is always set.")
                        .with_annotation(
                            Annotation::primary(value.span())
                                .with_message(format!("This is `{value_type}`, which is never null")),
                        )
                        .with_help("Remove this argument from `isset()`."),
                    from_docblock,
                );

                context.collector.report_with_code(code, issue);
            }
        }

        let result_type = if any_definitely_unset {
            get_false().with_from_docblock(from_docblock)
        } else if all_definitely_set {
            get_true().with_from_docblock(from_docblock)
        } else {
            get_bool()
        };

        artifacts.set_expression_type(self, result_type);
        if block_context.native_locals.is_some() {
            // IssetHandler folds captured reads on its post-revert scope. The
            // reads keep their operand positions; no expression is walked again.
            let mut verdict = Some(true);
            let mut available = true;
            for value in &self.values {
                match crate::native::isset(value, block_context, artifacts, context.codebase) {
                    Some(Some(false)) => verdict = Some(false),
                    Some(None) if verdict != Some(false) => verdict = None,
                    Some(_) => {},
                    None => available = false,
                }
            }
            if available {
                artifacts.set_rc_native_expression_type(self, Rc::new(match verdict {
                    Some(true) => get_true(),
                    Some(false) => get_false(),
                    None => get_bool(),
                }));
            }
        }

        Ok(())
    }
}

const fn is_valid_isset_expression(expression: &Expression) -> bool {
    match expression {
        Expression::Variable(_) | Expression::Access(_) | Expression::ArrayAccess(_) => true,
        Expression::Assignment(assignment) => assignment.operator.is_assign() && assignment.rhs.is_reference(),
        _ => false,
    }
}
