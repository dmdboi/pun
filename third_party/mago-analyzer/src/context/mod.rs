use std::rc::Rc;

use foldhash::HashMap;
use foldhash::HashSet;
use mago_allocator::Arena;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::reference::SymbolReferences;
use mago_codex::ttype::resolution::TypeResolutionContext;
use mago_codex::ttype::union::TUnion;
use mago_collector::Collector;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::scope::NamespaceScope;
use mago_phpdoc_syntax::PHPDocParser;
use mago_phpdoc_syntax::cst::Element;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::IssueCollection;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::comments::docblock::PrecedingDocblocks;
use mago_syntax::cst::Identifier;
use mago_syntax::cst::Trivia;

use crate::analysis_result::AnalysisResult;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::assertion::AssertionContext;
use crate::context::block::BlockContext;
use crate::external::ExternalAnalysisSession;
use crate::plugin::PluginRegistry;
use crate::resolver::function::resolve_function_name;
use crate::settings::Settings;

type PropertyTypes = Vec<(Word, Rc<TUnion>)>;

pub mod assertion;
pub mod block;
pub mod block_flags;
pub(crate) mod non_nullability;
pub mod scope;
pub mod utils;

#[derive(Debug)]
#[allow(clippy::field_scoped_visibility_modifiers)]
#[allow(clippy::struct_field_names)]
pub struct Context<'ctx, 'arena, A>
where
    A: Arena,
{
    pub(super) arena: &'arena A,
    pub(super) codebase: &'ctx CodebaseMetadata,
    pub(super) source_file: &'ctx File,
    pub(super) resolved_names: &'ctx ResolvedNames<'arena>,
    pub(super) type_resolution_context: TypeResolutionContext,
    pub(super) comments: &'arena [Trivia<'arena>],
    pub(super) settings: &'ctx Settings,
    pub(super) scope: NamespaceScope,
    pub(super) collector: Collector<'ctx, 'arena, A>,
    pub(super) statement_span: Span,
    /// CST braces owned by control statements are not PHP-Parser's standalone Block nodes.
    pub(super) control_body_blocks: HashSet<Span>,
    pub(super) plugin_registry: &'ctx PluginRegistry,
    pub(super) external_analysis_session: Option<&'ctx ExternalAnalysisSession>,
    pub(super) additional_symbol_references: Option<&'ctx SymbolReferences>,
    pub(super) property_types: HashMap<(Word, bool), PropertyTypes>,
    pub(super) reconciling_docblock_type: bool,
    class_initializers: WordMap<WordSet>,
    /// Initializer values from the full expression analyzer, keyed by declaration identity.
    pub(super) constant_types: HashMap<Span, TUnion>,
    /// PHPStan's speculative closure-return walk must not publish observer events.
    pub(super) raw_callback_gather_depth: u8,
    pub(crate) variable_flow: crate::variable_flow::State,
    pub(super) observations: crate::observations::ObservationState<'ctx, 'arena>,
    pub(super) observation_program: Option<&'arena mago_syntax::cst::Program<'arena>>,
    pub(super) ensured_non_null_types: Vec<WordMap<TUnion>>,
    pub(crate) consume_stored_expression_results: bool,
    pub(crate) called_method_properties: crate::property_initialization::CalledMethods,
    /// The observation pass's template argument constraints (see [`crate::template_arguments`]).
    pub(crate) template_arguments: std::cell::RefCell<crate::template_arguments::Observed>,
    /// ExpressionContext's in-assign-right-side variable: inside `$v = RHS`, a closure's `use (&$v)` enters with
    /// `$v`'s type before the assignment (null when undefined) joined with the right side's (ClosureProcessor).
    pub(crate) assign_by_ref_seed: Option<(Word, TUnion)>,
    /// A closure being assigned to one of its own by-ref uses (`$f = function () use (&$f)`): its invocations
    /// through that variable cannot all be followed, so its signature is not inferred from usages.
    pub(crate) self_capturing_closure: Option<mago_span::Span>,
}

impl<'ctx, 'arena, A> Context<'ctx, 'arena, A>
where
    A: Arena,
{
    pub fn new(
        arena: &'arena A,
        codebase: &'ctx CodebaseMetadata,
        source: &'ctx File,
        resolved_names: &'ctx ResolvedNames<'arena>,
        settings: &'ctx Settings,
        statement_span: Span,
        comments: &'arena [Trivia<'arena>],
        collector: Collector<'ctx, 'arena, A>,
        plugin_registry: &'ctx PluginRegistry,
        external_analysis_session: Option<&'ctx ExternalAnalysisSession>,
        additional_symbol_references: Option<&'ctx SymbolReferences>,
    ) -> Self {
        Self {
            arena,
            codebase,
            source_file: source,
            resolved_names,
            type_resolution_context: TypeResolutionContext::new(),
            comments,
            settings,
            scope: NamespaceScope::default(),
            statement_span,
            control_body_blocks: HashSet::default(),
            collector,
            plugin_registry,
            external_analysis_session,
            additional_symbol_references,
            property_types: HashMap::default(),
            reconciling_docblock_type: false,
            class_initializers: WordMap::default(),
            constant_types: HashMap::default(),
            raw_callback_gather_depth: 0,
            variable_flow: crate::variable_flow::State::default(),
            observations: crate::observations::ObservationState::default(),
            observation_program: None,
            ensured_non_null_types: Vec::new(),
            assign_by_ref_seed: None,
            self_capturing_closure: None,
            consume_stored_expression_results: false,
            called_method_properties: crate::property_initialization::CalledMethods::default(),
            template_arguments: std::cell::RefCell::default(),
        }
    }

    pub(crate) fn prepare_class_initializers(
        &mut self,
        class_like: &ClassLikeMetadata,
    ) -> Result<(), crate::error::AnalysisError> {
        if self.external_analysis_session.is_none() || !self.plugin_registry.may_have_class_initializer_provider() {
            return Ok(());
        }

        let classes =
            std::iter::once(class_like.name).chain(class_like.all_parent_classes.iter().copied()).collect::<Vec<_>>();
        for class in classes {
            if self.class_initializers.contains_key(&class) {
                continue;
            }

            let Some(metadata) = self.codebase.get_class_like(class.as_bytes()) else {
                continue;
            };
            let initializers =
                self.plugin_registry.get_class_initializers(self.codebase, metadata, self.external_analysis_session);
            self.class_initializers.insert(class, initializers);
        }

        Ok(())
    }

    #[inline]
    pub(crate) fn is_class_initializer_for(&self, metadata: &ClassLikeMetadata, method: Word) -> bool {
        self.settings.is_class_initializer_for(metadata, method)
            || self.class_initializers.get(&metadata.name).is_some_and(|methods| methods.contains(&method))
    }

    pub(crate) fn applicable_class_initializers<'meta>(
        &'meta self,
        metadata: &'meta ClassLikeMetadata,
    ) -> impl Iterator<Item = Word> + 'meta {
        self.settings
            .applicable_class_initializers(metadata)
            .chain(self.class_initializers.get(&metadata.name).into_iter().flat_map(|methods| methods.iter().copied()))
    }

    /// Resolves the correct function name based on PHP's dynamic name resolution rules.
    ///
    /// This function determines the fully qualified name (FQN) of a function being called,
    /// accounting for PHP's nuanced resolution rules:
    ///
    /// - If the function is explicitly imported via `use`, it resolves to the imported name.
    /// - If the function name starts with a leading `\`, it is treated as a global function.
    /// - If no `\` is present:
    ///   1. The function name is checked in the current namespace.
    ///   2. If not found, it falls back to the global namespace.
    ///   3. If neither exists, it defaults to the current namespace's FQN.
    ///
    /// # Arguments
    ///
    /// - `identifier`: The identifier representing the function name in the source code.
    ///
    /// # Returns
    ///
    /// - A reference to the resolved function name as a string.
    ///
    /// # Note
    ///
    /// Function names in PHP are case-insensitive; they are stored and looked up in lowercase
    /// within the codebase metadata.
    pub fn resolve_function_name<'ast>(&self, identifier: &'ast Identifier<'arena>) -> &'arena [u8] {
        resolve_function_name(identifier, self.resolved_names, self.codebase)
    }

    pub fn get_assertion_context_from_block(
        &self,
        block_context: &BlockContext<'ctx>,
    ) -> AssertionContext<'ctx, 'arena, A> {
        self.get_assertion_context(block_context.scope.get_class_like_name())
    }

    #[inline]
    pub fn get_assertion_context(&self, this_class_name: Option<Word>) -> AssertionContext<'ctx, 'arena, A> {
        AssertionContext {
            arena: self.arena,
            resolved_names: self.resolved_names,
            codebase: self.codebase,
            this_class_name,
            trust_existence_checks: self.settings.trust_existence_checks,
            strict_arithmetic: self.settings.strict_arithmetic,
        }
    }

    pub fn get_parsed_docblocks(&mut self) -> Vec<Element<'arena>> {
        let mut elements = vec![];
        for trivia in PrecedingDocblocks::new(self.comments, self.statement_span.start.offset) {
            let document = PHPDocParser::parse_without_trivia(self.arena, trivia.value, trivia.span);

            for error in document.errors {
                let error_span = error.span();

                let mut issue = Issue::error(error.to_string())
                    .with_annotation(
                        Annotation::primary(error_span).with_message("This part of the docblock has a syntax error"),
                    )
                    .with_note(error.note());

                if trivia.span != error_span {
                    issue = issue.with_annotation(
                        Annotation::secondary(trivia.span).with_message("The error is within this docblock"),
                    );
                }

                issue = issue.with_annotation(
                    Annotation::secondary(self.statement_span)
                        .with_message("This docblock is associated with the following statement"),
                );

                issue = issue.with_help(error.help());

                self.collector.report_with_code(IssueCode::InvalidDocblock, issue);
            }

            elements.extend(document.elements.iter().copied());
        }

        elements
    }

    pub fn record<T>(&mut self, callback: impl FnOnce(&mut Context<'ctx, 'arena, A>) -> T) -> (T, IssueCollection) {
        self.collector.start_recording();
        let result = callback(self);
        let issues = self.collector.finish_recording().unwrap_or_default();

        (result, issues)
    }

    /// Run a raw callable gather without retaining diagnostics or mutable analysis state.
    /// Restore before the caller propagates a Result error, just as on success.
    pub(crate) fn gather_callback<T>(&mut self, callback: impl FnOnce(&mut Self) -> T) -> T {
        let scope = self.scope.clone();
        let resolution = self.type_resolution_context.clone();
        let statement = self.statement_span;
        let properties = self.property_types.clone();
        let initializers = self.class_initializers.clone();
        self.raw_callback_gather_depth += 1;
        let (result, _) = self.record(callback);
        self.raw_callback_gather_depth -= 1;
        self.scope = scope;
        self.type_resolution_context = resolution;
        self.statement_span = statement;
        self.property_types = properties;
        self.class_initializers = initializers;
        result
    }

    /// Walk Rector's unreachable catch decoration without publishing flow or diagnostics.
    /// Expression hooks still observe the genuine evaluation, unlike a raw callback gather.
    pub(super) fn isolate_unmatched_catch<T>(&mut self, callback: impl FnOnce(&mut Self) -> T) -> T {
        let scope = self.scope.clone();
        let resolution = self.type_resolution_context.clone();
        let statement = self.statement_span;
        let bodies = self.control_body_blocks.clone();
        let properties = self.property_types.clone();
        let initializers = self.class_initializers.clone();
        let constants = self.constant_types.clone();
        let non_null = self.ensured_non_null_types.clone();
        let consume = self.consume_stored_expression_results;
        let flow = std::mem::take(&mut self.variable_flow);
        let observations = std::mem::take(&mut self.observations);
        self.observations.calls = observations.calls.clone();
        self.observations.pricing = observations.pricing;
        let called_methods = std::mem::take(&mut self.called_method_properties);
        self.called_method_properties.processing = called_methods.processing;
        let (result, _) = self.record(callback);
        self.scope = scope;
        self.type_resolution_context = resolution;
        self.statement_span = statement;
        self.control_body_blocks = bodies;
        self.property_types = properties;
        self.class_initializers = initializers;
        self.constant_types = constants;
        self.ensured_non_null_types = non_null;
        self.consume_stored_expression_results = consume;
        self.variable_flow = flow;
        self.observations = observations;
        self.called_method_properties = called_methods;
        result
    }

    /// A type-pricing world owns its collector and never publishes statement or call events.
    pub(super) fn fork_for_observation(&self) -> Self {
        let program = self.observation_program.expect("requested observations retain the program");
        let mut fork = Self::new(
            self.arena,
            self.codebase,
            self.source_file,
            self.resolved_names,
            self.settings,
            self.statement_span,
            self.comments,
            Collector::new(self.arena, self.source_file, program, &[]),
            self.plugin_registry,
            self.external_analysis_session,
            self.additional_symbol_references,
        );
        fork.scope = self.scope.clone();
        fork.type_resolution_context = self.type_resolution_context.clone();
        fork.control_body_blocks = self.control_body_blocks.clone();
        fork.property_types = self.property_types.clone();
        fork.class_initializers = self.class_initializers.clone();
        fork.constant_types = self.constant_types.clone();
        fork.ensured_non_null_types = self.ensured_non_null_types.clone();
        fork.consume_stored_expression_results = self.consume_stored_expression_results;
        fork.observation_program = self.observation_program;
        fork.observations.calls = self.observations.calls.clone();
        fork.observations.pricing = true;
        fork
    }

    pub fn finish(self, artifacts: AnalysisArtifacts, analysis_result: &mut AnalysisResult) {
        analysis_result.issues.extend(self.collector.finish());
        analysis_result.symbol_references.extend(artifacts.symbol_references);
    }

    /// Drain the collector into the analysis result and return any
    /// unreported issues. Used by [`crate::Analyzer::analyze_with_artifacts`]
    /// when the caller needs to retain ownership of [`AnalysisArtifacts`]
    /// after analysis completes.
    pub fn finish_collector(self, analysis_result: &mut AnalysisResult, defer_pragmas: bool) {
        if defer_pragmas {
            let (issues, pragmas) = self.collector.defer();
            analysis_result.issues.extend(issues);
            analysis_result.add_deferred_pragmas(pragmas);
        } else {
            analysis_result.issues.extend(self.collector.finish());
        }
    }
}
