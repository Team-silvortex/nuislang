use nuis_semantics::model::{
    AstDestructureBinding, AstDestructureField, AstExpr, AstMatchArm, AstMatchPattern, AstStmt,
    NirTypeRef,
};
use std::borrow::Cow;
use std::collections::BTreeMap;

const PRIVATE_PREFIX: &str = "__nuis_match$";

pub(in crate::frontend) fn source_binding_name(name: &str) -> &str {
    name.strip_prefix(PRIVATE_PREFIX)
        .map_or(name, |source| source.trim_end_matches('$'))
}

// A sole fallback is spliced into the enclosing statement sequence. Protect
// its local declarations before the expression result is wrapped in a let
// and before the distinction between declarations and assignments is lost.
pub(in crate::frontend) fn scope_single_arm<'a>(
    arms: &'a [AstMatchArm],
    outer: &BTreeMap<String, NirTypeRef>,
) -> Cow<'a, [AstMatchArm]> {
    let [arm] = arms else {
        return Cow::Borrowed(arms);
    };
    if arm.guard.is_some() || outer.is_empty() {
        return Cow::Borrowed(arms);
    }
    if matches!(arm.pattern, AstMatchPattern::Wildcard)
        && !arm.body.iter().any(|stmt| match stmt {
            AstStmt::Let { name, .. } | AstStmt::Const { name, .. } => outer.contains_key(name),
            AstStmt::DestructureLet { .. } => true,
            _ => false,
        })
    {
        return Cow::Borrowed(arms);
    }
    let mut arm = arm.clone();
    let mut scope = Scope {
        outer,
        names: BTreeMap::new(),
    };
    scope.arm(&mut arm);
    Cow::Owned(vec![arm])
}

#[derive(Clone)]
struct Scope<'a> {
    outer: &'a BTreeMap<String, NirTypeRef>,
    names: BTreeMap<String, String>,
}

impl Scope<'_> {
    fn declare(&mut self, name: &mut String) {
        if self.outer.contains_key(name) {
            // '$' cannot occur in a source identifier. Also avoid enclosing
            // synthetic locals when one single-arm match contains another.
            let mut fresh = self.names.get(name).map_or_else(
                || format!("{PRIVATE_PREFIX}{name}"),
                |previous| format!("{previous}$"),
            );
            while self.outer.contains_key(&fresh) {
                fresh.push('$');
            }
            self.names.insert(name.clone(), fresh.clone());
            *name = fresh;
        }
    }

    fn reference(&self, name: &mut String) {
        if let Some(local) = self.names.get(name) {
            name.clone_from(local);
        }
    }

    fn arm(&mut self, arm: &mut AstMatchArm) {
        let mut patterns = vec![&mut arm.pattern];
        while let Some(pattern) = patterns.pop() {
            match pattern {
                AstMatchPattern::Bind(name) => self.declare(name),
                AstMatchPattern::Tuple(items) | AstMatchPattern::Or(items) => {
                    patterns.extend(items)
                }
                AstMatchPattern::PayloadStruct { payload, .. } => patterns.push(payload),
                AstMatchPattern::StructFields { fields, .. } => {
                    patterns.extend(fields.iter_mut().map(|(_, p)| p));
                }
                _ => {}
            }
        }
        if let Some(guard) = &mut arm.guard {
            self.expr(guard);
        }
        self.block(&mut arm.body);
    }

    fn destructure(&mut self, fields: &mut [AstDestructureField]) {
        for field in fields {
            match &mut field.binding {
                AstDestructureBinding::Bind(name) => self.declare(name),
                AstDestructureBinding::Nested { fields, .. } => self.destructure(fields),
                AstDestructureBinding::Ignore => {}
            }
        }
    }

    fn block(&mut self, body: &mut [AstStmt]) {
        for stmt in body {
            match stmt {
                AstStmt::Let { name, value, .. } | AstStmt::Const { name, value, .. } => {
                    self.expr(value);
                    self.declare(name);
                }
                AstStmt::AssignLocal { name, value } => {
                    self.expr(value);
                    self.reference(name);
                }
                AstStmt::DestructureLet { fields, value, .. } => {
                    self.expr(value);
                    self.destructure(fields);
                }
                AstStmt::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    self.expr(condition);
                    self.clone().block(then_body);
                    self.clone().block(else_body);
                }
                AstStmt::While { condition, body } => {
                    self.expr(condition);
                    self.clone().block(body);
                }
                AstStmt::Match { value, arms } => {
                    self.expr(value);
                    for arm in arms {
                        self.clone().arm(arm);
                    }
                }
                AstStmt::Print(value)
                | AstStmt::Await(value)
                | AstStmt::Expr(value)
                | AstStmt::Return(Some(value)) => self.expr(value),
                AstStmt::Return(None) | AstStmt::Break | AstStmt::Continue => {}
            }
        }
    }

    fn expr(&self, expr: &mut AstExpr) {
        if self.names.is_empty() {
            return;
        }
        let mut pending = vec![expr];
        while let Some(expr) = pending.pop() {
            match expr {
                AstExpr::Var(name) => self.reference(name),
                AstExpr::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    pending.push(condition);
                    self.clone().block(then_body);
                    self.clone().block(else_body);
                }
                AstExpr::Match { value, arms } => {
                    pending.push(value);
                    for arm in arms {
                        self.clone().arm(arm);
                    }
                }
                AstExpr::Lambda { params, body, .. } => {
                    let mut scope = self.clone();
                    for param in params {
                        scope.declare(&mut param.name);
                    }
                    scope.block(body);
                }
                AstExpr::Call { args, .. } => pending.extend(args),
                AstExpr::MethodCall { receiver, args, .. }
                | AstExpr::Invoke {
                    callee: receiver,
                    args,
                } => {
                    pending.push(receiver);
                    pending.extend(args);
                }
                AstExpr::StructLiteral { fields, .. } => {
                    pending.extend(fields.iter_mut().map(|(_, v)| v))
                }
                AstExpr::FieldAccess { base, .. }
                | AstExpr::Unary { operand: base, .. }
                | AstExpr::Await(base)
                | AstExpr::Try(base) => pending.push(base),
                AstExpr::Binary { lhs, rhs, .. } => pending.extend([lhs.as_mut(), rhs.as_mut()]),
                AstExpr::Bool(_)
                | AstExpr::Int(_)
                | AstExpr::Float(_)
                | AstExpr::Text(_)
                | AstExpr::Instantiate { .. } => {}
            }
        }
    }
}
