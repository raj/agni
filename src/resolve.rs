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
//!    tel quel (espace global, ou inconnu — le typeur le signalera). Un nom
//!    déjà qualifié (`ns::nom`) est pris tel quel, depuis la racine. Un nom
//!    précédé de `::` (`::nom`, `::ns::nom`) désigne l'espace global et lui
//!    seul : il garde sa marque s'il n'y est pas trouvé, pour qu'une
//!    résolution ultérieure ne le requalifie pas dans l'espace courant.
//! 3. **`a::b(…)`** : le parseur ne peut pas savoir si `a` est une जाति, un
//!    espace de noms ou une constante. Une जाति `a` suivie d'exactement une
//!    valeur donne une variante ; `a::b` est sinon cherchée comme la fonction
//!    `a::b`, puis comme la constante `a::b`.
//!
//! Les noms de variables locales ne sont PAS touchés : une constante globale
//! (`नित्यम्`) et une variable locale partagent la même syntaxe, et seule
//! l'une ou l'autre existe selon la portée. Le typeur, l'évaluateur de
//! constantes et le codegen les résolvent à l'usage (espace courant, puis
//! global ; `::nom` : espace global seulement).

use crate::ast::*;
use crate::diag::{Diag, Err};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

/// Nombre maximal de nœuds de type construits par le développement d'un
/// alias (ou d'une annotation de type qui en cite). Des alias qui se
/// dédoublent (`T2 = vidhi[T1, T1] -> T1`) croissent de façon
/// exponentielle : 600 octets de source demandaient 7,7 s à la 14e
/// génération et ne terminaient pas à la 18e.
pub const MAX_ALIAS_EXPANSION_NODES: u64 = 100_000;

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
///
/// À appliquer une seule fois, au programme complet (imports fusionnés) —
/// c'est ce que fait [`crate::parser::Parser::parse_program`]. Un nom résolu
/// vers l'espace global depuis un espace nommé (`::Point` → `Point`) y perd
/// sa marque : un second passage le chercherait dans l'espace courant. Un
/// fichier importé n'est donc pas résolu isolément, seulement analysé
/// ([`crate::parser::Parser::parse_program_unresolved`]) ; résolu seul, il ne
/// connaîtrait pas les déclarations globales de l'importeura.
pub fn resolve_program(program: &mut Program) -> Result<(), Diag> {
    // Une erreur ici ne dépend d'aucun jeton : pas de position à montrer.
    crate::diag::set_current(crate::diag::Span::NONE);
    let names = Names::new(program);
    // Chaque déclaration est résolue dans son propre espace.
    for s in &mut program.structs {
        for f in &mut s.fields {
            f.ty = names.type_of(&f.ty, &s.namespace, &s.type_params)?;
            if let Some(d) = &mut f.default {
                let expr = std::mem::replace(&mut **d, ExprKind::Idam.into());
                **d = names.expr(expr, &s.namespace, &s.type_params)?;
            }
        }
    }
    for e in &mut program.enums {
        for v in &mut e.variants {
            if let Some(ty) = &mut v.payload_ty {
                *ty = names.type_of(ty, &e.namespace, &e.type_params)?;
            }
        }
    }
    for t in &mut program.traits {
        for m in &mut t.methods {
            names.signature(&mut m.params, &mut m.return_type, &t.namespace, &[])?;
        }
    }
    for impl_block in &mut program.impls {
        for method in &mut impl_block.methods {
            let mut tp = impl_block.type_params.clone();
            tp.extend(method.type_params.iter().cloned());
            names.signature(
                &mut method.params,
                &mut method.return_type,
                &impl_block.namespace,
                &tp,
            )?;
            names.block(&mut method.body, &impl_block.namespace, &tp)?;
        }
    }
    for e in &mut program.extern_fns {
        let ns = e.namespace.clone();
        names.signature(&mut e.params, &mut e.return_type, &ns, &[])?;
    }
    for f in &mut program.functions {
        names.signature(
            &mut f.params,
            &mut f.return_type,
            &f.namespace,
            &f.type_params,
        )?;
        names.block(&mut f.body, &f.namespace, &f.type_params)?;
    }
    for c in &mut program.consts {
        let ns = c.namespace.clone();
        if let Some(ty) = &mut c.ty {
            *ty = names.type_of(ty, &ns, &[])?;
        }
        let value = std::mem::replace(&mut c.value, ExprKind::Idam.into());
        c.value = names.expr(value, &ns, &[])?;
    }
    for g in &mut program.globals {
        let ns = g.namespace.clone();
        if let Some(ty) = &mut g.ty {
            *ty = names.type_of(ty, &ns, &[])?;
        }
        let init = std::mem::replace(&mut g.init, ExprKind::Number(0).into());
        g.init = names.expr(init, &ns, &[])?;
    }
    // Les alias visent des types déjà développés : chaque cible devient sa
    // forme finale, et l'AST ne contient plus aucun nom d'alias.
    for a in &mut program.type_aliases {
        let mut path = vec![qname(a.namespace.as_deref(), &a.name)];
        names.expanded.set(0);
        let root_alias = path[0].clone();
        names.path_set.borrow_mut().insert(root_alias.clone());
        let expanded = names.expand(&a.ty, &a.namespace, &[], &mut path);
        names.path_set.borrow_mut().remove(&root_alias);
        a.ty = expanded?;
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
    /// Constantes, par nom qualifié : une référence `ns::CONST` se présente
    /// comme une variante de जाति et doit être reconnue ici.
    consts: HashSet<String>,
    aliases: HashMap<String, TypeAlias>,
    /// Nœuds construits depuis le début du développement en cours (borne
    /// [`MAX_ALIAS_EXPANSION_NODES`], remise à zéro à chaque point d'entrée).
    expanded: Cell<u64>,
    /// Profondeur courante d'expansion (borne alignée sur le parseur).
    depth: Cell<usize>,
    /// Miroir ensembliste de la chaîne d'alias (recherche de cycle en O(1)).
    path_set: RefCell<HashSet<String>>,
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
            functions: program
                .functions
                .iter()
                .map(fn_key)
                .chain(
                    program
                        .extern_fns
                        .iter()
                        .map(|e| qname(e.namespace.as_deref(), &e.name)),
                )
                .collect(),
            consts: program
                .consts
                .iter()
                .map(|c| qname(c.namespace.as_deref(), &c.name))
                .collect(),
            aliases: program
                .type_aliases
                .iter()
                .map(|a| (qname(a.namespace.as_deref(), &a.name), a.clone()))
                .collect(),
            expanded: Cell::new(0),
            depth: Cell::new(0),
            path_set: RefCell::new(HashSet::new()),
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

    /// Nom de `name` une fois résolu ; `name` lui-même s'il ne désigne aucune
    /// déclaration (le typeur le signalera). La marque `::` d'un nom global
    /// non trouvé est conservée : une résolution ultérieure ne doit pas le
    /// requalifier dans l'espace courant.
    fn qualified(&self, ns: &Option<String>, name: &str, has: impl Fn(&str) -> bool) -> String {
        self.local(ns, name, has)
            .unwrap_or_else(|| name.to_string())
    }

    /// Type `ty` écrit dans l'espace `ns`, alias développés et noms de types
    /// personnalisés qualifiés. `path` est la chaîne des alias en cours de
    /// développement (détection de cycle).
    fn expand(
        &self,
        ty: &Type,
        ns: &Option<String>,
        tp: &[String],
        path: &mut Vec<String>,
    ) -> Result<Type, Diag> {
        let depth = self.depth.get() + 1;
        if depth > crate::parser::MAX_NESTING_DEPTH {
            return Err(format!(
                "Erreur de typage : imbrication trop profonde (plus de {} niveaux de types)",
                crate::parser::MAX_NESTING_DEPTH
            ));
        }
        self.depth.set(depth);
        // Borne d'expansion : comptée seulement à l'intérieur d'un alias
        // (les annotations ordinaires ne sont pas limitées).
        if !path.is_empty() {
            let nodes = self.expanded.get() + 1;
            if nodes > MAX_ALIAS_EXPANSION_NODES {
                self.depth.set(depth - 1);
                return Err(format!(
                    "Erreur de typage : le développement de l'alias de type '{}' dépasse {} nœuds de type — des alias qui se dédoublent (`T2 = vidhi[T1, T1] -> T1`) croissent de façon exponentielle ; simplifiez la définition",
                    path[0], MAX_ALIAS_EXPANSION_NODES
                ));
            }
            self.expanded.set(nodes);
        }
        let result = self.expand_inner(ty, ns, tp, path);
        self.depth.set(depth - 1);
        result
    }

    fn expand_inner(
        &self,
        ty: &Type,
        ns: &Option<String>,
        tp: &[String],
        path: &mut Vec<String>,
    ) -> Result<Type, Diag> {
        Ok(match ty {
            Type::Custom(name) => {
                if !name.contains("::") && tp.iter().any(|p| p == name) {
                    return Ok(Type::TypeParam(name.clone()));
                }
                let key = self.local(ns, name, |n| self.aliases.contains_key(n));
                match key {
                    Some(key) => {
                        if self.path_set.borrow().contains(&key) {
                            path.push(key);
                            return Err(format!(
                                "Erreur de typage : cycle d'alias de types détecté en partant de '{}' ({})",
                                path[0],
                                path.join(" -> ")
                            ));
                        }
                        path.push(key.clone());
                        self.path_set.borrow_mut().insert(key.clone());
                        let TypeAlias { ty, namespace, .. } = &self.aliases[&key];
                        let expanded = self.expand(ty, namespace, &[], path)?;
                        path.pop();
                        self.path_set.borrow_mut().remove(&key);
                        expanded
                    }
                    // Un type personnalisé peut être une रूपम् ou une जाति :
                    // les deux se qualifient de la même façon.
                    None => Type::Custom(self.qualified(ns, name, |n| {
                        self.structs.contains(n) || self.enums.contains(n)
                    })),
                }
            }
            Type::Generic { name, args } => {
                let mut resolved_args = Vec::with_capacity(args.len());
                for a in args {
                    resolved_args.push(self.expand(a, ns, tp, path)?);
                }
                if !name.contains("::") && tp.iter().any(|p| p == name) {
                    return Ok(Type::Generic {
                        name: name.clone(),
                        args: resolved_args,
                    });
                }
                if let Some(key) = self.local(ns, name, |n| self.aliases.contains_key(n)) {
                    return Err(format!(
                        "Erreur de typage : l'alias de type '{}' n'est pas générique",
                        key
                    ));
                }
                let resolved_name = self.qualified(ns, name, |n| {
                    self.structs.contains(n) || self.enums.contains(n)
                });
                Type::Generic {
                    name: resolved_name,
                    args: resolved_args,
                }
            }
            Type::Shreni(elem) => Type::Shreni(Box::new(self.expand(elem, ns, tp, path)?)),
            Type::FrozenArray(elem) => {
                Type::FrozenArray(Box::new(self.expand(elem, ns, tp, path)?))
            }
            Type::DynBoundedArray(elem) => {
                Type::DynBoundedArray(Box::new(self.expand(elem, ns, tp, path)?))
            }
            Type::VarintArray(elem) => {
                Type::VarintArray(Box::new(self.expand(elem, ns, tp, path)?))
            }
            Type::GrowShrinkArray(elem) => {
                Type::GrowShrinkArray(Box::new(self.expand(elem, ns, tp, path)?))
            }
            Type::Queue(elem) => Type::Queue(Box::new(self.expand(elem, ns, tp, path)?)),
            Type::Pratijna(elem) => Type::Pratijna(Box::new(self.expand(elem, ns, tp, path)?)),
            Type::FixedArray(elem, k) => {
                Type::FixedArray(Box::new(self.expand(elem, ns, tp, path)?), *k)
            }
            Type::BoundedArray(elem, k) => {
                Type::BoundedArray(Box::new(self.expand(elem, ns, tp, path)?), *k)
            }
            Type::Ref {
                pointee,
                is_const,
                optional,
            } => Type::Ref {
                pointee: Box::new(self.expand(pointee, ns, tp, path)?),
                is_const: *is_const,
                optional: *optional,
            },
            // Référence relative et type d'index : le pointé (la base) est
            // résolu comme n'importe quel type — un paramètre de type générique
            // y devient `TypeParam`, sans quoi la monomorphisation ne le
            // substitue pas (`rupam H<T> { r: T&<u32 in pool> }`).
            Type::RelRef {
                pointee,
                bits,
                signed,
                pool,
                is_const,
            } => Type::RelRef {
                pointee: Box::new(self.expand(pointee, ns, tp, path)?),
                bits: *bits,
                signed: *signed,
                pool: pool.clone(),
                is_const: *is_const,
            },
            Type::Index { container, base } => Type::Index {
                container: container.clone(),
                base: Box::new(self.expand(base, ns, tp, path)?),
            },
            Type::Slice(elem) => Type::Slice(Box::new(self.expand(elem, ns, tp, path)?)),
            Type::Vidhi { params, ret } => {
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    ps.push(self.expand(p, ns, tp, path)?);
                }
                Type::Vidhi {
                    params: ps,
                    ret: Box::new(self.expand(ret, ns, tp, path)?),
                }
            }
            Type::Tuple(types) => {
                let mut out = Vec::with_capacity(types.len());
                for t in types {
                    out.push(self.expand(t, ns, tp, path)?);
                }
                Type::Tuple(out)
            }
            other => other.clone(),
        })
    }

    fn type_of(&self, ty: &Type, ns: &Option<String>, tp: &[String]) -> Result<Type, Diag> {
        self.expanded.set(0);
        self.expand(ty, ns, tp, &mut Vec::new())
    }

    fn type_args(
        &self,
        args: Vec<Type>,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<Vec<Type>, Diag> {
        args.into_iter().map(|t| self.type_of(&t, ns, tp)).collect()
    }

    fn signature(
        &self,
        params: &mut [Param],
        return_type: &mut Type,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<(), Diag> {
        for p in params {
            p.ty = self.type_of(&p.ty, ns, tp)?;
        }
        *return_type = self.type_of(return_type, ns, tp)?;
        Ok(())
    }

    fn block(
        &self,
        stmts: &mut Vec<Statement>,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<(), Diag> {
        for s in stmts {
            let kind = std::mem::replace(&mut s.kind, StatementKind::Break);
            s.kind = self.statement(kind, ns, tp)?;
        }
        Ok(())
    }

    fn statement(
        &self,
        kind: StatementKind,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<StatementKind, Diag> {
        use StatementKind as S;
        Ok(match kind {
            S::VarDecl {
                name,
                ty,
                init,
                mutable,
            } => {
                let ty = match ty {
                    Some(t) => Some(self.type_of(&t, ns, tp)?),
                    None => None,
                };
                S::VarDecl {
                    name,
                    ty,
                    init: self.expr(init, ns, tp)?,
                    mutable,
                }
            }
            S::TupleDecl {
                names,
                init,
                mutable,
            } => S::TupleDecl {
                names,
                init: self.expr(init, ns, tp)?,
                mutable,
            },
            S::Assign { name, expr } => S::Assign {
                name,
                expr: self.expr(expr, ns, tp)?,
            },
            S::RefAssign { place, expr } => S::RefAssign {
                place: self.expr(place, ns, tp)?,
                expr: self.expr(expr, ns, tp)?,
            },
            S::AssignOp { name, op, expr } => S::AssignOp {
                name,
                op,
                expr: self.expr(expr, ns, tp)?,
            },
            S::FieldAssign {
                object,
                field,
                expr,
            } => S::FieldAssign {
                object: self.expr(object, ns, tp)?,
                field,
                expr: self.expr(expr, ns, tp)?,
            },
            S::FieldAssignOp {
                object,
                field,
                op,
                expr,
            } => S::FieldAssignOp {
                object: self.expr(object, ns, tp)?,
                field,
                op,
                expr: self.expr(expr, ns, tp)?,
            },
            S::IndexAssign { array, index, expr } => S::IndexAssign {
                array: self.expr(array, ns, tp)?,
                index: self.expr(index, ns, tp)?,
                expr: self.expr(expr, ns, tp)?,
            },
            S::IndexAssignOp {
                array,
                index,
                op,
                expr,
            } => S::IndexAssignOp {
                array: self.expr(array, ns, tp)?,
                index: self.expr(index, ns, tp)?,
                op,
                expr: self.expr(expr, ns, tp)?,
            },
            S::Scope(body) => S::Scope(self.stmts(body, ns, tp)?),
            S::For { var, iter, body } => S::For {
                var,
                iter: self.expr(iter, ns, tp)?,
                body: self.stmts(body, ns, tp)?,
            },
            S::Async {
                task_var,
                result_ty,
                body,
            } => S::Async {
                task_var,
                result_ty: self.type_of(&result_ty, ns, tp)?,
                body: self.stmts(body, ns, tp)?,
            },
            S::ChanSend { channel, expr } => S::ChanSend {
                channel: self.expr(channel, ns, tp)?,
                expr: self.expr(expr, ns, tp)?,
            },
            S::While { cond, body } => S::While {
                cond: self.expr(cond, ns, tp)?,
                body: self.stmts(body, ns, tp)?,
            },
            S::Guard { cond, else_body } => S::Guard {
                cond: self.expr(cond, ns, tp)?,
                else_body: self.stmts(else_body, ns, tp)?,
            },
            S::Defer { body } => S::Defer {
                body: self.stmts(body, ns, tp)?,
            },
            S::ConstFor {
                var,
                kind,
                source_ty,
                body,
            } => S::ConstFor {
                var,
                kind,
                source_ty: self.type_of(&source_ty, ns, tp)?,
                body: self.stmts(body, ns, tp)?,
            },
            S::Return(e) => S::Return(e.map(|e| self.expr(e, ns, tp)).transpose()?),
            S::ReturnFrom { expr, target } => S::ReturnFrom {
                expr: expr.map(|e| self.expr(e, ns, tp)).transpose()?,
                target: self.qualified(ns, &target, |n| self.functions.contains(n)),
            },
            S::Assert { cond, line, col } => S::Assert {
                cond: self.expr(cond, ns, tp)?,
                line,
                col,
            },
            S::Expr(e) => S::Expr(self.expr(e, ns, tp)?),
            S::Break | S::Continue => kind,
        })
    }

    fn stmts(
        &self,
        stmts: Vec<Statement>,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<Vec<Statement>, Diag> {
        let mut out = Vec::with_capacity(stmts.len());
        for mut s in stmts {
            let kind = std::mem::replace(&mut s.kind, StatementKind::Break);
            s.kind = self.statement(kind, ns, tp)?;
            out.push(s);
        }
        Ok(out)
    }

    fn expr(&self, e: Expr, ns: &Option<String>, tp: &[String]) -> Result<Expr, Diag> {
        let span = e.span;
        let kind = self.expr_kind(e.kind, ns, tp)?;
        Ok(Expr::new(kind, span))
    }

    fn expr_kind(
        &self,
        kind: ExprKind,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<ExprKind, Diag> {
        use ExprKind as E;
        Ok(match kind {
            E::Number(_)
            | E::BigInt(_)
            | E::FloatLit { .. }
            | E::StringLit(_)
            | E::BoolLit(_)
            | E::Variable(_)
            | E::Null
            | E::Idam => kind,
            E::RepeatLit { value, count } => E::RepeatLit {
                value: Box::new(self.expr(*value, ns, tp)?),
                count: Box::new(self.expr(*count, ns, tp)?),
            },
            E::Cast { expr, ty, checked } => E::Cast {
                expr: Box::new(self.expr(*expr, ns, tp)?),
                ty: self.type_of(&ty, ns, tp)?,
                checked,
            },
            E::Unary { op, expr } => E::Unary {
                op,
                expr: Box::new(self.expr(*expr, ns, tp)?),
            },
            E::RefOf(inner) => E::RefOf(Box::new(self.expr(*inner, ns, tp)?)),
            E::StructInit {
                name,
                type_args,
                fields,
            } => {
                let name = self.qualified(ns, &name, |n| self.structs.contains(n));
                let type_args = self.type_args(type_args, ns, tp)?;
                let mut out = Vec::with_capacity(fields.len());
                for (f, e) in fields {
                    out.push((f, self.expr(e, ns, tp)?));
                }
                E::StructInit {
                    name,
                    type_args,
                    fields: out,
                }
            }
            E::FieldAccess { object, field } => E::FieldAccess {
                object: Box::new(self.expr(*object, ns, tp)?),
                field,
            },
            E::MethodCall {
                object,
                method,
                type_args,
                args,
            } => E::MethodCall {
                object: Box::new(self.expr(*object, ns, tp)?),
                method,
                type_args: self.type_args(type_args, ns, tp)?,
                args: self.exprs(args, ns, tp)?,
            },
            E::ArrayLit(elements) => E::ArrayLit(self.exprs(elements, ns, tp)?),
            E::IndexAccess { array, index } => E::IndexAccess {
                array: Box::new(self.expr(*array, ns, tp)?),
                index: Box::new(self.expr(*index, ns, tp)?),
            },
            E::Binary { op, left, right } => E::Binary {
                op,
                left: Box::new(self.expr(*left, ns, tp)?),
                right: Box::new(self.expr(*right, ns, tp)?),
            },
            E::Call {
                func,
                type_args,
                args,
            } => {
                // `a::b(…)` sans exactement une valeur : `a` ne peut pas
                // être une जाति (une variante à valeur s'écrit `a::b(valeur)`).
                let bare = explicit_global(&func).to_string();
                let global_only = func.starts_with("::");
                if let Some((a, _)) = bare.split_once("::")
                    && self
                        .local(
                            ns,
                            &if global_only {
                                format!("::{a}")
                            } else {
                                a.to_string()
                            },
                            |n| self.enums.contains(n),
                        )
                        .is_some()
                {
                    return Err(format!(
                        "Erreur : '{}' est une variante de la जाति '{}', pas une fonction ; une variante qui transporte une valeur s'écrit `{}(valeur)`, les autres s'écrivent sans parenthèses",
                        bare, a, bare
                    ));
                }
                // `::f(…)` ne cherche que dans l'espace global. Les fonctions
                // intégrées y vivent : `::mudraya` leur revient.
                let resolved = self.qualified(ns, &func, |n| self.functions.contains(n));
                let func = if global_only
                    && resolved.starts_with("::")
                    && crate::typechecker::lookup_builtin(&bare).is_some()
                {
                    bare
                } else {
                    resolved
                };
                E::Call {
                    func,
                    type_args: self.type_args(type_args, ns, tp)?,
                    args: self.exprs(args, ns, tp)?,
                }
            }
            E::EnumVariant {
                enum_name,
                type_args,
                variant,
                payload,
            } => {
                let payload = payload.map(|p| self.expr(*p, ns, tp)).transpose()?;
                let type_args = self.type_args(type_args, ns, tp)?;
                // Le nom porte encore sa marque `::` : `local` n'en tient
                // compte que là (un nom simple, il le cherche dans l'espace
                // courant puis dans l'espace global).
                let bare = explicit_global(&enum_name).to_string();
                let qualified = format!("{}::{}", bare, variant);
                match self.local(ns, &enum_name, |n| self.enums.contains(n)) {
                    Some(key) => E::EnumVariant {
                        enum_name: key,
                        type_args,
                        variant,
                        payload: payload.map(Box::new),
                    },
                    // `a::b(x)` : pas une जाति connue — un appel qualifié
                    // d'une fonction `a::b` à un argument.
                    None if type_args.is_empty()
                        && payload.is_some()
                        && self.functions.contains(&qualified) =>
                    {
                        E::Call {
                            func: qualified,
                            type_args: Vec::new(),
                            args: payload.into_iter().collect(),
                        }
                    }
                    // `a::b` : pas une variante — une constante de l'espace
                    // `a`. Déjà qualifiée, elle est prise telle quelle.
                    None if type_args.is_empty()
                        && payload.is_none()
                        && self.consts.contains(&qualified) =>
                    {
                        E::Variable(qualified)
                    }
                    // Ni जाति, ni fonction, ni constante connue : le nom garde
                    // sa marque `::` pour un message fidèle au source.
                    None => E::EnumVariant {
                        enum_name,
                        type_args,
                        variant,
                        payload: payload.map(Box::new),
                    },
                }
            }
            E::Await(inner) => E::Await(Box::new(self.expr(*inner, ns, tp)?)),
            E::ChanRecv(inner) => E::ChanRecv(Box::new(self.expr(*inner, ns, tp)?)),
            E::Block { stmts, has_value } => E::Block {
                stmts: self.stmts(stmts, ns, tp)?,
                has_value,
            },
            E::Lambda { params, body } => {
                let mut params = params;
                for p in &mut params {
                    p.ty = self.type_of(&p.ty, ns, tp)?;
                }
                E::Lambda {
                    params,
                    body: Box::new(self.expr(*body, ns, tp)?),
                }
            }
            E::CallValue { callee, args } => {
                let mut out_args = Vec::with_capacity(args.len());
                for a in args {
                    out_args.push(self.expr(a, ns, tp)?);
                }
                E::CallValue {
                    callee: Box::new(self.expr(*callee, ns, tp)?),
                    args: out_args,
                }
            }
            E::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => E::ConstIf {
                cond: Box::new(self.expr(*cond, ns, tp)?),
                then_branch: Box::new(self.expr(*then_branch, ns, tp)?),
                else_branch: else_branch
                    .map(|b| self.expr(*b, ns, tp))
                    .transpose()?
                    .map(Box::new),
            },
            E::If {
                cond,
                then_branch,
                else_branch,
            } => E::If {
                cond: Box::new(self.expr(*cond, ns, tp)?),
                then_branch: Box::new(self.expr(*then_branch, ns, tp)?),
                else_branch: else_branch
                    .map(|b| self.expr(*b, ns, tp))
                    .transpose()?
                    .map(Box::new),
            },
            E::Match { expr, arms } => {
                let mut out = Vec::with_capacity(arms.len());
                for mut arm in arms {
                    arm.pattern = self.pattern(arm.pattern, ns, tp)?;
                    arm.body = Box::new(self.expr(*arm.body, ns, tp)?);
                    out.push(arm);
                }
                E::Match {
                    expr: Box::new(self.expr(*expr, ns, tp)?),
                    arms: out,
                }
            }
            E::Range {
                start,
                end,
                inclusive,
            } => E::Range {
                start: start
                    .map(|e| self.expr(*e, ns, tp))
                    .transpose()?
                    .map(Box::new),
                end: end
                    .map(|e| self.expr(*e, ns, tp))
                    .transpose()?
                    .map(Box::new),
                inclusive,
            },
            E::TupleLit(items) => E::TupleLit(self.exprs(items, ns, tp)?),
            E::SizeOf { ty } => E::SizeOf {
                ty: self.type_of(&ty, ns, tp)?,
            },
            E::OffsetOf { ty, field } => {
                // Un alias de structure vaut pour la structure visée.
                let ty = self.type_of(&ty, ns, tp)?;
                match &ty {
                    Type::Custom(_) | Type::Generic { .. } | Type::TypeParam(_) => {}
                    _ => {
                        return Err(
                            "Erreur de typage : 'विस्थापनम्' (visthapanam / offsetof) attend une structure, pas un alias de type simple"
                                .to_string(),
                        );
                    }
                }
                E::OffsetOf { ty, field }
            }
        })
    }

    fn exprs(
        &self,
        exprs: Vec<Expr>,
        ns: &Option<String>,
        tp: &[String],
    ) -> Result<Vec<Expr>, Diag> {
        let mut out = Vec::with_capacity(exprs.len());
        for e in exprs {
            out.push(self.expr(e, ns, tp)?);
        }
        Ok(out)
    }

    fn pattern(&self, p: Pattern, ns: &Option<String>, tp: &[String]) -> Result<Pattern, Diag> {
        Ok(match p {
            Pattern::Variant {
                enum_name,
                type_args,
                variant,
                bind_var,
            } => {
                // Un nom connu est qualifié ; un nom inconnu reste tel quel
                // (le typeur le signale).
                let enum_name =
                    enum_name.map(|n| self.qualified(ns, &n, |x| self.enums.contains(x)));
                let type_args = self.type_args(type_args, ns, tp)?;
                Pattern::Variant {
                    enum_name,
                    type_args,
                    variant,
                    bind_var,
                }
            }
            Pattern::Or(items) => {
                let mut out = Vec::with_capacity(items.len());
                for p in items {
                    out.push(self.pattern(p, ns, tp)?);
                }
                Pattern::Or(out)
            }
            Pattern::Ref { inner, is_const } => Pattern::Ref {
                inner: Box::new(self.pattern(*inner, ns, tp)?),
                is_const,
            },
            Pattern::Struct {
                name,
                type_args,
                fields,
            } => {
                let name = self.qualified(ns, &name, |x| self.structs.contains(x));
                let type_args = self.type_args(type_args, ns, tp)?;
                let mut out_fields = Vec::with_capacity(fields.len());
                for (fname, sub) in fields {
                    out_fields.push((fname, self.pattern(sub, ns, tp)?));
                }
                Pattern::Struct {
                    name,
                    type_args,
                    fields: out_fields,
                }
            }
            Pattern::Wildcard | Pattern::Int(_) | Pattern::IntRange { .. } => p,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    /// Programme analysé mais non résolu (comme un fichier importé).
    fn parse_unresolved(src: &str) -> Program {
        let tokens = Lexer::new(src).tokenize().expect("lexique");
        Parser::new(tokens)
            .parse_program_unresolved()
            .expect("analyse")
    }

    /// Fusionne `other` dans `program`, comme le fait l'import.
    fn merge(program: &mut Program, other: Program) {
        program.structs.extend(other.structs);
        program.enums.extend(other.enums);
        program.traits.extend(other.traits);
        program.impls.extend(other.impls);
        program.functions.extend(other.functions);
        program.extern_fns.extend(other.extern_fns);
        program.consts.extend(other.consts);
        program.type_aliases.extend(other.type_aliases);
    }

    fn function<'a>(program: &'a Program, ns: &str, name: &str) -> &'a Function {
        program
            .functions
            .iter()
            .find(|f| f.name == name && f.namespace.as_deref() == Some(ns))
            .unwrap_or_else(|| panic!("fonction {ns}::{name}"))
    }

    /// Expressions rendues (`pratigaccha e ;`) par une fonction, dans l'ordre.
    fn returned(f: &Function) -> Vec<&ExprKind> {
        f.body
            .iter()
            .filter_map(|s| match s.kind() {
                StatementKind::Return(Some(e)) => Some(e.kind()),
                _ => None,
            })
            .collect()
    }

    /// Expressions d'initialisation (`mana x = e ;`) d'une fonction.
    fn inits(f: &Function) -> Vec<&ExprKind> {
        f.body
            .iter()
            .filter_map(|s| match s.kind() {
                StatementKind::VarDecl { init, .. } => Some(init.kind()),
                _ => None,
            })
            .collect()
    }

    const GLOBAL: &str = r#"
        rupam Point { g: purnanka }
        nityam MAX = 1 ;
        karyam lire() -> purnanka { pratigaccha 1 ; }
        karyam mukhyam() -> purnanka { pratigaccha 0 ; }
    "#;
    const IMAGE: &str = r#"
        namespace image ;
        nityam MAX = 10 ;
    "#;
    const OMBRE: &str = r#"
        namespace ombre ;
        rupam Point { c: purnanka }
        nityam MAX = 2 ;
        karyam lire() -> purnanka { pratigaccha 2 ; }
        karyam param_global(p: ::Point) -> purnanka { pratigaccha 0 ; }
        karyam param_local(p: Point) -> purnanka { pratigaccha 0 ; }
        karyam appel_global() -> purnanka { pratigaccha ::lire() ; }
        karyam appel_local() -> purnanka { pratigaccha lire() ; }
        karyam constante() -> purnanka {
            mana a = ::MAX ; mana b = MAX ; mana c = ::image::MAX ; mana d = image::MAX ;
            pratigaccha 0 ;
        }
    "#;

    #[test]
    fn alias_expansion_is_bounded() {
        // Revue du 13/12 (M1) : des alias qui se dédoublent croissent de
        // façon exponentielle (3^n feuilles ici) — 7,7 s à la 14e
        // génération, pas de terme à la 18e. Le développement est borné et
        // rend une erreur ; un développement raisonnable passe.
        let doubling = |n: usize| {
            let mut src = String::from("prakara T0 = purnanka;\n");
            for i in 1..=n {
                src.push_str(&format!(
                    "prakara T{i} = vidhi[T{}, T{}] -> T{};\n",
                    i - 1,
                    i - 1,
                    i - 1
                ));
            }
            src.push_str(&format!("karyam f(x: T{n}) -> T{n} {{ pratigaccha x; }}\n"));
            src
        };
        let started = std::time::Instant::now();
        let mut program = parse_unresolved(&doubling(14));
        let err = match resolve_program(&mut program) {
            Result::Err(err) => err,
            Result::Ok(()) => panic!("accepté à tort"),
        };
        assert!(err.contains("dépasse"), "{err}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "trop lent : {:?}",
            started.elapsed()
        );
        let mut ok = parse_unresolved(&doubling(4));
        resolve_program(&mut ok).expect("alias raisonnables");
        let f = ok
            .functions
            .iter()
            .find(|f| f.name == "f")
            .expect("fonction f");
        assert!(matches!(&f.params[0].ty, Type::Vidhi { .. }));
    }

    #[test]
    fn global_marker_targets_the_global_namespace_only() {
        // Trois fichiers fusionnés, résolus une seule fois : le fichier
        // importé connaît les déclarations globales de l'importeura.
        let mut program = parse_unresolved(GLOBAL);
        merge(&mut program, parse_unresolved(IMAGE));
        merge(&mut program, parse_unresolved(OMBRE));
        resolve_program(&mut program).expect("résolution");

        // Types : `::Point` est le Point global, `Point` celui de l'espace courant.
        assert_eq!(
            function(&program, "ombre", "param_global").params[0].ty,
            Type::Custom("Point".into())
        );
        assert_eq!(
            function(&program, "ombre", "param_local").params[0].ty,
            Type::Custom("ombre::Point".into())
        );
        // Fonctions.
        for (name, expected) in [("appel_global", "lire"), ("appel_local", "ombre::lire")] {
            let [ExprKind::Call { func, .. }] = returned(function(&program, "ombre", name))[..]
            else {
                panic!("{name} : attendu un appel");
            };
            assert_eq!(func, expected, "{name}");
        }
        // Constantes : `::nom` garde sa marque (le typeur, l'évaluateur de
        // constantes et le codegen ne le cherchent alors qu'en global) ;
        // `ns::CONST` devient une référence à la constante qualifiée.
        let expected = [
            ExprKind::Variable("::MAX".into()),
            ExprKind::Variable("MAX".into()),
            ExprKind::Variable("image::MAX".into()),
            ExprKind::Variable("image::MAX".into()),
        ];
        let got = inits(function(&program, "ombre", "constante"));
        let expected: Vec<&ExprKind> = expected.iter().collect();
        assert_eq!(got.as_slice(), expected.as_slice());
    }

    #[test]
    fn unknown_global_name_keeps_its_marker() {
        // `::Inconnu` ne retombe pas sur un homonyme de l'espace courant, et
        // garde sa marque pour que l'erreur cite le nom écrit.
        let mut program = parse_unresolved(
            r#"
            namespace ombre ;
            rupam Point { c: purnanka }
            karyam f(p: ::Inconnu) -> purnanka { pratigaccha 0 ; }
            karyam g() -> purnanka { mana x = ::Point { c: 1 } ; pratigaccha 0 ; }
            karyam mukhyam() -> purnanka { pratigaccha 0 ; }
            "#,
        );
        resolve_program(&mut program).expect("résolution");
        assert_eq!(
            program.functions[0].params[0].ty,
            Type::Custom("::Inconnu".into()),
            "un type global introuvable garde sa marque"
        );
        let [ExprKind::StructInit { name, .. }] = inits(&program.functions[1])[..] else {
            panic!("attendu une instanciation");
        };
        assert_eq!(name, "::Point");
    }

    #[test]
    fn qualified_constant_is_recognized_before_an_enum_variant() {
        // `image::MAX` : ni जाति ni fonction — une constante. `Choix::Plein(x)`
        // reste une variante, `outil::f(x)` un appel qualifié.
        let mut program = parse_unresolved(
            r#"
            jati Choix { Plein(purnanka), Vide }
            karyam mukhyam() -> purnanka { pratigaccha 0 ; }
            "#,
        );
        merge(
            &mut program,
            parse_unresolved(
                r#"
                namespace outil ;
                nityam MAX = 10 ;
                karyam f(x: purnanka) -> purnanka { pratigaccha x ; }
                "#,
            ),
        );
        merge(
            &mut program,
            parse_unresolved(
                r#"
                namespace client ;
                karyam probe() -> purnanka {
                    mana a = Choix::Vide ; mana b = Choix::Plein(1) ;
                    mana c = outil::f(2) ; mana d = outil::MAX ;
                    pratigaccha 0 ;
                }
                "#,
            ),
        );
        resolve_program(&mut program).expect("résolution");
        let got = inits(function(&program, "client", "probe"));
        let kinds = |k: &ExprKind| format!("{k:?}");
        assert!(
            matches!(got[0], ExprKind::EnumVariant { enum_name, variant, .. } if enum_name == "Choix" && variant == "Vide")
        );
        assert!(
            matches!(got[1], ExprKind::EnumVariant { enum_name, variant, payload: Some(_) , .. } if enum_name == "Choix" && variant == "Plein")
        );
        assert!(matches!(got[2], ExprKind::Call { func, .. } if func == "outil::f"));
        assert!(
            matches!(got[3], ExprKind::Variable(v) if v == "outil::MAX"),
            "{}",
            kinds(got[3])
        );
    }
}
