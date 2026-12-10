//! Résolution des noms et des alias de types, entre l'analyse syntaxique et
//! la vérification de types.
//!
//! Le programme vient d'être analysé : les imports sont fusionnés et chaque
//! déclaration porte son espace de noms. Cette passe lève les ambiguïtés une
//! seule fois, pour le typeur comme pour le codegen, qui n'ont plus rien à
//! re-résoudre :
//!
//! 1. **Alias de types** (`प्रकार A = T`) : chaque occurrence est remplacée
//!    par le type visé, récursivement. Un cycle est refusé ici, avant toute
//!    descente récursive du typeur ou du codegen.
//! 2. **Espaces de noms** : un nom simple devient `ns::nom` quand la
//!    déclaration visée est dans l'espace du code qui l'écrit. Sinon il reste
//!    tel quel (espace global, ou inconnu — le typeur le signalera).
//! 3. **`a::b(…)`** : le parseur ne peut pas savoir si `a` est une जाति ou
//!    un espace de noms. Une जाति `a` suivie d'exactement une valeur donne
//!    une variante ; sinon `b` est cherchée comme la fonction `a::b`.
//!
//! Les noms de variables ne sont PAS touchés : une constante globale
//! (`नित्यम्`) et une variable locale partagent la même syntaxe, et seule
//! l'une ou l'autre existe selon la portée. Le typeur et le codegen les
//! résolvent à l'usage (espace courant, puis global).

use crate::ast::*;
use crate::diag::{Diag, Err};
use std::collections::{HashMap, HashSet};

/// Nom qualifié d'une déclaration : `ns::nom`, ou `nom` seul dans l'espace
/// global.
pub fn qname(ns: Option<&str>, name: &str) -> String {
    match ns {
        Some(ns) => format!("{}::{}", ns, name),
        None => name.to_string(),
    }
}

/// Nom d'une expression ou d'un type précédé de `::` au source : il désigne
/// l'espace global. La marque du parseur est retirée.
pub fn explicit_global(name: &str) -> &str {
    name.strip_prefix("::").unwrap_or(name)
}

/// Nom sous lequel une fonction est désignée : `main` / `मुख्यम्` reste
/// toujours dans l'espace global.
pub fn fn_key(f: &Function) -> String {
    if f.name == "main" {
        "main".to_string()
    } else {
        qname(f.namespace.as_deref(), &f.name)
    }
}

/// Résout les alias et qualifie les noms d'un programme analysé, en place.
pub fn resolve_program(program: &mut Program) -> Result<(), Diag> {
    // Une erreur ici ne dépend d'aucun jeton : pas de position à montrer.
    crate::diag::set_current(crate::diag::Span::NONE);
    let names = Names::new(program);
    // Chaque déclaration est résolue dans son propre espace.
    for s in &mut program.structs {
        for f in &mut s.fields {
            f.ty = names.type_of(&f.ty, &s.namespace)?;
        }
    }
    for e in &mut program.enums {
        for v in &mut e.variants {
            if let Some(ty) = &mut v.payload_ty {
                *ty = names.type_of(ty, &e.namespace)?;
            }
        }
    }
    for t in &mut program.traits {
        for m in &mut t.methods {
            names.signature(&mut m.params, &mut m.return_type, &t.namespace)?;
        }
    }
    for impl_block in &mut program.impls {
        for method in &mut impl_block.methods {
            names.signature(
                &mut method.params,
                &mut method.return_type,
                &impl_block.namespace,
            )?;
            names.block(&mut method.body, &impl_block.namespace)?;
        }
    }
    for f in &mut program.functions {
        names.signature(&mut f.params, &mut f.return_type, &f.namespace)?;
        names.block(&mut f.body, &f.namespace)?;
    }
    for c in &mut program.consts {
        let ns = c.namespace.clone();
        if let Some(ty) = &mut c.ty {
            *ty = names.type_of(ty, &ns)?;
        }
        let value = std::mem::replace(&mut c.value, ExprKind::Idam.into());
        c.value = names.expr(value, &ns)?;
    }
    // Les alias visent des types déjà développés : chaque cible devient sa
    // forme finale, et l'AST ne contient plus aucun nom d'alias.
    for a in &mut program.type_aliases {
        let mut path = vec![qname(a.namespace.as_deref(), &a.name)];
        a.ty = names.expand(&a.ty, &a.namespace, &mut path)?;
    }
    Ok(())
}

/// Tables des déclarations d'un programme, par nom qualifié. Elles
/// appartiennent à la résolution : le programme peut être modifié pendant
/// qu'elle consulte les déclarations.
struct Names {
    structs: HashSet<String>,
    enums: HashSet<String>,
    functions: HashSet<String>,
    aliases: HashMap<String, TypeAlias>,
}

impl Names {
    fn new(program: &Program) -> Self {
        Self {
            structs: program
                .structs
                .iter()
                .map(|s| qname(s.namespace.as_deref(), &s.name))
                .collect(),
            enums: program
                .enums
                .iter()
                .map(|e| qname(e.namespace.as_deref(), &e.name))
                .collect(),
            functions: program.functions.iter().map(fn_key).collect(),
            aliases: program
                .type_aliases
                .iter()
                .map(|a| (qname(a.namespace.as_deref(), &a.name), a.clone()))
                .collect(),
        }
    }

    /// Nom de `name` écrit dans l'espace `ns` : l'espace courant d'abord,
    /// puis l'espace global. Un nom déjà qualifié (`ns::nom`) est pris tel
    /// quel, un nom explicitement global (`::nom`) n'est cherché que là.
    fn local(&self, ns: &Option<String>, name: &str, has: impl Fn(&str) -> bool) -> Option<String> {
        if let Some(global) = name.strip_prefix("::") {
            return has(global).then(|| global.to_string());
        }
        if !name.contains("::")
            && let Some(ns) = ns
            && has(&qname(Some(ns.as_str()), name))
        {
            return Some(qname(Some(ns.as_str()), name));
        }
        has(name).then(|| name.to_string())
    }

    fn structure(&self, ns: &Option<String>, name: &str) -> Option<String> {
        self.local(ns, name, |n| self.structs.contains(n))
    }

    fn enum_name(&self, ns: &Option<String>, name: &str) -> Option<String> {
        self.local(ns, name, |n| self.enums.contains(n))
    }

    fn function(&self, ns: &Option<String>, name: &str) -> Option<String> {
        self.local(ns, name, |n| self.functions.contains(n))
    }

    fn alias(&self, ns: &Option<String>, name: &str) -> Option<String> {
        self.local(ns, name, |n| self.aliases.contains_key(n))
    }

    /// Type `ty` écrit dans l'espace `ns`, alias développés et noms de types
    /// personnalisés qualifiés. `path` est la chaîne des alias en cours de
    /// développement (détection de cycle).
    fn expand(&self, ty: &Type, ns: &Option<String>, path: &mut Vec<String>) -> Result<Type, Diag> {
        Ok(match ty {
            Type::Custom(name) => {
                let key = self.alias(ns, name);
                match key {
                    Some(key) => {
                        if path.contains(&key) {
                            path.push(key);
                            return Err(format!(
                                "Erreur de typage : cycle d'alias de types détecté en partant de '{}' ({})",
                                path[0],
                                path.join(" -> ")
                            ));
                        }
                        path.push(key.clone());
                        let TypeAlias { ty, namespace, .. } = &self.aliases[&key];
                        let expanded = self.expand(ty, namespace, path)?;
                        path.pop();
                        expanded
                    }
                    // Un type personnalisé peut être une रूपम् ou une जाति :
                    // les deux se qualifient de la même façon.
                    None => Type::Custom(
                        self.structure(ns, name)
                            .or_else(|| self.enum_name(ns, name))
                            .unwrap_or_else(|| explicit_global(name).to_string()),
                    ),
                }
            }
            Type::Shreni(elem) => Type::Shreni(Box::new(self.expand(elem, ns, path)?)),
            Type::FixedArray(elem, k) => {
                Type::FixedArray(Box::new(self.expand(elem, ns, path)?), *k)
            }
            Type::Ref { pointee, is_const } => Type::Ref {
                pointee: Box::new(self.expand(pointee, ns, path)?),
                is_const: *is_const,
            },
            Type::Slice(elem) => Type::Slice(Box::new(self.expand(elem, ns, path)?)),
            Type::Tuple(types) => {
                let mut out = Vec::with_capacity(types.len());
                for t in types {
                    out.push(self.expand(t, ns, path)?);
                }
                Type::Tuple(out)
            }
            other => other.clone(),
        })
    }

    fn type_of(&self, ty: &Type, ns: &Option<String>) -> Result<Type, Diag> {
        self.expand(ty, ns, &mut Vec::new())
    }

    fn signature(
        &self,
        params: &mut [Param],
        return_type: &mut Type,
        ns: &Option<String>,
    ) -> Result<(), Diag> {
        for p in params {
            p.ty = self.type_of(&p.ty, ns)?;
        }
        *return_type = self.type_of(return_type, ns)?;
        Ok(())
    }

    fn block(&self, stmts: &mut Vec<Statement>, ns: &Option<String>) -> Result<(), Diag> {
        for s in stmts {
            let kind = std::mem::replace(&mut s.kind, StatementKind::Break);
            s.kind = self.statement(kind, ns)?;
        }
        Ok(())
    }

    fn statement(&self, kind: StatementKind, ns: &Option<String>) -> Result<StatementKind, Diag> {
        use StatementKind as S;
        Ok(match kind {
            S::VarDecl {
                name,
                ty,
                init,
                mutable,
            } => {
                let ty = match ty {
                    Some(t) => Some(self.type_of(&t, ns)?),
                    None => None,
                };
                S::VarDecl {
                    name,
                    ty,
                    init: self.expr(init, ns)?,
                    mutable,
                }
            }
            S::TupleDecl {
                names,
                init,
                mutable,
            } => S::TupleDecl {
                names,
                init: self.expr(init, ns)?,
                mutable,
            },
            S::Assign { name, expr } => S::Assign {
                name,
                expr: self.expr(expr, ns)?,
            },
            S::RefAssign { name, expr } => S::RefAssign {
                name,
                expr: self.expr(expr, ns)?,
            },
            S::AssignOp { name, op, expr } => S::AssignOp {
                name,
                op,
                expr: self.expr(expr, ns)?,
            },
            S::FieldAssign {
                object,
                field,
                expr,
            } => S::FieldAssign {
                object: self.expr(object, ns)?,
                field,
                expr: self.expr(expr, ns)?,
            },
            S::FieldAssignOp {
                object,
                field,
                op,
                expr,
            } => S::FieldAssignOp {
                object: self.expr(object, ns)?,
                field,
                op,
                expr: self.expr(expr, ns)?,
            },
            S::IndexAssign { array, index, expr } => S::IndexAssign {
                array: self.expr(array, ns)?,
                index: self.expr(index, ns)?,
                expr: self.expr(expr, ns)?,
            },
            S::IndexAssignOp {
                array,
                index,
                op,
                expr,
            } => S::IndexAssignOp {
                array: self.expr(array, ns)?,
                index: self.expr(index, ns)?,
                op,
                expr: self.expr(expr, ns)?,
            },
            S::Scope(body) => S::Scope(self.stmts(body, ns)?),
            S::For { var, iter, body } => S::For {
                var,
                iter: self.expr(iter, ns)?,
                body: self.stmts(body, ns)?,
            },
            S::Async { task_var, body } => S::Async {
                task_var,
                body: self.stmts(body, ns)?,
            },
            S::ChanSend { channel, expr } => S::ChanSend {
                channel: self.expr(channel, ns)?,
                expr: self.expr(expr, ns)?,
            },
            S::While { cond, body } => S::While {
                cond: self.expr(cond, ns)?,
                body: self.stmts(body, ns)?,
            },
            S::Return(e) => S::Return(e.map(|e| self.expr(e, ns)).transpose()?),
            S::Assert { cond, line, col } => S::Assert {
                cond: self.expr(cond, ns)?,
                line,
                col,
            },
            S::Expr(e) => S::Expr(self.expr(e, ns)?),
            S::Break | S::Continue => kind,
        })
    }

    fn stmts(&self, stmts: Vec<Statement>, ns: &Option<String>) -> Result<Vec<Statement>, Diag> {
        let mut out = Vec::with_capacity(stmts.len());
        for mut s in stmts {
            let kind = std::mem::replace(&mut s.kind, StatementKind::Break);
            s.kind = self.statement(kind, ns)?;
            out.push(s);
        }
        Ok(out)
    }

    fn expr(&self, e: Expr, ns: &Option<String>) -> Result<Expr, Diag> {
        let span = e.span;
        let kind = self.expr_kind(e.kind, ns)?;
        Ok(Expr::new(kind, span))
    }

    fn expr_kind(&self, kind: ExprKind, ns: &Option<String>) -> Result<ExprKind, Diag> {
        use ExprKind as E;
        Ok(match kind {
            E::Number(_)
            | E::BigInt(_)
            | E::FloatLit { .. }
            | E::StringLit(_)
            | E::BoolLit(_)
            | E::Variable(_)
            | E::Idam => kind,
            E::Cast { expr, ty, checked } => E::Cast {
                expr: Box::new(self.expr(*expr, ns)?),
                ty: self.type_of(&ty, ns)?,
                checked,
            },
            E::Unary { op, expr } => E::Unary {
                op,
                expr: Box::new(self.expr(*expr, ns)?),
            },
            E::RefOf(inner) => E::RefOf(Box::new(self.expr(*inner, ns)?)),
            E::StructInit { name, fields } => {
                let name = self
                    .structure(ns, &name)
                    .unwrap_or_else(|| explicit_global(&name).to_string());
                let mut out = Vec::with_capacity(fields.len());
                for (f, e) in fields {
                    out.push((f, self.expr(e, ns)?));
                }
                E::StructInit { name, fields: out }
            }
            E::FieldAccess { object, field } => E::FieldAccess {
                object: Box::new(self.expr(*object, ns)?),
                field,
            },
            E::MethodCall {
                object,
                method,
                args,
            } => E::MethodCall {
                object: Box::new(self.expr(*object, ns)?),
                method,
                args: self.exprs(args, ns)?,
            },
            E::ArrayLit(elements) => E::ArrayLit(self.exprs(elements, ns)?),
            E::IndexAccess { array, index } => E::IndexAccess {
                array: Box::new(self.expr(*array, ns)?),
                index: Box::new(self.expr(*index, ns)?),
            },
            E::Binary { op, left, right } => E::Binary {
                op,
                left: Box::new(self.expr(*left, ns)?),
                right: Box::new(self.expr(*right, ns)?),
            },
            E::Call { func, args } => {
                // `a::b(…)` sans exactement une valeur : `a` ne peut pas
                // être une जाति (une variante à valeur s'écrit `a::b(valeur)`).
                let func = explicit_global(&func).to_string();
                if let Some((a, _)) = func.split_once("::")
                    && self.enum_name(ns, a).is_some()
                {
                    return Err(format!(
                        "Erreur : '{}' est une variante de la जाति '{}', pas une fonction ; une variante qui transporte une valeur s'écrit `{}(valeur)`, les autres s'écrivent sans parenthèses",
                        func, a, func
                    ));
                }
                E::Call {
                    func: self.function(ns, &func).unwrap_or(func),
                    args: self.exprs(args, ns)?,
                }
            }
            E::EnumVariant {
                enum_name,
                variant,
                payload,
            } => {
                let payload = payload.map(|p| self.expr(*p, ns)).transpose()?;
                let enum_name = explicit_global(&enum_name).to_string();
                match self.enum_name(ns, &enum_name) {
                    Some(key) => E::EnumVariant {
                        enum_name: key,
                        variant,
                        payload: payload.map(Box::new),
                    },
                    // `a::b(x)` : pas une जाति connue — un appel qualifié
                    // d'une fonction `a::b` à un argument.
                    None if payload.is_some()
                        && self
                            .functions
                            .contains(&format!("{}::{}", enum_name, variant)) =>
                    {
                        E::Call {
                            func: format!("{}::{}", enum_name, variant),
                            args: payload.into_iter().collect(),
                        }
                    }
                    None => E::EnumVariant {
                        enum_name,
                        variant,
                        payload: payload.map(Box::new),
                    },
                }
            }
            E::Await(inner) => E::Await(Box::new(self.expr(*inner, ns)?)),
            E::ChanRecv(inner) => E::ChanRecv(Box::new(self.expr(*inner, ns)?)),
            E::Block { stmts, has_value } => E::Block {
                stmts: self.stmts(stmts, ns)?,
                has_value,
            },
            E::If {
                cond,
                then_branch,
                else_branch,
            } => E::If {
                cond: Box::new(self.expr(*cond, ns)?),
                then_branch: Box::new(self.expr(*then_branch, ns)?),
                else_branch: else_branch
                    .map(|b| self.expr(*b, ns))
                    .transpose()?
                    .map(Box::new),
            },
            E::Match { expr, arms } => {
                let mut out = Vec::with_capacity(arms.len());
                for mut arm in arms {
                    arm.pattern = self.pattern(arm.pattern, ns)?;
                    arm.body = Box::new(self.expr(*arm.body, ns)?);
                    out.push(arm);
                }
                E::Match {
                    expr: Box::new(self.expr(*expr, ns)?),
                    arms: out,
                }
            }
            E::Range {
                start,
                end,
                inclusive,
            } => E::Range {
                start: start.map(|e| self.expr(*e, ns)).transpose()?.map(Box::new),
                end: end.map(|e| self.expr(*e, ns)).transpose()?.map(Box::new),
                inclusive,
            },
            E::TupleLit(items) => E::TupleLit(self.exprs(items, ns)?),
            E::SizeOf { ty } => E::SizeOf {
                ty: self.type_of(&ty, ns)?,
            },
            E::OffsetOf { struct_name, field } => {
                // Un alias de structure vaut pour la structure visée.
                let struct_name = match self.type_of(&Type::Custom(struct_name), ns)? {
                    Type::Custom(key) => key,
                    _ => {
                        return Err(
                            "Erreur de typage : 'विस्थापनम्' (visthapanam / offsetof) attend une structure, pas un alias de type simple"
                                .to_string(),
                        );
                    }
                };
                E::OffsetOf {
                    struct_name: self.structure(ns, &struct_name).unwrap_or(struct_name),
                    field,
                }
            }
        })
    }

    fn exprs(&self, exprs: Vec<Expr>, ns: &Option<String>) -> Result<Vec<Expr>, Diag> {
        let mut out = Vec::with_capacity(exprs.len());
        for e in exprs {
            out.push(self.expr(e, ns)?);
        }
        Ok(out)
    }

    fn pattern(&self, p: Pattern, ns: &Option<String>) -> Result<Pattern, Diag> {
        Ok(match p {
            Pattern::Variant {
                enum_name,
                variant,
                bind_var,
            } => {
                // Un nom connu est qualifié ; un nom inconnu reste tel quel
                // (le typeur le signale).
                let enum_name = enum_name.map(|n| self.enum_name(ns, &n).unwrap_or(n));
                Pattern::Variant {
                    enum_name,
                    variant,
                    bind_var,
                }
            }
            Pattern::Or(items) => {
                let mut out = Vec::with_capacity(items.len());
                for p in items {
                    out.push(self.pattern(p, ns)?);
                }
                Pattern::Or(out)
            }
            Pattern::Wildcard | Pattern::Int(_) | Pattern::IntRange { .. } => p,
        })
    }
}
