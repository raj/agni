//! Types numériques et règles de typage partagées.
//!
//! Le typechecker et le codegen dérivent chacun les types des expressions.
//! Pour tomber d'accord, ils s'appuient sur les mêmes fonctions pures :
//! [`int_const`] (valeur d'un littéral entier), [`is_float_literal`],
//! [`is_implicit`] (conversions implicites) et [`common_type`] (type commun
//! d'une opération binaire). Les règles sont celles de la spécification de
//! Goose (§3.1, §6.1 et §6.3) :
//!
//! - un littéral entier n'a pas de type : il prend celui que demande le
//!   contexte si sa valeur y tient, et vaut `i64` (ou `u64` au-delà) sinon ;
//! - un opérateur binaire travaille à un seul type commun : types égaux,
//!   littéral qui s'adapte, élargissement implicite d'un seul côté, sinon
//!   erreur demandant un cast ;
//! - conversions implicites : élargissement de même signe, non signé vers
//!   signé strictement plus large, `f32` vers `f64`, tout entier vers un
//!   flottant. Jamais l'inverse.

use crate::ast::{BinOp, Expr, ExprKind, Type, UnOp};

/// Largeur et signe d'un type entier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntKind {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
}

impl IntKind {
    /// Les huit largeurs.
    pub const ALL: [IntKind; 8] = [
        IntKind::I8,
        IntKind::I16,
        IntKind::I32,
        IntKind::I64,
        IntKind::U8,
        IntKind::U16,
        IntKind::U32,
        IntKind::U64,
    ];

    /// Nombre de bits.
    pub fn bits(self) -> u32 {
        match self {
            IntKind::I8 | IntKind::U8 => 8,
            IntKind::I16 | IntKind::U16 => 16,
            IntKind::I32 | IntKind::U32 => 32,
            IntKind::I64 | IntKind::U64 => 64,
        }
    }

    pub fn is_signed(self) -> bool {
        matches!(
            self,
            IntKind::I8 | IntKind::I16 | IntKind::I32 | IntKind::I64
        )
    }

    /// Nom dans le source (`i8`, `u64`…).
    pub fn name(self) -> &'static str {
        match self {
            IntKind::I8 => "i8",
            IntKind::I16 => "i16",
            IntKind::I32 => "i32",
            IntKind::I64 => "i64",
            IntKind::U8 => "u8",
            IntKind::U16 => "u16",
            IntKind::U32 => "u32",
            IntKind::U64 => "u64",
        }
    }

    /// Type LLVM : toujours `iN`, le signe n'y apparaît pas (`u8` → `i8`).
    pub fn llvm(self) -> String {
        format!("i{}", self.bits())
    }

    /// Plus petite valeur représentable.
    pub fn min(self) -> i128 {
        if self.is_signed() {
            -(1i128 << (self.bits() - 1))
        } else {
            0
        }
    }

    /// Plus grande valeur représentable.
    pub fn max(self) -> i128 {
        if self.is_signed() {
            (1i128 << (self.bits() - 1)) - 1
        } else {
            (1i128 << self.bits()) - 1
        }
    }

    /// La valeur tient-elle dans ce type ?
    pub fn fits(self, v: i128) -> bool {
        self.min() <= v && v <= self.max()
    }

    /// Le type désigné par son nom (`i8`…`u64`).
    pub fn from_name(name: &str) -> Option<IntKind> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    /// Plage pour les messages d'erreur.
    pub fn range(self) -> String {
        format!("{} à {}", self.min(), self.max())
    }
}

/// Largeur d'un type flottant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatKind {
    F32,
    F64,
}

impl FloatKind {
    /// Nom dans le source (`f32`, `f64`).
    pub fn name(self) -> &'static str {
        match self {
            FloatKind::F32 => "f32",
            FloatKind::F64 => "f64",
        }
    }

    /// Type LLVM (`float`, `double`).
    pub fn llvm(self) -> &'static str {
        match self {
            FloatKind::F32 => "float",
            FloatKind::F64 => "double",
        }
    }

    /// Le type désigné par son nom (`f32`, `f64`).
    pub fn from_name(name: &str) -> Option<FloatKind> {
        match name {
            "f32" => Some(FloatKind::F32),
            "f64" => Some(FloatKind::F64),
            _ => None,
        }
    }
}

/// Valeur d'une expression constante entière : un littéral, ou un littéral
/// précédé de `-`. `None` pour tout le reste.
pub fn int_const(expr: &Expr) -> Option<i128> {
    match expr.kind() {
        ExprKind::Number(v) => Some(i128::from(*v)),
        ExprKind::BigInt(v) => Some(i128::from(*v)),
        ExprKind::Unary {
            op: UnOp::Neg,
            expr,
        } => int_const(expr).map(|v| -v),
        _ => None,
    }
}

/// L'expression est-elle un littéral flottant (`1.5`, `2e-3`) ?
pub fn is_float_literal(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::FloatLit { .. })
}

/// Conversion implicite `from` → `to` : élargissement de même signe, non
/// signé vers signé strictement plus large, `f32` vers `f64`, tout entier vers
/// un flottant. Le rétrécissement, le changement de signe à largeur égale,
/// signé vers non signé et flottant vers entier ne sont jamais implicites.
pub fn is_implicit(from: &Type, to: &Type) -> bool {
    match (from, to) {
        (Type::Int(a), Type::Int(b)) => {
            a.bits() < b.bits() && (b.is_signed() || a.is_signed() == b.is_signed())
        }
        (Type::Int(_), Type::Float(_)) => true,
        (Type::Float(FloatKind::F32), Type::Float(FloatKind::F64)) => true,
        _ => false,
    }
}

/// Type commun des deux opérandes d'une opération binaire numérique, qui est
/// aussi le type du résultat.
///
/// Les décalages rendent le type de l'opérande gauche : le compteur est
/// converti vers ce type, quel que soit le sien. Sinon : types égaux ;
/// un littéral prend le type entier de l'autre opérande s'il y tient (erreur
/// sinon), ou son type flottant s'il est flottant ; à défaut, un seul côté
/// doit s'élargir implicitement dans l'autre. Tout le reste demande un cast.
pub fn common_type(op: BinOp, left: &(Type, &Expr), right: &(Type, &Expr)) -> Result<Type, String> {
    let (l_ty, l_expr) = left;
    let (r_ty, r_expr) = right;
    if l_ty == r_ty {
        return Ok(l_ty.clone());
    }
    if matches!(op, BinOp::Shl | BinOp::Shr) {
        return Ok(l_ty.clone());
    }
    if let (Some(c), Type::Int(k)) = (int_const(l_expr), r_ty) {
        return literal_type(c, *k, r_ty);
    }
    if let (Some(c), Type::Int(k)) = (int_const(r_expr), l_ty) {
        return literal_type(c, *k, l_ty);
    }
    if is_float_literal(l_expr) && r_ty.is_float() {
        return Ok(r_ty.clone());
    }
    if is_float_literal(r_expr) && l_ty.is_float() {
        return Ok(l_ty.clone());
    }
    if is_implicit(l_ty, r_ty) {
        return Ok(r_ty.clone());
    }
    if is_implicit(r_ty, l_ty) {
        return Ok(l_ty.clone());
    }
    Err(format!(
        "Incohérence de type pour l'opérateur {:?} : '{}' et '{}' n'ont pas de type commun ; un cast explicite (`as` ou `as!`) est requis",
        op, l_ty, r_ty
    ))
}

/// Message d'erreur quand un littéral ne tient pas dans le type attendu.
pub fn literal_out_of_range(expected: &Type, expr: &Expr) -> Option<String> {
    let (c, Type::Int(k)) = (int_const(expr)?, expected) else {
        return None;
    };
    (!k.fits(c)).then(|| {
        format!(
            "Littéral {} hors limites pour le type '{}' ({})",
            c,
            k.name(),
            k.range()
        )
    })
}

fn literal_type(c: i128, k: IntKind, ty: &Type) -> Result<Type, String> {
    if k.fits(c) {
        Ok(ty.clone())
    } else {
        Err(format!(
            "Littéral {} hors limites pour le type '{}' ({})",
            c,
            k.name(),
            k.range()
        ))
    }
}

impl Type {
    pub fn is_integer(&self) -> bool {
        matches!(self, Type::Int(_))
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Type::Float(_))
    }

    /// Entier ou flottant.
    pub fn is_numeric(&self) -> bool {
        self.is_integer() || self.is_float()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(name: &str) -> Type {
        if let Some(k) = IntKind::from_name(name) {
            Type::Int(k)
        } else {
            Type::Float(FloatKind::from_name(name).unwrap())
        }
    }

    fn lit(v: i64) -> Expr {
        ExprKind::Number(v).into()
    }

    fn var() -> Expr {
        ExprKind::Variable("x".to_string()).into()
    }

    #[test]
    fn int_kind_ranges() {
        assert_eq!((IntKind::I8.min(), IntKind::I8.max()), (-128, 127));
        assert_eq!((IntKind::U8.min(), IntKind::U8.max()), (0, 255));
        assert_eq!(IntKind::U64.max(), u64::MAX as i128);
        assert_eq!(IntKind::I64.min(), i64::MIN as i128);
        assert!(IntKind::U8.fits(255) && !IntKind::U8.fits(256) && !IntKind::U8.fits(-1));
        assert_eq!(IntKind::from_name("i16"), Some(IntKind::I16));
        assert_eq!(IntKind::from_name("i128"), None);
    }

    #[test]
    fn implicit_conversions() {
        assert!(is_implicit(&ty("u8"), &ty("u16")));
        assert!(is_implicit(&ty("u32"), &ty("i64")));
        assert!(is_implicit(&ty("i8"), &ty("i32")));
        assert!(is_implicit(&ty("u64"), &ty("f32")));
        assert!(is_implicit(&ty("f32"), &ty("f64")));
        // Jamais implicites.
        assert!(!is_implicit(&ty("i64"), &ty("i32")));
        assert!(!is_implicit(&ty("i32"), &ty("u32")));
        assert!(!is_implicit(&ty("i32"), &ty("u64")));
        assert!(!is_implicit(&ty("u64"), &ty("i64")));
        assert!(!is_implicit(&ty("f64"), &ty("f32")));
        assert!(!is_implicit(&ty("f64"), &ty("i64")));
        assert!(!is_implicit(&ty("u32"), &ty("i32")));
    }

    #[test]
    fn common_type_of_operands() {
        let x = var();
        let add = BinOp::Add;
        // Égalité, puis littéral qui s'adapte.
        assert_eq!(
            common_type(add, &(ty("u8"), &x), &(ty("u8"), &x)),
            Ok(ty("u8"))
        );
        assert_eq!(
            common_type(add, &(ty("i64"), &lit(1)), &(ty("u8"), &x)),
            Ok(ty("u8"))
        );
        assert_eq!(
            common_type(add, &(ty("i64"), &lit(1)), &(ty("f32"), &x)),
            Ok(ty("f32"))
        );
        // Élargissement d'un seul côté, entier rencontrant flottant.
        assert_eq!(
            common_type(add, &(ty("u8"), &x), &(ty("i64"), &x)),
            Ok(ty("i64"))
        );
        assert_eq!(
            common_type(add, &(ty("i32"), &x), &(ty("f32"), &x)),
            Ok(ty("f32"))
        );
        assert_eq!(
            common_type(add, &(ty("f32"), &x), &(ty("i64"), &x)),
            Ok(ty("f32"))
        );
        assert_eq!(
            common_type(add, &(ty("f32"), &x), &(ty("f64"), &x)),
            Ok(ty("f64"))
        );
        // Littéral flottant vers f32, littéral entier hors limites.
        let f = &Expr::from(ExprKind::FloatLit {
            value: 0.5,
            text: "0.5".into(),
        });
        assert_eq!(
            common_type(add, &(ty("f64"), f), &(ty("f32"), &x)),
            Ok(ty("f32"))
        );
        assert!(common_type(add, &(ty("i64"), &lit(300)), &(ty("u8"), &x)).is_err());
        assert!(common_type(add, &(ty("i64"), &lit(-1)), &(ty("u8"), &x)).is_err());
        // Sans type commun.
        assert!(common_type(add, &(ty("u32"), &x), &(ty("i32"), &x)).is_err());
        assert!(common_type(add, &(ty("u64"), &x), &(ty("i64"), &x)).is_err());
        // Un `f32` s'élargit en `f64` : c'est le type commun.
        assert_eq!(
            common_type(add, &(ty("f64"), &x), &(ty("f32"), &x)),
            Ok(ty("f64"))
        );
        assert!(common_type(BinOp::Lt, &(ty("i32"), &x), &(ty("u32"), &x)).is_err());
    }

    #[test]
    fn shifts_take_the_left_type() {
        let x = var();
        assert_eq!(
            common_type(BinOp::Shl, &(ty("i32"), &x), &(ty("u8"), &x)),
            Ok(ty("i32"))
        );
        assert_eq!(
            common_type(BinOp::Shr, &(ty("u64"), &x), &(ty("i64"), &x)),
            Ok(ty("u64"))
        );
    }

    #[test]
    fn int_constants() {
        assert_eq!(int_const(&lit(3)), Some(3));
        assert_eq!(
            int_const(&Expr::from(ExprKind::Unary {
                op: UnOp::Neg,
                expr: Box::new(lit(3))
            })),
            Some(-3)
        );
        assert_eq!(
            int_const(&Expr::from(ExprKind::BigInt(u64::MAX))),
            Some(i128::from(u64::MAX))
        );
        assert_eq!(int_const(&var()), None);
        assert!(is_float_literal(&Expr::from(ExprKind::FloatLit {
            value: 0.5,
            text: "0.5".into(),
        })));
        assert_eq!(
            int_const(&Expr::from(ExprKind::Cast {
                expr: Box::new(lit(3)),
                ty: Type::Int(IntKind::U8),
                checked: true
            })),
            None
        );
    }
}
