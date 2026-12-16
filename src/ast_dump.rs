//! Dump canonique de l'AST non résolu (référence du parseur auto-hébergé,
//! `docs/PLAN_SELFHOST_PARSER.md`) : une ligne par section de déclaration,
//! S-expressions imbriquées, chaînes brutes préfixées par leur longueur
//! en octets (`{5:hello}`), `nil` pour une option absente.
//!
//! Format propre aux deux outils (Rust ici, Agni dans `selfhost/parser/`) :
//! aucun échappement du `Debug` de Rust n'est à répliquer, et l'ordre des
//! sections est celui de [`Program`] — celui dans lequel l'AST est produit
//! par `parse_program_unresolved`.

use crate::ast::*;
use crate::diag::Span;

/// Rend un programme non résolu dans le format canonique partagé.
/// `spans` : préfixe chaque nœud de `@début.fin ` (offsets d'octets dans
/// le fichier courant ; `file` omis en fichier seul).
pub fn dump_program(program: &Program, spans: bool) -> String {
    let mut out = String::new();
    let mut w = |s: &str| {
        out.push_str(s);
        out.push('\n');
    };
    if let Some(ns) = &program.namespace {
        w(&format!("(Namespace {})", raw(ns)));
    }
    for s in &program.structs {
        w(&dump_struct(s, spans));
    }
    for e in &program.enums {
        w(&dump_enum(e, spans));
    }
    for t in &program.traits {
        w(&dump_trait(t, spans));
    }
    for i in &program.impls {
        w(&dump_impl(i, spans));
    }
    for f in &program.functions {
        w(&dump_function(f, spans));
    }
    for f in &program.extern_fns {
        w(&dump_extern(f, spans));
    }
    for g in &program.globals {
        w(&dump_global(g, spans));
    }
    for c in &program.consts {
        w(&dump_const(c, spans));
    }
    for a in &program.type_aliases {
        w(&format!(
            "(TypeAlias {} {} {})",
            raw(&a.name),
            dump_type(&a.ty),
            opt_string(&a.namespace)
        ));
    }
    out
}

/// Chaîne brute préfixée par sa longueur en octets : aucun échappement.
fn raw(s: &str) -> String {
    format!("{{{}:{}}}", s.len(), s)
}

fn sp(span: Span, spans: bool) -> String {
    if spans {
        // Fichier d'origine préfixé seulement hors fichier principal
        // (`@f:début.fin`) : le format mono-fichier reste `@début.fin`.
        if span.file != 0 {
            format!("@{}:{}.{} ", span.file, span.start, span.end)
        } else {
            format!("@{}.{} ", span.start, span.end)
        }
    } else {
        String::new()
    }
}

fn bolt(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

fn origin(o: &Origin) -> String {
    format!("(Origin {} {})", bolt(o.private), o.file)
}

fn opt_string(o: &Option<String>) -> String {
    match o {
        Some(s) => raw(s),
        None => "nil".to_string(),
    }
}

fn opt_type(t: &Option<Type>) -> String {
    match t {
        Some(t) => dump_type(t),
        None => "nil".to_string(),
    }
}

fn dump_type(ty: &Type) -> String {
    match ty {
        Type::Int(k) => format!(
            "(Int {})",
            match k {
                crate::ty::IntKind::I8 => "I8",
                crate::ty::IntKind::I16 => "I16",
                crate::ty::IntKind::I32 => "I32",
                crate::ty::IntKind::I64 => "I64",
                crate::ty::IntKind::U8 => "U8",
                crate::ty::IntKind::U16 => "U16",
                crate::ty::IntKind::U32 => "U32",
                crate::ty::IntKind::U64 => "U64",
                crate::ty::IntKind::Varint => "Varint",
            }
        ),
        Type::Float(k) => format!(
            "(Float {})",
            match k {
                crate::ty::FloatKind::F32 => "F32",
                crate::ty::FloatKind::F64 => "F64",
            }
        ),
        Type::Satyam => "(Satyam)".into(),
        Type::Shunyam => "(Shunyam)".into(),
        Type::Custom(n) => format!("(Custom {})", raw(n)),
        Type::TypeParam(n) => format!("(TypeParam {})", raw(n)),
        Type::Generic { name, args } => {
            let a: Vec<String> = args.iter().map(dump_type).collect();
            format!("(Generic {} ({}))", raw(name), a.join(" "))
        }
        Type::Shreni(e) => format!("(Shreni {})", dump_type(e)),
        Type::FixedArray(e, k) => format!("(FixedArray {} {})", dump_type(e), k),
        Type::BoundedArray(e, k) => format!("(BoundedArray {} {})", dump_type(e), k),
        Type::FrozenArray(e) => format!("(FrozenArray {})", dump_type(e)),
        Type::DynBoundedArray(e) => format!("(DynBoundedArray {})", dump_type(e)),
        Type::VarintArray(e) => format!("(VarintArray {})", dump_type(e)),
        Type::GrowShrinkArray(e) => format!("(GrowShrinkArray {})", dump_type(e)),
        Type::Queue(e) => format!("(Queue {})", dump_type(e)),
        Type::Ref {
            pointee,
            is_const,
            optional,
        } => format!(
            "(Ref {} {} {})",
            dump_type(pointee),
            bolt(*is_const),
            bolt(*optional)
        ),
        Type::Vidhi { params, ret } => {
            let p: Vec<String> = params.iter().map(dump_type).collect();
            format!("(Vidhi ({}) {})", p.join(" "), dump_type(ret))
        }
        Type::Slice(e) => format!("(Slice {})", dump_type(e)),
        Type::Nadi => "(Nadi)".into(),
        Type::Pratijna(e) => format!("(Pratijna {})", dump_type(e)),
        Type::Tuple(ts) => {
            let a: Vec<String> = ts.iter().map(dump_type).collect();
            format!("(Tuple ({}))", a.join(" "))
        }
        Type::RelRef {
            pointee,
            bits,
            signed,
            pool,
            is_const,
        } => format!(
            "(RelRef {} {} {} {} {})",
            dump_type(pointee),
            bits,
            bolt(*signed),
            raw(pool),
            bolt(*is_const)
        ),
        Type::Index { container, base } => {
            format!("(Index {} {})", raw(container), dump_type(base))
        }
    }
}

fn dump_param(p: &Param, spans: bool) -> String {
    // Pas d'origine par paramètre dans l'AST (elle vit sur la fonction).
    format!(
        "(Param {} {} {})",
        raw(&p.name),
        dump_type(&p.ty),
        sp(p.span, spans)
    )
}

fn dump_params(params: &[Param], spans: bool) -> String {
    let a: Vec<String> = params.iter().map(|p| dump_param(p, spans)).collect();
    format!("(Params {})", a.join(" "))
}

fn dump_struct(s: &StructDef, spans: bool) -> String {
    let fields: Vec<String> = s
        .fields
        .iter()
        .map(|f| {
            let d = match &f.default {
                Some(d) => dump_expr(d, spans),
                None => "nil".to_string(),
            };
            format!(
                "(Field {} {} {} {})",
                raw(&f.name),
                dump_type(&f.ty),
                d,
                origin(&f.origin)
            )
        })
        .collect();
    format!(
        "(Struct {} {} {} ({}) ({}) {} {})",
        raw(&s.name),
        s.align,
        bolt(s.root),
        s.type_params
            .iter()
            .map(|t| raw(t))
            .collect::<Vec<_>>()
            .join(" "),
        fields.join(" "),
        opt_string(&s.namespace),
        origin(&s.origin)
    )
}

fn dump_enum(e: &EnumDef, _spans: bool) -> String {
    let vs: Vec<String> = e
        .variants
        .iter()
        .map(|v| format!("(Variant {} {})", raw(&v.name), opt_type(&v.payload_ty)))
        .collect();
    format!(
        "(Enum {} ({}) ({}) {} {})",
        raw(&e.name),
        e.type_params
            .iter()
            .map(|t| raw(t))
            .collect::<Vec<_>>()
            .join(" "),
        vs.join(" "),
        opt_string(&e.namespace),
        origin(&e.origin)
    )
}

fn dump_trait(t: &TraitDef, spans: bool) -> String {
    let ms: Vec<String> = t
        .methods
        .iter()
        .map(|m| {
            format!(
                "(Method {} {} {})",
                raw(&m.name),
                dump_params(&m.params, spans),
                dump_type(&m.return_type)
            )
        })
        .collect();
    format!(
        "(Trait {} ({}) {} {})",
        raw(&t.name),
        ms.join(" "),
        opt_string(&t.namespace),
        origin(&t.origin)
    )
}

fn dump_function(f: &Function, spans: bool) -> String {
    let body: Vec<String> = f.body.iter().map(|s| dump_stmt(s, spans)).collect();
    format!(
        "(Function {} {} {} {} (TypeParams {}) {} {} (Body {}) {} {})",
        raw(&f.name),
        bolt(f.recursive),
        bolt(f.exported),
        bolt(f.checkfree),
        f.type_params
            .iter()
            .map(|t| raw(t))
            .collect::<Vec<_>>()
            .join(" "),
        dump_params(&f.params, spans),
        dump_type(&f.return_type),
        body.join(" "),
        opt_string(&f.namespace),
        origin(&f.origin)
    )
}

fn dump_extern(f: &ExternDef, spans: bool) -> String {
    format!(
        "(Extern {} {} {} {} {} {})",
        raw(&f.name),
        dump_params(&f.params, spans),
        dump_type(&f.return_type),
        opt_string(&f.lib),
        origin(&f.origin),
        opt_string(&f.namespace)
    )
}

fn dump_impl(i: &ImplBlock, spans: bool) -> String {
    let ms: Vec<String> = i.methods.iter().map(|m| dump_function(m, spans)).collect();
    format!(
        "(Impl {} ({}) {} ({}) {})",
        raw(&i.struct_name),
        i.type_params
            .iter()
            .map(|t| raw(t))
            .collect::<Vec<_>>()
            .join(" "),
        opt_string(&i.trait_name),
        ms.join(" "),
        opt_string(&i.namespace)
    )
}

fn dump_global(g: &GlobalDef, spans: bool) -> String {
    format!(
        "(Global {} {}{} {} {} {} {})",
        raw(&g.name),
        sp(g.span, spans),
        opt_type(&g.ty),
        dump_expr(&g.init, spans),
        bolt(g.mutable),
        origin(&g.origin),
        opt_string(&g.namespace)
    )
}

fn dump_const(c: &ConstDef, spans: bool) -> String {
    format!(
        "(Const {} {}{} {} {} {})",
        raw(&c.name),
        sp(c.span, spans),
        opt_type(&c.ty),
        dump_expr(&c.value, spans),
        origin(&c.origin),
        opt_string(&c.namespace)
    )
}

fn dump_expr(e: &Expr, spans: bool) -> String {
    let pre = sp(e.span, spans);
    let k = &e.kind;
    let s = match k {
        ExprKind::Number(v) => format!("(IntLit {})", v),
        ExprKind::BigInt(v) => format!("(IntLitU64 {})", v),
        ExprKind::FloatLit { text, .. } => format!("(FloatLit {})", raw(text)),
        ExprKind::Cast { expr, ty, checked } => {
            format!(
                "(Cast {} {} {})",
                dump_expr(expr, spans),
                dump_type(ty),
                bolt(*checked)
            )
        }
        ExprKind::StringLit(s) => format!("(StringLit {})", raw(s)),
        ExprKind::BoolLit(b) => format!("(BoolLit {})", bolt(*b)),
        ExprKind::Null => "(Null)".into(),
        ExprKind::Variable(n) => format!("(Variable {})", raw(n)),
        ExprKind::Unary { op, expr } => {
            format!("(Unary {} {})", dump_unop(*op), dump_expr(expr, spans))
        }
        ExprKind::ConstIf {
            cond,
            then_branch,
            else_branch,
        } => format!(
            "(ConstIf {} {} {})",
            dump_expr(cond, spans),
            dump_expr(then_branch, spans),
            opt_expr(else_branch, spans)
        ),
        ExprKind::RefOf(e) => format!("(RefOf {})", dump_expr(e, spans)),
        ExprKind::Idam => "(Idam)".into(),
        ExprKind::StructInit {
            name,
            type_args,
            fields,
        } => {
            let ta: Vec<String> = type_args.iter().map(dump_type).collect();
            let fs: Vec<String> = fields
                .iter()
                .map(|(n, e)| format!("(Field {} {})", raw(n), dump_expr(e, spans)))
                .collect();
            format!(
                "(StructInit {} ({}) ({}))",
                raw(name),
                ta.join(" "),
                fs.join(" ")
            )
        }
        ExprKind::FieldAccess { object, field } => {
            format!("(FieldAccess {} {})", dump_expr(object, spans), raw(field))
        }
        ExprKind::MethodCall {
            object,
            method,
            type_args,
            args,
        } => {
            let ta: Vec<String> = type_args.iter().map(dump_type).collect();
            let a: Vec<String> = args.iter().map(|e| dump_expr(e, spans)).collect();
            format!(
                "(MethodCall {} {} ({}) ({}))",
                dump_expr(object, spans),
                raw(method),
                ta.join(" "),
                a.join(" ")
            )
        }
        ExprKind::ArrayLit(xs) => {
            let a: Vec<String> = xs.iter().map(|e| dump_expr(e, spans)).collect();
            format!("(ArrayLit ({}))", a.join(" "))
        }
        ExprKind::RepeatLit { value, count } => {
            format!(
                "(RepeatLit {} {})",
                dump_expr(value, spans),
                dump_expr(count, spans)
            )
        }
        ExprKind::IndexAccess { array, index } => {
            format!(
                "(IndexAccess {} {})",
                dump_expr(array, spans),
                dump_expr(index, spans)
            )
        }
        ExprKind::Binary { op, left, right } => format!(
            "(Binary {} {} {})",
            dump_binop(*op),
            dump_expr(left, spans),
            dump_expr(right, spans)
        ),
        ExprKind::Call {
            func,
            type_args,
            args,
        } => {
            let ta: Vec<String> = type_args.iter().map(dump_type).collect();
            let a: Vec<String> = args.iter().map(|e| dump_expr(e, spans)).collect();
            format!("(Call {} ({}) ({}))", raw(func), ta.join(" "), a.join(" "))
        }
        ExprKind::Lambda { params, body } => {
            format!(
                "(Lambda {} {})",
                dump_params(params, spans),
                dump_expr(body, spans)
            )
        }
        ExprKind::CallValue { callee, args } => {
            let a: Vec<String> = args.iter().map(|e| dump_expr(e, spans)).collect();
            format!("(CallValue {} ({}))", dump_expr(callee, spans), a.join(" "))
        }
        ExprKind::EnumVariant {
            enum_name,
            type_args,
            variant,
            payload,
        } => {
            let ta: Vec<String> = type_args.iter().map(dump_type).collect();
            format!(
                "(EnumVariant {} ({}) {} {})",
                raw(enum_name),
                ta.join(" "),
                raw(variant),
                opt_expr(payload, spans)
            )
        }
        ExprKind::Await(e) => format!("(Await {})", dump_expr(e, spans)),
        ExprKind::ChanRecv(e) => format!("(ChanRecv {})", dump_expr(e, spans)),
        ExprKind::Block { stmts, has_value } => {
            let a: Vec<String> = stmts.iter().map(|s| dump_stmt(s, spans)).collect();
            format!("(Block {} ({}))", bolt(*has_value), a.join(" "))
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => format!(
            "(If {} {} {})",
            dump_expr(cond, spans),
            dump_expr(then_branch, spans),
            opt_expr(else_branch, spans)
        ),
        ExprKind::Match { expr, arms } => {
            let a: Vec<String> = arms
                .iter()
                .map(|arm| {
                    format!(
                        "(Arm {} {})",
                        dump_pattern(&arm.pattern),
                        dump_expr(&arm.body, spans)
                    )
                })
                .collect();
            format!("(Match {} ({}))", dump_expr(expr, spans), a.join(" "))
        }
        ExprKind::Range {
            start,
            end,
            inclusive,
        } => format!(
            "(Range {} {} {})",
            opt_expr(start, spans),
            opt_expr(end, spans),
            bolt(*inclusive)
        ),
        ExprKind::TupleLit(xs) => {
            let a: Vec<String> = xs.iter().map(|e| dump_expr(e, spans)).collect();
            format!("(TupleLit ({}))", a.join(" "))
        }
        ExprKind::SizeOf { ty } => format!("(SizeOf {})", dump_type(ty)),
        ExprKind::OffsetOf { ty, field } => {
            format!("(OffsetOf {} {})", dump_type(ty), raw(field))
        }
    };
    format!("{}{}", pre, s)
}

fn opt_expr(e: &Option<Box<Expr>>, spans: bool) -> String {
    match e {
        Some(e) => dump_expr(e, spans),
        None => "nil".to_string(),
    }
}

fn dump_unop(op: UnOp) -> &'static str {
    match op {
        UnOp::Neg => "Neg",
        UnOp::BitNot => "BitNot",
        UnOp::Not => "Not",
    }
}

fn dump_binop(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "Add",
        BinOp::Sub => "Sub",
        BinOp::Mul => "Mul",
        BinOp::Div => "Div",
        BinOp::Mod => "Mod",
        BinOp::Eq => "Eq",
        BinOp::Ne => "Ne",
        BinOp::Lt => "Lt",
        BinOp::Le => "Le",
        BinOp::Gt => "Gt",
        BinOp::Ge => "Ge",
        BinOp::Or => "Or",
        BinOp::And => "And",
        BinOp::BitAnd => "BitAnd",
        BinOp::BitOr => "BitOr",
        BinOp::BitXor => "BitXor",
        BinOp::Shl => "Shl",
        BinOp::Shr => "Shr",
        BinOp::RefEq => "RefEq",
        BinOp::RefNe => "RefNe",
    }
}

fn dump_pattern(p: &Pattern) -> String {
    match p {
        Pattern::Wildcard => "(Wildcard)".into(),
        Pattern::Variant {
            enum_name,
            type_args,
            variant,
            bind_var,
        } => {
            let ta: Vec<String> = type_args.iter().map(dump_type).collect();
            let b = match bind_var {
                Some(b) => raw(b),
                None => "nil".to_string(),
            };
            format!(
                "(VariantPat {} ({}) {} {})",
                opt_string(enum_name),
                ta.join(" "),
                raw(variant),
                b
            )
        }
        Pattern::Int(v) => format!("(IntPat {})", v),
        Pattern::IntRange {
            start,
            end,
            inclusive,
        } => {
            format!("(IntRange {} {} {})", start, end, bolt(*inclusive))
        }
        Pattern::Or(ps) => {
            let a: Vec<String> = ps.iter().map(dump_pattern).collect();
            format!("(Or ({}))", a.join(" "))
        }
        Pattern::Ref { inner, is_const } => {
            format!("(RefPat {} {})", dump_pattern(inner), bolt(*is_const))
        }
        Pattern::Struct {
            name,
            type_args,
            fields,
        } => {
            let ta: Vec<String> = type_args.iter().map(dump_type).collect();
            let fs: Vec<String> = fields
                .iter()
                .map(|(n, p)| format!("(Field {} {})", raw(n), dump_pattern(p)))
                .collect();
            format!(
                "(StructPat {} ({}) ({}))",
                raw(name),
                ta.join(" "),
                fs.join(" ")
            )
        }
    }
}

fn dump_stmt(s: &Statement, spans: bool) -> String {
    let pre = sp(s.span, spans);
    let body = |stmts: &[Statement]| -> String {
        let a: Vec<String> = stmts.iter().map(|x| dump_stmt(x, spans)).collect();
        format!("({})", a.join(" "))
    };
    let k = &s.kind;
    let v = match k {
        StatementKind::VarDecl {
            name,
            ty,
            init,
            mutable,
        } => format!(
            "(VarDecl {} {} {} {})",
            raw(name),
            opt_type(ty),
            dump_expr(init, spans),
            bolt(*mutable)
        ),
        StatementKind::TupleDecl {
            names,
            init,
            mutable,
        } => {
            let ns: Vec<String> = names
                .iter()
                .map(|n| match n {
                    Some(n) => raw(n),
                    None => "_".to_string(),
                })
                .collect();
            format!(
                "(TupleDecl ({}) {} {})",
                ns.join(" "),
                dump_expr(init, spans),
                bolt(*mutable)
            )
        }
        StatementKind::Assign { name, expr } => {
            format!("(Assign {} {})", raw(name), dump_expr(expr, spans))
        }
        StatementKind::RefAssign { place, expr } => {
            format!(
                "(RefAssign {} {})",
                dump_expr(place, spans),
                dump_expr(expr, spans)
            )
        }
        StatementKind::AssignOp { name, op, expr } => {
            format!(
                "(AssignOp {} {} {})",
                raw(name),
                dump_binop(*op),
                dump_expr(expr, spans)
            )
        }
        StatementKind::FieldAssign {
            object,
            field,
            expr,
        } => format!(
            "(FieldAssign {} {} {})",
            dump_expr(object, spans),
            raw(field),
            dump_expr(expr, spans)
        ),
        StatementKind::FieldAssignOp {
            object,
            field,
            op,
            expr,
        } => format!(
            "(FieldAssignOp {} {} {} {})",
            dump_expr(object, spans),
            raw(field),
            dump_binop(*op),
            dump_expr(expr, spans)
        ),
        StatementKind::IndexAssign { array, index, expr } => format!(
            "(IndexAssign {} {} {})",
            dump_expr(array, spans),
            dump_expr(index, spans),
            dump_expr(expr, spans)
        ),
        StatementKind::IndexAssignOp {
            array,
            index,
            op,
            expr,
        } => format!(
            "(IndexAssignOp {} {} {} {})",
            dump_expr(array, spans),
            dump_expr(index, spans),
            dump_binop(*op),
            dump_expr(expr, spans)
        ),
        StatementKind::Scope(stmts) => format!("(Scope {})", body(stmts)),
        StatementKind::For { var, iter, body: b } => {
            format!("(For {} {} {})", raw(var), dump_expr(iter, spans), body(b))
        }
        StatementKind::Async {
            task_var,
            result_ty,
            body: b,
        } => format!(
            "(Async {} {} {})",
            opt_string(task_var),
            dump_type(result_ty),
            body(b)
        ),
        StatementKind::ChanSend { channel, expr } => {
            format!(
                "(ChanSend {} {})",
                dump_expr(channel, spans),
                dump_expr(expr, spans)
            )
        }
        StatementKind::Guard { cond, else_body } => {
            format!("(Guard {} {})", dump_expr(cond, spans), body(else_body))
        }
        StatementKind::ConstFor {
            var,
            kind,
            source_ty,
            body: b,
        } => {
            let kd = match kind {
                ConstForKind::Fields => "Fields",
                ConstForKind::Variants => "Variants",
            };
            format!(
                "(ConstFor {} {} {} {})",
                raw(var),
                kd,
                dump_type(source_ty),
                body(b)
            )
        }
        StatementKind::Defer { body: b } => format!("(Defer {})", body(b)),
        StatementKind::While { cond, body: b } => {
            format!("(While {} {})", dump_expr(cond, spans), body(b))
        }
        StatementKind::Return(e) => format!(
            "(Return {})",
            match e {
                Some(e) => dump_expr(e, spans),
                None => "nil".to_string(),
            }
        ),
        StatementKind::ReturnFrom { expr, target } => format!(
            "(ReturnFrom {} {})",
            match expr {
                Some(e) => dump_expr(e, spans),
                None => "nil".to_string(),
            },
            raw(target)
        ),
        StatementKind::Break => "(Break)".into(),
        StatementKind::Continue => "(Continue)".into(),
        StatementKind::Assert { cond, line, col } => {
            format!("(Assert {} {} {})", dump_expr(cond, spans), line, col)
        }
        StatementKind::Expr(e) => format!("(Expr {})", dump_expr(e, spans)),
    };
    format!("{}{}", pre, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn parse(src: &str) -> Program {
        let tokens = Lexer::new(src).tokenize().unwrap();
        Parser::new(tokens).parse_program_unresolved().unwrap()
    }

    #[test]
    fn dump_is_stable_on_a_small_program() {
        let p = parse("karyam f(x: purnanka) -> purnanka { pratigaccha x + 1; }");
        let want = "(Function {1:f} false false false (TypeParams ) (Params (Param {1:x} (Int I64) )) (Int I64) (Body (Return (Binary Add (Variable {1:x}) (IntLit 1)))) nil (Origin false 1))\n";
        assert_eq!(dump_program(&p, false), want);
        // Avec spans : chaque nœud porte @début.fin (offsets d'octets).
        let with = dump_program(&p, true);
        assert!(with.contains("(Binary Add"), "{with}");
        assert!(with.contains('@'), "{with}");
    }

    #[test]
    fn dump_raw_strings_need_no_escaping() {
        // Les chaînes brutes sont préfixées par leur longueur : aucune
        // séquence du source ne peut être ambiguë, même avec accolades.
        let p = parse("karyam mukhyam() -> purnanka { mana s = \"a}b{c\"; pratigaccha 0; }");
        let d = dump_program(&p, false);
        assert!(d.contains("{5:a}b{c}"), "{d}");
    }
}
