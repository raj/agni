//! Passe de monomorphisation : spécialisation des fonctions, méthodes,
//! structures (`रूपम्<T>`) et énumérations (`जाति<T>`) génériques, ainsi que
//! des paramètres polymorphes non typés.
//!
//! La passe part du programme résolu par [`crate::resolve`], déduit ou vérifie
//! les arguments de type à chaque site d'emploi, spécialise récursivement les
//! définitions atteignables (en détectant les spécialisations infinies) et
//! produit un [`Program`] entièrement concret pour [`crate::typechecker`] et
//! [`crate::codegen`].

use crate::ast::*;
use crate::const_eval::{self, ConstTypes};
use crate::diag::{self, Diag};
use crate::resolve::{explicit_global, fn_key, qname};
use crate::ty::{FloatKind, IntKind};
use crate::typechecker::{
    Builtin, RetSpec, builtin_sig, expr_terminates, is_len_method, is_push_method, lookup_builtin,
};
use std::collections::{HashMap, HashSet};

const MAX_MONO_DEPTH: usize = 32;
const IDAM: &str = "इदम्";

/// Indique si le programme contient des déclarations ou usages génériques
/// nécessitant la passe de monomorphisation.
pub fn has_generics(program: &Program) -> bool {
    program.structs.iter().any(|s| {
        !s.type_params.is_empty()
            || s.fields.iter().any(|f| {
                ty_has_generic(&f.ty) || f.default.as_ref().is_some_and(|d| expr_has_generic(d))
            })
    }) || program.enums.iter().any(|e| {
        !e.type_params.is_empty()
            || e.variants
                .iter()
                .any(|v| v.payload_ty.as_ref().is_some_and(ty_has_generic))
    }) || program.traits.iter().any(|t| {
        t.methods.iter().any(|m| {
            ty_has_generic(&m.return_type) || m.params.iter().any(|p| ty_has_generic(&p.ty))
        })
    }) || program.impls.iter().any(|i| {
        !i.type_params.is_empty()
            || i.methods.iter().any(|m| {
                !m.type_params.is_empty()
                    || ty_has_generic(&m.return_type)
                    || m.params.iter().any(|p| ty_has_generic(&p.ty))
                    || m.body.iter().any(stmt_has_generic)
            })
    }) || program.functions.iter().any(|f| {
        !f.type_params.is_empty()
            || ty_has_generic(&f.return_type)
            || f.params.iter().any(|p| ty_has_generic(&p.ty))
            || f.body.iter().any(stmt_has_generic)
    }) || program
        .consts
        .iter()
        .any(|c| c.ty.as_ref().is_some_and(ty_has_generic) || expr_has_generic(&c.value))
        || program.type_aliases.iter().any(|a| ty_has_generic(&a.ty))
}

fn ty_has_generic(ty: &Type) -> bool {
    match ty {
        Type::TypeParam(_) | Type::Generic { .. } => true,
        Type::Shreni(e)
        | Type::FixedArray(e, _)
        | Type::BoundedArray(e, _)
        | Type::FrozenArray(e)
        | Type::DynBoundedArray(e)
        | Type::VarintArray(e)
        | Type::GrowShrinkArray(e)
        | Type::Queue(e)
        | Type::Pratijna(e)
        | Type::Index { base: e, .. }
        | Type::RelRef { pointee: e, .. }
        | Type::Slice(e) => ty_has_generic(e),
        Type::Ref { pointee, .. } => ty_has_generic(pointee),
        Type::Vidhi { params, ret } => params.iter().any(ty_has_generic) || ty_has_generic(ret),
        Type::Tuple(ts) => ts.iter().any(ty_has_generic),
        _ => false,
    }
}

fn stmt_has_generic(s: &Statement) -> bool {
    match s.kind() {
        StatementKind::VarDecl { ty, init, .. } => {
            ty.as_ref().is_some_and(ty_has_generic) || expr_has_generic(init)
        }
        StatementKind::TupleDecl { init, .. }
        | StatementKind::Assign { expr: init, .. }
        | StatementKind::RefAssign { expr: init, .. }
        | StatementKind::AssignOp { expr: init, .. }
        | StatementKind::Assert { cond: init, .. }
        | StatementKind::Expr(init) => expr_has_generic(init),
        StatementKind::FieldAssign { object, expr, .. }
        | StatementKind::FieldAssignOp { object, expr, .. } => {
            expr_has_generic(object) || expr_has_generic(expr)
        }
        StatementKind::IndexAssign { array, index, expr }
        | StatementKind::IndexAssignOp {
            array, index, expr, ..
        } => expr_has_generic(array) || expr_has_generic(index) || expr_has_generic(expr),
        StatementKind::ChanSend { channel, expr } => {
            expr_has_generic(channel) || expr_has_generic(expr)
        }
        StatementKind::Scope(b) => b.iter().any(stmt_has_generic),
        StatementKind::Async {
            result_ty, body, ..
        } => ty_has_generic(result_ty) || body.iter().any(stmt_has_generic),
        StatementKind::For { iter, body, .. } => {
            expr_has_generic(iter) || body.iter().any(stmt_has_generic)
        }
        StatementKind::While { cond, body } => {
            expr_has_generic(cond) || body.iter().any(stmt_has_generic)
        }
        StatementKind::Guard { cond, else_body } => {
            expr_has_generic(cond) || else_body.iter().any(stmt_has_generic)
        }
        StatementKind::Defer { body } => body.iter().any(stmt_has_generic),
        StatementKind::ConstFor { .. } => true,
        StatementKind::Return(e) | StatementKind::ReturnFrom { expr: e, .. } => {
            e.as_ref().is_some_and(expr_has_generic)
        }
        StatementKind::Break | StatementKind::Continue => false,
    }
}

fn expr_has_generic(e: &Expr) -> bool {
    match e.kind() {
        ExprKind::Cast { expr, ty, .. } => ty_has_generic(ty) || expr_has_generic(expr),
        ExprKind::SizeOf { ty } | ExprKind::OffsetOf { ty, .. } => ty_has_generic(ty),
        ExprKind::StructInit {
            type_args, fields, ..
        } => {
            !type_args.is_empty()
                || type_args.iter().any(ty_has_generic)
                || fields.iter().any(|(_, v)| expr_has_generic(v))
        }
        ExprKind::MethodCall {
            object,
            type_args,
            args,
            ..
        } => {
            !type_args.is_empty()
                || type_args.iter().any(ty_has_generic)
                || expr_has_generic(object)
                || args.iter().any(expr_has_generic)
        }
        ExprKind::Call {
            type_args, args, ..
        } => {
            !type_args.is_empty()
                || type_args.iter().any(ty_has_generic)
                || args.iter().any(expr_has_generic)
        }
        ExprKind::EnumVariant {
            type_args, payload, ..
        } => {
            !type_args.is_empty()
                || type_args.iter().any(ty_has_generic)
                || payload.as_deref().is_some_and(expr_has_generic)
        }
        ExprKind::Unary { expr, .. }
        | ExprKind::RefOf(expr)
        | ExprKind::FieldAccess { object: expr, .. }
        | ExprKind::Await(expr)
        | ExprKind::ChanRecv(expr) => expr_has_generic(expr),
        ExprKind::ArrayLit(xs) | ExprKind::TupleLit(xs) => xs.iter().any(expr_has_generic),
        ExprKind::RepeatLit { value, count } => expr_has_generic(value) || expr_has_generic(count),
        ExprKind::IndexAccess { array, index } => {
            expr_has_generic(array) || expr_has_generic(index)
        }
        ExprKind::Binary { left, right, .. } => expr_has_generic(left) || expr_has_generic(right),
        ExprKind::Block { stmts, .. } => stmts.iter().any(stmt_has_generic),
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_has_generic(cond)
                || expr_has_generic(then_branch)
                || else_branch.as_deref().is_some_and(expr_has_generic)
        }
        ExprKind::ConstIf {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_has_generic(cond)
                || expr_has_generic(then_branch)
                || else_branch.as_deref().is_some_and(expr_has_generic)
        }
        ExprKind::Match { expr, arms } => {
            expr_has_generic(expr)
                || arms
                    .iter()
                    .any(|a| pattern_has_generic(&a.pattern) || expr_has_generic(&a.body))
        }
        ExprKind::Range { start, end, .. } => {
            start.as_deref().is_some_and(expr_has_generic)
                || end.as_deref().is_some_and(expr_has_generic)
        }
        ExprKind::Lambda { .. } => true,
        ExprKind::CallValue { callee, args } => {
            expr_has_generic(callee) || args.iter().any(expr_has_generic)
        }
        ExprKind::Number(_)
        | ExprKind::BigInt(_)
        | ExprKind::FloatLit { .. }
        | ExprKind::StringLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Variable(_)
        | ExprKind::Null
        | ExprKind::Idam => false,
    }
}

fn pattern_has_generic(p: &Pattern) -> bool {
    match p {
        Pattern::Variant { type_args, .. } => {
            !type_args.is_empty() || type_args.iter().any(ty_has_generic)
        }
        Pattern::Or(items) => items.iter().any(pattern_has_generic),
        Pattern::Ref { inner, .. } => pattern_has_generic(inner),
        Pattern::Struct {
            type_args, fields, ..
        } => {
            !type_args.is_empty()
                || type_args.iter().any(ty_has_generic)
                || fields.iter().any(|(_, p)| pattern_has_generic(p))
        }
        Pattern::Wildcard | Pattern::Int(_) | Pattern::IntRange { .. } => false,
    }
}

/// Nom canonique d'un type concret pour les clés de spécialisation.
pub fn type_key(ty: &Type) -> String {
    match ty {
        Type::Int(k) => k.name().to_string(),
        Type::Float(f) => f.name().to_string(),
        Type::Satyam => "satyam".to_string(),
        Type::Shunyam => "shunyam".to_string(),
        Type::Nadi => "nadi".to_string(),
        Type::Pratijna(e) => format!("pratijna<{}>", type_key(e)),
        Type::Index { container, base } => format!("index<{} in {}>", type_key(base), container),
        // `is_const` fait partie de la clé : deux instanciations qui ne
        // diffèrent que par lui sont deux types distincts (l'effacement
        // faisait rejeter à tort l'un des deux programmes par le premier
        // arrivé).
        Type::RelRef {
            pointee,
            bits,
            signed,
            pool,
            is_const,
        } => format!(
            "relref<{}{}&<{}{} in {}>>",
            if *is_const { "const " } else { "" },
            type_key(pointee),
            if *signed { "i" } else { "u" },
            bits,
            pool
        ),
        Type::Custom(name) | Type::TypeParam(name) => name.clone(),
        Type::Generic { name, args } => specialized_name(name, args),
        Type::Shreni(e) => format!("{}[>..]", type_key(e)),
        Type::FixedArray(e, k) => format!("{}[{}]", type_key(e), k),
        Type::BoundedArray(e, k) => format!("{}[..{}]", type_key(e), k),
        Type::FrozenArray(e) => format!("{}[]", type_key(e)),
        Type::DynBoundedArray(e) => format!("{}[..]", type_key(e)),
        Type::VarintArray(e) => format!("{}[varint]", type_key(e)),
        Type::GrowShrinkArray(e) => format!("{}[>..<]", type_key(e)),
        Type::Queue(e) => format!("queue<{}>", type_key(e)),
        Type::Slice(e) => format!("{}[:]", type_key(e)),
        Type::Vidhi { params, ret } => format!(
            "vidhi[{}]->{}",
            params.iter().map(type_key).collect::<Vec<_>>().join(","),
            type_key(ret)
        ),
        Type::Ref {
            pointee,
            is_const,
            optional,
        } => {
            let suffix = if *optional { "?" } else { "&" };
            if *is_const {
                format!("const {}{}", type_key(pointee), suffix)
            } else {
                format!("{}{}", type_key(pointee), suffix)
            }
        }
        Type::Tuple(ts) => format!(
            "({})",
            ts.iter().map(type_key).collect::<Vec<_>>().join(", ")
        ),
    }
}

fn specialized_name(base: &str, args: &[Type]) -> String {
    if args.is_empty() {
        base.to_string()
    } else {
        format!(
            "{}<{}>",
            base,
            args.iter().map(type_key).collect::<Vec<_>>().join(", ")
        )
    }
}

// Supprimé: `type_complexity` est maintenant une méthode sur `Monomorphizer` pour
// inspecter `specialized_origin` sur les types déjà monomorphisés (`Type::Custom`).

/// Erreur interne de baisse d'expression : distingue une erreur réelle
/// d'un manque d'information de type pouvant être résolu avec un type attendu.
enum LowerErr {
    Diag(Diag),
    NeedsType(Diag),
}

impl From<Diag> for LowerErr {
    fn from(d: Diag) -> Self {
        LowerErr::Diag(d)
    }
}

impl From<String> for LowerErr {
    fn from(s: String) -> Self {
        LowerErr::Diag(Diag::error(s))
    }
}

impl LowerErr {
    fn into_diag(self) -> Diag {
        match self {
            LowerErr::Diag(d) | LowerErr::NeedsType(d) => d,
        }
    }
}

#[derive(Clone)]
struct VarEntry {
    ty: Type,
    mutable: bool,
}

#[derive(Clone, Default)]
struct LocalEnv {
    scopes: Vec<HashMap<String, VarEntry>>,
}

impl LocalEnv {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }
    fn pop_scope(&mut self) {
        self.scopes.pop();
    }
    fn insert(&mut self, name: String, entry: VarEntry) {
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name, entry);
        }
    }
    fn get(&self, name: &str) -> Option<&VarEntry> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }
}

struct Mono {
    struct_templates: HashMap<String, StructDef>,
    enum_templates: HashMap<String, EnumDef>,
    fn_templates: HashMap<String, Function>,
    impl_templates: HashMap<String, Vec<ImplBlock>>,

    concrete_structs: HashMap<String, StructDef>,
    concrete_enums: HashMap<String, EnumDef>,
    concrete_fns: HashMap<String, Function>,
    concrete_impls: HashMap<(String, Option<String>), ImplBlock>,
    concrete_methods: HashMap<(String, String), Function>,

    order_structs: Vec<String>,
    order_enums: Vec<String>,
    order_fns: Vec<String>,
    order_impls: Vec<(String, Option<String>)>,

    /// Pour chaque type spécialisé (`"ns::Box<i64>"`), le nom du gabarit et ses
    /// arguments concrets (`("ns::Box", [i64])`).
    specialized_origin: HashMap<String, (String, Vec<Type>)>,
    consts: HashMap<String, Type>,

    type_stack: Vec<(String, usize, String)>,
    in_progress_types: HashSet<String>,
    call_stack: Vec<(String, usize, String)>,
    in_progress_fns: HashSet<String>,
    in_progress_methods: HashSet<(String, String)>,

    current_namespace: Option<String>,
    current_ret_type: Option<Type>,
    /// Compteur des lambdas soulevées (`agni_lambda_N`).
    lambda_counter: usize,
    /// Noms pris par des fonctions/méthodes sources : `agni_lambda_N` est un
    /// identifiant latin légal, et un homonyme ferait un `define` dupliqué
    /// (rejet tardif par `llc`, voire remplacement silencieux).
    lambda_reserved: HashSet<String>,
}

/// Monomorphise le programme et retourne un [`Program`] purement concret.
pub fn monomorphize(program: &Program) -> Result<Program, Diag> {
    let mut mono = Mono {
        struct_templates: HashMap::new(),
        enum_templates: HashMap::new(),
        fn_templates: HashMap::new(),
        impl_templates: HashMap::new(),
        concrete_structs: HashMap::new(),
        concrete_enums: HashMap::new(),
        concrete_fns: HashMap::new(),
        concrete_impls: HashMap::new(),
        concrete_methods: HashMap::new(),
        order_structs: Vec::new(),
        order_enums: Vec::new(),
        order_fns: Vec::new(),
        order_impls: Vec::new(),
        specialized_origin: HashMap::new(),
        consts: HashMap::new(),
        type_stack: Vec::new(),
        in_progress_types: HashSet::new(),
        call_stack: Vec::new(),
        in_progress_fns: HashSet::new(),
        in_progress_methods: HashSet::new(),
        lambda_counter: 0,
        lambda_reserved: HashSet::new(),
        current_namespace: None,
        current_ret_type: None,
    };
    mono.run(program)
}

impl Mono {
    fn run(&mut self, program: &Program) -> Result<Program, Diag> {
        self.register_templates(program)?;
        self.prevalidate(program)?;

        // 1. Structures et énumérations non génériques (leurs champs peuvent
        //    utiliser des types génériques appliqués, ex. Option<i64>).
        for s in &program.structs {
            if s.type_params.is_empty() {
                let key = qname(s.namespace.as_deref(), &s.name);
                let mut concrete_s = s.clone();
                let empty = HashMap::new();
                for f in &mut concrete_s.fields {
                    f.ty = self.instantiate_type(&f.ty, &empty)?;
                }
                self.concrete_structs.insert(key.clone(), concrete_s);
                self.order_structs.push(key);
            }
        }
        for e in &program.enums {
            if e.type_params.is_empty() {
                let key = qname(e.namespace.as_deref(), &e.name);
                let mut concrete_e = e.clone();
                let empty = HashMap::new();
                for v in &mut concrete_e.variants {
                    if let Some(ty) = &mut v.payload_ty {
                        *ty = self.instantiate_type(ty, &empty)?;
                    }
                }
                self.concrete_enums.insert(key.clone(), concrete_e);
                self.order_enums.push(key);
            }
        }

        // 2. Alias de types : résolus vers les types concrets.
        let mut type_aliases = program.type_aliases.clone();
        let empty = HashMap::new();
        for a in &mut type_aliases {
            a.ty = self.instantiate_type(&a.ty, &empty)?;
        }

        // 3. Constantes : spécialiser d'éventuels Types dans sizeof/offsetof/cast,
        //    puis évaluer leurs types pour les expressions de corps.
        let mut consts = program.consts.clone();
        for c in &mut consts {
            if let Some(ty) = &mut c.ty {
                *ty = self.instantiate_type(ty, &empty)?;
            }
            self.subst_generic_types_in_expr(&mut c.value, &empty)?;
        }
        self.eval_consts(&consts)?;

        // 3bis. Globales : instancier leurs types comme les constantes.
        let mut globals = program.globals.clone();
        for g in &mut globals {
            if let Some(ty) = &mut g.ty {
                *ty = self.instantiate_type(ty, &empty)?;
            }
            self.subst_generic_types_in_expr(&mut g.init, &empty)?;
        }

        // 4. Signatures des fonctions et méthodes non génériques (doivent être
        //    connues avant de baisser les corps qui s'appellent entre eux).
        let mut root_fns = Vec::new();
        for f in &program.functions {
            if f.type_params.is_empty() {
                let mut cf = f.clone();
                for p in &mut cf.params {
                    p.ty = self.instantiate_type(&p.ty, &empty)?;
                }
                cf.return_type = self.instantiate_type(&cf.return_type, &empty)?;
                // Déroule les `const prati` éventuels (subst vide).
                self.subst_stmts(&mut cf.body, &empty)?;
                let key = fn_key(&cf);
                self.concrete_fns.insert(key.clone(), cf.clone());
                self.order_fns.push(key.clone());
                root_fns.push(key);
            }
        }

        let mut root_methods: Vec<(String, Option<String>, Function)> = Vec::new();
        for impl_block in &program.impls {
            if impl_block.type_params.is_empty() {
                let owner_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
                self.ensure_impl_bucket(
                    &owner_key,
                    &impl_block.struct_name,
                    &impl_block.trait_name,
                    &impl_block.namespace,
                );
                for m in &impl_block.methods {
                    if m.type_params.is_empty() {
                        let mut cm = m.clone();
                        for p in &mut cm.params {
                            p.ty = self.instantiate_type(&p.ty, &empty)?;
                        }
                        cm.return_type = self.instantiate_type(&cm.return_type, &empty)?;
                        self.subst_stmts(&mut cm.body, &empty)?;
                        self.concrete_methods
                            .insert((owner_key.clone(), cm.name.clone()), cm.clone());
                        root_methods.push((owner_key.clone(), impl_block.trait_name.clone(), cm));
                    }
                }
            }
        }

        // 5. Baisser tous les corps racines (fonctions et méthodes non génériques),
        //    ce qui déclenche récursivement toutes les spécialisations utiles.
        for key in root_fns {
            let mut func = self.concrete_fns[&key].clone();
            self.current_namespace = func.namespace.clone();
            self.current_ret_type = Some(func.return_type.clone());
            let mut env = LocalEnv::new();
            for p in &func.params {
                env.insert(
                    p.name.clone(),
                    VarEntry {
                        ty: p.ty.clone(),
                        mutable: true,
                    },
                );
            }
            self.lower_block(&mut func.body, &mut env)
                .map_err(LowerErr::into_diag)?;
            self.concrete_fns.insert(key, func);
        }

        for (owner_key, trait_name, mut method) in root_methods {
            self.current_namespace = method.namespace.clone();
            self.current_ret_type = Some(method.return_type.clone());
            let mut env = LocalEnv::new();
            env.insert(
                IDAM.to_string(),
                VarEntry {
                    ty: Type::Custom(owner_key.clone()),
                    mutable: false,
                },
            );
            for p in &method.params {
                env.insert(
                    p.name.clone(),
                    VarEntry {
                        ty: p.ty.clone(),
                        mutable: true,
                    },
                );
            }
            self.lower_block(&mut method.body, &mut env)
                .map_err(LowerErr::into_diag)?;
            self.concrete_methods
                .insert((owner_key.clone(), method.name.clone()), method.clone());
            if let Some(bucket) = self.concrete_impls.get_mut(&(owner_key, trait_name)) {
                bucket.methods.push(method);
            }
        }

        // 6. Assembler le programme concret dans un ordre déterministe.
        let structs = self
            .order_structs
            .iter()
            .filter_map(|k| self.concrete_structs.get(k).cloned())
            .collect();
        let enums = self
            .order_enums
            .iter()
            .filter_map(|k| self.concrete_enums.get(k).cloned())
            .collect();
        let functions = self
            .order_fns
            .iter()
            .filter_map(|k| self.concrete_fns.get(k).cloned())
            .collect();
        let impls = self
            .order_impls
            .iter()
            .filter_map(|k| self.concrete_impls.get(k).cloned())
            .collect();

        Ok(Program {
            namespace: program.namespace.clone(),
            structs,
            enums,
            traits: program.traits.clone(),
            impls,
            functions,
            extern_fns: program.extern_fns.clone(),
            globals,
            consts,
            type_aliases,
        })
    }

    fn register_templates(&mut self, program: &Program) -> Result<(), Diag> {
        // Réserve les noms sources pour l'élévation des lambdas (`agni_lambda_N`
        // est un identifiant latin légal) : noms nus + clés qualifiés.
        for f in &program.functions {
            self.lambda_reserved.insert(f.name.clone());
        }
        for impl_block in &program.impls {
            for m in &impl_block.methods {
                self.lambda_reserved.insert(m.name.clone());
            }
        }
        for s in &program.structs {
            let key = qname(s.namespace.as_deref(), &s.name);
            if self.struct_templates.contains_key(&key) {
                return Err(Diag::error(format!(
                    "Erreur de typage : la structure '{}' est déclarée plusieurs fois dans le même espace de noms",
                    s.name
                )));
            }
            self.struct_templates.insert(key, s.clone());
        }
        for e in &program.enums {
            let key = qname(e.namespace.as_deref(), &e.name);
            if self.enum_templates.contains_key(&key) || self.struct_templates.contains_key(&key) {
                return Err(Diag::error(format!(
                    "Erreur de typage : le type '{}' est déclaré plusieurs fois",
                    e.name
                )));
            }
            self.enum_templates.insert(key, e.clone());
        }
        for f in &program.functions {
            let key = fn_key(f);
            if self.fn_templates.contains_key(&key) {
                return Err(Diag::error(format!(
                    "Erreur de typage : la fonction '{}' est déclarée plusieurs fois dans le même espace de noms",
                    f.name
                )));
            }
            self.fn_templates.insert(key, f.clone());
        }
        for ib in &program.impls {
            let key = qname(ib.namespace.as_deref(), &ib.struct_name);
            self.impl_templates.entry(key).or_default().push(ib.clone());
        }
        Ok(())
    }

    fn prevalidate(&self, program: &Program) -> Result<(), Diag> {
        let check_unique_tp = |tp: &[String], owner: &str| -> Result<(), Diag> {
            let mut seen = HashSet::new();
            for p in tp {
                if !seen.insert(p) {
                    return Err(Diag::error(format!(
                        "Erreur de typage : paramètre de type en double '{}' sur {}",
                        p, owner
                    )));
                }
            }
            Ok(())
        };

        for s in &program.structs {
            check_unique_tp(&s.type_params, &format!("la structure '{}'", s.name))?;
            for f in &s.fields {
                self.prevalidate_type(&f.ty, &s.type_params)?;
            }
        }
        for e in &program.enums {
            check_unique_tp(&e.type_params, &format!("la जाति '{}'", e.name))?;
            for v in &e.variants {
                if let Some(ty) = &v.payload_ty {
                    self.prevalidate_type(ty, &e.type_params)?;
                }
            }
        }
        for t in &program.traits {
            for m in &t.methods {
                for p in &m.params {
                    self.prevalidate_type(&p.ty, &[])?;
                }
                self.prevalidate_type(&m.return_type, &[])?;
            }
        }
        for ib in &program.impls {
            check_unique_tp(&ib.type_params, &format!("साधयति {}", ib.struct_name))?;
            let target_key = qname(ib.namespace.as_deref(), &ib.struct_name);
            let target_tp_len = if let Some(s) = self.struct_templates.get(&target_key) {
                s.type_params.len()
            } else if let Some(e) = self.enum_templates.get(&target_key) {
                e.type_params.len()
            } else {
                return Err(Diag::error(format!(
                    "Erreur de typage : implémentation pour une structure inexistante '{}'",
                    ib.struct_name
                )));
            };
            if ib.type_params.len() != target_tp_len {
                return Err(Diag::error(format!(
                    "Erreur de typage : 'साधयति {}' attend {} paramètre(s) de type, {} déclaré(s)",
                    ib.struct_name,
                    target_tp_len,
                    ib.type_params.len()
                )));
            }
            for m in &ib.methods {
                check_unique_tp(
                    &m.type_params,
                    &format!("la méthode '{}' de '{}'", m.name, ib.struct_name),
                )?;
                for mp in &m.type_params {
                    if ib.type_params.contains(mp) {
                        return Err(Diag::error(format!(
                            "Erreur de typage : le paramètre de type '{}' de la méthode '{}' masque celui de '{}'",
                            mp, m.name, ib.struct_name
                        )));
                    }
                }
                let mut combined = ib.type_params.clone();
                combined.extend(m.type_params.iter().cloned());
                for p in &m.params {
                    self.prevalidate_type(&p.ty, &combined)?;
                }
                self.prevalidate_type(&m.return_type, &combined)?;
            }
        }
        for f in &program.functions {
            if f.name == "main" && !f.type_params.is_empty() {
                return Err(Diag::error(
                    "Erreur de typage : la fonction principale 'मुख्यम्' (main) ne peut pas être générique",
                ));
            }
            check_unique_tp(&f.type_params, &format!("la fonction '{}'", f.name))?;
            for p in &f.params {
                self.prevalidate_type(&p.ty, &f.type_params)?;
            }
            self.prevalidate_type(&f.return_type, &f.type_params)?;
        }
        for a in &program.type_aliases {
            self.prevalidate_type(&a.ty, &[])?;
        }
        Ok(())
    }

    fn type_param_arity(&self, key: &str) -> Option<usize> {
        let key = explicit_global(key);
        self.struct_templates
            .get(key)
            .map(|s| s.type_params.len())
            .or_else(|| self.enum_templates.get(key).map(|e| e.type_params.len()))
    }

    fn prevalidate_type(&self, ty: &Type, active_tp: &[String]) -> Result<(), Diag> {
        match ty {
            Type::TypeParam(_) => Ok(()),
            Type::Custom(name) => {
                if let Some(arity) = self.type_param_arity(name)
                    && arity > 0
                {
                    return Err(Diag::error(format!(
                        "Erreur de typage : le type générique '{}' attend {} argument(s) de type (ex. {}<...>)",
                        explicit_global(name),
                        arity,
                        explicit_global(name)
                    )));
                }
                Ok(())
            }
            Type::Generic { name, args } => {
                if !name.contains("::") && active_tp.iter().any(|p| p == name) {
                    return Err(Diag::error(format!(
                        "Erreur de typage : le paramètre de type '{}' ne peut pas recevoir d'arguments de type",
                        name
                    )));
                }
                let Some(arity) = self.type_param_arity(name) else {
                    return Err(Diag::error(format!(
                        "Erreur de typage : type générique inconnu '{}'",
                        explicit_global(name)
                    )));
                };
                if arity == 0 {
                    return Err(Diag::error(format!(
                        "Erreur de typage : le type '{}' n'est pas générique",
                        explicit_global(name)
                    )));
                }
                if args.len() != arity {
                    return Err(Diag::error(format!(
                        "Erreur de typage : le type générique '{}' attend {} argument(s) de type, {} reçu(s)",
                        explicit_global(name),
                        arity,
                        args.len()
                    )));
                }
                for a in args {
                    self.prevalidate_type(a, active_tp)?;
                }
                Ok(())
            }
            Type::Shreni(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e)
            | Type::Queue(e)
            | Type::Pratijna(e)
            | Type::Index { base: e, .. }
            | Type::RelRef { pointee: e, .. }
            | Type::Slice(e) => self.prevalidate_type(e, active_tp),
            Type::Ref { pointee, .. } => self.prevalidate_type(pointee, active_tp),
            Type::Tuple(ts) => ts
                .iter()
                .try_for_each(|t| self.prevalidate_type(t, active_tp)),
            _ => Ok(()),
        }
    }

    fn eval_consts(&mut self, consts: &[ConstDef]) -> Result<(), Diag> {
        if consts.is_empty() {
            return Ok(());
        }
        let temp_prog = Program {
            namespace: None,
            structs: self.concrete_structs.values().cloned().collect(),
            enums: self.concrete_enums.values().cloned().collect(),
            traits: Vec::new(),
            impls: Vec::new(),
            functions: Vec::new(),
            extern_fns: Vec::new(),
            globals: Vec::new(),
            consts: consts.to_vec(),
            type_aliases: Vec::new(),
        };
        let align_map: HashMap<String, u64> = self
            .concrete_structs
            .iter()
            .map(|(k, s)| (k.clone(), s.align))
            .collect();
        let field_map: HashMap<String, Vec<(String, Type)>> = self
            .concrete_structs
            .iter()
            .map(|(k, s)| {
                (
                    k.clone(),
                    s.fields
                        .iter()
                        .map(|f| (f.name.clone(), f.ty.clone()))
                        .collect(),
                )
            })
            .collect();
        let resolver = |name: &str| -> Option<crate::ty::CustomDef<'_>> {
            let name = explicit_global(name);
            if let Some(fields) = field_map.get(name) {
                Some(crate::ty::CustomDef::Struct(
                    fields.as_slice(),
                    align_map.get(name).copied().unwrap_or(0),
                ))
            } else {
                self.concrete_enums.get(name).map(|e| {
                    crate::ty::CustomDef::Enum(
                        e.variants.iter().map(|v| v.payload_ty.clone()).collect(),
                    )
                })
            }
        };
        let values =
            const_eval::eval_program_consts(&temp_prog, &ConstTypes { custom: &resolver })?;
        for (key, value) in values {
            self.consts.insert(key, value.ty());
        }
        Ok(())
    }

    fn ensure_impl_bucket(
        &mut self,
        owner_key: &str,
        short_name: &str,
        trait_name: &Option<String>,
        ns: &Option<String>,
    ) {
        let key = (owner_key.to_string(), trait_name.clone());
        if !self.concrete_impls.contains_key(&key) {
            self.concrete_impls.insert(
                key.clone(),
                ImplBlock {
                    struct_name: short_name.to_string(),
                    type_params: Vec::new(),
                    trait_name: trait_name.clone(),
                    methods: Vec::new(),
                    namespace: ns.clone(),
                },
            );
            self.order_impls.push(key);
        }
    }

    // ---------------------------------------------------------------------
    // Instanciation des types génériques
    // ---------------------------------------------------------------------

    fn type_complexity(&self, ty: &Type) -> usize {
        match ty {
            Type::Generic { args, .. } => {
                1 + args.iter().map(|a| self.type_complexity(a)).sum::<usize>()
            }
            Type::Custom(name) => {
                1 + self
                    .specialized_origin
                    .get(name)
                    .map(|(_, args)| args.iter().map(|a| self.type_complexity(a)).sum::<usize>())
                    .unwrap_or(0)
            }
            Type::Shreni(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e)
            | Type::Queue(e)
            | Type::Pratijna(e)
            | Type::Index { base: e, .. }
            | Type::RelRef { pointee: e, .. }
            | Type::Slice(e)
            | Type::Ref { pointee: e, .. } => 1 + self.type_complexity(e),
            Type::Tuple(ts) => 1 + ts.iter().map(|t| self.type_complexity(t)).sum::<usize>(),
            _ => 1,
        }
    }

    fn instantiate_type(&mut self, ty: &Type, subst: &HashMap<String, Type>) -> Result<Type, Diag> {
        Ok(match ty {
            Type::TypeParam(name) => subst.get(name).cloned().ok_or_else(|| {
                Diag::error(format!(
                    "Erreur interne : paramètre de type non lié '{}'",
                    name
                ))
            })?,
            Type::Generic { name, args } => {
                let mut concrete_args = Vec::with_capacity(args.len());
                for a in args {
                    concrete_args.push(self.instantiate_type(a, subst)?);
                }
                self.specialize_named_type(name, &concrete_args)?
            }
            Type::Custom(name) => {
                if let Some(arity) = self.type_param_arity(name)
                    && arity > 0
                {
                    return Err(Diag::error(format!(
                        "Erreur de typage : le type générique '{}' attend {} argument(s) de type (ex. {}<...>)",
                        explicit_global(name),
                        arity,
                        explicit_global(name)
                    )));
                }
                Type::Custom(explicit_global(name).to_string())
            }
            Type::Shreni(e) => Type::Shreni(Box::new(self.instantiate_type(e, subst)?)),
            Type::FixedArray(e, k) => {
                Type::FixedArray(Box::new(self.instantiate_type(e, subst)?), *k)
            }
            Type::BoundedArray(e, k) => {
                Type::BoundedArray(Box::new(self.instantiate_type(e, subst)?), *k)
            }
            Type::FrozenArray(e) => Type::FrozenArray(Box::new(self.instantiate_type(e, subst)?)),
            Type::DynBoundedArray(e) => {
                Type::DynBoundedArray(Box::new(self.instantiate_type(e, subst)?))
            }
            Type::VarintArray(e) => Type::VarintArray(Box::new(self.instantiate_type(e, subst)?)),
            Type::GrowShrinkArray(e) => {
                Type::GrowShrinkArray(Box::new(self.instantiate_type(e, subst)?))
            }
            Type::Queue(e) => Type::Queue(Box::new(self.instantiate_type(e, subst)?)),
            Type::Pratijna(e) => Type::Pratijna(Box::new(self.instantiate_type(e, subst)?)),
            Type::Slice(e) => Type::Slice(Box::new(self.instantiate_type(e, subst)?)),
            Type::Vidhi { params, ret } => {
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    ps.push(self.instantiate_type(p, subst)?);
                }
                Type::Vidhi {
                    params: ps,
                    ret: Box::new(self.instantiate_type(ret, subst)?),
                }
            }
            Type::Ref {
                pointee,
                is_const,
                optional,
            } => Type::Ref {
                pointee: Box::new(self.instantiate_type(pointee, subst)?),
                is_const: *is_const,
                optional: *optional,
            },
            // Référence relative et type d'index : le paramètre de type est
            // dans le pointé (la base) ; pool et conteneur sont des noms.
            Type::RelRef {
                pointee,
                bits,
                signed,
                pool,
                is_const,
            } => Type::RelRef {
                pointee: Box::new(self.instantiate_type(pointee, subst)?),
                bits: *bits,
                signed: *signed,
                pool: pool.clone(),
                is_const: *is_const,
            },
            Type::Index { container, base } => Type::Index {
                container: container.clone(),
                base: Box::new(self.instantiate_type(base, subst)?),
            },
            Type::Tuple(ts) => {
                let mut out = Vec::with_capacity(ts.len());
                for t in ts {
                    out.push(self.instantiate_type(t, subst)?);
                }
                Type::Tuple(out)
            }
            other => other.clone(),
        })
    }

    fn specialize_named_type(&mut self, name: &str, args: &[Type]) -> Result<Type, Diag> {
        let key = explicit_global(name).to_string();
        let Some(arity) = self.type_param_arity(&key) else {
            return Err(Diag::error(format!(
                "Erreur de typage : type générique inconnu '{}'",
                key
            )));
        };
        if arity == 0 {
            return Err(Diag::error(format!(
                "Erreur de typage : le type '{}' n'est pas générique",
                key
            )));
        }
        if args.len() != arity {
            return Err(Diag::error(format!(
                "Erreur de typage : le type générique '{}' attend {} argument(s) de type, {} reçu(s)",
                key,
                arity,
                args.len()
            )));
        }

        let (base_short, ns, type_params) = if let Some(s) = self.struct_templates.get(&key) {
            (s.name.clone(), s.namespace.clone(), s.type_params.clone())
        } else {
            let e = &self.enum_templates[&key];
            (e.name.clone(), e.namespace.clone(), e.type_params.clone())
        };
        let spec_short = specialized_name(&base_short, args);
        let spec_qname = qname(ns.as_deref(), &spec_short);

        if self.concrete_structs.contains_key(&spec_qname)
            || self.concrete_enums.contains_key(&spec_qname)
            || self.in_progress_types.contains(&spec_qname)
        {
            return Ok(Type::Custom(spec_qname));
        }

        let total_complexity: usize = args.iter().map(|t| self.type_complexity(t)).sum();
        if self.type_stack.len() >= MAX_MONO_DEPTH
            || self
                .type_stack
                .iter()
                .any(|(k, prev_c, _)| k == &key && total_complexity > *prev_c)
        {
            let mut chain: Vec<String> =
                self.type_stack.iter().map(|(_, _, l)| l.clone()).collect();
            chain.push(spec_qname.clone());
            return Err(Diag::error(format!(
                "Erreur de typage : spécialisation générique infinie détectée pour le type '{}' ({})",
                base_short,
                chain.join(" -> ")
            )));
        }

        self.specialized_origin
            .insert(spec_qname.clone(), (key.clone(), args.to_vec()));
        self.in_progress_types.insert(spec_qname.clone());
        self.type_stack
            .push((key.clone(), total_complexity, spec_qname.clone()));

        let subst: HashMap<String, Type> =
            type_params.into_iter().zip(args.iter().cloned()).collect();

        let is_struct = self.struct_templates.contains_key(&key);
        if is_struct {
            let template = self.struct_templates[&key].clone();
            let mut fields = Vec::with_capacity(template.fields.len());
            for f in &template.fields {
                let mut default = f.default.clone();
                if let Some(d) = &mut default {
                    self.subst_expr(d, &subst)?;
                }
                fields.push(StructField {
                    name: f.name.clone(),
                    ty: self.instantiate_type(&f.ty, &subst)?,
                    origin: f.origin,
                    default,
                });
            }
            self.concrete_structs.insert(
                spec_qname.clone(),
                StructDef {
                    name: spec_short.clone(),
                    align: template.align,
                    root: template.root,
                    type_params: Vec::new(),
                    fields,
                    namespace: ns.clone(),
                    origin: template.origin,
                },
            );
            self.order_structs.push(spec_qname.clone());
        } else {
            let template = self.enum_templates[&key].clone();
            let mut variants = Vec::with_capacity(template.variants.len());
            for v in &template.variants {
                let payload_ty = v
                    .payload_ty
                    .as_ref()
                    .map(|t| self.instantiate_type(t, &subst))
                    .transpose()?;
                variants.push(EnumVariant {
                    name: v.name.clone(),
                    payload_ty,
                });
            }
            self.concrete_enums.insert(
                spec_qname.clone(),
                EnumDef {
                    name: spec_short.clone(),
                    type_params: Vec::new(),
                    variants,
                    namespace: ns.clone(),
                    origin: template.origin,
                },
            );
            self.order_enums.push(spec_qname.clone());
        }

        self.type_stack.pop();
        self.in_progress_types.remove(&spec_qname);

        // Si le type générique implémente un धर्म (trait), spécialiser toutes
        // ses méthodes maintenant pour que le vérificateur de trait passe.
        if let Some(impls) = self.impl_templates.get(&key).cloned() {
            for ib in impls {
                if ib.trait_name.is_some() {
                    self.ensure_impl_bucket(
                        &spec_qname,
                        &spec_short,
                        &ib.trait_name,
                        &ib.namespace,
                    );
                    for m in &ib.methods {
                        if m.type_params.is_empty() {
                            self.specialize_method(&spec_qname, &ib, m, args, &[])?;
                        }
                    }
                }
            }
        }

        Ok(Type::Custom(spec_qname))
    }

    // ---------------------------------------------------------------------
    // Spécialisation des fonctions et méthodes
    // ---------------------------------------------------------------------

    fn specialize_fn(&mut self, fn_key_name: &str, args: &[Type]) -> Result<(String, Type), Diag> {
        let template = self
            .fn_templates
            .get(fn_key_name)
            .cloned()
            .ok_or_else(|| Diag::error(format!("Fonction non déclarée : '{}'", fn_key_name)))?;
        if args.len() != template.type_params.len() {
            return Err(Diag::error(format!(
                "Erreur de typage : la fonction '{}' attend {} argument(s) de type, {} reçu(s)",
                template.name,
                template.type_params.len(),
                args.len()
            )));
        }

        let spec_short = specialized_name(&template.name, args);
        let spec_key = qname(template.namespace.as_deref(), &spec_short);

        let subst: HashMap<String, Type> = template
            .type_params
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect();

        let mut params = Vec::with_capacity(template.params.len());
        for p in &template.params {
            params.push(Param {
                name: p.name.clone(),
                span: p.span,
                ty: self.instantiate_type(&p.ty, &subst)?,
            });
        }
        let return_type = self.instantiate_type(&template.return_type, &subst)?;

        if self.concrete_fns.contains_key(&spec_key) || self.in_progress_fns.contains(&spec_key) {
            return Ok((spec_key, return_type));
        }

        let stack_id = format!("fn:{}", fn_key_name);
        let total_complexity: usize = args.iter().map(|t| self.type_complexity(t)).sum();
        if self.call_stack.len() >= MAX_MONO_DEPTH
            || self
                .call_stack
                .iter()
                .any(|(id, prev_c, _)| id == &stack_id && total_complexity > *prev_c)
        {
            let mut chain: Vec<String> =
                self.call_stack.iter().map(|(_, _, l)| l.clone()).collect();
            chain.push(spec_key.clone());
            return Err(Diag::error(format!(
                "Erreur de typage : spécialisation générique infinie détectée pour '{}' ({})",
                template.name,
                chain.join(" -> ")
            )));
        }

        self.in_progress_fns.insert(spec_key.clone());
        self.call_stack
            .push((stack_id, total_complexity, spec_key.clone()));

        let mut body = template.body.clone();
        self.subst_stmts(&mut body, &subst)?;

        let saved_ns = self.current_namespace.clone();
        let saved_ret = self.current_ret_type.clone();
        self.current_namespace = template.namespace.clone();
        self.current_ret_type = Some(return_type.clone());

        let mut env = LocalEnv::new();
        for p in &params {
            env.insert(
                p.name.clone(),
                VarEntry {
                    ty: p.ty.clone(),
                    mutable: true,
                },
            );
        }
        let res = self.lower_block(&mut body, &mut env);

        self.current_namespace = saved_ns;
        self.current_ret_type = saved_ret;
        self.call_stack.pop();
        self.in_progress_fns.remove(&spec_key);

        res.map_err(LowerErr::into_diag)?;

        self.concrete_fns.insert(
            spec_key.clone(),
            Function {
                name: spec_short,
                recursive: template.recursive,
                exported: template.exported,
                checkfree: template.checkfree,
                type_params: Vec::new(),
                params,
                return_type: return_type.clone(),
                body,
                namespace: template.namespace,
                origin: template.origin,
            },
        );
        self.order_fns.push(spec_key.clone());
        Ok((spec_key, return_type))
    }

    fn specialize_method(
        &mut self,
        owner_qname: &str,
        impl_block: &ImplBlock,
        method: &Function,
        owner_args: &[Type],
        method_args: &[Type],
    ) -> Result<(String, Type), Diag> {
        if owner_args.len() != impl_block.type_params.len() {
            return Err(Diag::error(format!(
                "Erreur de typage : nombre d'arguments de type incorrect pour '{}'",
                owner_qname
            )));
        }
        if method_args.len() != method.type_params.len() {
            return Err(Diag::error(format!(
                "Erreur de typage : la méthode '{}' attend {} argument(s) de type, {} reçu(s)",
                method.name,
                method.type_params.len(),
                method_args.len()
            )));
        }

        let spec_method_name = specialized_name(&method.name, method_args);
        let m_key = (owner_qname.to_string(), spec_method_name.clone());

        let mut subst: HashMap<String, Type> = impl_block
            .type_params
            .iter()
            .cloned()
            .zip(owner_args.iter().cloned())
            .collect();
        for (k, v) in method
            .type_params
            .iter()
            .cloned()
            .zip(method_args.iter().cloned())
        {
            subst.insert(k, v);
        }

        let mut params = Vec::with_capacity(method.params.len());
        for p in &method.params {
            params.push(Param {
                name: p.name.clone(),
                span: p.span,
                ty: self.instantiate_type(&p.ty, &subst)?,
            });
        }
        let return_type = self.instantiate_type(&method.return_type, &subst)?;

        if self.concrete_methods.contains_key(&m_key) || self.in_progress_methods.contains(&m_key) {
            return Ok((spec_method_name, return_type));
        }

        let template_owner = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
        let stack_id = format!("method:{}.{}", template_owner, method.name);
        let label = format!("{}.{}", owner_qname, spec_method_name);
        let total_complexity: usize = owner_args
            .iter()
            .chain(method_args.iter())
            .map(|t| self.type_complexity(t))
            .sum();

        if self.call_stack.len() >= MAX_MONO_DEPTH
            || self
                .call_stack
                .iter()
                .any(|(id, prev_c, _)| id == &stack_id && total_complexity > *prev_c)
        {
            let mut chain: Vec<String> =
                self.call_stack.iter().map(|(_, _, l)| l.clone()).collect();
            chain.push(label.clone());
            return Err(Diag::error(format!(
                "Erreur de typage : spécialisation générique infinie détectée pour la méthode '{}' ({})",
                method.name,
                chain.join(" -> ")
            )));
        }

        let owner_short = self
            .concrete_structs
            .get(owner_qname)
            .map(|s| s.name.clone())
            .or_else(|| self.concrete_enums.get(owner_qname).map(|e| e.name.clone()))
            .unwrap_or_else(|| impl_block.struct_name.clone());
        self.ensure_impl_bucket(
            owner_qname,
            &owner_short,
            &impl_block.trait_name,
            &impl_block.namespace,
        );

        self.in_progress_methods.insert(m_key.clone());
        self.call_stack.push((stack_id, total_complexity, label));

        let mut body = method.body.clone();
        self.subst_stmts(&mut body, &subst)?;

        let saved_ns = self.current_namespace.clone();
        let saved_ret = self.current_ret_type.clone();
        self.current_namespace = impl_block.namespace.clone();
        self.current_ret_type = Some(return_type.clone());

        let mut env = LocalEnv::new();
        env.insert(
            IDAM.to_string(),
            VarEntry {
                ty: Type::Custom(owner_qname.to_string()),
                mutable: false,
            },
        );
        for p in &params {
            env.insert(
                p.name.clone(),
                VarEntry {
                    ty: p.ty.clone(),
                    mutable: true,
                },
            );
        }
        let res = self.lower_block(&mut body, &mut env);

        self.current_namespace = saved_ns;
        self.current_ret_type = saved_ret;
        self.call_stack.pop();
        self.in_progress_methods.remove(&m_key);

        res.map_err(LowerErr::into_diag)?;

        let spec_fn = Function {
            name: spec_method_name.clone(),
            recursive: method.recursive,
            exported: method.exported,
            checkfree: method.checkfree,
            type_params: Vec::new(),
            params,
            return_type: return_type.clone(),
            body,
            namespace: impl_block.namespace.clone(),
            origin: method.origin,
        };
        self.concrete_methods.insert(m_key, spec_fn.clone());
        if let Some(bucket) = self
            .concrete_impls
            .get_mut(&(owner_qname.to_string(), impl_block.trait_name.clone()))
        {
            bucket.methods.push(spec_fn);
        }

        Ok((spec_method_name, return_type))
    }

    // ---------------------------------------------------------------------
    // Substitution des paramètres de type dans l'AST cloné
    // ---------------------------------------------------------------------

    fn subst_type_shallow(&self, ty: &mut Type, subst: &HashMap<String, Type>) -> Result<(), Diag> {
        let mut t = std::mem::replace(ty, Type::Shunyam);
        t = self.subst_type_rec(t, subst)?;
        *ty = t;
        Ok(())
    }

    fn subst_type_rec(&self, ty: Type, subst: &HashMap<String, Type>) -> Result<Type, Diag> {
        Ok(match ty {
            Type::TypeParam(name) => subst.get(&name).cloned().ok_or_else(|| {
                Diag::error(format!(
                    "Erreur interne : paramètre de type non lié '{}'",
                    name
                ))
            })?,
            Type::Generic { name, args } => Type::Generic {
                name,
                args: args
                    .into_iter()
                    .map(|a| self.subst_type_rec(a, subst))
                    .collect::<Result<Vec<_>, _>>()?,
            },
            Type::Shreni(e) => Type::Shreni(Box::new(self.subst_type_rec(*e, subst)?)),
            Type::FixedArray(e, k) => {
                Type::FixedArray(Box::new(self.subst_type_rec(*e, subst)?), k)
            }
            Type::BoundedArray(e, k) => {
                Type::BoundedArray(Box::new(self.subst_type_rec(*e, subst)?), k)
            }
            Type::FrozenArray(e) => Type::FrozenArray(Box::new(self.subst_type_rec(*e, subst)?)),
            Type::DynBoundedArray(e) => {
                Type::DynBoundedArray(Box::new(self.subst_type_rec(*e, subst)?))
            }
            Type::VarintArray(e) => Type::VarintArray(Box::new(self.subst_type_rec(*e, subst)?)),
            Type::GrowShrinkArray(e) => {
                Type::GrowShrinkArray(Box::new(self.subst_type_rec(*e, subst)?))
            }
            Type::Queue(e) => Type::Queue(Box::new(self.subst_type_rec(*e, subst)?)),
            Type::Pratijna(e) => Type::Pratijna(Box::new(self.subst_type_rec(*e, subst)?)),
            Type::Slice(e) => Type::Slice(Box::new(self.subst_type_rec(*e, subst)?)),
            Type::Vidhi { params, ret } => {
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    ps.push(self.subst_type_rec(p, subst)?);
                }
                Type::Vidhi {
                    params: ps,
                    ret: Box::new(self.subst_type_rec(*ret, subst)?),
                }
            }
            Type::Ref {
                pointee,
                is_const,
                optional,
            } => Type::Ref {
                pointee: Box::new(self.subst_type_rec(*pointee, subst)?),
                is_const,
                optional,
            },
            Type::RelRef {
                pointee,
                bits,
                signed,
                pool,
                is_const,
            } => Type::RelRef {
                pointee: Box::new(self.subst_type_rec(*pointee, subst)?),
                bits,
                signed,
                pool,
                is_const,
            },
            Type::Index { container, base } => Type::Index {
                container,
                base: Box::new(self.subst_type_rec(*base, subst)?),
            },
            Type::Tuple(ts) => Type::Tuple(
                ts.into_iter()
                    .map(|t| self.subst_type_rec(t, subst))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            other => other,
        })
    }

    fn subst_generic_types_in_expr(
        &mut self,
        expr: &mut Expr,
        subst: &HashMap<String, Type>,
    ) -> Result<(), Diag> {
        match &mut expr.kind {
            ExprKind::SizeOf { ty } | ExprKind::OffsetOf { ty, .. } | ExprKind::Cast { ty, .. } => {
                *ty = self.instantiate_type(ty, subst)?;
                if let ExprKind::Cast { expr: inner, .. } = &mut expr.kind {
                    self.subst_generic_types_in_expr(inner, subst)?;
                }
            }
            ExprKind::Unary { expr: inner, .. } => {
                self.subst_generic_types_in_expr(inner, subst)?
            }
            ExprKind::Binary { left, right, .. } => {
                self.subst_generic_types_in_expr(left, subst)?;
                self.subst_generic_types_in_expr(right, subst)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn subst_stmts(
        &mut self,
        stmts: &mut Vec<Statement>,
        subst: &HashMap<String, Type>,
    ) -> Result<(), Diag> {
        let mut i = 0;
        while i < stmts.len() {
            if matches!(stmts[i].kind(), StatementKind::ConstFor { .. }) {
                let stmt = stmts.remove(i);
                let expanded = self.expand_const_for(stmt, subst)?;
                let n = expanded.len();
                stmts.splice(i..i, expanded);
                i += n;
                continue;
            }
            self.subst_stmt(&mut stmts[i], subst)?;
            i += 1;
        }
        Ok(())
    }

    /// Déroule un `const prati` (P2 vague 4) après substitution du type
    /// source : une copie du corps par champ/variante, la variable liée
    /// au nom littéral dans une portée par itération.
    fn expand_const_for(
        &mut self,
        stmt: Statement,
        subst: &HashMap<String, Type>,
    ) -> Result<Vec<Statement>, Diag> {
        let span = stmt.span;
        let StatementKind::ConstFor {
            var,
            kind,
            source_ty,
            body,
        } = stmt.kind
        else {
            unreachable!("expand_const_for appelé hors ConstFor")
        };
        let ty = self.instantiate_type(&source_ty, subst)?;
        let Type::Custom(name) = &ty else {
            return Err(Diag::error(format!(
                "const prati : la source doit être une रूपम् (fields) ou une जाति (variants), trouvé '{}'",
                ty
            ))
            .with_label(span, "source du const for"));
        };
        let base = name.split('<').next().unwrap_or(name.as_str());
        let names: Vec<String> = match kind {
            ConstForKind::Fields => {
                let def = self
                    .struct_templates
                    .get(base)
                    .or_else(|| self.concrete_structs.get(base))
                    .ok_or_else(|| {
                        Diag::error(format!(
                            "const prati fields({}) : structure inconnue '{}'",
                            name, name
                        ))
                    })?;
                def.fields.iter().map(|f| f.name.clone()).collect()
            }
            ConstForKind::Variants => {
                let def = self
                    .enum_templates
                    .get(base)
                    .or_else(|| self.concrete_enums.get(base))
                    .ok_or_else(|| {
                        Diag::error(format!(
                            "const prati variants({}) : जाति inconnue '{}'",
                            name, name
                        ))
                    })?;
                def.variants.iter().map(|v| v.name.clone()).collect()
            }
        };
        let mut out = Vec::with_capacity(names.len());
        for fname in names {
            let mut iter_body = vec![Statement::new(
                StatementKind::VarDecl {
                    name: var.clone(),
                    ty: Some(Type::Shreni(Box::new(Type::Int(IntKind::U8)))),
                    init: Expr::from(ExprKind::StringLit(fname)),
                    mutable: false,
                },
                span,
            )];
            let mut body_copy = body.clone();
            self.subst_stmts(&mut body_copy, subst)?;
            iter_body.extend(body_copy);
            out.push(Statement::new(StatementKind::Scope(iter_body), span));
        }
        Ok(out)
    }

    fn subst_stmt(&mut self, s: &mut Statement, subst: &HashMap<String, Type>) -> Result<(), Diag> {
        match &mut s.kind {
            StatementKind::VarDecl { ty, init, .. } => {
                if let Some(t) = ty {
                    self.subst_type_shallow(t, subst)?;
                }
                self.subst_expr(init, subst)?;
            }
            StatementKind::TupleDecl { init, .. }
            | StatementKind::Assign { expr: init, .. }
            | StatementKind::RefAssign { expr: init, .. }
            | StatementKind::AssignOp { expr: init, .. }
            | StatementKind::Assert { cond: init, .. }
            | StatementKind::Expr(init) => self.subst_expr(init, subst)?,
            StatementKind::FieldAssign { object, expr, .. }
            | StatementKind::FieldAssignOp { object, expr, .. } => {
                self.subst_expr(object, subst)?;
                self.subst_expr(expr, subst)?;
            }
            StatementKind::IndexAssign { array, index, expr }
            | StatementKind::IndexAssignOp {
                array, index, expr, ..
            } => {
                self.subst_expr(array, subst)?;
                self.subst_expr(index, subst)?;
                self.subst_expr(expr, subst)?;
            }
            StatementKind::ChanSend { channel, expr } => {
                self.subst_expr(channel, subst)?;
                self.subst_expr(expr, subst)?;
            }
            StatementKind::Scope(b) => {
                self.subst_stmts(b, subst)?;
            }
            StatementKind::Async {
                result_ty, body, ..
            } => {
                self.subst_type_shallow(result_ty, subst)?;
                self.subst_stmts(body, subst)?;
            }
            StatementKind::For { iter, body, .. } => {
                self.subst_expr(iter, subst)?;
                self.subst_stmts(body, subst)?;
            }
            StatementKind::While { cond, body } => {
                self.subst_expr(cond, subst)?;
                self.subst_stmts(body, subst)?;
            }
            StatementKind::Guard { cond, else_body } => {
                self.subst_expr(cond, subst)?;
                self.subst_stmts(else_body, subst)?;
            }
            StatementKind::Defer { body } => {
                self.subst_stmts(body, subst)?;
            }
            StatementKind::Return(e) | StatementKind::ReturnFrom { expr: e, .. } => {
                if let Some(e) = e {
                    self.subst_expr(e, subst)?;
                }
            }
            StatementKind::ConstFor { .. } => {
                return Err(Diag::error(
                    "erreur interne : const prati non expansé avant substitution",
                ));
            }
            StatementKind::Break | StatementKind::Continue => {}
        }
        Ok(())
    }

    fn subst_expr(&mut self, expr: &mut Expr, subst: &HashMap<String, Type>) -> Result<(), Diag> {
        match &mut expr.kind {
            ExprKind::Cast {
                expr: inner, ty, ..
            } => {
                self.subst_expr(inner, subst)?;
                self.subst_type_shallow(ty, subst)?;
            }
            ExprKind::SizeOf { ty } | ExprKind::OffsetOf { ty, .. } => {
                self.subst_type_shallow(ty, subst)?;
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::RefOf(inner)
            | ExprKind::FieldAccess { object: inner, .. }
            | ExprKind::Await(inner)
            | ExprKind::ChanRecv(inner) => self.subst_expr(inner, subst)?,
            ExprKind::StructInit {
                type_args, fields, ..
            } => {
                for t in type_args {
                    self.subst_type_shallow(t, subst)?;
                }
                for (_, e) in fields {
                    self.subst_expr(e, subst)?;
                }
            }
            ExprKind::MethodCall {
                object,
                type_args,
                args,
                ..
            } => {
                self.subst_expr(object, subst)?;
                for t in type_args {
                    self.subst_type_shallow(t, subst)?;
                }
                for a in args {
                    self.subst_expr(a, subst)?;
                }
            }
            ExprKind::Call {
                type_args, args, ..
            } => {
                for t in type_args {
                    self.subst_type_shallow(t, subst)?;
                }
                for a in args {
                    self.subst_expr(a, subst)?;
                }
            }
            ExprKind::EnumVariant {
                type_args, payload, ..
            } => {
                for t in type_args {
                    self.subst_type_shallow(t, subst)?;
                }
                if let Some(p) = payload {
                    self.subst_expr(p, subst)?;
                }
            }
            ExprKind::ArrayLit(xs) | ExprKind::TupleLit(xs) => {
                for x in xs {
                    self.subst_expr(x, subst)?;
                }
            }
            ExprKind::RepeatLit { value, count } => {
                self.subst_expr(value, subst)?;
                self.subst_expr(count, subst)?;
            }
            ExprKind::IndexAccess { array, index } => {
                self.subst_expr(array, subst)?;
                self.subst_expr(index, subst)?;
            }
            ExprKind::Binary { left, right, .. } => {
                self.subst_expr(left, subst)?;
                self.subst_expr(right, subst)?;
            }
            ExprKind::Block { stmts, .. } => self.subst_stmts(stmts, subst)?,
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.subst_expr(cond, subst)?;
                self.subst_expr(then_branch, subst)?;
                if let Some(eb) = else_branch {
                    self.subst_expr(eb, subst)?;
                }
            }
            ExprKind::CallValue { callee, args } => {
                self.subst_expr(callee, subst)?;
                for a in args {
                    self.subst_expr(a, subst)?;
                }
            }
            ExprKind::Lambda { params, body } => {
                for p in params {
                    // Les paramètres synthétiques `$T…` des lambdas non
                    // typées sont résolus à l'abaissement depuis le
                    // contexte `vidhi` attendu, pas ici.
                    if !matches!(&p.ty, Type::TypeParam(n) if n.starts_with('$')) {
                        self.subst_type_shallow(&mut p.ty, subst)?;
                    }
                }
                self.subst_expr(body, subst)?;
            }
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                self.subst_expr(cond, subst)?;
                self.subst_expr(then_branch, subst)?;
                if let Some(eb) = else_branch {
                    self.subst_expr(eb, subst)?;
                }
            }
            ExprKind::Match { expr: scrut, arms } => {
                self.subst_expr(scrut, subst)?;
                for arm in arms {
                    self.subst_pattern(&mut arm.pattern, subst)?;
                    self.subst_expr(&mut arm.body, subst)?;
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    self.subst_expr(s, subst)?;
                }
                if let Some(e) = end {
                    self.subst_expr(e, subst)?;
                }
            }
            ExprKind::Number(_)
            | ExprKind::BigInt(_)
            | ExprKind::FloatLit { .. }
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Variable(_)
            | ExprKind::Null
            | ExprKind::Idam => {}
        }
        Ok(())
    }

    fn subst_pattern(&self, pat: &mut Pattern, subst: &HashMap<String, Type>) -> Result<(), Diag> {
        match pat {
            Pattern::Variant { type_args, .. } => {
                for t in type_args {
                    self.subst_type_shallow(t, subst)?;
                }
            }
            Pattern::Or(items) => {
                for item in items {
                    self.subst_pattern(item, subst)?;
                }
            }
            Pattern::Ref { inner, .. } => {
                self.subst_pattern(inner, subst)?;
            }
            Pattern::Struct {
                type_args, fields, ..
            } => {
                for t in type_args {
                    self.subst_type_shallow(t, subst)?;
                }
                for (_, sub) in fields {
                    self.subst_pattern(sub, subst)?;
                }
            }
            Pattern::Wildcard | Pattern::Int(_) | Pattern::IntRange { .. } => {}
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Inférence des appels et baisse des corps concrets
    // ---------------------------------------------------------------------

    fn lower_block(&mut self, stmts: &mut [Statement], env: &mut LocalEnv) -> Result<(), LowerErr> {
        for s in stmts {
            self.lower_stmt(s, env)?;
        }
        Ok(())
    }

    fn lower_stmt(&mut self, stmt: &mut Statement, env: &mut LocalEnv) -> Result<(), LowerErr> {
        let _span = diag::enter(stmt.span);
        let empty = HashMap::new();
        match &mut stmt.kind {
            StatementKind::ConstFor { .. } => {
                return Err(LowerErr::Diag(Diag::error(
                    "erreur interne : const prati non expansé avant l'abaissement",
                )));
            }
            StatementKind::VarDecl {
                name,
                ty,
                init,
                mutable,
            } => {
                let resolved_ty = ty
                    .as_ref()
                    .map(|t| self.instantiate_type(t, &empty))
                    .transpose()?;
                let init_ty = self.lower_expr(init, resolved_ty.as_ref(), env)?;
                let final_ty = match resolved_ty {
                    Some(t) => {
                        *ty = Some(t.clone());
                        t
                    }
                    None => init_ty,
                };
                env.insert(
                    name.clone(),
                    VarEntry {
                        ty: final_ty,
                        mutable: *mutable,
                    },
                );
            }
            StatementKind::TupleDecl {
                names,
                init,
                mutable,
            } => {
                let init_ty = self.lower_expr(init, None, env)?;
                if let Type::Tuple(tys) = init_ty {
                    for (opt_name, t) in names.iter().zip(tys) {
                        if let Some(n) = opt_name {
                            env.insert(
                                n.clone(),
                                VarEntry {
                                    ty: t,
                                    mutable: *mutable,
                                },
                            );
                        }
                    }
                }
            }
            StatementKind::Assign { name, expr } | StatementKind::AssignOp { name, expr, .. } => {
                let expected = env.get(name).map(|v| match &v.ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    other => other.clone(),
                });
                self.lower_expr(expr, expected.as_ref(), env)?;
            }
            StatementKind::RefAssign { place, expr } => {
                // La place peut contenir des appels génériques (index,
                // objet) : la descendre aussi.
                match &mut place.kind {
                    ExprKind::FieldAccess { object, .. } => {
                        self.lower_expr(object, None, env)?;
                    }
                    ExprKind::IndexAccess { array, index } => {
                        self.lower_expr(array, None, env)?;
                        self.lower_expr(index, None, env)?;
                    }
                    _ => {}
                }
                let expected = match place.kind() {
                    ExprKind::Variable(name) => env.get(name).map(|v| v.ty.clone()),
                    _ => None,
                };
                self.lower_expr(expr, expected.as_ref(), env)?;
            }
            StatementKind::FieldAssign {
                object,
                field,
                expr,
            }
            | StatementKind::FieldAssignOp {
                object,
                field,
                expr,
                ..
            } => {
                let obj_ty = deref_type(&self.lower_expr(object, None, env)?);
                let field_ty = self.struct_field_ty(&obj_ty, field).map(|t| match t {
                    Type::Ref { pointee, .. } => *pointee,
                    other => other,
                });
                self.lower_expr(expr, field_ty.as_ref(), env)?;
            }
            StatementKind::IndexAssign { array, index, expr }
            | StatementKind::IndexAssignOp {
                array, index, expr, ..
            } => {
                let arr_ty = deref_type(&self.lower_expr(array, None, env)?);
                self.lower_expr(index, None, env)?;
                let elem_ty = elem_type_of(&arr_ty).map(|t| match t {
                    Type::Ref { pointee, .. } => *pointee,
                    other => other,
                });
                self.lower_expr(expr, elem_ty.as_ref(), env)?;
            }
            StatementKind::Scope(body) => {
                env.push_scope();
                let res = self.lower_block(body, env);
                env.pop_scope();
                res?;
            }
            StatementKind::For { var, iter, body } => {
                let loop_ty = if let ExprKind::Range { start, end, .. } = &mut iter.kind {
                    let st = start
                        .as_deref_mut()
                        .map(|s| self.lower_expr(s, None, env))
                        .transpose()?;
                    let en = end
                        .as_deref_mut()
                        .map(|e| self.lower_expr(e, None, env))
                        .transpose()?;
                    match (start.as_deref(), st, end.as_deref(), en) {
                        (Some(se), Some(sty), Some(ee), Some(ety)) => {
                            iterate_int_type_inferred(se, &sty, ee, &ety)
                        }
                        _ => Type::Int(IntKind::I64),
                    }
                } else {
                    let it_ty = deref_type(&self.lower_expr(iter, None, env)?);
                    if it_ty.is_integer() {
                        it_ty
                    } else {
                        elem_type_of(&it_ty).unwrap_or(Type::Shunyam)
                    }
                };
                env.push_scope();
                env.insert(
                    var.clone(),
                    VarEntry {
                        ty: loop_ty,
                        mutable: false,
                    },
                );
                let res = self.lower_block(body, env);
                env.pop_scope();
                res?;
            }
            StatementKind::Async {
                task_var,
                result_ty,
                body,
            } => {
                let empty = HashMap::new();
                *result_ty = self.instantiate_type(result_ty, &empty)?;
                if let Some(v) = task_var {
                    env.insert(
                        v.clone(),
                        VarEntry {
                            ty: Type::Pratijna(Box::new(result_ty.clone())),
                            mutable: false,
                        },
                    );
                }
                let saved_ret = self.current_ret_type.clone();
                self.current_ret_type = Some(result_ty.clone());
                env.push_scope();
                let res = self.lower_block(body, env);
                env.pop_scope();
                self.current_ret_type = saved_ret;
                res?;
            }
            StatementKind::ChanSend { channel, expr } => {
                self.lower_expr(channel, None, env)?;
                self.lower_expr(expr, Some(&Type::Int(IntKind::I64)), env)?;
            }
            StatementKind::While { cond, body } => {
                self.lower_expr(cond, Some(&Type::Satyam), env)?;
                env.push_scope();
                let res = self.lower_block(body, env);
                env.pop_scope();
                res?;
            }
            StatementKind::Guard { cond, else_body } => {
                self.lower_expr(cond, Some(&Type::Satyam), env)?;
                env.push_scope();
                let res = self.lower_block(else_body, env);
                env.pop_scope();
                res?;
            }
            StatementKind::Defer { body } => {
                env.push_scope();
                let res = self.lower_block(body, env);
                env.pop_scope();
                res?;
            }
            StatementKind::Return(opt) | StatementKind::ReturnFrom { expr: opt, .. } => {
                if let Some(e) = opt {
                    let expected = self.current_ret_type.clone();
                    if let (Some(Type::Tuple(ts)), ExprKind::TupleLit(items)) =
                        (expected.as_ref(), &mut e.kind)
                    {
                        for (i, item) in items.iter_mut().enumerate() {
                            self.lower_expr(item, ts.get(i), env)?;
                        }
                    } else {
                        self.lower_expr(e, expected.as_ref(), env)?;
                    }
                }
            }
            StatementKind::Assert { cond, .. } => {
                self.lower_expr(cond, None, env)?;
            }
            StatementKind::Expr(e) => {
                self.lower_expr(e, None, env)?;
            }
            StatementKind::Break | StatementKind::Continue => {}
        }
        Ok(())
    }

    fn lower_expr(
        &mut self,
        expr: &mut Expr,
        expected: Option<&Type>,
        env: &mut LocalEnv,
    ) -> Result<Type, LowerErr> {
        let _span = diag::enter(expr.span);
        let empty = HashMap::new();
        match &mut expr.kind {
            ExprKind::Number(_) => Ok(Type::Int(IntKind::I64)),
            ExprKind::BigInt(_) => Ok(Type::Int(IntKind::U64)),
            ExprKind::FloatLit { .. } => Ok(Type::Float(FloatKind::F64)),
            ExprKind::StringLit(_) => Ok(Type::Slice(Box::new(Type::Int(IntKind::U8)))),
            ExprKind::BoolLit(_) => Ok(Type::Satyam),
            ExprKind::Null => Err(LowerErr::Diag(Diag::error(
                "'null' (रिक्तम्) n'a pas de type propre : il ne peut pas déterminer un type générique",
            ))),
            ExprKind::Variable(name) => {
                // Même ordre de recherche que le typeur, l'évaluateur de
                // constantes et le codegen : `::nom`, ou `ns::nom` déjà
                // qualifié, ne cherche que dans l'espace global.
                let global = explicit_global(name);
                let qualified = if name.starts_with("::") || global.contains("::") {
                    None
                } else {
                    Some(qname(self.current_namespace.as_deref(), global))
                };
                if let Some(ty) = qualified
                    .as_deref()
                    .and_then(|k| self.consts.get(k))
                    .or_else(|| self.consts.get(global))
                {
                    return Ok(ty.clone());
                }
                if let Some(entry) = env.get(name) {
                    return Ok(entry.ty.clone());
                }
                // Laisser TypeChecker signaler la variable inconnue (avec suggestions).
                Ok(Type::Shunyam)
            }
            ExprKind::Idam => Ok(env.get(IDAM).map(|v| v.ty.clone()).unwrap_or(Type::Shunyam)),
            ExprKind::Cast {
                expr: inner, ty, ..
            } => {
                *ty = self.instantiate_type(ty, &empty)?;
                self.lower_expr(inner, None, env)?;
                Ok(ty.clone())
            }
            ExprKind::SizeOf { ty } => {
                *ty = self.instantiate_type(ty, &empty)?;
                Ok(Type::Int(IntKind::I64))
            }
            ExprKind::OffsetOf { ty, .. } => {
                *ty = self.instantiate_type(ty, &empty)?;
                Ok(Type::Int(IntKind::I64))
            }
            ExprKind::Unary { op, expr: inner } => {
                let ty = deref_type(&self.lower_expr(inner, None, env)?);
                match op {
                    UnOp::Not => Ok(Type::Satyam),
                    _ => Ok(ty),
                }
            }
            ExprKind::RefOf(inner) => {
                let pointee = self.lower_expr(inner, None, env)?;
                if matches!(pointee, Type::Ref { .. }) {
                    return Ok(pointee);
                }
                let is_const = self.place_is_const_approx(inner, env);
                Ok(Type::Ref {
                    pointee: Box::new(pointee),
                    is_const,
                    optional: false,
                })
            }
            ExprKind::FieldAccess { object, field } => {
                let obj_ty = deref_type(&self.lower_expr(object, None, env)?);
                Ok(self
                    .struct_field_ty(&obj_ty, field)
                    .unwrap_or(Type::Shunyam))
            }
            ExprKind::RepeatLit { value, count } => {
                let elem_expected = expected.and_then(elem_type_of);
                let first_ty = self.lower_expr(value, elem_expected.as_ref(), env)?;
                self.lower_expr(count, Some(&Type::Int(IntKind::I64)), env)?;
                if let Some(e) = expected
                    && matches!(e, Type::Shreni(_) | Type::FixedArray(_, _) | Type::Slice(_))
                {
                    return Ok(e.clone());
                }
                Ok(Type::Shreni(Box::new(first_ty)))
            }
            ExprKind::ArrayLit(elements) => {
                let elem_expected = expected.and_then(elem_type_of);
                if elements.is_empty() {
                    if let Some(e) = expected
                        && matches!(e, Type::Shreni(_) | Type::FixedArray(_, _) | Type::Slice(_))
                    {
                        return Ok(e.clone());
                    }
                    return Ok(Type::Shreni(Box::new(Type::Int(IntKind::I64))));
                }
                let first_ty = self.lower_expr(&mut elements[0], elem_expected.as_ref(), env)?;
                let target_elem = elem_expected.as_ref().unwrap_or(&first_ty);
                for elem in elements.iter_mut().skip(1) {
                    self.lower_expr(elem, Some(target_elem), env)?;
                }
                if let Some(e) = expected
                    && matches!(e, Type::Shreni(_) | Type::FixedArray(_, _) | Type::Slice(_))
                {
                    return Ok(e.clone());
                }
                let elem_ty = if first_ty == Type::Slice(Box::new(Type::Int(IntKind::U8))) {
                    Type::Shreni(Box::new(Type::Int(IntKind::U8)))
                } else {
                    first_ty
                };
                Ok(Type::Shreni(Box::new(elem_ty)))
            }
            ExprKind::IndexAccess { array, index } => {
                let arr_ty = deref_type(&self.lower_expr(array, None, env)?);
                if let ExprKind::Range { start, end, .. } = &mut index.kind {
                    if let Some(s) = start {
                        self.lower_expr(s, None, env)?;
                    }
                    if let Some(e) = end {
                        self.lower_expr(e, None, env)?;
                    }
                    return Ok(elem_type_of(&arr_ty)
                        .map(|e| Type::Slice(Box::new(e)))
                        .unwrap_or(Type::Shunyam));
                }
                self.lower_expr(index, None, env)?;
                Ok(elem_type_of(&arr_ty).unwrap_or(Type::Shunyam))
            }
            ExprKind::Binary { op, left, right } => {
                let l_ty = deref_type(&self.lower_expr(left, None, env)?);
                let r_ty = deref_type(&self.lower_expr(right, None, env)?);
                if matches!(
                    op,
                    BinOp::Eq
                        | BinOp::Ne
                        | BinOp::Lt
                        | BinOp::Le
                        | BinOp::Gt
                        | BinOp::Ge
                        | BinOp::RefEq
                        | BinOp::RefNe
                ) {
                    return Ok(Type::Satyam);
                }
                if crate::ty::is_u8_family(&l_ty) && crate::ty::is_u8_family(&r_ty) {
                    return Ok(if *op == BinOp::Add {
                        Type::Shreni(Box::new(Type::Int(IntKind::U8)))
                    } else {
                        Type::Shunyam
                    });
                }
                if matches!(op, BinOp::And | BinOp::Or) {
                    if l_ty == Type::Satyam && r_ty == Type::Satyam {
                        return Ok(Type::Satyam);
                    }
                    if l_ty == Type::Int(IntKind::I64) && r_ty == Type::Int(IntKind::I64) {
                        return Ok(Type::Int(IntKind::I64));
                    }
                }
                if l_ty.is_numeric() && r_ty.is_numeric() {
                    Ok(
                        crate::ty::common_type(*op, &(l_ty.clone(), left), &(r_ty, right))
                            .unwrap_or(l_ty),
                    )
                } else {
                    Ok(l_ty)
                }
            }
            ExprKind::Block { stmts, has_value } => {
                env.push_scope();
                let res = (|| {
                    if *has_value && let Some((last, head)) = stmts.split_last_mut() {
                        self.lower_block(head, env)?;
                        if let StatementKind::Expr(e) = &mut last.kind {
                            return self.lower_expr(e, expected, env);
                        }
                    }
                    self.lower_block(stmts, env)?;
                    Ok(Type::Shunyam)
                })();
                env.pop_scope();
                res
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.lower_expr(cond, Some(&Type::Satyam), env)?;
                let then_ty = self.lower_expr(then_branch, expected, env)?;
                let then_term = expr_terminates(then_branch);
                let Some(eb) = else_branch else {
                    return Ok(Type::Shunyam);
                };
                let else_ty = self.lower_expr(eb, expected, env)?;
                let else_term = expr_terminates(eb);
                Ok(match (then_term, else_term) {
                    (true, true) => Type::Shunyam,
                    (true, false) => else_ty,
                    (false, true) => then_ty,
                    (false, false) => {
                        if then_ty != Type::Shunyam {
                            then_ty
                        } else {
                            else_ty
                        }
                    }
                })
            }
            ExprKind::CallValue { callee, args } => {
                let callee_ty = self.lower_expr(callee, None, env)?;
                let ret = match &callee_ty {
                    Type::Vidhi { params, ret } => {
                        if args.len() != params.len() {
                            return Err(LowerErr::Diag(Diag::error(format!(
                                "appel indirect : {} argument(s) pour {} paramètre(s)",
                                args.len(),
                                params.len()
                            ))));
                        }
                        let ret = (**ret).clone();
                        for (a, p) in args.iter_mut().zip(params.iter()) {
                            self.lower_expr(a, Some(p), env)?;
                        }
                        ret
                    }
                    Type::Ref { pointee, .. } => match &**pointee {
                        Type::Vidhi { params, ret } => {
                            if args.len() != params.len() {
                                return Err(LowerErr::Diag(Diag::error(format!(
                                    "appel indirect : {} argument(s) pour {} paramètre(s)",
                                    args.len(),
                                    params.len()
                                ))));
                            }
                            let ret = (**ret).clone();
                            for (a, p) in args.iter_mut().zip(params.iter()) {
                                self.lower_expr(a, Some(p), env)?;
                            }
                            ret
                        }
                        _ => {
                            for a in args.iter_mut() {
                                self.lower_expr(a, None, env)?;
                            }
                            Type::Shunyam
                        }
                    },
                    _ => {
                        for a in args.iter_mut() {
                            self.lower_expr(a, None, env)?;
                        }
                        Type::Shunyam
                    }
                };
                Ok(ret)
            }
            ExprKind::Lambda { params, body } => {
                // Soulèvement (P2 vague 6) : fonction synthétique sans
                // capture ; les types des paramètres viennent des
                // annotations ou du `vidhi` attendu.
                let params = params.clone();
                let mut body_expr = (**body).clone();
                let expected_vidhi = expected.and_then(|t| match t {
                    Type::Vidhi { params: p, ret } => Some((p.clone(), (**ret).clone())),
                    Type::Ref { pointee, .. } => match &**pointee {
                        Type::Vidhi { params: p, ret } => Some((p.clone(), (**ret).clone())),
                        _ => None,
                    },
                    _ => None,
                });
                let empty_subst = HashMap::new();
                let mut resolved_params: Vec<Param> = Vec::with_capacity(params.len());
                for (i, p) in params.iter().enumerate() {
                    let is_synth = matches!(&p.ty, Type::TypeParam(n) if n.starts_with('$'));
                    let ty = if is_synth {
                        expected_vidhi
                            .as_ref()
                            .and_then(|(ps, _)| ps.get(i).cloned())
                            .ok_or_else(|| {
                                LowerErr::Diag(Diag::error(format!(
                                    "paramètre '{}' de lambda non typé sans contexte 'vidhi' attendu",
                                    p.name
                                )))
                            })?
                    } else {
                        self.instantiate_type(&p.ty, &empty_subst)?
                    };
                    resolved_params.push(Param {
                        span: expr.span,
                        name: p.name.clone(),
                        ty,
                    });
                }
                let synth = {
                    let mut name = format!("agni_lambda_{}", self.lambda_counter);
                    self.lambda_counter += 1;
                    while self.lambda_reserved.contains(&name)
                        || self.concrete_fns.contains_key(&name)
                        || self.fn_templates.contains_key(&name)
                    {
                        name = format!("agni_lambda_{}", self.lambda_counter);
                        self.lambda_counter += 1;
                    }
                    name
                };
                let saved_ret = self.current_ret_type.clone();
                let mut lenv = LocalEnv::new();
                for p in &resolved_params {
                    lenv.insert(
                        p.name.clone(),
                        VarEntry {
                            ty: p.ty.clone(),
                            mutable: true,
                        },
                    );
                }
                let expected_ret = expected_vidhi.as_ref().map(|(_, r)| r.clone());
                self.current_ret_type = expected_ret.clone();
                let body_ty = self.lower_expr(&mut body_expr, expected_ret.as_ref(), &mut lenv);
                self.current_ret_type = saved_ret;
                let body_ty = body_ty?;
                let ret_ty = expected_ret.unwrap_or(body_ty);
                let func = Function {
                    name: synth.clone(),
                    recursive: false,
                    exported: false,
                    checkfree: false,
                    type_params: Vec::new(),
                    params: resolved_params.clone(),
                    return_type: ret_ty.clone(),
                    body: vec![Statement::new(
                        StatementKind::Return(Some(body_expr)),
                        expr.span,
                    )],
                    namespace: self.current_namespace.clone(),
                    origin: Origin::default(),
                };
                self.concrete_fns.insert(synth.clone(), func);
                self.order_fns.push(synth.clone());
                *expr = Expr::new(ExprKind::Variable(synth), expr.span);
                Ok(Type::Vidhi {
                    params: resolved_params.iter().map(|p| p.ty.clone()).collect(),
                    ret: Box::new(ret_ty),
                })
            }
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                // Abaissement tolérant : les deux branches sont abaissées
                // (le typeur et le codegen n'en retiendront qu'une).
                self.lower_expr(cond, Some(&Type::Satyam), env)?;
                let then_ty = self.lower_expr(then_branch, expected, env)?;
                let then_term = expr_terminates(then_branch);
                let Some(eb) = else_branch else {
                    return Ok(Type::Shunyam);
                };
                let else_ty = self.lower_expr(eb, expected, env)?;
                let else_term = expr_terminates(eb);
                Ok(match (then_term, else_term) {
                    (true, true) => Type::Shunyam,
                    (true, false) => else_ty,
                    (false, true) => then_ty,
                    (false, false) => {
                        if then_ty != Type::Shunyam {
                            then_ty
                        } else {
                            else_ty
                        }
                    }
                })
            }
            ExprKind::Match { expr: scrut, arms } => {
                let scrut_ty = self.lower_expr(scrut, None, env)?;
                let mut res_ty: Option<Type> = None;
                let enum_def = match &scrut_ty {
                    Type::Custom(k) => self.concrete_enums.get(explicit_global(k)).cloned(),
                    _ => None,
                };
                for arm in arms {
                    env.push_scope();
                    let arm_res = (|| {
                        if let Some(ed) = &enum_def {
                            self.lower_match_pattern(&mut arm.pattern, &scrut_ty, ed, env)?;
                        }
                        self.lower_expr(&mut arm.body, expected, env)
                    })();
                    env.pop_scope();
                    let arm_ty = arm_res?;
                    if !expr_terminates(&arm.body) && res_ty.is_none() {
                        res_ty = Some(arm_ty);
                    }
                }
                Ok(res_ty.unwrap_or(Type::Shunyam))
            }
            ExprKind::StructInit {
                name,
                type_args,
                fields,
            } => self.lower_struct_init(name, type_args, fields, expected, env),
            ExprKind::EnumVariant {
                enum_name,
                type_args,
                variant,
                payload,
            } => self.lower_enum_variant(enum_name, type_args, variant, payload, expected, env),
            ExprKind::Call {
                func,
                type_args,
                args,
            } => self.lower_call(func, type_args, args, expected, env),
            ExprKind::MethodCall {
                object,
                method,
                type_args,
                args,
            } => self.lower_method_call(object, method, type_args, args, expected, env),
            ExprKind::Await(inner) => {
                let t = self.lower_expr(inner, None, env)?;
                Ok(match t {
                    Type::Pratijna(elem) => *elem,
                    _ => Type::Int(IntKind::I64),
                })
            }
            ExprKind::ChanRecv(inner) => {
                self.lower_expr(inner, None, env)?;
                Ok(Type::Int(IntKind::I64))
            }
            ExprKind::TupleLit(items) => {
                let mut ts = Vec::with_capacity(items.len());
                for item in items {
                    ts.push(self.lower_expr(item, None, env)?);
                }
                Ok(Type::Tuple(ts))
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    self.lower_expr(s, None, env)?;
                }
                if let Some(e) = end {
                    self.lower_expr(e, None, env)?;
                }
                Ok(Type::Shunyam)
            }
        }
    }

    fn lower_match_pattern(
        &mut self,
        pat: &mut Pattern,
        scrut_ty: &Type,
        enum_def: &EnumDef,
        env: &mut LocalEnv,
    ) -> Result<(), LowerErr> {
        let empty = HashMap::new();
        let enum_qname = qname(enum_def.namespace.as_deref(), &enum_def.name);
        match pat {
            Pattern::Ref { inner, .. } => {
                let inner_ty = match scrut_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                self.lower_match_pattern(inner, &inner_ty, enum_def, env)?;
            }
            Pattern::Struct { fields, .. } => {
                // Abaissement tolérant : la validation des champs et de
                // leurs liaisons est faite par le typeur après
                // monomorphisation ; ici on descend seulement dans les
                // sous-motifs structurels éventuels.
                for (_, sub) in fields {
                    match sub {
                        Pattern::Ref { .. } | Pattern::Struct { .. } | Pattern::Or(_) => {
                            self.lower_match_pattern(sub, scrut_ty, enum_def, env)?;
                        }
                        _ => {}
                    }
                }
            }
            Pattern::Variant {
                enum_name,
                type_args,
                variant,
                bind_var,
            } => {
                let resolved_args: Vec<Type> = type_args
                    .iter()
                    .map(|t| self.instantiate_type(t, &empty))
                    .collect::<Result<Vec<_>, _>>()?;
                let origin = self.specialized_origin.get(&enum_qname).cloned();
                let matches_enum = match enum_name.as_deref() {
                    None => true,
                    Some(en) => {
                        let en_clean = explicit_global(en);
                        if en_clean == enum_def.name || en_clean == enum_qname {
                            true
                        } else if let Some((orig_key, _)) = &origin {
                            let orig_short = orig_key.rsplit("::").next().unwrap_or(orig_key);
                            en_clean == orig_key || en_clean == orig_short
                        } else {
                            false
                        }
                    }
                };
                if matches_enum && !resolved_args.is_empty() {
                    let expected_args = origin.as_ref().map(|(_, a)| a.as_slice()).unwrap_or(&[]);
                    if expected_args != resolved_args.as_slice() {
                        return Err(LowerErr::Diag(Diag::error(format!(
                            "Erreur de typage : les arguments de type du motif '<{}>' ne correspondent pas au type '{}'",
                            resolved_args
                                .iter()
                                .map(type_key)
                                .collect::<Vec<_>>()
                                .join(", "),
                            scrut_ty
                        ))));
                    }
                }
                if matches_enum && enum_name.is_some() {
                    *enum_name = Some(enum_def.name.clone());
                }
                type_args.clear();
                if let Some(var_name) = bind_var
                    && var_name != "_"
                    && let Some(vdef) = enum_def.variants.iter().find(|v| v.name == *variant)
                    && let Some(pty) = &vdef.payload_ty
                {
                    env.insert(
                        var_name.clone(),
                        VarEntry {
                            ty: pty.clone(),
                            mutable: false,
                        },
                    );
                }
            }
            Pattern::Or(items) => {
                for item in items {
                    self.lower_match_pattern(item, scrut_ty, enum_def, env)?;
                }
            }
            Pattern::Wildcard | Pattern::Int(_) | Pattern::IntRange { .. } => {}
        }
        Ok(())
    }

    fn lower_struct_init(
        &mut self,
        name: &mut String,
        type_args: &mut Vec<Type>,
        fields: &mut Vec<(String, Expr)>,
        expected: Option<&Type>,
        env: &mut LocalEnv,
    ) -> Result<Type, LowerErr> {
        let key = explicit_global(name).to_string();
        let Some(template) = self.struct_templates.get(&key).cloned() else {
            // Struct inconnue ou जाति : baisser les champs et laisser TypeChecker signaler.
            for (_, e) in fields {
                self.lower_expr(e, None, env)?;
            }
            return Ok(Type::Custom(key));
        };
        if template.type_params.is_empty() {
            if !type_args.is_empty() {
                return Err(LowerErr::Diag(Diag::error(format!(
                    "Erreur de typage : la structure '{}' n'est pas générique",
                    template.name
                ))));
            }
            let c_struct = self.concrete_structs.get(&key).cloned();
            for (fname, fexpr) in fields {
                let f_expected = c_struct
                    .as_ref()
                    .and_then(|s| s.fields.iter().find(|f| &f.name == fname))
                    .map(|f| f.ty.clone());
                self.lower_expr(fexpr, f_expected.as_ref(), env)?;
            }
            return Ok(Type::Custom(key));
        }

        let empty = HashMap::new();
        let concrete_args = if !type_args.is_empty() {
            if type_args.len() != template.type_params.len() {
                return Err(LowerErr::Diag(Diag::error(format!(
                    "Erreur de typage : la structure générique '{}' attend {} argument(s) de type, {} reçu(s)",
                    template.name,
                    template.type_params.len(),
                    type_args.len()
                ))));
            }
            type_args
                .iter()
                .map(|t| self.instantiate_type(t, &empty))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            let mut bindings: HashMap<String, (Type, bool)> = HashMap::new();
            let mut deferred: Vec<(usize, Diag)> = Vec::new();
            for (i, (fname, fexpr)) in fields.iter_mut().enumerate() {
                let Some(f_pat) = template
                    .fields
                    .iter()
                    .find(|f| &f.name == fname)
                    .map(|f| f.ty.clone())
                else {
                    self.lower_expr(fexpr, None, env)?;
                    continue;
                };
                let partial = self.partial_subst(&f_pat, &bindings);
                let partial_concrete = if ty_has_generic(&partial) {
                    None
                } else {
                    Some(partial)
                };
                let mut probe = fexpr.clone();
                match self.lower_expr(&mut probe, partial_concrete.as_ref(), env) {
                    Ok(actual_ty) => {
                        let is_lit = is_untyped_literal(fexpr);
                        *fexpr = probe;
                        self.unify_type(&f_pat, &actual_ty, is_lit, &mut bindings);
                    }
                    Err(LowerErr::NeedsType(d)) if ty_has_generic(&f_pat) => {
                        deferred.push((i, d));
                    }
                    Err(e) => return Err(e),
                }
            }
            if let Some(exp) = expected {
                let pat = Type::Generic {
                    name: key.clone(),
                    args: template
                        .type_params
                        .iter()
                        .cloned()
                        .map(Type::TypeParam)
                        .collect(),
                };
                self.unify_type(&pat, exp, false, &mut bindings);
            }
            let mut resolved = Vec::with_capacity(template.type_params.len());
            for tp in &template.type_params {
                match bindings.get(tp) {
                    Some((t, _)) => resolved.push(t.clone()),
                    None => {
                        let msg = if let Some((_, d)) = deferred.first() {
                            d.message.clone()
                        } else {
                            format!(
                                "Erreur de typage : impossible de déduire le paramètre de type '{}' pour '{}' ; précisez-le (ex. {}<...> {{ ... }})",
                                tp, template.name, template.name
                            )
                        };
                        return Err(LowerErr::NeedsType(Diag::error(msg)));
                    }
                }
            }
            let spec_ty = self.specialize_named_type(&key, &resolved)?;
            let Type::Custom(spec_qname) = &spec_ty else {
                unreachable!();
            };
            let c_struct = self.concrete_structs[spec_qname].clone();
            for (i, _) in deferred {
                let (fname, fexpr) = &mut fields[i];
                let f_ty = c_struct
                    .fields
                    .iter()
                    .find(|f| &f.name == fname)
                    .map(|f| f.ty.clone());
                self.lower_expr(fexpr, f_ty.as_ref(), env)?;
            }
            *name = spec_qname.clone();
            type_args.clear();
            return Ok(spec_ty);
        };

        let spec_ty = self.specialize_named_type(&key, &concrete_args)?;
        let Type::Custom(spec_qname) = &spec_ty else {
            unreachable!();
        };
        let c_struct = self.concrete_structs[spec_qname].clone();
        for (fname, fexpr) in fields {
            let f_expected = c_struct
                .fields
                .iter()
                .find(|f| &f.name == fname)
                .map(|f| f.ty.clone());
            self.lower_expr(fexpr, f_expected.as_ref(), env)?;
        }
        *name = spec_qname.clone();
        type_args.clear();
        Ok(spec_ty)
    }

    fn lower_enum_variant(
        &mut self,
        enum_name: &mut String,
        type_args: &mut Vec<Type>,
        variant: &str,
        payload: &mut Option<Box<Expr>>,
        expected: Option<&Type>,
        env: &mut LocalEnv,
    ) -> Result<Type, LowerErr> {
        let key = explicit_global(enum_name).to_string();
        let Some(template) = self.enum_templates.get(&key).cloned() else {
            if let Some(p) = payload {
                self.lower_expr(p, None, env)?;
            }
            return Ok(Type::Custom(key));
        };
        if template.type_params.is_empty() {
            if !type_args.is_empty() {
                return Err(LowerErr::Diag(Diag::error(format!(
                    "Erreur de typage : la जाति '{}' n'est pas générique",
                    template.name
                ))));
            }
            if let Some(p) = payload {
                let expected_p = self
                    .concrete_enums
                    .get(&key)
                    .and_then(|e| e.variants.iter().find(|v| v.name == variant))
                    .and_then(|v| v.payload_ty.clone());
                self.lower_expr(p, expected_p.as_ref(), env)?;
            }
            return Ok(Type::Custom(key));
        }

        let empty = HashMap::new();
        let concrete_args = if !type_args.is_empty() {
            if type_args.len() != template.type_params.len() {
                return Err(LowerErr::Diag(Diag::error(format!(
                    "Erreur de typage : la जाति générique '{}' attend {} argument(s) de type, {} reçu(s)",
                    template.name,
                    template.type_params.len(),
                    type_args.len()
                ))));
            }
            type_args
                .iter()
                .map(|t| self.instantiate_type(t, &empty))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            let mut bindings: HashMap<String, (Type, bool)> = HashMap::new();
            let variant_pat = template
                .variants
                .iter()
                .find(|v| v.name == variant)
                .and_then(|v| v.payload_ty.clone());
            let mut deferred_payload = false;
            if let Some(p) = payload {
                if let Some(v_pat) = &variant_pat {
                    let mut probe = (**p).clone();
                    match self.lower_expr(&mut probe, None, env) {
                        Ok(actual) => {
                            let is_lit = is_untyped_literal(p);
                            **p = probe;
                            self.unify_type(v_pat, &actual, is_lit, &mut bindings);
                        }
                        Err(LowerErr::NeedsType(_)) => deferred_payload = true,
                        Err(e) => return Err(e),
                    }
                } else {
                    self.lower_expr(p, None, env)?;
                }
            }
            if let Some(exp) = expected {
                let pat = Type::Generic {
                    name: key.clone(),
                    args: template
                        .type_params
                        .iter()
                        .cloned()
                        .map(Type::TypeParam)
                        .collect(),
                };
                self.unify_type(&pat, exp, false, &mut bindings);
            }
            let mut resolved = Vec::with_capacity(template.type_params.len());
            for tp in &template.type_params {
                match bindings.get(tp) {
                    Some((t, _)) => resolved.push(t.clone()),
                    None => {
                        return Err(LowerErr::NeedsType(Diag::error(format!(
                            "Erreur de typage : impossible de déduire l'argument de type '{}' pour '{}::{}' ; précisez-le (ex. {}<...>::{}) ou annotez le type attendu",
                            tp, template.name, variant, template.name, variant
                        ))));
                    }
                }
            }
            let spec_ty = self.specialize_named_type(&key, &resolved)?;
            let Type::Custom(spec_qname) = &spec_ty else {
                unreachable!();
            };
            if deferred_payload && let Some(p) = payload {
                let expected_p = self.concrete_enums[spec_qname]
                    .variants
                    .iter()
                    .find(|v| v.name == variant)
                    .and_then(|v| v.payload_ty.clone());
                self.lower_expr(p, expected_p.as_ref(), env)?;
            }
            *enum_name = spec_qname.clone();
            type_args.clear();
            return Ok(spec_ty);
        };

        let spec_ty = self.specialize_named_type(&key, &concrete_args)?;
        let Type::Custom(spec_qname) = &spec_ty else {
            unreachable!();
        };
        if let Some(p) = payload {
            let expected_p = self.concrete_enums[spec_qname]
                .variants
                .iter()
                .find(|v| v.name == variant)
                .and_then(|v| v.payload_ty.clone());
            self.lower_expr(p, expected_p.as_ref(), env)?;
        }
        *enum_name = spec_qname.clone();
        type_args.clear();
        Ok(spec_ty)
    }

    fn lower_call(
        &mut self,
        func: &mut String,
        type_args: &mut Vec<Type>,
        args: &mut [Expr],
        expected: Option<&Type>,
        env: &mut LocalEnv,
    ) -> Result<Type, LowerErr> {
        if let Some((b, canonical)) = lookup_builtin(explicit_global(func)) {
            // Files typées (P2 vague 29) : new explicite par type_args,
            // send/recv spécialisés sur le canal.
            if matches!(
                b,
                Builtin::QueueNew
                    | Builtin::QueueSend
                    | Builtin::QueueRecv
                    | Builtin::QueueTryRecv
                    | Builtin::QueueClose
                    | Builtin::QueueLen
                    | Builtin::QueueCapacity
            ) {
                // La monomorphisation précède le typeur : une arité fautive
                // (`queue_new<T>()`, `queue_send(q)`) reçoit son diagnostic
                // de celui-ci (`check_queue_call`). Ici, on abaisse les
                // arguments sans rien supposer de leur nombre — jamais un
                // index hors bornes.
                let want = match b {
                    Builtin::QueueNew
                    | Builtin::QueueClose
                    | Builtin::QueueLen
                    | Builtin::QueueCapacity => 1,
                    _ => 2,
                };
                if args.len() != want {
                    for a in args.iter_mut() {
                        self.lower_expr(a, None, env)?;
                    }
                    return Ok(Type::Shunyam);
                }
                let mut queue_elem = |env: &mut LocalEnv| -> Result<Type, LowerErr> {
                    let qt = deref_type(&self.lower_expr(&mut args[0], None, env)?);
                    match qt {
                        Type::Queue(e) => Ok(*e),
                        other => Err(LowerErr::Diag(Diag::error(format!(
                            "Erreur de typage : '{canonical}' attend une file typée नाडी[T], trouvé '{other}'"
                        )))),
                    }
                };
                return Ok(match b {
                    Builtin::QueueNew => {
                        if type_args.len() != 1 {
                            return Err(LowerErr::Diag(Diag::error(format!(
                                "Erreur de typage : '{canonical}' exige un type explicite : {canonical}<T>(capacité)"
                            ))));
                        }
                        self.lower_expr(&mut args[0], None, env)?;
                        Type::Queue(Box::new(type_args[0].clone()))
                    }
                    Builtin::QueueSend => {
                        let elem = queue_elem(env)?;
                        self.lower_expr(&mut args[1], Some(&elem), env)?;
                        Type::Shunyam
                    }
                    Builtin::QueueRecv => {
                        let elem = queue_elem(env)?;
                        self.lower_expr(&mut args[1], Some(&elem), env)?;
                        elem
                    }
                    Builtin::QueueTryRecv => {
                        let elem = queue_elem(env)?;
                        self.lower_expr(&mut args[1], Some(&elem), env)?;
                        Type::Tuple(vec![elem, Type::Satyam])
                    }
                    Builtin::QueueClose => {
                        queue_elem(env)?;
                        Type::Shunyam
                    }
                    _ => {
                        queue_elem(env)?;
                        Type::Int(IntKind::I64)
                    }
                });
            }
            if !type_args.is_empty() {
                return Err(LowerErr::Diag(Diag::error(format!(
                    "Erreur de typage : la fonction intégrée '{}' n'accepte pas de paramètres de type",
                    canonical
                ))));
            }
            let sig = builtin_sig(b);
            let mut arg_tys = Vec::with_capacity(args.len());
            for a in args.iter_mut() {
                arg_tys.push(self.lower_expr(a, None, env)?);
            }
            return Ok(match sig.ret {
                RetSpec::Ty(t) => t,
                RetSpec::SwapNumeric => match arg_tys.first() {
                    Some(t) if t.is_integer() => Type::Float(FloatKind::F64),
                    _ => Type::Int(IntKind::I64),
                },
            });
        }

        let key = explicit_global(func).to_string();
        let Some(template) = self.fn_templates.get(&key).cloned() else {
            for a in args {
                self.lower_expr(a, None, env)?;
            }
            return Ok(Type::Shunyam);
        };

        if template.type_params.is_empty() {
            if !type_args.is_empty() {
                return Err(LowerErr::Diag(Diag::error(format!(
                    "Erreur de typage : la fonction '{}' n'est pas générique",
                    template.name
                ))));
            }
            let c_sig = self.concrete_fns.get(&key).cloned().unwrap_or(template);
            for (i, a) in args.iter_mut().enumerate() {
                let param_ty = c_sig.params.get(i).map(|p| p.ty.clone());
                self.lower_expr(a, param_ty.as_ref(), env)?;
            }
            return Ok(c_sig.return_type);
        }

        let empty = HashMap::new();
        let concrete_args = if !type_args.is_empty() {
            type_args
                .iter()
                .map(|t| self.instantiate_type(t, &empty))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            self.deduce_callable_type_args(
                &template.name,
                &template.type_params,
                &template.params,
                &template.return_type,
                args,
                expected,
                &empty,
                env,
            )?
        };

        let (spec_key, ret_ty) = self.specialize_fn(&key, &concrete_args)?;
        let c_fn = self.concrete_fns.get(&spec_key).cloned();
        let subst: HashMap<String, Type> = template
            .type_params
            .iter()
            .cloned()
            .zip(concrete_args)
            .collect();
        for (i, a) in args.iter_mut().enumerate() {
            let p_ty = c_fn
                .as_ref()
                .and_then(|f| f.params.get(i))
                .map(|p| p.ty.clone())
                .or_else(|| {
                    template
                        .params
                        .get(i)
                        .and_then(|p| self.instantiate_type(&p.ty, &subst).ok())
                });
            // Si explicit type_args était fourni, les args n'ont pas encore été baissés.
            if !type_args.is_empty() {
                self.lower_expr(a, p_ty.as_ref(), env)?;
            }
        }
        *func = spec_key;
        type_args.clear();
        Ok(ret_ty)
    }

    fn lower_method_call(
        &mut self,
        object: &mut Expr,
        method: &mut String,
        type_args: &mut Vec<Type>,
        args: &mut [Expr],
        expected: Option<&Type>,
        env: &mut LocalEnv,
    ) -> Result<Type, LowerErr> {
        let obj_ty = deref_type(&self.lower_expr(object, None, env)?);
        match &obj_ty {
            Type::Shreni(elem_ty)
            | Type::FrozenArray(elem_ty)
            | Type::DynBoundedArray(elem_ty)
            | Type::VarintArray(elem_ty)
            | Type::GrowShrinkArray(elem_ty) => {
                if !type_args.is_empty() {
                    return Err(LowerErr::Diag(Diag::error(format!(
                        "Erreur de typage : la méthode '{}' sur श्रेणी n'accepte pas de paramètres de type",
                        method
                    ))));
                }
                if is_len_method(method) {
                    return Ok(Type::Int(IntKind::I64));
                }
                if is_push_method(method) {
                    if let Some(a) = args.first_mut() {
                        self.lower_expr(a, Some(elem_ty), env)?;
                    }
                    return Ok(obj_ty.clone());
                }
                for a in args {
                    self.lower_expr(a, None, env)?;
                }
                Ok(Type::Shunyam)
            }
            Type::FixedArray(_, _) | Type::Slice(_) => {
                if !type_args.is_empty() {
                    return Err(LowerErr::Diag(Diag::error(format!(
                        "Erreur de typage : la méthode '{}' n'accepte pas de paramètres de type",
                        method
                    ))));
                }
                for a in args {
                    self.lower_expr(a, None, env)?;
                }
                Ok(if is_len_method(method) {
                    Type::Int(IntKind::I64)
                } else {
                    Type::Shunyam
                })
            }
            Type::Custom(owner_key) => {
                let owner_key = explicit_global(owner_key).to_string();
                let (template_owner, owner_args) = self
                    .specialized_origin
                    .get(&owner_key)
                    .cloned()
                    .unwrap_or_else(|| (owner_key.clone(), Vec::new()));

                let found = self.impl_templates.get(&template_owner).and_then(|ibs| {
                    ibs.iter().find_map(|ib| {
                        ib.methods
                            .iter()
                            .find(|m| &m.name == method)
                            .map(|m| (ib.clone(), m.clone()))
                    })
                });

                let Some((ib, m_tmpl)) = found else {
                    for a in args {
                        self.lower_expr(a, None, env)?;
                    }
                    return Ok(Type::Shunyam);
                };

                if owner_args.is_empty() && m_tmpl.type_params.is_empty() {
                    if !type_args.is_empty() {
                        return Err(LowerErr::Diag(Diag::error(format!(
                            "Erreur de typage : la méthode '{}' n'est pas générique",
                            method
                        ))));
                    }
                    let c_m = self
                        .concrete_methods
                        .get(&(owner_key.clone(), method.clone()))
                        .cloned();
                    for (i, a) in args.iter_mut().enumerate() {
                        let p_ty = c_m
                            .as_ref()
                            .and_then(|m| m.params.get(i))
                            .map(|p| p.ty.clone());
                        self.lower_expr(a, p_ty.as_ref(), env)?;
                    }
                    return Ok(c_m.map(|m| m.return_type).unwrap_or(Type::Shunyam));
                }

                let owner_subst: HashMap<String, Type> = ib
                    .type_params
                    .iter()
                    .cloned()
                    .zip(owner_args.iter().cloned())
                    .collect();
                let empty = HashMap::new();
                let method_args = if !type_args.is_empty() {
                    type_args
                        .iter()
                        .map(|t| self.instantiate_type(t, &empty))
                        .collect::<Result<Vec<_>, _>>()?
                } else if m_tmpl.type_params.is_empty() {
                    Vec::new()
                } else {
                    self.deduce_callable_type_args(
                        &m_tmpl.name,
                        &m_tmpl.type_params,
                        &m_tmpl.params,
                        &m_tmpl.return_type,
                        args,
                        expected,
                        &owner_subst,
                        env,
                    )?
                };

                let (spec_method_name, ret_ty) =
                    self.specialize_method(&owner_key, &ib, &m_tmpl, &owner_args, &method_args)?;
                if !type_args.is_empty() || m_tmpl.type_params.is_empty() {
                    let c_m = self
                        .concrete_methods
                        .get(&(owner_key, spec_method_name.clone()))
                        .cloned();
                    for (i, a) in args.iter_mut().enumerate() {
                        let p_ty = c_m
                            .as_ref()
                            .and_then(|m| m.params.get(i))
                            .map(|p| p.ty.clone());
                        self.lower_expr(a, p_ty.as_ref(), env)?;
                    }
                }
                *method = spec_method_name;
                type_args.clear();
                Ok(ret_ty)
            }
            _ => {
                for a in args {
                    self.lower_expr(a, None, env)?;
                }
                Ok(Type::Shunyam)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn deduce_callable_type_args(
        &mut self,
        fn_name: &str,
        type_params: &[String],
        params: &[Param],
        return_type: &Type,
        args: &mut [Expr],
        expected: Option<&Type>,
        base_subst: &HashMap<String, Type>,
        env: &mut LocalEnv,
    ) -> Result<Vec<Type>, LowerErr> {
        if args.len() != params.len() {
            return Err(LowerErr::Diag(Diag::error(format!(
                "Nombre d'arguments incorrect pour l'appel à '{}' : attendu {}, trouvé {}",
                fn_name,
                params.len(),
                args.len()
            ))));
        }

        let mut bindings: HashMap<String, (Type, bool)> = base_subst
            .iter()
            .map(|(k, v)| (k.clone(), (v.clone(), false)))
            .collect();

        let mut deferred: Vec<(usize, Diag)> = Vec::new();
        for (i, (a, p)) in args.iter_mut().zip(params.iter()).enumerate() {
            let partial = self.partial_subst(&p.ty, &bindings);
            if !ty_has_generic(&partial) {
                let concrete_p = self.instantiate_type(&partial, &HashMap::new())?;
                let actual = self.lower_expr(a, Some(&concrete_p), env)?;
                let is_lit = is_untyped_literal(a);
                self.unify_type(&p.ty, &actual, is_lit, &mut bindings);
            } else {
                let mut probe = a.clone();
                match self.lower_expr(&mut probe, None, env) {
                    Ok(actual) => {
                        let is_lit = is_untyped_literal(a);
                        *a = probe;
                        self.unify_type(&p.ty, &actual, is_lit, &mut bindings);
                    }
                    Err(LowerErr::NeedsType(d)) => {
                        deferred.push((i, d));
                    }
                    Err(e) => return Err(e),
                }
            }
        }

        if let Some(exp) = expected {
            self.unify_type(return_type, exp, false, &mut bindings);
        }

        let mut out = Vec::with_capacity(type_params.len());
        for tp in type_params {
            match bindings.get(tp) {
                Some((t, _)) => out.push(t.clone()),
                None => {
                    let msg = if let Some((_, d)) = deferred.first() {
                        d.message.clone()
                    } else {
                        format!(
                            "Erreur de typage : impossible de déduire le paramètre de type '{}' pour l'appel à '{}' ; précisez les types avec {}<...>(...)",
                            tp, fn_name, fn_name
                        )
                    };
                    return Err(LowerErr::NeedsType(Diag::error(msg)));
                }
            }
        }

        let full_subst: HashMap<String, Type> = base_subst
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .chain(type_params.iter().cloned().zip(out.iter().cloned()))
            .collect();
        for (i, _) in deferred {
            let p_ty = self.instantiate_type(&params[i].ty, &full_subst)?;
            self.lower_expr(&mut args[i], Some(&p_ty), env)?;
        }

        Ok(out)
    }

    fn partial_subst(&self, ty: &Type, bindings: &HashMap<String, (Type, bool)>) -> Type {
        match ty {
            Type::TypeParam(n) => bindings
                .get(n)
                .map(|(t, _)| t.clone())
                .unwrap_or_else(|| Type::TypeParam(n.clone())),
            Type::Generic { name, args } => Type::Generic {
                name: name.clone(),
                args: args
                    .iter()
                    .map(|a| self.partial_subst(a, bindings))
                    .collect(),
            },
            Type::Shreni(e) => Type::Shreni(Box::new(self.partial_subst(e, bindings))),
            Type::FixedArray(e, k) => {
                Type::FixedArray(Box::new(self.partial_subst(e, bindings)), *k)
            }
            Type::BoundedArray(e, k) => {
                Type::BoundedArray(Box::new(self.partial_subst(e, bindings)), *k)
            }
            Type::FrozenArray(e) => Type::FrozenArray(Box::new(self.partial_subst(e, bindings))),
            Type::DynBoundedArray(e) => {
                Type::DynBoundedArray(Box::new(self.partial_subst(e, bindings)))
            }
            Type::VarintArray(e) => Type::VarintArray(Box::new(self.partial_subst(e, bindings))),
            Type::GrowShrinkArray(e) => {
                Type::GrowShrinkArray(Box::new(self.partial_subst(e, bindings)))
            }
            Type::Queue(e) => Type::Queue(Box::new(self.partial_subst(e, bindings))),
            Type::Pratijna(e) => Type::Pratijna(Box::new(self.partial_subst(e, bindings))),
            Type::Slice(e) => Type::Slice(Box::new(self.partial_subst(e, bindings))),
            Type::Ref {
                pointee,
                is_const,
                optional,
            } => Type::Ref {
                pointee: Box::new(self.partial_subst(pointee, bindings)),
                is_const: *is_const,
                optional: *optional,
            },
            Type::RelRef {
                pointee,
                bits,
                signed,
                pool,
                is_const,
            } => Type::RelRef {
                pointee: Box::new(self.partial_subst(pointee, bindings)),
                bits: *bits,
                signed: *signed,
                pool: pool.clone(),
                is_const: *is_const,
            },
            Type::Index { container, base } => Type::Index {
                container: container.clone(),
                base: Box::new(self.partial_subst(base, bindings)),
            },
            Type::Vidhi { params, ret } => Type::Vidhi {
                params: params
                    .iter()
                    .map(|t| self.partial_subst(t, bindings))
                    .collect(),
                ret: Box::new(self.partial_subst(ret, bindings)),
            },
            Type::Tuple(ts) => {
                Type::Tuple(ts.iter().map(|t| self.partial_subst(t, bindings)).collect())
            }
            other => other.clone(),
        }
    }

    fn unify_type(
        &self,
        pattern: &Type,
        actual: &Type,
        is_lit: bool,
        bindings: &mut HashMap<String, (Type, bool)>,
    ) {
        if let Type::TypeParam(tp) = pattern {
            match bindings.get(tp) {
                None => {
                    bindings.insert(tp.clone(), (actual.clone(), is_lit));
                }
                Some((_, true)) if !is_lit => {
                    bindings.insert(tp.clone(), (actual.clone(), false));
                }
                _ => {}
            }
            return;
        }
        // Déréférencement transparent quand le motif n'attend pas une référence
        // (une référence relative attend, elle, une prise de référence
        // ordinaire : le pointé s'y déduit).
        if !matches!(pattern, Type::Ref { .. } | Type::RelRef { .. })
            && let Type::Ref { pointee, .. } = actual
        {
            self.unify_type(pattern, pointee, is_lit, bindings);
            return;
        }
        // De même pour un type d'index, vu comme sa base entière.
        if !matches!(pattern, Type::Index { .. })
            && let Type::Index { base, .. } = actual
        {
            self.unify_type(pattern, base, is_lit, bindings);
            return;
        }
        match (pattern, actual) {
            (
                Type::Shreni(p)
                | Type::FrozenArray(p)
                | Type::DynBoundedArray(p)
                | Type::VarintArray(p)
                | Type::GrowShrinkArray(p),
                Type::Shreni(a)
                | Type::FrozenArray(a)
                | Type::DynBoundedArray(a)
                | Type::VarintArray(a)
                | Type::GrowShrinkArray(a)
                | Type::Slice(a)
                | Type::FixedArray(a, _)
                | Type::BoundedArray(a, _),
            )
            | (
                Type::Slice(p),
                Type::Slice(a)
                | Type::Shreni(a)
                | Type::FrozenArray(a)
                | Type::DynBoundedArray(a)
                | Type::VarintArray(a)
                | Type::GrowShrinkArray(a)
                | Type::FixedArray(a, _)
                | Type::BoundedArray(a, _),
            ) => self.unify_type(p, a, is_lit, bindings),
            (Type::Queue(p), Type::Queue(a)) => self.unify_type(p, a, is_lit, bindings),
            (Type::Pratijna(p), Type::Pratijna(a)) => self.unify_type(p, a, is_lit, bindings),
            (Type::FixedArray(p, k1), Type::FixedArray(a, k2)) if k1 == k2 => {
                self.unify_type(p, a, is_lit, bindings)
            }
            (Type::Ref { pointee: p, .. }, Type::Ref { pointee: a, .. }) => {
                self.unify_type(p, a, is_lit, bindings)
            }
            (Type::RelRef { pointee: p, .. }, Type::RelRef { pointee: a, .. }) => {
                self.unify_type(p, a, is_lit, bindings)
            }
            // Un champ référence relative s'initialise depuis une prise de
            // référence ordinaire (`r: &pool[1]`) : le pointé se déduit.
            (Type::RelRef { pointee: p, .. }, Type::Ref { pointee: a, .. }) => {
                self.unify_type(p, a, is_lit, bindings)
            }
            (Type::Index { base: p, .. }, a) => self.unify_type(p, a, is_lit, bindings),
            (
                Type::Vidhi {
                    params: ps,
                    ret: pr,
                },
                Type::Vidhi {
                    params: as_,
                    ret: ar,
                },
            ) if ps.len() == as_.len() => {
                for (p, a) in ps.iter().zip(as_.iter()) {
                    self.unify_type(p, a, is_lit, bindings);
                }
                self.unify_type(pr, ar, is_lit, bindings);
            }
            (Type::Tuple(ps), Type::Tuple(as_)) if ps.len() == as_.len() => {
                for (p, a) in ps.iter().zip(as_.iter()) {
                    self.unify_type(p, a, is_lit, bindings);
                }
            }
            (
                Type::Generic {
                    name: pn,
                    args: pargs,
                },
                Type::Generic {
                    name: an,
                    args: aargs,
                },
            ) if explicit_global(pn) == explicit_global(an) && pargs.len() == aargs.len() => {
                for (p, a) in pargs.iter().zip(aargs.iter()) {
                    self.unify_type(p, a, is_lit, bindings);
                }
            }
            (
                Type::Generic {
                    name: pn,
                    args: pargs,
                },
                Type::Custom(an),
            ) => {
                if let Some((orig_key, orig_args)) =
                    self.specialized_origin.get(explicit_global(an))
                    && orig_key == explicit_global(pn)
                    && pargs.len() == orig_args.len()
                {
                    for (p, a) in pargs.iter().zip(orig_args.iter()) {
                        self.unify_type(p, a, is_lit, bindings);
                    }
                }
            }
            _ => {}
        }
    }

    fn struct_field_ty(&self, obj_ty: &Type, field: &str) -> Option<Type> {
        let Type::Custom(name) = obj_ty else {
            return None;
        };
        let s = self.concrete_structs.get(explicit_global(name))?;
        s.fields
            .iter()
            .find(|f| f.name == field)
            .map(|f| f.ty.clone())
    }

    fn place_is_const_approx(&self, place: &Expr, env: &LocalEnv) -> bool {
        match place.kind() {
            ExprKind::Variable(v) => env.get(v).is_some_and(|info| {
                !info.mutable
                    && !matches!(
                        info.ty,
                        Type::Custom(_)
                            | Type::Generic { .. }
                            | Type::FixedArray(_, _)
                            | Type::Shreni(_)
                            | Type::Tuple(_)
                            | Type::Shunyam
                    )
            }),
            ExprKind::FieldAccess { object, .. } => {
                matches!(
                    self.approx_expr_ty(object, env),
                    Some(Type::Ref { is_const: true, .. })
                )
            }
            ExprKind::IndexAccess { array, .. } => {
                matches!(
                    self.approx_expr_ty(array, env),
                    Some(Type::Ref { is_const: true, .. })
                )
            }
            _ => false,
        }
    }

    fn approx_expr_ty(&self, expr: &Expr, env: &LocalEnv) -> Option<Type> {
        match expr.kind() {
            ExprKind::Variable(v) => env.get(v).map(|i| i.ty.clone()),
            ExprKind::Idam => env.get(IDAM).map(|i| i.ty.clone()),
            ExprKind::FieldAccess { object, field } => {
                let ot = deref_type(&self.approx_expr_ty(object, env)?);
                self.struct_field_ty(&ot, field)
            }
            ExprKind::IndexAccess { array, .. } => {
                let at = deref_type(&self.approx_expr_ty(array, env)?);
                elem_type_of(&at)
            }
            _ => None,
        }
    }
}

fn deref_type(ty: &Type) -> Type {
    match ty {
        Type::Ref { pointee, .. } => (**pointee).clone(),
        other => other.clone(),
    }
}

fn elem_type_of(ty: &Type) -> Option<Type> {
    match ty {
        Type::Shreni(e)
        | Type::FixedArray(e, _)
        | Type::BoundedArray(e, _)
        | Type::FrozenArray(e)
        | Type::DynBoundedArray(e)
        | Type::VarintArray(e)
        | Type::GrowShrinkArray(e)
        | Type::Slice(e) => Some((**e).clone()),
        _ => None,
    }
}

fn is_untyped_literal(expr: &Expr) -> bool {
    if crate::ty::int_const(expr).is_some() || crate::ty::is_float_literal(expr) {
        return true;
    }
    match expr.kind() {
        ExprKind::ArrayLit(xs) => xs.is_empty() || xs.iter().all(is_untyped_literal),
        _ => false,
    }
}

fn iterate_int_type_inferred(start: &Expr, start_ty: &Type, end: &Expr, end_ty: &Type) -> Type {
    if !start_ty.is_integer() || !end_ty.is_integer() {
        return Type::Int(IntKind::I64);
    }
    let s_lit = crate::ty::int_const(start).is_some();
    let e_lit = crate::ty::int_const(end).is_some();
    match (s_lit, e_lit) {
        (true, true) => Type::Int(IntKind::I64),
        (true, false) => end_ty.clone(),
        (false, true) => start_ty.clone(),
        (false, false) => {
            if start_ty == end_ty || crate::ty::is_implicit(end_ty, start_ty) {
                start_ty.clone()
            } else if crate::ty::is_implicit(start_ty, end_ty) {
                end_ty.clone()
            } else {
                start_ty.clone()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn parse_and_resolve(src: &str) -> Result<Program, String> {
        crate::diag::reset();
        let tokens = Lexer::new(src).tokenize().map_err(|d| d.to_string())?;
        // `parse_program` résout déjà les noms — une seule fois.
        Parser::new(tokens)
            .parse_program()
            .map_err(|d| d.to_string())
    }

    fn mono_ok(src: &str) -> Program {
        let prog = parse_and_resolve(src).expect("parse/resolve ok");
        let conc = monomorphize(&prog).expect("monomorphize ok");
        assert!(
            !has_generics(&conc),
            "des génériques subsistent après monomorphisation"
        );
        conc
    }

    #[test]
    fn test_lambda_lifting_avoids_source_function_collision() {
        // Revue du 21/12 (m3) : `agni_lambda_0` est un identifiant latin
        // légal ; l'élévation d'une lambda doit choisir un nom libre.
        let conc = mono_ok(
            "karyam agni_lambda_0(x: purnanka) -> purnanka { pratigaccha x + 1 ; }\
             karyam mukhyam() -> purnanka {\
                 mana f = (x: purnanka) => x * 2 ;\
                 pratigaccha f(5) + agni_lambda_0(1) ;\
             }",
        );
        let names: Vec<&str> = conc.functions.iter().map(|f| f.name.as_str()).collect();
        assert!(
            names.iter().any(|n| *n == "agni_lambda_0"),
            "la fonction source doit rester : {:?}",
            names
        );
        let lifted = names
            .iter()
            .filter(|n| n.starts_with("agni_lambda"))
            .count();
        assert_eq!(
            lifted, 2,
            "la lambda élevée doit avoir un autre nom : {:?}",
            names
        );
    }

    fn mono_err(src: &str) -> String {
        let prog = parse_and_resolve(src).expect("parse/resolve ok");
        monomorphize(&prog)
            .expect_err("devait échouer à la monomorphisation")
            .to_string()
    }

    #[test]
    fn test_monomorph_explicit_inferred_and_generic_containers() {
        let src = r#"
        rupam Box<T> { val: T }
        jati Maybe<T> { Just(T), Nothing }
        sadhayati Box<T> {
            karyam get() -> T { pratigaccha idam.val; }
        }
        karyam id<T>(x: T) -> T { pratigaccha x; }
        karyam mukhyam() -> purnanka {
            mana a = id<purnanka>(41);
            mana b = id("agni");
            mana bx = Box { val: a };
            mana m: Maybe<purnanka> = Maybe::Nothing;
            mana m2 = Maybe::Just(bx.get());
            pratigaccha a;
        }
        "#;
        let conc = mono_ok(src);
        let fn_names: Vec<&str> = conc.functions.iter().map(|f| f.name.as_str()).collect();
        assert!(fn_names.contains(&"id<i64>"), "{fn_names:?}");
        assert!(fn_names.contains(&"id<u8[:]>"), "{fn_names:?}");
        assert!(
            conc.structs.iter().any(|s| s.name == "Box<i64>"),
            "struct Box<i64> attendu"
        );
        assert!(
            conc.enums.iter().any(|e| e.name == "Maybe<i64>"),
            "enum Maybe<i64> attendu"
        );
    }

    #[test]
    fn test_monomorph_arg_swap_recursion_terminates() {
        let src = r#"
        karyam ping<A, B>(n: purnanka, a: A, b: B) -> purnanka {
            yadi (n <= 0) { pratigaccha 1; }
            pratigaccha ping(n - 1, b, a);
        }
        karyam mukhyam() -> purnanka {
            pratigaccha ping(3, 10, "hi");
        }
        "#;
        let conc = mono_ok(src);
        let fn_names: Vec<&str> = conc.functions.iter().map(|f| f.name.as_str()).collect();
        assert!(fn_names.contains(&"ping<i64, u8[:]>"), "{fn_names:?}");
        assert!(fn_names.contains(&"ping<u8[:], i64>"), "{fn_names:?}");
    }

    #[test]
    fn test_monomorph_array_deferral_and_literal_priority() {
        let src = r#"
        rupam Holder<T> { items: shreni[T] }
        karyam first<T>(xs: shreni[T]) -> T { pratigaccha xs[0]; }
        karyam identity(x) -> purnanka { pratigaccha x as purnanka; }
        karyam mukhyam() -> purnanka {
            mana a = first([10, 20]);
            mana b = first([1 as u8, 2]);
            mana h: Holder<u8> = Holder { items: [] };
            mana c = identity(7 as u16);
            pratigaccha a + (b as purnanka) + c;
        }
        "#;
        let conc = mono_ok(src);
        let fn_names: Vec<&str> = conc.functions.iter().map(|f| f.name.as_str()).collect();
        assert!(fn_names.contains(&"first<i64>"), "{fn_names:?}");
        assert!(fn_names.contains(&"first<u8>"), "{fn_names:?}");
        assert!(fn_names.contains(&"identity<u16>"), "{fn_names:?}");
        assert!(conc.structs.iter().any(|s| s.name == "Holder<u8>"));
    }

    #[test]
    fn test_monomorph_infinite_specialization_and_errors() {
        let inf_fn = mono_err(
            r#"
            rupam Box<T> { v: T }
            karyam rec<T>(x: T) -> purnanka {
                mana b = Box<T> { v: x };
                pratigaccha rec(b);
            }
            karyam mukhyam() -> purnanka { pratigaccha rec(1); }
            "#,
        );
        assert!(
            inf_fn.contains("infinie") || inf_fn.contains("Récursion générique"),
            "inf_fn={inf_fn}"
        );

        let inf_ty = mono_err(
            r#"
            rupam Wrap<T> { x: T }
            rupam Bad<T> { inner: Wrap<Bad<Wrap<T>>> }
            karyam mukhyam() -> purnanka {
                mana b = Bad<purnanka> { inner: Wrap { x: 0 } };
                pratigaccha 0;
            }
            "#,
        );
        assert!(
            inf_ty.contains("infinie") || inf_ty.contains("Profondeur"),
            "inf_ty={inf_ty}"
        );

        let unresolvable = mono_err(
            r#"
            jati Maybe<T> { Just(T), Nothing }
            karyam empty<T>() -> Maybe<T> { pratigaccha Maybe<T>::Nothing; }
            karyam mukhyam() -> purnanka {
                mana x = empty();
                pratigaccha 0;
            }
            "#,
        );
        assert!(
            unresolvable.contains("inférer") || unresolvable.contains("type"),
            "unresolvable={unresolvable}"
        );

        let arity = mono_err(
            r#"
            rupam Box<T> { v: T }
            karyam mukhyam() -> purnanka {
                mana b: Box<purnanka, vakya> = Box { v: 1 };
                pratigaccha 0;
            }
            "#,
        );
        assert!(arity.contains("argument(s) de type"), "arity={arity}");

        let gen_main = mono_err(
            r#"
            karyam mukhyam<T>() -> purnanka { pratigaccha 0; }
            "#,
        );
        assert!(
            gen_main.contains("ne peut pas être générique"),
            "gen_main={gen_main}"
        );
    }

    #[test]
    fn test_monomorph_inference_allows_implicit_conversions() {
        // Le type attendu d'un appel n'est qu'une indication : le langage y
        // admet les conversions implicites (élargissement, `वाक्यम्` ↔ tranche)
        // pour le résultat comme pour un argument. L'inférence ne doit pas les
        // rejeter — seul le typeur juge les incohérences réelles.
        let src = r#"
        rupam Boite<T> { contenu: T }
        sadhayati Boite<T> {
            karyam avec<U>(u: U) -> T { pratigaccha idam.contenu; }
        }
        karyam id<T>(x: T) -> T { pratigaccha x; }
        karyam affiche(n: purnanka) -> purnanka { pratigaccha n; }
        karyam paire<T>(x: T, y: T) -> purnanka { pratigaccha 0; }
        karyam au_retour() -> purnanka { pratigaccha id(5 as u8); }
        karyam methode() -> purnanka {
            mana b = Boite { contenu: 5 as u8 };
            pratigaccha b.avec(1);
        }
        karyam mukhyam() -> purnanka {
            mana a: purnanka = id(5 as u8);
            mana s: vakyam = id("hi");
            mana d: dashamsha = id(1.5 as f32);
            mana n = affiche(id(5 as u8));
            mana a32 = 1 as u32;
            mana p = paire(a32, 2 as u16);
            pratigaccha a + n + p + au_retour() + methode();
        }
        "#;
        let conc = mono_ok(src);
        let fn_names: Vec<&str> = conc.functions.iter().map(|f| f.name.as_str()).collect();
        assert!(fn_names.contains(&"id<u8>"), "{fn_names:?}");
        assert!(fn_names.contains(&"id<u8[:]>"), "{fn_names:?}");
        assert!(
            fn_names.iter().any(|n| n.starts_with("id<f32")),
            "{fn_names:?}"
        );
        assert!(fn_names.contains(&"paire<u32>"), "{fn_names:?}");

        // Un vrai conflit n'est pas tranché par l'inférence : la première
        // liaison l'emporte, et le typeur signale l'argument fautif.
        let conc = mono_ok(
            r#"
            karyam foo<T>(x: T, y: T) -> purnanka { pratigaccha 0; }
            karyam mukhyam() -> purnanka {
                mana a = 5 as u8;
                mana b = 10 as purnanka;
                pratigaccha foo(a, b);
                pratigaccha 0;
            }
            "#,
        );
        assert!(
            conc.functions.iter().any(|f| f.name == "foo<u8>"),
            "la première liaison (u8) l'emporte"
        );
    }
}
