//! Évaluation des expressions constantes des `नित्यम्` / `const`.
//!
//! Une constante est évaluée ici, une seule fois, avec les règles de typage
//! du langage ([`crate::ty`]) : le typeur en tire le type, le codegen la
//! valeur LLVM — les deux lisent le même résultat.
//!
//! Les opérations sont vérifiées. Une constante qui déborde, divise par zéro
//! ou perd une conversion vérifiée (`as`) est refusée à la compilation : rien
//! de tel ne peut dépendre d'une entrée, c'est une faute de programmation.

use crate::ast::{BinOp, ConstDef, Expr, ExprKind, Program, Type, UnOp};
use crate::diag::Diag;
use crate::resolve::{explicit_global, qname};
use crate::ty::{self, FloatKind, IntKind};
use std::cell::{Cell, RefCell};

/// Profondeur maximale d'évaluation récursive : au-delà, l'expression ou la
/// chaîne de constantes est refusée plutôt que de faire exploser la pile du
/// compilateur (une chaîne plate de 3 000 constantes ou de 5 000 termes
/// `1 + 1 + …` provoquait un débordement brutal).
const MAX_EVAL_DEPTH: usize = 256;

thread_local! {
    static EVAL_DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Garde de profondeur pour `eval` (décrémentée à la sortie, chemins d'erreur
/// inclus).
struct DepthGuard;

impl Drop for DepthGuard {
    fn drop(&mut self) {
        EVAL_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

/// Valeur d'une expression constante, avec son type.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    /// Entier : valeur en complément à deux sur la largeur de son type.
    Int(i128, IntKind),
    /// Flottant : valeur, type, et texte d'émission (le littéral d'origine
    /// quand il y en a un, pour écrire un `f32` sans double arrondi).
    Float {
        value: f64,
        kind: FloatKind,
        text: String,
    },
    Bool(bool),
}

impl ConstValue {
    /// Type de la constante.
    pub fn ty(&self) -> Type {
        match self {
            ConstValue::Int(_, k) => Type::Int(*k),
            ConstValue::Float { kind, .. } => Type::Float(*kind),
            ConstValue::Bool(_) => Type::Satyam,
        }
    }
}

/// Les types du programme, tels qu'une constante les interroge
/// (`मात्रा` / `विस्थापनम्`).
pub struct ConstTypes<'a> {
    /// Définitions des types personnalisés (`रूपम्` et `जाति`) par nom qualifié.
    pub custom: &'a crate::ty::CustomResolver<'a>,
}

/// Évalue les constantes du programme, dans l'ordre de déclaration : nom
/// qualifié → valeur. Une constante peut en citer une autre, de son espace ou
/// de l'espace global, déclarée avant ou après elle ; un cycle est refusé.
/// Évalue la vérité d'une condition constante (P2 vague 4, `const yadi`) :
/// littéraux, opérations constantes, constantes globales fournies et
/// `मात्रा`/`विस्थापनम्` sur des types concrets. `None` si l'expression
/// n'est pas constante à la compilation (variable ordinaire, type
/// générique non résolu, valeur flottante, erreur d'évaluation…).
pub fn eval_const_truthy(
    expr: &Expr,
    consts: &std::collections::HashMap<String, ConstValue>,
    types: &ConstTypes<'_>,
) -> Option<bool> {
    let lookup = |name: &str| {
        consts
            .get(name)
            .or_else(|| consts.get(explicit_global(name)))
            .cloned()
    };
    match eval(expr, &lookup, types) {
        Ok(ConstValue::Bool(b)) => Some(b),
        Ok(ConstValue::Int(x, _)) => Some(x != 0),
        _ => None,
    }
}

pub fn eval_program_consts(
    program: &Program,
    types: &ConstTypes<'_>,
) -> Result<Vec<(String, ConstValue)>, Diag> {
    let done = RefCell::new(Vec::with_capacity(program.consts.len()));
    for c in &program.consts {
        value_of(program, c, &done, &RefCell::new(Vec::new()), types)?;
    }
    // Rendues dans l'ordre de déclaration (une constante citée est évaluée
    // avant celle qui la cite).
    let cached = done.into_inner();
    Ok(program
        .consts
        .iter()
        .map(|c| {
            let key = qname(c.namespace.as_deref(), &c.name);
            let value = cached
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
                .expect("constante évaluée");
            (key, value)
        })
        .collect())
}

/// Valeur de la constante `c` : depuis le cache si déjà calculée, sinon
/// évaluée (et mise en cache). `path` est la chaîne des constantes en cours
/// d'évaluation.
fn value_of(
    program: &Program,
    c: &ConstDef,
    done: &RefCell<Vec<(String, ConstValue)>>,
    path: &RefCell<Vec<String>>,
    types: &ConstTypes<'_>,
) -> Result<ConstValue, Diag> {
    let key = qname(c.namespace.as_deref(), &c.name);
    if let Some((_, v)) = done.borrow().iter().find(|(k, _)| *k == key) {
        return Ok(v.clone());
    }
    if path.borrow().contains(&key) {
        path.borrow_mut().push(key);
        return Err(Diag::error(format!(
            "Erreur de typage : cycle de constantes détecté ({}) : une constante ne peut pas se définir par elle-même",
            path.borrow().join(" -> ")
        )));
    }
    if path.borrow().len() > MAX_EVAL_DEPTH {
        return Err(Diag::error(format!(
            "Erreur de typage : chaîne de constantes trop profonde (plus de {MAX_EVAL_DEPTH} constantes citées) : '{}'",
            c.name
        )));
    }
    path.borrow_mut().push(key.clone());

    // Une constante en cite une autre : évaluée à la demande, dans l'espace
    // de la constante courante puis dans l'espace global. L'échec d'une
    // constante citée est la cause première : il est restitué tel quel.
    let failure: RefCell<Option<String>> = RefCell::new(None);
    let ns = &c.namespace;
    let consts = |name: &str| -> Option<ConstValue> {
        // `::nom`, ou un nom déjà qualifié (`ns::nom`, pris tel quel depuis la
        // racine) : l'espace global seulement. Sinon l'espace de la constante
        // courante, puis l'espace global.
        let global = explicit_global(name);
        let current_ns = if name.starts_with("::") || global.contains("::") {
            None
        } else {
            Some(qname(ns.as_deref(), global))
        };
        for k in current_ns
            .as_deref()
            .into_iter()
            .chain(std::iter::once(global))
        {
            if let Some((_, v)) = done.borrow().iter().find(|(dk, _)| *dk == k) {
                return Some(v.clone());
            }
            if let Some(other) = program
                .consts
                .iter()
                .find(|o| qname(o.namespace.as_deref(), &o.name) == k)
            {
                return match value_of(program, other, done, path, types) {
                    Ok(v) => Some(v),
                    Err(e) => {
                        *failure.borrow_mut() = Some(e.message);
                        None
                    }
                };
            }
        }
        None
    };

    let _span = crate::diag::enter(c.value.span);
    let value = eval(&c.value, &consts, types).and_then(|v| match &c.ty {
        Some(t) => coerce(v, t, &c.value),
        None => Ok(v),
    });
    path.borrow_mut().pop();
    let value = match value {
        Ok(v) => v,
        Err(message) => {
            return Err(match failure.into_inner() {
                // L'erreur d'une constante citée est la cause première.
                Some(cause) => Diag::error(cause),
                None => Diag::error(format!(
                    "Erreur de typage de la constante '{}' : {message}",
                    c.name
                )),
            });
        }
    };
    done.borrow_mut().push((key, value.clone()));
    Ok(value)
}

/// Ramène une valeur au type annoté `target` : mêmes règles qu'une
/// initialisation de variable (littéral qui s'adapte, élargissement implicite).
pub fn coerce(v: ConstValue, target: &Type, expr: &Expr) -> Result<ConstValue, String> {
    let literal = ty::int_const(expr).is_some() || ty::is_float_literal(expr);
    let mismatch = || {
        format!(
            "déclarée comme '{}', mais initialisée avec une valeur de type '{}'",
            target,
            v.ty()
        )
    };
    match (target, &v) {
        (Type::Int(k), ConstValue::Int(x, vk)) => {
            if vk == k {
                return Ok(v);
            }
            if !k.fits(*x) {
                return Err(format!(
                    "Littéral {} hors limites pour le type '{}' ({})",
                    x,
                    k.name(),
                    k.range()
                ));
            }
            // Un littéral prend le type demandé ; sinon il faut un
            // élargissement implicite.
            if !literal && !ty::is_implicit(&Type::Int(*vk), target) {
                return Err(mismatch());
            }
            Ok(ConstValue::Int(*x, *k))
        }
        // Déjà du type annoté (ex. `(-A) as f32`).
        (Type::Float(k), ConstValue::Float { kind, .. }) if kind == k => Ok(v),
        // Un littéral flottant prend le type annoté : il est lu directement
        // dans la précision de ce type (pas de double arrondi), sans exiger
        // qu'il y soit représentable exactement — comme `mana a: f32 = 0.1`
        // à l'exécution. Il doit seulement y rester fini.
        (Type::Float(_), ConstValue::Float { value, text, .. }) if literal => {
            let converted = convert(v.clone(), target, false)?;
            match &converted {
                ConstValue::Float { value: single, .. } if !single.is_finite() => Err(format!(
                    "{} est hors limites pour le type '{}'",
                    text, target
                )),
                _ => Ok(converted),
            }
        }
        (Type::Float(_), ConstValue::Float { .. }) | (Type::Float(_), ConstValue::Int(..))
            if literal || ty::is_implicit(&v.ty(), target) =>
        {
            convert(v, target, true)
        }
        (Type::Satyam, ConstValue::Bool(_)) => Ok(v),
        _ => Err(mismatch()),
    }
}

/// `value` (avec son texte) au type flottant `f`.
fn float(value: f64, text: String, f: FloatKind) -> ConstValue {
    ConstValue::Float {
        // En `f32`, la valeur est celle du texte lu en simple précision.
        value: if f == FloatKind::F32 {
            f64::from(text.parse::<f32>().unwrap_or(value as f32))
        } else {
            value
        },
        kind: f,
        text,
    }
}

/// Évalue une expression constante. `consts` rend la valeur d'une autre
/// constante citée par son nom.
fn eval(
    expr: &Expr,
    consts: &dyn Fn(&str) -> Option<ConstValue>,
    types: &ConstTypes<'_>,
) -> Result<ConstValue, String> {
    let depth = EVAL_DEPTH.with(|d| {
        let n = d.get() + 1;
        d.set(n);
        n
    });
    if depth > MAX_EVAL_DEPTH {
        EVAL_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
        return Err(format!(
            "expression constante trop profonde (plus de {MAX_EVAL_DEPTH} niveaux d'imbrication)"
        ));
    }
    let _guard = DepthGuard;
    match expr.kind() {
        ExprKind::Number(v) => Ok(ConstValue::Int(i128::from(*v), IntKind::I64)),
        ExprKind::BigInt(v) => Ok(ConstValue::Int(i128::from(*v), IntKind::U64)),
        ExprKind::FloatLit { value, text } => Ok(ConstValue::Float {
            value: *value,
            kind: FloatKind::F64,
            text: text.to_string(),
        }),
        ExprKind::BoolLit(b) => Ok(ConstValue::Bool(*b)),
        ExprKind::Variable(name) => consts(name)
            .ok_or_else(|| format!("'{}' n'est pas une autre constante ({NOT_CONST})", name)),
        ExprKind::SizeOf { ty } => {
            check_known(ty, types)?;
            let (size, _) = ty::layout_size_and_align(ty, types.custom)?;
            if !IntKind::I64.fits(i128::from(size)) {
                return Err(format!(
                    "matra (sizeof) : la taille {} dépasse la plage de '{}'",
                    size,
                    IntKind::I64.name()
                ));
            }
            Ok(ConstValue::Int(size.into(), IntKind::I64))
        }
        ExprKind::OffsetOf { ty, field } => {
            let struct_name = match ty {
                Type::Custom(name) => explicit_global(name),
                other => {
                    return Err(format!(
                        "विस्थापनम् (offsetof) : structure attendue, trouvé '{}'",
                        other
                    ));
                }
            };
            let fields = match (types.custom)(struct_name) {
                Some(ty::CustomDef::Struct(fields, _)) => fields,
                _ => {
                    return Err(format!(
                        "विस्थापनम् (offsetof) : structure inconnue '{}'",
                        struct_name
                    ));
                }
            };
            let offset = ty::layout_field_offset(fields, field, types.custom).map_err(|_| {
                format!(
                    "विस्थापनम् (offsetof) : champ inconnu '{}' sur la structure '{}'",
                    field, struct_name
                )
            })?;
            if !IntKind::I64.fits(i128::from(offset)) {
                return Err(format!(
                    "विस्थापनम् (offsetof) : le décalage {} dépasse la plage de '{}'",
                    offset,
                    IntKind::I64.name()
                ));
            }
            Ok(ConstValue::Int(offset.into(), IntKind::I64))
        }
        ExprKind::Cast { expr, ty, checked } => {
            let v = eval(expr, consts, types)?;
            if !matches!(ty, Type::Int(_) | Type::Float(_) | Type::Satyam) {
                return Err(format!(
                    "un cast `as` de constante s'applique à un nombre, trouvé '{}'",
                    ty
                ));
            }
            convert(v, ty, *checked)
        }
        ExprKind::Unary { op, expr } => {
            let v = eval(expr, consts, types)?;
            match (op, &v) {
                (UnOp::Neg, ConstValue::Int(x, k)) => {
                    if !k.fits(-x) {
                        return Err(format!(
                            "débordement : -{} n'est pas représentable dans le type '{}'",
                            x,
                            k.name()
                        ));
                    }
                    Ok(ConstValue::Int(-x, *k))
                }
                (UnOp::Neg, ConstValue::Float { value, kind, text }) => Ok(ConstValue::Float {
                    value: -value,
                    kind: *kind,
                    // `-(–1.5)` doit donner `1.5`, pas `––1.5`.
                    text: text
                        .strip_prefix('-')
                        .map_or_else(|| format!("-{text}"), |s| s.to_string()),
                }),
                (UnOp::BitNot, ConstValue::Int(x, k)) => {
                    // `~` est défini à la largeur du type : ~0u8 vaut 255.
                    Ok(ConstValue::Int(wrap(!x, *k), *k))
                }
                (UnOp::Not, ConstValue::Bool(b)) => Ok(ConstValue::Bool(!b)),
                (op, other) => Err(format!(
                    "l'opérateur unaire {:?} ne s'applique pas à un '{}'",
                    op,
                    other.ty()
                )),
            }
        }
        ExprKind::Binary { op, left, right } => {
            if matches!(op, BinOp::RefEq | BinOp::RefNe) {
                return Err("les références n'existent pas dans une constante".to_string());
            }
            let l = eval(left, consts, types)?;
            let r = eval(right, consts, types)?;
            if let (ConstValue::Bool(a), ConstValue::Bool(b)) = (&l, &r) {
                return match op {
                    BinOp::And => Ok(ConstValue::Bool(*a && *b)),
                    BinOp::Or => Ok(ConstValue::Bool(*a || *b)),
                    BinOp::Eq => Ok(ConstValue::Bool(a == b)),
                    BinOp::Ne => Ok(ConstValue::Bool(a != b)),
                    other => Err(format!(
                        "l'opérateur {:?} ne s'applique pas à deux booléens",
                        other
                    )),
                };
            }
            if !l.ty().is_numeric() || !r.ty().is_numeric() {
                return Err(format!(
                    "l'opérateur {:?} s'applique à deux nombres, trouvé '{}' et '{}'",
                    op,
                    l.ty(),
                    r.ty()
                ));
            }
            // Type commun : mêmes règles qu'à l'exécution (littéral qui
            // s'adapte, élargissement d'un seul côté).
            match ty::common_type(*op, &(l.ty(), left), &(r.ty(), right))? {
                Type::Int(k) => int_op(*op, as_int(&l), as_int(&r), k),
                Type::Float(f) => float_op(*op, as_float(&l), as_float(&r), f),
                other => Err(format!(
                    "'{}' et '{}' n'ont pas de type commun : {}",
                    l.ty(),
                    r.ty(),
                    other
                )),
            }
        }
        other => Err(format!("{} ({NOT_CONST})", kind_label(other))),
    }
}

const NOT_CONST: &str = "expression constante attendue : littéral, arithmétique entre constantes, cast, autre constante, मात्रा / sizeof ou विस्थापनम् / offsetof";

/// Ce qu'est une expression qui n'a pas sa place dans une constante.
fn kind_label(kind: &ExprKind) -> &'static str {
    use ExprKind as E;
    match kind {
        E::StringLit(_) => "une chaîne n'est pas une valeur de constante",
        E::ArrayLit(_) => "un tableau n'est pas une valeur de constante",
        E::RepeatLit { .. } => "une répétition '[val; count]' n'est pas une valeur de constante",
        E::StructInit { .. } => "une रूपम् n'est pas une valeur de constante",
        E::EnumVariant { .. } => "une variante de जाति n'est pas une valeur de constante",
        E::Call { .. } => "un appel de fonction n'est pas une expression constante",
        E::MethodCall { .. } => "un appel de méthode n'est pas une expression constante",
        E::Idam => "'इदम्' n'existe pas dans une constante",
        E::RefOf(_) | E::FieldAccess { .. } | E::IndexAccess { .. } => {
            "un emplacement n'est pas une expression constante"
        }
        E::Null => "'null' n'est pas une valeur de constante",
        E::Await(_) | E::ChanRecv(_) | E::Range { .. } | E::TupleLit(_) => {
            "expression non constante"
        }
        E::Block { .. }
        | E::If { .. }
        | E::ConstIf { .. }
        | E::Match { .. }
        | E::Lambda { .. }
        | E::CallValue { .. } => "un bloc n'est pas une expression constante",
        E::Number(_)
        | E::BigInt(_)
        | E::FloatLit { .. }
        | E::BoolLit(_)
        | E::Variable(_)
        | E::Unary { .. }
        | E::Cast { .. }
        | E::Binary { .. }
        | E::SizeOf { .. }
        | E::OffsetOf { .. } => "expression non constante",
    }
}

fn as_int(v: &ConstValue) -> i128 {
    match v {
        ConstValue::Int(x, _) => *x,
        ConstValue::Bool(b) => i128::from(*b),
        ConstValue::Float { .. } => unreachable!("opérande entier"),
    }
}

fn as_float(v: &ConstValue) -> f64 {
    match v {
        ConstValue::Int(x, _) => *x as f64,
        ConstValue::Float { value, .. } => *value,
        ConstValue::Bool(_) => unreachable!("opérande flottant"),
    }
}

/// Opération sur deux entiers, au type commun `k`.
fn int_op(op: BinOp, a: i128, b: i128, k: IntKind) -> Result<ConstValue, String> {
    let overflow = |symbol: &str| {
        format!(
            "débordement : {} {} {} n'est pas représentable dans le type '{}'",
            a,
            symbol,
            b,
            k.name()
        )
    };
    // Le résultat doit tenir dans le type commun.
    let fits = |v: i128, symbol: &str| -> Result<ConstValue, String> {
        if k.fits(v) {
            Ok(ConstValue::Int(v, k))
        } else {
            Err(overflow(symbol))
        }
    };
    match op {
        BinOp::Add => fits(a.checked_add(b).ok_or_else(|| overflow("+"))?, "+"),
        BinOp::Sub => fits(a.checked_sub(b).ok_or_else(|| overflow("-"))?, "-"),
        BinOp::Mul => fits(a.checked_mul(b).ok_or_else(|| overflow("*"))?, "*"),
        BinOp::Div => {
            if b == 0 {
                return Err("division par zéro".to_string());
            }
            let v = a.checked_div(b).ok_or_else(|| overflow("/"))?;
            fits(v, "/")
        }
        BinOp::Mod => {
            if b == 0 {
                return Err("modulo par zéro".to_string());
            }
            // Comme la division : MIN % -1 vaut 0 en i128 mais est indéfini
            // à la largeur du type (srem trappé sur x86-64).
            if a == k.min() && b == -1 {
                return Err(overflow("%"));
            }
            let v = a.checked_rem(b).ok_or_else(|| overflow("%"))?;
            fits(v, "%")
        }
        BinOp::Shl | BinOp::Shr => {
            // À l'exécution le compteur est masqué (`cnt & largeur-1`) : un
            // décalage au-delà de la largeur est une faute, pas un arrondi.
            let bits = i128::from(k.bits());
            if b < 0 || b >= bits {
                return Err(format!(
                    "compte de décalage {} hors limites pour le type '{}' (0 à {})",
                    b,
                    k.name(),
                    bits - 1
                ));
            }
            if op == BinOp::Shl {
                fits(a << b, "<<")
            } else {
                fits(a >> b, ">>")
            }
        }
        BinOp::BitAnd => fits(a & b, "&"),
        BinOp::BitOr => fits(a | b, "|"),
        BinOp::BitXor => fits(a ^ b, "^"),
        BinOp::Eq => Ok(ConstValue::Bool(a == b)),
        BinOp::Ne => Ok(ConstValue::Bool(a != b)),
        // Les valeurs non signées sont positives : la comparaison signée
        // donne le même résultat.
        BinOp::Lt => Ok(ConstValue::Bool(a < b)),
        BinOp::Le => Ok(ConstValue::Bool(a <= b)),
        BinOp::Gt => Ok(ConstValue::Bool(a > b)),
        BinOp::Ge => Ok(ConstValue::Bool(a >= b)),
        BinOp::And | BinOp::Or | BinOp::RefEq | BinOp::RefNe => Err(format!(
            "l'opérateur {:?} ne s'applique pas à deux entiers",
            op
        )),
    }
}

/// Opération sur deux flottants, au type commun `f`.
fn float_op(op: BinOp, a: f64, b: f64, f: FloatKind) -> Result<ConstValue, String> {
    let compare = match op {
        BinOp::Eq => Some(a == b),
        BinOp::Ne => Some(a != b),
        BinOp::Lt => Some(a < b),
        BinOp::Le => Some(a <= b),
        BinOp::Gt => Some(a > b),
        BinOp::Ge => Some(a >= b),
        _ => None,
    };
    if let Some(b) = compare {
        return Ok(ConstValue::Bool(b));
    }
    let value = match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => a * b,
        BinOp::Div => {
            if b == 0.0 {
                return Err("division par zéro".to_string());
            }
            a / b
        }
        BinOp::Mod => {
            return Err("l'opérateur modulo '%' n'est pas supporté sur les flottants".to_string());
        }
        other => {
            return Err(format!(
                "l'opérateur {:?} ne s'applique pas à des flottants",
                other
            ));
        }
    };
    if !value.is_finite() {
        return Err(format!(
            "débordement : le résultat ({value}) n'est pas fini"
        ));
    }
    // Le texte d'un résultat calculé : représentation la plus courte qui
    // retrouve exactement la valeur.
    let result = float(value, format!("{value:?}"), f);
    // En f32, le résultat peut déborder alors que le calcul en f64 était fini.
    if let ConstValue::Float { value: v, .. } = &result
        && !v.is_finite()
    {
        return Err(format!(
            "débordement : le résultat ({value}) n'est pas représentable en '{}'",
            f.name()
        ));
    }
    Ok(result)
}

/// Conversion explicite. `checked` : `as` refuse une perte ; `as!` tronque.
fn convert(v: ConstValue, target: &Type, checked: bool) -> Result<ConstValue, String> {
    let lossy = |what: &str| {
        format!(
            "la conversion vérifiée `as` perd des informations ({what}) ; utilisez `as!` pour tronquer"
        )
    };
    Ok(match (&v, target) {
        (ConstValue::Int(x, _), Type::Int(k)) => {
            if k.fits(*x) {
                ConstValue::Int(*x, *k)
            } else if checked {
                return Err(lossy(&format!("{} ne tient pas dans '{}'", x, k.name())));
            } else {
                ConstValue::Int(wrap(*x, *k), *k)
            }
        }
        (ConstValue::Int(x, _), Type::Float(f)) => {
            let value = if *f == FloatKind::F32 {
                f64::from(*x as f32)
            } else {
                *x as f64
            };
            if checked && value as i128 != *x {
                return Err(lossy(&format!(
                    "{} n'est pas représentable exactement en '{}'",
                    x,
                    f.name()
                )));
            }
            float(value, x.to_string(), *f)
        }
        (ConstValue::Float { value, text, .. }, Type::Int(k)) => {
            if !value.is_finite() {
                return Err(format!("'{}' n'est pas un nombre fini", text));
            }
            if checked && value.fract() != 0.0 {
                return Err(lossy(&format!("{} n'est pas un entier", text)));
            }
            let x = value.trunc();
            // `k.max() as f64` arrondit au-dessus de la borne exacte pour
            // i64/u64 (2^63, 2^64) : comparer en f64 laisserait passer
            // `9223372036854775808.0 as i64`. On ramène d'abord la valeur
            // dans i128 (le cast `as` sature au-delà, ce qui échouera à
            // `fits`) puis on teste l'appartenance exacte au type.
            let xi = x as i128;
            if !k.fits(xi) {
                return Err(format!(
                    "{} est hors limites pour le type '{}'",
                    text,
                    k.name()
                ));
            }
            ConstValue::Int(xi, *k)
        }
        (
            ConstValue::Float {
                value, text, kind, ..
            },
            Type::Float(f),
        ) => {
            if *kind == *f {
                return Ok(v);
            }
            if checked && *f == FloatKind::F32 && f64::from(*value as f32) != *value {
                return Err(lossy(&format!(
                    "{} n'est pas représentable exactement en f32",
                    text
                )));
            }
            float(*value, text.clone(), *f)
        }
        (ConstValue::Bool(_), Type::Satyam) => v,
        _ => {
            return Err(format!(
                "pas de conversion de '{}' vers '{}'",
                v.ty(),
                target
            ));
        }
    })
}

/// Réduit `x` au type `k` modulo sa largeur (troncature `as!`).
fn wrap(x: i128, k: IntKind) -> i128 {
    let bits = k.bits();
    let mask = (1i128 << bits) - 1;
    let u = x & mask;
    if k.is_signed() && (u >> (bits - 1)) & 1 == 1 {
        u - (1i128 << bits)
    } else {
        u
    }
}

/// Vérifie qu'un type ne cite aucune रूपम् / जाति inconnue.
fn check_known(ty: &Type, types: &ConstTypes<'_>) -> Result<(), String> {
    match ty {
        Type::Custom(name) => {
            if (types.custom)(explicit_global(name)).is_some() {
                Ok(())
            } else {
                Err(format!("मात्रा (sizeof) : type inconnu '{}'", name))
            }
        }
        Type::Shreni(e) | Type::Slice(e) | Type::FixedArray(e, _) => check_known(e, types),
        Type::Ref { pointee, .. } => check_known(pointee, types),
        Type::Tuple(ts) => ts.iter().try_for_each(|t| check_known(t, types)),
        Type::TypeParam(n) => Err(format!(
            "मात्रा (sizeof) : le paramètre de type '{}' n'existe pas dans une constante",
            n
        )),
        Type::Generic { name, .. } => Err(format!(
            "मात्रा (sizeof) : le type générique '{}' doit être spécialisé",
            name
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = "karyam mukhyam() -> purnanka { pratigaccha 0 ; }";

    fn eval(src: &str) -> Result<Vec<(String, ConstValue)>, Diag> {
        let tokens = crate::lexer::Lexer::new(src).tokenize().unwrap();
        let program = crate::parser::Parser::new(tokens).parse_program().unwrap();
        let empty = |_: &str| -> Option<ty::CustomDef<'_>> { None };
        eval_program_consts(&program, &ConstTypes { custom: &empty })
    }

    /// Valeur de la dernière constante de `src`.
    fn last(src: &str) -> ConstValue {
        eval(src)
            .expect("constantes valides")
            .pop()
            .expect("une constante")
            .1
    }

    fn err(src: &str) -> String {
        eval(src).expect_err("constante refusée").message
    }

    fn int(v: i128, k: IntKind) -> ConstValue {
        ConstValue::Int(v, k)
    }

    #[test]
    fn arithmetic_follows_the_operand_types() {
        let src = format!(
            "nityam A = 10 / 2 ; nityam B = (0 - 9) / 2 ; nityam C = (0 - 8) >> 1 ; \
             nityam D = 0 - 8 ; nityam E = ~0 ; nityam F = 1 << 4 ; nityam G = 7 % 3 ; \
             nityam H = 6 & 3 ; nityam I = 6 | 3 ; nityam J = 6 ^ 3 ; {MAIN}"
        );
        assert_eq!(
            eval(&src).unwrap(),
            vec![
                ("A".into(), int(5, IntKind::I64)),
                ("B".into(), int(-4, IntKind::I64)),
                ("C".into(), int(-4, IntKind::I64)),
                ("D".into(), int(-8, IntKind::I64)),
                ("E".into(), int(-1, IntKind::I64)),
                ("F".into(), int(16, IntKind::I64)),
                ("G".into(), int(1, IntKind::I64)),
                ("H".into(), int(2, IntKind::I64)),
                ("I".into(), int(7, IntKind::I64)),
                ("J".into(), int(5, IntKind::I64)),
            ]
        );
        // Un décalage à droite est logique sur un non signé.
        assert_eq!(
            last(&format!(
                "nityam X: u8 = 200 as! u8 ; nityam Y = X >> 1 ; {MAIN}"
            )),
            int(100, IntKind::U8)
        );
        // Le complément binaire est défini à la largeur du type.
        assert_eq!(
            last(&format!("nityam X: u8 = 0 ; nityam Y = ~X ; {MAIN}")),
            int(255, IntKind::U8)
        );
        assert_eq!(
            last(&format!("nityam X: i8 = 0 ; nityam Y = ~X ; {MAIN}")),
            int(-1, IntKind::I8)
        );
    }

    #[test]
    fn float_negation_text_follows_the_value() {
        // Le texte d'un flottant est réémis tel quel pour `f32` : il doit
        // toujours représenter la valeur. `-1.5` est replié par le parseur
        // avec son signe, et chaque négation le bascule.
        let values = eval(&format!(
            "nityam A: dashamsha = -1.5 ; nityam B = -A ; nityam C = -B ; {MAIN}"
        ))
        .unwrap();
        let seen: Vec<(f64, String)> = values
            .iter()
            .map(|(_, v)| match v {
                ConstValue::Float { value, text, .. } => (*value, text.clone()),
                other => panic!("attendu un flottant, trouvé {other:?}"),
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                (-1.5, "-1.5".into()),
                (1.5, "1.5".into()),
                (-1.5, "-1.5".into())
            ]
        );
    }

    #[test]
    fn negative_float_literal_keeps_its_sign_in_f32() {
        // La valeur d'une constante `f32` est relue depuis le texte du
        // littéral : un littéral négatif doit rester négatif.
        assert_eq!(
            last(&format!("nityam K: f32 = -1.5 ; {MAIN}")),
            ConstValue::Float {
                value: -1.5,
                kind: FloatKind::F32,
                text: "-1.5".into()
            }
        );
    }

    #[test]
    fn float_constants_follow_the_runtime_rules() {
        let f = |x: f32| f64::from(x);
        // Un littéral annoté f32 prend ce type, lu directement dans cette
        // précision (un seul arrondi), sans exiger une représentation exacte :
        // comme `mana a: f32 = 0.1` à l'exécution.
        assert_eq!(
            last(&format!("nityam K: f32 = 0.1 ; {MAIN}")),
            ConstValue::Float {
                value: f(0.1),
                kind: FloatKind::F32,
                text: "0.1".into()
            }
        );
        // Une valeur déjà du type annoté est acceptée (identité, comme pour
        // les entiers).
        assert_eq!(
            last(&format!(
                "nityam A: dashamsha = -1.5 ; nityam C: f32 = (-A) as f32 ; {MAIN}"
            )),
            ConstValue::Float {
                value: 1.5,
                kind: FloatKind::F32,
                text: "1.5".into()
            }
        );
        assert_eq!(
            last(&format!("nityam Z: f32 = 0.1 as! f32 ; {MAIN}")),
            ConstValue::Float {
                value: f(0.1),
                kind: FloatKind::F32,
                text: "0.1".into()
            }
        );
        // Un littéral hors limites reste refusé ; un cast vérifié qui perd
        // des informations aussi.
        assert!(
            err(&format!("nityam X: f32 = 1e300 ; {MAIN}")).contains("hors limites"),
            "{}",
            err(&format!("nityam X: f32 = 1e300 ; {MAIN}"))
        );
        assert!(err(&format!("nityam X = 0.1 as f32 ; {MAIN}")).contains("perd"));
    }

    #[test]
    fn comparisons_yield_booleans() {
        assert_eq!(
            last(&format!("nityam B = 1 < 2 ; {MAIN}")),
            ConstValue::Bool(true)
        );
        assert_eq!(
            last(&format!("nityam B = (1 == 1) && mithya ; {MAIN}")),
            ConstValue::Bool(false)
        );
        assert_eq!(
            last(&format!("nityam B = !satyam ; {MAIN}")),
            ConstValue::Bool(false)
        );
        // Un non signé est comparé sans signe.
        assert_eq!(
            last(&format!("nityam X: u8 = 200 ; nityam B = X > 100 ; {MAIN}")),
            ConstValue::Bool(true)
        );
    }

    #[test]
    fn floats_keep_their_kind() {
        assert_eq!(
            last(&format!("nityam X = 1.5 + 2.5 ; {MAIN}")),
            ConstValue::Float {
                value: 4.0,
                kind: FloatKind::F64,
                text: "4.0".into()
            }
        );
        assert_eq!(
            last(&format!("nityam X = 7.0 / 2.0 ; {MAIN}")),
            ConstValue::Float {
                value: 3.5,
                kind: FloatKind::F64,
                text: "3.5".into()
            }
        );
        assert_eq!(
            last(&format!("nityam X: f32 = 1.5 ; {MAIN}")),
            ConstValue::Float {
                value: 1.5,
                kind: FloatKind::F32,
                text: "1.5".into()
            }
        );
    }

    #[test]
    fn the_annotation_controls_the_value() {
        // Un littéral prend le type annoté.
        assert_eq!(
            last(&format!("nityam K: u8 = 5 ; {MAIN}")),
            int(5, IntKind::U8)
        );
        assert_eq!(
            last(&format!("nityam K: dashamsha = 3 ; {MAIN}")),
            ConstValue::Float {
                value: 3.0,
                kind: FloatKind::F64,
                text: "3".into()
            }
        );
        assert!(err(&format!("nityam K: u8 = 300 ; {MAIN}")).contains("hors limites"));
        assert!(err(&format!("nityam K: u8 = 250 + 10 ; {MAIN}")).contains("hors limites"));
        assert!(err(&format!("nityam K: purnanka = 1.5 ; {MAIN}")).contains("déclarée comme"));
        assert!(err(&format!("nityam K: u8 = 2.5 ; {MAIN}")).contains("déclarée comme"));
        // `as` vérifié refuse une perte, `as!` tronque.
        assert!(err(&format!("nityam K = 300 as u8 ; {MAIN}")).contains("perd"));
        assert_eq!(
            last(&format!("nityam K = 300 as! u8 ; {MAIN}")),
            int(44, IntKind::U8)
        );
        assert_eq!(
            last(&format!("nityam K = 2.0 as purnanka ; {MAIN}")),
            int(2, IntKind::I64)
        );
    }

    #[test]
    fn faults_are_rejected() {
        for (src, needle) in [
            ("nityam X = 1 / 0 ;", "division par zéro"),
            ("nityam X = 5 % 0 ;", "modulo par zéro"),
            ("nityam X = 1.0 / 0.0 ;", "division par zéro"),
            (
                "nityam X: u8 = 200 as! u8 ; nityam Y: u8 = X + 100 ;",
                "débordement",
            ),
            ("nityam X = 1 << 70 ;", "compte de décalage"),
            ("nityam X = inconnu ;", "expression constante"),
            ("nityam X = \"texte\" ;", "chaîne"),
            ("nityam A = B ; nityam B = A ;", "cycle"),
            ("nityam X = 2.5 as purnanka ;", "perd"),
            (
                "nityam X = 9223372036854775808.0 as purnanka ;",
                "hors limites",
            ),
            (
                "nityam X = 18446744073709551616.0 as! u64 ;",
                "hors limites",
            ),
            (
                "nityam X = 0 - 9223372036854775807 - 1 - 1 ;",
                "débordement",
            ),
        ] {
            let message = err(&format!("{src} {MAIN}"));
            assert!(message.contains(needle), "{src} : {message}");
        }
    }

    #[test]
    fn a_const_may_quote_another() {
        let src = format!("nityam BASE = 10 ; nityam DERIVE = BASE * 2 + 1 ; {MAIN}");
        assert_eq!(eval(&src).unwrap()[1].1, int(21, IntKind::I64));
        // Quel que soit l'ordre de déclaration.
        let src = format!("nityam DERIVE = BASE + 1 ; nityam BASE = 10 ; {MAIN}");
        assert_eq!(eval(&src).unwrap()[0].1, int(11, IntKind::I64));
    }

    #[test]
    fn compiler_crashes_are_now_diagnostics() {
        // Revue §3 : entrées qui faisaient paniquer le compilateur.
        for (src, needle) in [
            ("nityam X = 1 << 2.0 ;", "deux entiers"),
            ("nityam X = 2.0 >> 1 ;", "deux entiers"),
            (
                "nityam X = (0 - 9223372036854775807 - 1) % -1 ;",
                "débordement",
            ),
            // (`1e500` lui-même est refusé plus tôt, par le lexer : un
            // littéral hors des `double` n'est plus accepté.)
            ("nityam X: f32 = 1e300 ;", "hors limites"),
            (
                "nityam A: f32 = 1e38 ; nityam X: f32 = A * 10.0 ;",
                "débordement",
            ),
            (
                "nityam X = matra(u8[10000000000000000000]);",
                "dépasse la plage",
            ),
        ] {
            let message = err(&format!("{src} {MAIN}"));
            assert!(message.contains(needle), "{src} : {message}");
        }
        // Chaîne profonde de constantes citées en ordre inverse : refusée
        // proprement plutôt que débordement de pile. (300 > la limite de 256,
        // mais le harnais de test n'a pas la grande pile du pilote.)
        let mut src = String::new();
        for i in (0..300).rev() {
            if i == 0 {
                src.push_str("nityam C0 = 0 ; ");
            } else {
                src.push_str(&format!("nityam C{i} = C{} + 1 ; ", i - 1));
            }
        }
        let message = err(&format!("{src} {MAIN}"));
        assert!(message.contains("trop profonde"), "{message}");
        // Le cas d'une expression plate de 300 termes est couvert via le
        // pilote (grande pile) : le harnais de test n'a que 2 Mio de pile et
        // le typeur y descend récursivement avant l'évaluateur.
    }
}
