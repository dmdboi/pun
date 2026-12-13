use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::*;
use pun_phpstan::types::{Level, Type};

use super::super::members::{self, Method};
use super::super::{Checker, declared};
use super::flow::unparen;

pub(super) const IDENTIFIERS: &[&str] = &["nullsafe.neverNull"];

const TIP: &str = "Because the type is coming from a PHPDoc, you can turn off this check by setting treatPhpDocTypesAsCertain: false in your %configurationFile%.";

pub(super) fn typed(e: &Expression, spans: &mut Vec<Span>) {
    match e {
        Expression::Access(Access::NullSafeProperty(p)) => spans.push(p.object.span()),
        Expression::Call(Call::NullSafeMethod(m)) => spans.push(m.object.span()),
        _ => {}
    }
}

fn native_may_be_null(c: &Checker, e: &Expression) -> bool {
    let (object, method) = match unparen(e) {
        Expression::Call(Call::Method(m)) => (m.object, &m.method),
        Expression::Call(Call::NullSafeMethod(m)) => (m.object, &m.method),
        _ => return false,
    };
    let ClassLikeMemberSelector::Identifier(name) = method else {
        return false;
    };
    let class = match unparen(object) {
        Expression::Variable(Variable::Direct(v)) if v.name == b"$this" => c.class_scope(),
        object => c.type_of(object).and_then(|t| {
            match t
                .types
                .iter()
                .filter(|t| !t.is_null())
                .collect::<Vec<_>>()
                .as_slice()
            {
                [TAtomic::Object(TObject::Named(o))] => {
                    c.codebase.get_class_like(o.name.as_bytes())
                }
                _ => None,
            }
        }),
    };
    let Some(Method::User { f, .. }) = class.and_then(|k| members::method(c, k, name.value)) else {
        return false;
    };
    f.return_type_declaration_metadata
        .as_ref()
        .is_none_or(|t| !c.to_phpstan(&t.type_union).is_null().no())
}

fn check(c: &mut Checker, t: Type, at: Span, kind: &str, add_tip: bool) {
    if c.level < 4 {
        return;
    }
    if !t.is_null().no() {
        return;
    }
    let described = declared::with_classes(c, || t.describe(Level::TypeOnly));
    let tip = add_tip.then_some(TIP);
    c.report(
        at,
        "nullsafe.neverNull",
        format!("Using nullsafe {kind} on non-nullable type {described}. Use -> instead."),
        tip,
    );
}

pub(in super::super) fn property(c: &mut Checker, p: &NullSafePropertyAccess) {
    if super::super::property_access::undefined_allowed(c, p.span()) {
        return;
    }
    let t = if certain(c) {
        c.phpstan_type(p.object)
    } else {
        c.phpstan_type_in(p.object, &c.native_types)
    };
    let Some(t) = t else {
        return;
    };
    let add_tip = certain(c) && native_may_be_null(c, p.object);
    check(c, t, p.property.span(), "property access", add_tip);
}

/// NullsafeMethodCallRule and NullsafePropertyFetchRule read the called-on native type when
/// treatPhpDocTypesAsCertain is off.
fn certain(c: &Checker) -> bool {
    c.on(crate::rules::Switches::TREAT_PHP_DOC_TYPES_AS_CERTAIN)
}

pub(in super::super) fn method(c: &mut Checker, m: &NullSafeMethodCall) {
    let Some(full) = c.nullsafe_method_receiver_types.get(&m.span()) else {
        return;
    };
    let t = if certain(c) {
        c.phpstan_type_from(m.object, full)
    } else {
        let Some(t) = c.phpstan_type_in(m.object, &c.native_types) else {
            return;
        };
        t
    };
    let add_tip = certain(c) && native_may_be_null(c, m.object);
    check(c, t, m.method.span(), "method call", add_tip);
}
