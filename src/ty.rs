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
use std::collections::HashMap;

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
    /// Entier à longueur variable (P2 vague 16) : valeur non signée
    /// 64 bits, encodage LEB128 explicite via les builtins dédiés.
    Varint,
}

impl IntKind {
    /// Les huit largeurs, plus `varint`.
    pub const ALL: [IntKind; 9] = [
        IntKind::I8,
        IntKind::I16,
        IntKind::I32,
        IntKind::I64,
        IntKind::U8,
        IntKind::U16,
        IntKind::U32,
        IntKind::U64,
        IntKind::Varint,
    ];

    /// Nombre de bits.
    pub fn bits(self) -> u32 {
        match self {
            IntKind::I8 | IntKind::U8 => 8,
            IntKind::I16 | IntKind::U16 => 16,
            IntKind::I32 | IntKind::U32 => 32,
            IntKind::I64 | IntKind::U64 | IntKind::Varint => 64,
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
            IntKind::Varint => "varint",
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
    if let Type::Index { base, .. } = from {
        return is_implicit(base, to);
    }
    if let Type::Index { base, .. } = to {
        return is_implicit(from, base);
    }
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
    if let Type::Index { base, .. } = l_ty {
        return common_type(op, &((**base).clone(), l_expr), right);
    }
    if let Type::Index { base, .. } = r_ty {
        return common_type(op, left, &((**base).clone(), r_expr));
    }
    if matches!(op, BinOp::Shl | BinOp::Shr) {
        // Les deux opérandes doivent être entiers : sans ce contrôle,
        // `1 << 2.0` traversait jusqu'au `unreachable!` de const_eval.
        if !l_ty.is_integer() || !r_ty.is_integer() {
            return Err(format!(
                "Incohérence de type pour l'opérateur {:?} : un décalage exige deux entiers, trouvé '{}' et '{}'",
                op, l_ty, r_ty
            ));
        }
        return Ok(l_ty.clone());
    }
    if l_ty == r_ty {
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
        matches!(self, Type::Int(_) | Type::Index { .. })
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
        Type::Shreni(e)
        | Type::Slice(e)
        | Type::FixedArray(e, _)
        | Type::BoundedArray(e, _)
        | Type::FrozenArray(e)
        | Type::DynBoundedArray(e)
        | Type::VarintArray(e)
        | Type::GrowShrinkArray(e)
            if matches!(**e, Type::Int(IntKind::U8))
    )
}

/// Définition d'un type personnalisé (`रूपम्` ou `जाति`) pour le calcul
/// de taille et d'alignement.
pub enum CustomDef<'a> {
    Struct(&'a [(String, Type)], u64),
    /// Type du payload de chaque variante, dans l'ordre ; `None` sans payload.
    Enum(Vec<Option<Type>>),
}

/// Résolution d'un type personnalisé (`रूपम्` / `जाति`) par son nom qualifié.
pub type CustomResolver<'a> = dyn Fn(&str) -> Option<CustomDef<'a>> + 'a;

/// Zone du payload d'une `जाति` en ligne : type du payload le plus grand
/// (premier en cas d'égalité, `None` si aucune variante n'a de taille
/// positive), taille et alignement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumZone {
    pub ty: Option<Type>,
    pub size: u64,
    pub align: u64,
}

/// Détermine la zone de payload d'une `जाति` : le payload de plus grande taille
/// (premier en cas d'égalité), ou `ty: None` si aucune variante n'a de taille
/// positive.
pub fn enum_payload_zone(
    payloads: &[Option<Type>],
    custom: &CustomResolver<'_>,
) -> Result<EnumZone, String> {
    enum_payload_zone_rec(payloads, custom, &mut Vec::new())
}

fn enum_payload_zone_rec(
    payloads: &[Option<Type>],
    custom: &CustomResolver<'_>,
    visiting: &mut Vec<String>,
) -> Result<EnumZone, String> {
    let mut best: Option<(Type, u64, u64)> = None;
    for p in payloads.iter().flatten() {
        let (psize, palign) = layout_size_and_align_rec(p, custom, visiting)?;
        if psize > 0
            && best
                .as_ref()
                .is_none_or(|(_, best_size, _)| psize > *best_size)
        {
            best = Some((p.clone(), psize, palign));
        }
    }
    Ok(match best {
        Some((ty, size, align)) => EnumZone {
            ty: Some(ty),
            size,
            align,
        },
        None => EnumZone {
            ty: None,
            size: 0,
            align: 1,
        },
    })
}

/// Taille (en octets) et alignement naturel (en octets) d'un type, pour
/// `मात्रा` (sizeof) et `विस्थापनम्` (offsetof). Suit l'agencement naturel
/// de LLVM (N9) : chaque champ est aligné sur son propre alignement, la
/// taille de l'agrégat est arrondie à l'alignement maximal de ses champs.
/// Une `जाति` a un tag `i64` en tête suivi de la zone du plus grand payload,
/// arrondie au multiple de 8.
pub fn layout_size_and_align(ty: &Type, custom: &CustomResolver<'_>) -> Result<(u64, u64), String> {
    layout_size_and_align_rec(ty, custom, &mut Vec::new())
}

/// Profondeur maximale d'imbrication de types personnalisés dans le
/// calcul de layout : les cycles par valeur sont déjà refusés, mais une
/// chaîne S1 contenant S2 contenant S3… de N niveaux ferait descendre la
/// récursion de N — un plafond explicite donne un diagnostic au lieu d'un
/// débordement de pile sur un usage bibliothèque (la pile du pilote est
/// grande, celle du LSP ou d'un hôte ne l'est pas forcément).
const MAX_CUSTOM_LAYOUT_DEPTH: usize = 128;

fn layout_size_and_align_rec(
    ty: &Type,
    custom: &CustomResolver<'_>,
    visiting: &mut Vec<String>,
) -> Result<(u64, u64), String> {
    // `visiting` ne porte que les types personnalisés du chemin courant :
    // sa longueur est la profondeur effective de récursion.
    if visiting.len() > MAX_CUSTOM_LAYOUT_DEPTH {
        return Err(format!(
            "imbrication de types trop profonde (plus de {} niveaux de रूपम्/जाति) : découpez la structure",
            MAX_CUSTOM_LAYOUT_DEPTH
        ));
    }
    match ty {
        Type::Int(k) => {
            let n = k.bits() as u64 / 8;
            Ok((n, n))
        }
        Type::Float(f) => match f {
            FloatKind::F32 => Ok((4, 4)),
            FloatKind::F64 => Ok((8, 8)),
        },
        Type::Index { base, .. } => layout_size_and_align_rec(base, custom, visiting),
        Type::RelRef { bits, .. } => Ok(((bits / 8) as u64, ((bits / 8) as u64).max(1))),
        Type::Satyam => Ok((1, 1)),
        Type::Nadi
        | Type::Shreni(_)
        | Type::FrozenArray(_)
        | Type::DynBoundedArray(_)
        | Type::VarintArray(_)
        | Type::GrowShrinkArray(_)
        | Type::Queue(_)
        | Type::Pratijna(_)
        | Type::Ref { .. }
        | Type::Vidhi { .. } => Ok((8, 8)),
        Type::Custom(name) => {
            if visiting.iter().any(|n| n == name) {
                return Err(format!("type récursif par valeur : '{}'", name));
            }
            match custom(name) {
                Some(CustomDef::Struct(fields, align)) => {
                    visiting.push(name.clone());
                    let res = layout_struct_rec(fields, align, custom, visiting);
                    visiting.pop();
                    res
                }
                Some(CustomDef::Enum(payloads)) => {
                    visiting.push(name.clone());
                    let zone = enum_payload_zone_rec(&payloads, custom, visiting);
                    visiting.pop();
                    let zone = zone?;
                    let total = 8u64
                        .checked_add(zone.size)
                        .ok_or_else(|| "taille de जाति débordante".to_string())?;
                    let size = total
                        .div_ceil(8)
                        .checked_mul(8)
                        .ok_or_else(|| "taille de जाति débordante".to_string())?;
                    Ok((size, 8))
                }
                None => Err(format!("type inconnu '{name}'")),
            }
        }
        Type::Slice(_) => Ok((16, 8)), // vue { adresse, longueur }
        Type::FixedArray(elem, k) => {
            let (es, ea) = layout_size_and_align_rec(elem, custom, visiting)?;
            es.checked_mul(*k)
                .map(|n| (n, ea))
                .ok_or_else(|| "taille de tableau fixe débordante".to_string())
        }
        Type::BoundedArray(elem, k) => {
            // En-tête `i64 len` (8 octets) suivi des `k` éléments en ligne.
            let (es, ea) = layout_size_and_align_rec(elem, custom, visiting)?;
            let align = ea.max(8);
            let data_off = 8u64.div_ceil(ea) * ea;
            let total = es
                .checked_mul(*k)
                .and_then(|n| data_off.checked_add(n))
                .ok_or_else(|| "taille de tableau borné débordante".to_string())?;
            let size = total
                .div_ceil(align)
                .checked_mul(align)
                .ok_or_else(|| "taille de tableau borné débordante".to_string())?;
            Ok((size, align))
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

/// Taille maximale d'un objet alloué en ligne (tableau fixe, structure, जाति) :
/// au-delà, le type LLVM agrégat devient déraisonnable pour `llc`.
pub const MAX_INLINE_TYPE_BYTES: u64 = 64 * 1024 * 1024;

/// Refuse un type dont la taille en ligne dépasserait
/// [`MAX_INLINE_TYPE_BYTES`], ainsi qu'un cycle par valeur.
pub fn check_inline_size<'a>(ty: &Type, custom: &'a CustomResolver<'a>) -> Result<(), String> {
    InlineSizeChecker::new(custom).check(ty)
}

/// Vérification des tailles en ligne, **avec mémoire** : la taille d'une
/// structure ou d'une जाति est calculée une fois pour toutes par
/// vérificateur. À réutiliser pour tous les types d'un même programme.
///
/// Sans mémoire, une chaîne de N structures `S_i { f: S_{i-1} }` coûtait
/// O(N³) — N vérifications, chacune O(N) de profondeur, chacune un
/// parcours linéaire de la pile des types en cours à chaque niveau : 5 000
/// structures demandaient 23 secondes, 10 000 ne terminaient pas.
pub struct InlineSizeChecker<'a> {
    custom: &'a CustomResolver<'a>,
    /// Tailles déjà calculées, par nom de type : `None` quand le type n'a
    /// pas de taille connue (générique non spécialisé). Les erreurs ne sont
    /// pas mémorisées.
    sizes: HashMap<String, Option<u64>>,
}

impl<'a> InlineSizeChecker<'a> {
    pub fn new(custom: &'a CustomResolver<'a>) -> Self {
        Self {
            custom,
            sizes: HashMap::new(),
        }
    }

    /// Vérifie un type (mêmes règles que [`check_inline_size`]).
    pub fn check(&mut self, ty: &Type) -> Result<(), String> {
        if let Some(bytes) = self.size(ty, &mut Vec::new())?
            && bytes > MAX_INLINE_TYPE_BYTES
        {
            return Err(format!(
                "type trop grand pour être alloué en ligne : {} octets (maximum {})",
                bytes, MAX_INLINE_TYPE_BYTES
            ));
        }
        Ok(())
    }

    fn size(&mut self, ty: &Type, visiting: &mut Vec<String>) -> Result<Option<u64>, String> {
        if visiting.len() > MAX_CUSTOM_LAYOUT_DEPTH {
            return Err(format!(
                "imbrication de types trop profonde (plus de {} niveaux de रूपम्/जाति) : découpez la structure",
                MAX_CUSTOM_LAYOUT_DEPTH
            ));
        }
        match ty {
            Type::Int(k) => Ok(Some(k.bits() as u64 / 8)),
            Type::Float(FloatKind::F32) => Ok(Some(4)),
            Type::Float(FloatKind::F64) => Ok(Some(8)),
            Type::Index { base, .. } => self.size(base, visiting),
            Type::RelRef { bits, .. } => Ok(Some((bits / 8) as u64)),
            Type::Satyam => Ok(Some(1)),
            Type::Nadi
            | Type::Shreni(_)
            | Type::FrozenArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::GrowShrinkArray(_)
            | Type::Queue(_)
            | Type::Pratijna(_)
            | Type::Ref { .. }
            | Type::Vidhi { .. } => Ok(Some(8)),
            Type::Slice(_) => Ok(Some(16)),
            Type::FixedArray(elem, k) => {
                Ok(self.size(elem, visiting)?.map(|e| e.saturating_mul(*k)))
            }
            Type::BoundedArray(elem, k) => Ok(self
                .size(elem, visiting)?
                .map(|e| 8u64.saturating_add(e.saturating_mul(*k)))),
            Type::Custom(name) => {
                if let Some(cached) = self.sizes.get(name) {
                    return Ok(*cached);
                }
                if visiting.iter().any(|n| n == name) {
                    return Err(format!("type récursif par valeur : '{}'", name));
                }
                let Some(def) = (self.custom)(name) else {
                    return Ok(None);
                };
                let bytes = match def {
                    CustomDef::Struct(fields, align) => {
                        visiting.push(name.clone());
                        let mut offset = 0u64;
                        let mut known = true;
                        for (_, fty) in fields {
                            match self.size(fty, visiting) {
                                Ok(Some(fsize)) => {
                                    let falign = fsize.clamp(1, 8);
                                    // Saturation : un débordement devient « trop
                                    // grand » au lieu de contourner silencieusement
                                    // la borne.
                                    offset = offset
                                        .div_ceil(falign)
                                        .saturating_mul(falign)
                                        .saturating_add(fsize);
                                }
                                Ok(None) => {
                                    known = false;
                                    break;
                                }
                                Err(e) => {
                                    visiting.pop();
                                    return Err(e);
                                }
                            }
                        }
                        visiting.pop();
                        known.then(|| {
                            let a = align.max(1);
                            offset.div_ceil(a).saturating_mul(a)
                        })
                    }
                    CustomDef::Enum(payloads) => {
                        visiting.push(name.clone());
                        let mut max_payload = 0u64;
                        // Contrat du checker (taille `None` quand elle
                        // n'est pas connue) : un payload à taille inconnue
                        // (paramètre de type, générique non spécialisé)
                        // rend l'enum entière inconnue — pas une taille
                        // partielle sous-estimée, qui contournerait le
                        // plafond 64 Mio après spécialisation.
                        let mut known = true;
                        for pty in payloads.iter().flatten() {
                            match self.size(pty, visiting) {
                                Ok(Some(psize)) => max_payload = max_payload.max(psize),
                                Ok(None) => {
                                    known = false;
                                    break;
                                }
                                Err(e) => {
                                    visiting.pop();
                                    return Err(e);
                                }
                            }
                        }
                        visiting.pop();
                        if !known {
                            return Ok(None);
                        }
                        let total = 8u64.saturating_add(max_payload);
                        Some(total.div_ceil(8).saturating_mul(8))
                    }
                };
                self.sizes.insert(name.clone(), bytes);
                Ok(bytes)
            }
            Type::Shunyam | Type::Tuple(_) | Type::TypeParam(_) | Type::Generic { .. } => Ok(None),
        }
    }
}

/// Agencement d'une structure (रूपम्) : taille totale et alignement.
/// `fields` est la liste ordonnée des champs (nom, type).
pub fn layout_struct(
    fields: &[(String, Type)],
    custom: &CustomResolver<'_>,
) -> Result<(u64, u64), String> {
    layout_struct_rec(fields, 0, custom, &mut Vec::new())
}

fn layout_struct_rec(
    fields: &[(String, Type)],
    align_decl: u64,
    custom: &CustomResolver<'_>,
    visiting: &mut Vec<String>,
) -> Result<(u64, u64), String> {
    let mut offset = 0u64;
    let mut max_align = 1u64;
    for (_, fty) in fields {
        let (fsize, falign) = layout_size_and_align_rec(fty, custom, visiting)?;
        offset = offset
            .div_ceil(falign)
            .checked_mul(falign)
            .and_then(|o| o.checked_add(fsize))
            .ok_or_else(|| "taille de structure débordante".to_string())?;
        max_align = max_align.max(falign);
    }
    let max_align = max_align.max(align_decl.max(1));
    let size = offset
        .div_ceil(max_align)
        .checked_mul(max_align)
        .ok_or_else(|| "taille de structure débordante".to_string())?;
    Ok((size, max_align))
}

/// Décalage en octets d'un champ dans une structure.
/// `fields` est la liste ordonnée des champs (nom, type).
pub fn layout_field_offset(
    fields: &[(String, Type)],
    field: &str,
    custom: &CustomResolver<'_>,
) -> Result<u64, String> {
    let mut visiting = Vec::new();
    let mut offset = 0u64;
    for (fname, fty) in fields {
        let (fsize, ftalign) = layout_size_and_align_rec(fty, custom, &mut visiting)?;
        let aligned = offset
            .div_ceil(ftalign)
            .checked_mul(ftalign)
            .ok_or_else(|| "taille de structure débordante".to_string())?;
        if fname == field {
            return Ok(aligned);
        }
        offset = aligned
            .checked_add(fsize)
            .ok_or_else(|| "taille de structure débordante".to_string())?;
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
        assert_eq!(
            layout_size_and_align(&Type::Pratijna(Box::new(Type::Int(IntKind::I64))), empty),
            Ok((8, 8))
        );
        assert_eq!(
            layout_size_and_align(&Type::Shreni(Box::new(Type::Int(IntKind::U8))), empty),
            Ok((8, 8))
        );

        // शून्यम् et Tuple n'ont pas de taille.
        assert!(layout_size_and_align(&Type::Shunyam, empty).is_err());
        assert!(layout_size_and_align(&Type::Tuple(vec![]), empty).is_err());

        // `जाति` en ligne : sans payload = 8 octets, payload scalaire = 16,
        // payload `रूपम्` de 16 octets = 24.
        let bindu_fields = [
            ("x".to_string(), Type::Int(IntKind::I64)),
            ("y".to_string(), Type::Int(IntKind::I64)),
        ];
        let bindu_fields: &[(String, Type)] = &bindu_fields;
        let enum_resolver: &CustomResolver<'_> = &|name| match name {
            "Rien" => Some(CustomDef::Enum(vec![None, None])),
            "Un" => Some(CustomDef::Enum(vec![Some(Type::Int(IntKind::U8)), None])),
            "Pt2" => Some(CustomDef::Struct(bindu_fields, 0)),
            "Pt" => Some(CustomDef::Enum(vec![
                Some(Type::Custom("Pt2".to_string())),
                None,
            ])),
            "Egal" => Some(CustomDef::Enum(vec![
                Some(Type::Int(IntKind::I64)),
                Some(Type::Float(FloatKind::F64)),
            ])),
            "Zero" => Some(CustomDef::Enum(vec![
                Some(Type::FixedArray(Box::new(Type::Int(IntKind::I64)), 0)),
                None,
            ])),
            _ => None,
        };
        assert_eq!(
            layout_size_and_align(&Type::Custom("Rien".to_string()), enum_resolver),
            Ok((8, 8))
        );
        assert_eq!(
            layout_size_and_align(&Type::Custom("Un".to_string()), enum_resolver),
            Ok((16, 8))
        );
        assert_eq!(
            layout_size_and_align(&Type::Custom("Pt".to_string()), enum_resolver),
            Ok((24, 8))
        );
        assert_eq!(
            enum_payload_zone(&[None, None], enum_resolver),
            Ok(EnumZone {
                ty: None,
                size: 0,
                align: 1,
            })
        );
        assert_eq!(
            enum_payload_zone(
                &[
                    Some(Type::Int(IntKind::I64)),
                    Some(Type::Float(FloatKind::F64))
                ],
                enum_resolver
            ),
            Ok(EnumZone {
                ty: Some(Type::Int(IntKind::I64)),
                size: 8,
                align: 8,
            })
        );
        assert_eq!(
            layout_size_and_align(&Type::Custom("Zero".to_string()), enum_resolver),
            Ok((8, 8))
        );
        assert!(
            layout_size_and_align(&Type::Custom("Inconnu".to_string()), enum_resolver).is_err()
        );

        // Structure avec deux champs i64 : 16 octets, alignement 8.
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
    fn inline_size_checker_is_linear_on_struct_chains() {
        // Revue du 13/12 (M1) : une chaîne de N structures `S_i { f: S_{i-1} }`
        // coûtait O(N³) (5 000 : 23 s ; 10 000 : pas de terme). Avec la
        // mémoire du vérificateur, chaque taille est calculée une fois.
        let n = 20_000u64;
        /// (nom, champs, alignement déclaré)
        type StructDef = (String, Vec<(String, Type)>, u64);
        let mut defs: Vec<StructDef> = Vec::with_capacity(n as usize + 1);
        defs.push((
            "S0".to_string(),
            vec![("x".to_string(), Type::Int(IntKind::I64))],
            0,
        ));
        for i in 1..n {
            defs.push((
                format!("S{i}"),
                vec![("f".to_string(), Type::Custom(format!("S{}", i - 1)))],
                0,
            ));
        }
        let resolver: &CustomResolver<'_> = &|name: &str| {
            name.strip_prefix('S')?
                .parse::<usize>()
                .ok()
                .and_then(|i| defs.get(i))
                .map(|(_, fields, align)| CustomDef::Struct(fields.as_slice(), *align))
        };
        let mut checker = InlineSizeChecker::new(resolver);
        let started = std::time::Instant::now();
        for (key, _, _) in &defs {
            checker
                .check(&Type::Custom(key.clone()))
                .unwrap_or_else(|e| panic!("{key} : {e}"));
        }
        // Chaque `S_i` n'a qu'un champ (le précédent) : 8 octets, mais
        // chacun doit avoir été calculé.
        assert_eq!(checker.sizes.len(), n as usize);
        assert_eq!(
            checker.size(&Type::Custom(format!("S{}", n - 1)), &mut Vec::new()),
            Ok(Some(8))
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "trop lent : {:?}",
            started.elapsed()
        );
        // Sans mémoire (une vérification par appel), le même travail est
        // quadratique : la fonction de confort garde ce comportement borné.
        assert!(check_inline_size(&Type::Custom("S100".to_string()), resolver).is_ok());
    }

    #[test]
    fn test_check_inline_size_saturates() {
        let empty: &CustomResolver<'_> = &|_| None;

        // 8 octets × 2^62 dépasse u64 : la taille sature et le type est
        // refusé au lieu de contourner la borne par un `checked_mul` nul.
        let huge = Type::FixedArray(Box::new(Type::Int(IntKind::I64)), 1 << 62);
        assert!(check_inline_size(&huge, empty).is_err());

        // Une structure contenant ce tableau fixe est refusée aussi.
        let fields = [("a".to_string(), huge.clone())];
        let fields: &[(String, Type)] = &fields;
        let resolver: &CustomResolver<'_> = &|name| match name {
            "Grand" => Some(CustomDef::Struct(fields, 0)),
            "GrandEnum" => Some(CustomDef::Enum(vec![Some(huge.clone()), None])),
            "Cycle" => Some(CustomDef::Enum(vec![
                Some(Type::Custom("Cycle".to_string())),
                None,
            ])),
            _ => None,
        };
        assert!(check_inline_size(&Type::Custom("Grand".to_string()), resolver).is_err());
        assert!(check_inline_size(&Type::Custom("GrandEnum".to_string()), resolver).is_err());

        // Un cycle est refusé proprement sans boucler.
        assert!(layout_size_and_align(&Type::Custom("Cycle".to_string()), resolver).is_err());
        assert!(check_inline_size(&Type::Custom("Cycle".to_string()), resolver).is_err());

        // Un tableau raisonnable reste accepté.
        let petit = Type::FixedArray(Box::new(Type::Int(IntKind::I64)), 4);
        assert!(check_inline_size(&petit, empty).is_ok());
    }
}
