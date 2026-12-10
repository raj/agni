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

/// Famille des chaînes sur octets (étape 11) : `u8[>..]`, `u8[k]`, `const u8[:]`.
pub fn is_u8_family(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Shreni(e) | Type::Slice(e) | Type::FixedArray(e, _)
            if matches!(**e, Type::Int(IntKind::U8))
    )
}

/// Résolution d'un type personnalisé (रूपम् / जाति) par son nom vers ses
/// champs (nom, type), ou None pour une `जाति`.
pub type CustomResolver<'a> = dyn Fn(&str) -> Option<&'a [(String, Type)]> + 'a;

/// Taille (en octets) et alignement naturel (en octets) d'un type, pour
/// `मात्रा` (sizeof) et `विस्थापनम्` (offsetof). Suit l'agencement naturel
/// de LLVM (N9) : chaque champ est aligné sur son propre alignement, la
/// taille de l'agrégat est arrondie à l'alignement maximal de ses champs.
/// `custom` permet de résoudre les types personnalisés (`रूपम्` / `जाति`) ;
/// `None` pour une `जाति` (traitée comme 16 octets).
pub fn layout_size_and_align(ty: &Type, custom: &CustomResolver<'_>) -> Result<(u64, u64), String> {
    match ty {
        Type::Int(k) => {
            let n = k.bits() as u64 / 8;
            Ok((n, n))
        }
        Type::Float(f) => match f {
            FloatKind::F32 => Ok((4, 4)),
            FloatKind::F64 => Ok((8, 8)),
        },
        Type::Satyam => Ok((1, 1)),
        Type::Nadi | Type::Shreni(_) | Type::Pratijna | Type::Ref { .. } => Ok((8, 8)),
        Type::Custom(name) => match custom(name) {
            Some(fields) => layout_struct(fields, custom),
            None => Ok((16, 8)), // enum : { i64 tag, i64 payload }
        },
        Type::Slice(_) => Ok((16, 8)), // vue { adresse, longueur }
        Type::FixedArray(elem, k) => {
            let (es, ea) = layout_size_and_align(elem, custom)?;
            es.checked_mul(*k)
                .map(|n| (n, ea))
                .ok_or_else(|| "taille de tableau fixe débordante".to_string())
        }
        Type::Shunyam => Err("'शून्यम्' n'a pas de taille".to_string()),
        Type::Tuple(_) => Err("un retour multiple n'a pas de taille".to_string()),
        Type::TypeParam(n) => Err(format!(
            "le paramètre de type '{}' n'a pas de taille concrète avant spécialisation",
            n
        )),
        Type::Generic { name, .. } => Err(format!(
            "le type générique '{}' n'a pas de taille concrète avant spécialisation",
            name
        )),
    }
}

/// Taille maximale d'un objet alloué en ligne (tableau fixe, structure) :
/// au-delà, le type LLVM agrégat devient déraisonnable pour `llc`.
pub const MAX_INLINE_TYPE_BYTES: u64 = 64 * 1024 * 1024;

/// Refuse un type dont la taille en ligne dépasserait
/// [`MAX_INLINE_TYPE_BYTES`]. Les structures récursives (refusées par
/// ailleurs) sont ignorées pour ne pas boucler.
pub fn check_inline_size(ty: &Type, custom: &CustomResolver<'_>) -> Result<(), String> {
    fn size(ty: &Type, custom: &CustomResolver<'_>, visiting: &mut Vec<String>) -> Option<u64> {
        match ty {
            Type::Int(k) => Some(k.bits() as u64 / 8),
            Type::Float(FloatKind::F32) => Some(4),
            Type::Float(FloatKind::F64) => Some(8),
            Type::Satyam => Some(1),
            Type::Nadi | Type::Shreni(_) | Type::Pratijna | Type::Ref { .. } => Some(8),
            Type::Slice(_) => Some(16),
            Type::FixedArray(elem, k) => Some(size(elem, custom, visiting)?.saturating_mul(*k)),
            Type::Custom(name) => {
                if !visiting.iter().any(|n| n == name)
                    && let Some(fields) = custom(name)
                {
                    visiting.push(name.clone());
                    let mut offset = 0u64;
                    for (_, fty) in fields {
                        let fsize = size(fty, custom, visiting)?;
                        let falign = fsize.clamp(1, 8);
                        // Saturation : un débordement devient « trop grand »
                        // au lieu de contourner silencieusement la borne.
                        offset = offset
                            .div_ceil(falign)
                            .saturating_mul(falign)
                            .saturating_add(fsize);
                    }
                    visiting.pop();
                    Some(offset)
                } else {
                    // जाति (16 octets) ou cycle en cours : pas de conclusion.
                    Some(16)
                }
            }
            Type::Shunyam | Type::Tuple(_) | Type::TypeParam(_) | Type::Generic { .. } => None,
        }
    }
    if let Some(bytes) = size(ty, custom, &mut Vec::new())
        && bytes > MAX_INLINE_TYPE_BYTES
    {
        return Err(format!(
            "type trop grand pour être alloué en ligne : {} octets (maximum {})",
            bytes, MAX_INLINE_TYPE_BYTES
        ));
    }
    Ok(())
}

/// Agencement d'une structure (रूपम्) : taille totale et alignement.
/// `fields` est la liste ordonnée des champs (nom, type).
pub fn layout_struct(
    fields: &[(String, Type)],
    custom: &CustomResolver<'_>,
) -> Result<(u64, u64), String> {
    let mut offset = 0u64;
    let mut max_align = 1u64;
    for (_, fty) in fields {
        let (fsize, falign) = layout_size_and_align(fty, custom)?;
        offset = offset.div_ceil(falign) * falign;
        max_align = max_align.max(falign);
        offset += fsize;
    }
    let size = offset.div_ceil(max_align) * max_align;
    Ok((size, max_align))
}

/// Décalage en octets d'un champ dans une structure.
/// `fields` est la liste ordonnée des champs (nom, type).
pub fn layout_field_offset(
    fields: &[(String, Type)],
    field: &str,
    custom: &CustomResolver<'_>,
) -> Result<u64, String> {
    let mut offset = 0u64;
    for (fname, fty) in fields {
        let (fsize, ftalign) = layout_size_and_align(fty, custom)?;
        if fname == field {
            return Ok(offset.div_ceil(ftalign) * ftalign);
        }
        offset = offset.div_ceil(ftalign) * ftalign;
        offset += fsize;
    }
    Err(format!("champ inconnu '{field}'"))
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

    #[test]
    fn test_layout_size_and_align() {
        let empty: &CustomResolver<'_> = &|_| None;

        // Scalaires.
        assert_eq!(
            layout_size_and_align(&Type::Int(IntKind::I8), empty),
            Ok((1, 1))
        );
        assert_eq!(
            layout_size_and_align(&Type::Int(IntKind::U8), empty),
            Ok((1, 1))
        );
        assert_eq!(
            layout_size_and_align(&Type::Int(IntKind::I16), empty),
            Ok((2, 2))
        );
        assert_eq!(
            layout_size_and_align(&Type::Int(IntKind::I32), empty),
            Ok((4, 4))
        );
        assert_eq!(
            layout_size_and_align(&Type::Int(IntKind::I64), empty),
            Ok((8, 8))
        );
        assert_eq!(
            layout_size_and_align(&Type::Int(IntKind::U64), empty),
            Ok((8, 8))
        );
        assert_eq!(
            layout_size_and_align(&Type::Float(FloatKind::F32), empty),
            Ok((4, 4))
        );
        assert_eq!(
            layout_size_and_align(&Type::Float(FloatKind::F64), empty),
            Ok((8, 8))
        );
        assert_eq!(layout_size_and_align(&Type::Satyam, empty), Ok((1, 1)));
        assert_eq!(
            layout_size_and_align(&Type::Shreni(Box::new(Type::Int(IntKind::U8))), empty),
            Ok((8, 8))
        );
        assert_eq!(layout_size_and_align(&Type::Nadi, empty), Ok((8, 8)));
        assert_eq!(layout_size_and_align(&Type::Pratijna, empty), Ok((8, 8)));
        assert_eq!(
            layout_size_and_align(&Type::Shreni(Box::new(Type::Int(IntKind::U8))), empty),
            Ok((8, 8))
        );

        // शून्यम् et Tuple n'ont pas de taille.
        assert!(layout_size_and_align(&Type::Shunyam, empty).is_err());
        assert!(layout_size_and_align(&Type::Tuple(vec![]), empty).is_err());

        // `जाति` (enum) n'a pas de champs connus : 16 octets, alignement 8.
        let enum_resolver: &CustomResolver<'_> = &|_| None;
        assert_eq!(
            layout_size_and_align(&Type::Custom("किसी".to_string()), enum_resolver),
            Ok((16, 8))
        );

        // Structure avec deux champs i64 : 16 octets, alignement 8.
        let bindu_fields = [
            ("x".to_string(), Type::Int(IntKind::I64)),
            ("y".to_string(), Type::Int(IntKind::I64)),
        ];
        let bindu_fields: &[(String, Type)] = &bindu_fields;
        assert_eq!(layout_struct(bindu_fields, empty), Ok((16, 8)));

        // Structure avec padding : u8 puis i64 => offset du i64 à 8, taille 16.
        let mixte_fields = [
            ("a".to_string(), Type::Int(IntKind::U8)),
            ("b".to_string(), Type::Int(IntKind::I64)),
        ];
        let mixte_fields: &[(String, Type)] = &mixte_fields;
        assert_eq!(layout_struct(mixte_fields, empty), Ok((16, 8)));

        // Offset de champ : pas de Custom imbriqué, résolver vide suffit.
        assert_eq!(layout_field_offset(bindu_fields, "x", empty), Ok(0));
        assert_eq!(layout_field_offset(bindu_fields, "y", empty), Ok(8));
        assert_eq!(layout_field_offset(mixte_fields, "a", empty), Ok(0));
        assert_eq!(layout_field_offset(mixte_fields, "b", empty), Ok(8));
        assert!(layout_field_offset(bindu_fields, "z", empty).is_err());
    }

    #[test]
    fn test_check_inline_size_saturates() {
        let empty: &CustomResolver<'_> = &|_| None;

        // 8 octets × 2^62 dépasse u64 : la taille sature et le type est
        // refusé au lieu de contourner la borne par un `checked_mul` nul.
        let huge = Type::FixedArray(Box::new(Type::Int(IntKind::I64)), 1 << 62);
        assert!(check_inline_size(&huge, empty).is_err());

        // Une structure contenant ce tableau fixe est refusée aussi.
        let fields = [("a".to_string(), huge)];
        let fields: &[(String, Type)] = &fields;
        let resolver: &CustomResolver<'_> = &|name| (name == "Grand").then_some(fields);
        assert!(check_inline_size(&Type::Custom("Grand".to_string()), resolver).is_err());

        // Un tableau raisonnable reste accepté.
        let petit = Type::FixedArray(Box::new(Type::Int(IntKind::I64)), 4);
        assert!(check_inline_size(&petit, empty).is_ok());
    }
}
