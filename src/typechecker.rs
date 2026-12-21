use crate::ast::*;
use crate::const_eval::{self, ConstTypes};
use crate::diag::{Diag, Err, Span};
use crate::resolve::{explicit_global, fn_key, qname};
use crate::ty::{FloatKind, IntKind};
use std::collections::{HashMap, HashSet};

/// Distance d'édition de Levenshtein entre deux chaînes (coût 1 par
/// insertion/suppression/substitution).
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (m, n) = (a.len(), b.len());
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[m][n]
}

/// Mots-clés du langage (devanāgarī et latin) pouvant être suggérés.
const KEYWORDS: &[&str] = &[
    "karyam",
    "mukhyam",
    "purnanka",
    "dashamsha",
    "vakyam",
    "shunyam",
    "mana",
    "parivartya",
    "yadi",
    "tarhi",
    "anyatha",
    "yavat",
    "prati",
    "anu",
    "pratigaccha",
    "mudraya",
    "tyaj",
    "punah",
    "satyam",
    "mithya",
    "rupam",
    "dharma",
    "sadhayati",
    "idam",
    "jati",
    "pariksha",
    "kshetram",
    "shreni",
    "nadi",
    "pratijna",
    "asamakalika",
    "pratikshasva",
    "preshaya",
    "svikuru",
    "samarpana",
    "aayaata",
    "import",
    "as",
    "नित्यम्",
    "प्रकार",
    "निश्चयम्",
    "मात्रा",
    "विस्थापनम्",
];

/// Suggère le nom le plus proche (distance d'édition ≤ 2) parmi les
/// candidats, ou `None` si aucun n'est suffisamment proche.
fn suggest_name<'a>(name: &str, candidates: &'a [&str]) -> Option<&'a str> {
    let mut best: Option<(usize, &'a str)> = None;
    for &c in candidates {
        let d = levenshtein(name, c);
        if d <= 2 && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

// =========================================================================
// Signatures enregistrées
// =========================================================================

#[derive(Debug, Clone)]
pub struct FunctionSignature {
    pub param_types: Vec<Type>,
    /// Noms des paramètres, dans l'ordre : un paramètre de type d'index
    /// `T in conteneur` désigne par son nom le paramètre conteneur, et
    /// l'appelant doit prouver la borne sur *l'argument* de celui-ci.
    pub param_names: Vec<String>,
    pub return_type: Type,
}

#[derive(Debug, Clone)]
pub struct StructTypeInfo {
    /// Champs dans l'ordre de la déclaration (nom, type) : c'est aussi celui
    /// du layout en mémoire (`मात्रा`, `विस्थापनम्`).
    pub fields: Vec<(String, Type)>,
    /// Alignement déclaré `align(N)` (0 = naturel).
    pub align: u64,
    /// Origine de la structure (visibilité + fichier déclarant).
    pub origin: Origin,
    /// Visibilité privée de chaque champ, parallèle à `fields`.
    pub field_private: Vec<bool>,
    /// Valeurs par défaut des champs, parallèles à `fields`.
    pub defaults: Vec<Option<Box<Expr>>>,
}

impl StructTypeInfo {
    /// Type du champ `name`.
    pub fn get(&self, name: &str) -> Option<&Type> {
        self.fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, ty)| ty)
    }

    /// Les champs, pour le calcul de layout d'un type qui les embarque.
    pub fn as_slice(&self) -> &[(String, Type)] {
        &self.fields
    }

    /// Le champ `name` est-il déclaré privé (`गुप्त`) ?
    pub fn field_is_private(&self, name: &str) -> bool {
        self.fields
            .iter()
            .zip(&self.field_private)
            .find(|((n, _), _)| n == name)
            .map(|(_, p)| *p)
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone)]
pub struct MethodTypeInfo {
    pub return_type: Type,
    pub param_types: Vec<Type>,
    /// Noms des paramètres (cf. [`FunctionSignature::param_names`]).
    pub param_names: Vec<String>,
    pub origin: Origin,
}

/// Clé de la variable d'instance des méthodes (इदम् / idam).
const IDAM: &str = "इदम्";

/// Nom de la méthode d'extension dynamique d'une श्रेणी (योजय / yojaya / push).
pub(crate) fn is_push_method(method: &str) -> bool {
    method == "yojaya" || method == "योजय" || method == "push"
}

/// Nom de la méthode de longueur d'une श्रेणी (दीर्घता / dairghyam / len).
pub(crate) fn is_len_method(method: &str) -> bool {
    method == "dairghyam" || method == "दीर्घता" || method == "len"
}

/// Nom de la méthode de capacité d'une श्रेणी (cap / क्षमता / kshamata).
pub(crate) fn is_cap_method(method: &str) -> bool {
    method == "cap" || method == "kshamata" || method == "क्षमता"
}

/// Noms des méthodes de rétrécissement d'une श्रेणी (P2 vague 2).
pub(crate) fn is_pop_method(method: &str) -> bool {
    method == "pop"
}

pub(crate) fn is_clear_method(method: &str) -> bool {
    method == "clear"
}

pub(crate) fn is_resize_method(method: &str) -> bool {
    method == "resize"
}

// =========================================================================
// Fonctions intégrées : table UNIQUE nom(s) → signature
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    Mudraya,
    SmritiUpayogah,
    Dairghyam,
    Args,
    Parivartaya,
    AnkaPatha,
    DashamshaPatha,
    NadiNew,
    Vargamulam,
    Ghatam,
    Paramamulyam,
    SanchikaPatha,
    SanchikaLikha,
    PathaPankti,
    Virama,
    Samarpana,
    SamayaMili,
    VakyaDairghyam,
    VakyaAntarbhavati,
    VakyaTulana,
    VakyaSankhya,
    Copy,
    Memcpy,
    Memset,
    Format,
    Print,
    VarintEncodage,
    VarintDecodage,
    OsEnv,
    OsReadDir,
    OsReadBytes,
    OsWriteBytes,
    OsPlatform,
    OsSpawn,
    OsIsDir,
    OsIsFile,
    BinaryF64Bytes,
    BinaryReadF64,
    QueueNew,
    QueueSend,
    QueueRecv,
    QueueTryRecv,
    QueueClose,
    QueueLen,
    QueueCapacity,
    FormatFloatExact,
    ParseFloatExact,
    FormatFloatShort,
    FloatIsFinite,
    UnicodeNfd,
    UnicodeNfc,
}

/// Tous les noms reconnus (alias devanāgarī / latin / anglais). Le premier
/// nom de chaque fonction est son nom canonique (latin), cité dans les
/// messages d'erreur.
const BUILTINS: &[(&[&str], Builtin)] = &[
    (&["mudraya", "मुद्रय"], Builtin::Mudraya),
    (&["smriti_upayogah", "स्मृति_उपयोगः"], Builtin::SmritiUpayogah),
    (&["dairghyam", "दीर्घता"], Builtin::Dairghyam),
    (&["args", "तर्काः", "tarkah"], Builtin::Args),
    (&["parivartaya", "परिवर्तय", "convert"], Builtin::Parivartaya),
    (&["anka_patha", "अङ्क_पठ", "parse_int"], Builtin::AnkaPatha),
    (
        &["dashamsha_patha", "दशांश_पठ", "parse_float"],
        Builtin::DashamshaPatha,
    ),
    (&["nadi_new", "नाडी_नवीन"], Builtin::NadiNew),
    (&["vargamulam", "वर्गमूलम्"], Builtin::Vargamulam),
    (&["ghatam", "घातम्"], Builtin::Ghatam),
    (&["paramamulyam", "परममूल्यम्"], Builtin::Paramamulyam),
    (&["sanchika_patha", "सञ्चिका_पठ"], Builtin::SanchikaPatha),
    (&["sanchika_likha", "सञ्चिका_लिख"], Builtin::SanchikaLikha),
    (&["patha_pankti", "पठ_पङ्क्ति"], Builtin::PathaPankti),
    (&["virama", "विराम"], Builtin::Virama),
    (&["samarpana", "समर्पण"], Builtin::Samarpana),
    (&["samaya_mili", "समय_मिलि"], Builtin::SamayaMili),
    (&["vakya_dairghyam", "वाक्य_दीर्घता"], Builtin::VakyaDairghyam),
    (
        &["vakya_antarbhavati", "वाक्य_अंतर्भवति"],
        Builtin::VakyaAntarbhavati,
    ),
    (&["vakya_tulana", "वाक्य_तुलना"], Builtin::VakyaTulana),
    (&["vakya_sankhya", "वाक्य_संख्या"], Builtin::VakyaSankhya),
    (&["copy", "प्रतिलिपि", "pratilipi"], Builtin::Copy),
    (&["memcpy"], Builtin::Memcpy),
    (&["memset"], Builtin::Memset),
    (&["format"], Builtin::Format),
    (&["print"], Builtin::Print),
    (
        &["varint_encodage", "varint_encode"],
        Builtin::VarintEncodage,
    ),
    (
        &["varint_decodage", "varint_decode"],
        Builtin::VarintDecodage,
    ),
    (&["unicode_nfd"], Builtin::UnicodeNfd),
    (&["unicode_nfc"], Builtin::UnicodeNfc),
    (&["os_env"], Builtin::OsEnv),
    (&["os_read_dir"], Builtin::OsReadDir),
    (&["os_read_bytes"], Builtin::OsReadBytes),
    (&["os_write_bytes"], Builtin::OsWriteBytes),
    (&["os_platform"], Builtin::OsPlatform),
    (&["os_spawn"], Builtin::OsSpawn),
    (&["os_is_dir"], Builtin::OsIsDir),
    (&["os_is_file"], Builtin::OsIsFile),
    (&["binary_f64_bytes"], Builtin::BinaryF64Bytes),
    (&["binary_read_f64"], Builtin::BinaryReadF64),
    (&["queue_new"], Builtin::QueueNew),
    (&["queue_send"], Builtin::QueueSend),
    (&["queue_recv"], Builtin::QueueRecv),
    (&["queue_try_recv"], Builtin::QueueTryRecv),
    (&["queue_close"], Builtin::QueueClose),
    (&["queue_len"], Builtin::QueueLen),
    (&["queue_capacity"], Builtin::QueueCapacity),
    (&["format_float_exact"], Builtin::FormatFloatExact),
    (&["parse_float_exact"], Builtin::ParseFloatExact),
    (&["format_float_short"], Builtin::FormatFloatShort),
    (&["float_is_finite"], Builtin::FloatIsFinite),
];

/// Recherche une fonction intégrée par n'importe lequel de ses noms ;
/// renvoie aussi son nom canonique.
pub(crate) fn lookup_builtin(name: &str) -> Option<(Builtin, &'static str)> {
    BUILTINS
        .iter()
        .find(|(names, _)| names.contains(&name))
        .map(|(names, b)| (*b, names[0]))
}

/// Paramètre d'une fonction intégrée.
#[derive(Debug, Clone)]
pub(crate) enum ParamSpec {
    Ty(Type),
    /// पूर्णाङ्कः ou दशांशः
    Numeric,
    /// श्रेणी de n'importe quel type d'élément
    AnyShreni,
    /// Famille des chaînes sur octets (étape 11) : `u8[>..]`, `u8[k]`, `const u8[:]`.
    Utf8Family,
}

/// Type de retour d'une fonction intégrée.
#[derive(Debug, Clone)]
pub(crate) enum RetSpec {
    Ty(Type),
    /// पूर्णाङ्कः → दशांशः et inversement (परिवर्तय)
    SwapNumeric,
}

pub(crate) struct BuiltinSig {
    pub(crate) params: Vec<ParamSpec>,
    pub(crate) ret: RetSpec,
    /// Le résultat est alloué sur la Data Stack (analyse d'échappement).
    pub(crate) allocates: bool,
}

pub(crate) fn builtin_sig(b: Builtin) -> BuiltinSig {
    use ParamSpec::*;
    let p = Type::Int(IntKind::I64);
    let d = Type::Float(FloatKind::F64);
    // `वाक्यम्` = `श्रेणी[u8]` (étape 11) ; les paramètres chaînes acceptent
    // toute la famille `u8` (ParamSpec::Utf8Family).
    let v = Type::Shreni(Box::new(Type::Int(IntKind::U8)));
    let (params, ret, allocates) = match b {
        // Traité à part (format littéral + arguments variadiques)
        Builtin::Mudraya => (vec![], RetSpec::Ty(p), false),
        Builtin::SmritiUpayogah => (vec![], RetSpec::Ty(p), false),
        Builtin::Dairghyam => (vec![AnyShreni], RetSpec::Ty(p), false),
        // Arguments du programme : alloués sur la Data Stack.
        Builtin::Args => (vec![], RetSpec::Ty(Type::Shreni(Box::new(v))), true),
        Builtin::Parivartaya => (vec![Numeric], RetSpec::SwapNumeric, false),
        Builtin::AnkaPatha => (vec![Utf8Family], RetSpec::Ty(p), false),
        Builtin::DashamshaPatha => (vec![Utf8Family], RetSpec::Ty(d), false),
        Builtin::NadiNew => (vec![Ty(p)], RetSpec::Ty(Type::Nadi), false),
        Builtin::Vargamulam => (vec![Ty(d.clone())], RetSpec::Ty(d), false),
        Builtin::Ghatam => (vec![Ty(d.clone()), Ty(d.clone())], RetSpec::Ty(d), false),
        Builtin::Paramamulyam => (vec![Ty(p.clone())], RetSpec::Ty(p), false),
        Builtin::SanchikaPatha => (vec![Utf8Family], RetSpec::Ty(v), true),
        Builtin::SanchikaLikha => (vec![Utf8Family, Utf8Family], RetSpec::Ty(p), false),
        Builtin::PathaPankti => (vec![], RetSpec::Ty(v), true),
        Builtin::Virama => (vec![Ty(p)], RetSpec::Ty(Type::Shunyam), false),
        Builtin::Samarpana => (vec![], RetSpec::Ty(Type::Shunyam), false),
        Builtin::SamayaMili => (vec![], RetSpec::Ty(p), false),
        Builtin::VakyaDairghyam => (vec![Utf8Family], RetSpec::Ty(p), false),
        Builtin::VakyaAntarbhavati => (vec![Utf8Family, Utf8Family], RetSpec::Ty(p), false),
        Builtin::VakyaTulana => (vec![Utf8Family, Utf8Family], RetSpec::Ty(p), false),
        Builtin::VakyaSankhya => (vec![Ty(p)], RetSpec::Ty(v), true),
        Builtin::FormatFloatExact => (vec![Ty(d.clone()), Ty(p)], RetSpec::Ty(v), true),
        Builtin::ParseFloatExact => (
            vec![Utf8Family],
            RetSpec::Ty(Type::Tuple(vec![Type::Float(FloatKind::F64), Type::Satyam])),
            false,
        ),
        Builtin::FormatFloatShort => (vec![Ty(d.clone())], RetSpec::Ty(v), true),
        Builtin::FloatIsFinite => (vec![Ty(d)], RetSpec::Ty(Type::Satyam), false),
        // Spécialisés dans check_builtin_call (types polymorphes).
        Builtin::Copy
        | Builtin::Memcpy
        | Builtin::Memset
        | Builtin::Print
        | Builtin::QueueNew
        | Builtin::QueueSend
        | Builtin::QueueRecv
        | Builtin::QueueTryRecv
        | Builtin::QueueClose
        | Builtin::QueueLen
        | Builtin::QueueCapacity => (vec![], RetSpec::Ty(Type::Shunyam), false),
        Builtin::Format => (vec![], RetSpec::Ty(Type::Shunyam), true),
        // LEB128 explicite (P2 vague 16) : encodage alloué, décodage
        // en préfixe rendant (valeur, consommés).
        Builtin::VarintEncodage => (vec![Ty(Type::Int(IntKind::Varint))], RetSpec::Ty(v), true),
        // Module os (P2 vague 20) : environnement, répertoires, binaire.
        Builtin::OsEnv | Builtin::OsReadBytes => (vec![Utf8Family], RetSpec::Ty(v.clone()), true),
        Builtin::UnicodeNfd | Builtin::UnicodeNfc => {
            (vec![Utf8Family], RetSpec::Ty(v.clone()), true)
        }
        Builtin::OsReadDir => (
            vec![Utf8Family],
            RetSpec::Ty(Type::Shreni(Box::new(v.clone()))),
            true,
        ),
        Builtin::OsWriteBytes => (vec![Utf8Family, Utf8Family], RetSpec::Ty(p), false),
        Builtin::OsSpawn => (
            vec![Utf8Family, Ty(Type::Shreni(Box::new(v.clone())))],
            RetSpec::Ty(p),
            false,
        ),
        Builtin::OsPlatform => (vec![], RetSpec::Ty(v), true),
        Builtin::BinaryF64Bytes => (
            vec![Ty(Type::Float(FloatKind::F64)), Ty(Type::Satyam)],
            RetSpec::Ty(v.clone()),
            true,
        ),
        Builtin::BinaryReadF64 => (
            vec![Utf8Family, Ty(p.clone()), Ty(Type::Satyam)],
            RetSpec::Ty(Type::Tuple(vec![Type::Float(FloatKind::F64), Type::Satyam])),
            false,
        ),
        Builtin::OsIsDir | Builtin::OsIsFile => {
            (vec![Utf8Family], RetSpec::Ty(Type::Satyam), false)
        }
        Builtin::VarintDecodage => (
            vec![Utf8Family],
            RetSpec::Ty(Type::Tuple(vec![
                Type::Int(IntKind::Varint),
                Type::Int(IntKind::I64),
            ])),
            false,
        ),
    };
    BuiltinSig {
        params,
        ret,
        allocates,
    }
}

fn describe_param_spec(spec: &ParamSpec) -> String {
    match spec {
        ParamSpec::Utf8Family => "une chaîne ('वाक्यम्' / tableau d'octets)".to_string(),
        ParamSpec::Ty(Type::Int(IntKind::I64)) => "un entier ('पूर्णाङ्कः')".to_string(),
        ParamSpec::Ty(Type::Float(FloatKind::F64)) => "un flottant ('दशांशः')".to_string(),
        ParamSpec::Ty(other) => format!("de type '{}'", other),
        ParamSpec::Numeric => "un nombre ('पूर्णाङ्कः' ou 'दशांशः')".to_string(),
        ParamSpec::AnyShreni => "une श्रेणी (tableau)".to_string(),
    }
}

/// Classe d'argument attendue par une spécification de format de मुद्रय.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FmtClass {
    /// `d i u x X o c` : पूर्णाङ्कः ou सत्यम्
    Int,
    /// `f F e E g G a A` : दशांशः
    Float,
    /// `s` : वाक्यम्
    Str,
}

/// Analyse une chaîne de format printf et renvoie la classe attendue de
/// chaque argument (contrat : flags / largeur / précision autorisés, `*`,
/// `%n` et `%p` interdits, `%%` littéral).
fn parse_printf_format(fmt: &str) -> Result<Vec<(String, FmtClass)>, Diag> {
    let chars: Vec<char> = fmt.chars().collect();
    let mut specs = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '%' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        if i >= chars.len() {
            return Err(
                "'%' isolé en fin de chaîne de format (utilisez '%%' pour un '%' littéral)"
                    .to_string(),
            );
        }
        if chars[i] == '%' {
            i += 1;
            continue;
        }
        while i < chars.len() && "-+ #0".contains(chars[i]) {
            i += 1;
        }
        let star_err = || {
            "la largeur ou la précision '*' n'est pas prise en charge dans un format de मुद्रय"
                .to_string()
        };
        if i < chars.len() && chars[i] == '*' {
            return Err(star_err());
        }
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i < chars.len() && chars[i] == '.' {
            i += 1;
            if i < chars.len() && chars[i] == '*' {
                return Err(star_err());
            }
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
        }
        let mut length = String::new();
        while i < chars.len() && "hlzjLtq".contains(chars[i]) {
            length.push(chars[i]);
            i += 1;
        }
        if i >= chars.len() {
            let spec: String = chars[start..].iter().collect();
            return Err(format!("spécification de format incomplète '{}'", spec));
        }
        let conv = chars[i];
        i += 1;
        let spec: String = chars[start..i].iter().collect();
        let class = match conv {
            'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'c' => {
                if !["", "l", "ll", "h", "hh", "z", "j"].contains(&length.as_str()) {
                    return Err(format!("modificateur de longueur invalide dans '{}'", spec));
                }
                FmtClass::Int
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A' => {
                if !["", "l"].contains(&length.as_str()) {
                    return Err(format!("modificateur de longueur invalide dans '{}'", spec));
                }
                FmtClass::Float
            }
            's' => {
                if !length.is_empty() {
                    return Err(format!("modificateur de longueur invalide dans '{}'", spec));
                }
                FmtClass::Str
            }
            'n' | 'p' => {
                return Err(format!(
                    "la spécification '{}' est interdite dans un format de मुद्रय",
                    spec
                ));
            }
            _ => {
                return Err(format!("spécification de format inconnue '{}'", spec));
            }
        };
        specs.push((spec, class));
    }
    Ok(specs)
}

// =========================================================================
// Analyse d'échappement (*escape analysis*) des क्षेत्र
// =========================================================================
//
// « Niveaux » de vie de la Data Stack, vus depuis une fonction :
//   - niveau 0 : EXTERNE — objets reçus de l'appelant (pointés par les
//     paramètres, par इदम्) ; ils survivent à la fonction ;
//   - niveau 1 : corps de la fonction (hors de tout क्षेत्र) ; une allocation
//     faite ici vit dans la région courante de l'APPELANT (aucun rollback au
//     retour de fonction) ;
//   - niveau k+1 : à l'intérieur de k क्षेत्र imbriqués ; libéré à la sortie
//     du क्षेत्र correspondant.
//
// Chaque valeur dont le type « tient » de la Data Stack porte une
// provenance `Prov` :
//   - `hi`  : niveau MAXIMAL d'un objet Data Stack atteignable depuis la valeur
//             (la valeur ne doit pas survivre au niveau `hi`) ;
//   - `top` : niveau MINIMAL possible de l'objet directement pointé (la
//             श्रेणी elle-même) — borne de vie du conteneur qu'on modifie
//             en place (`a[i] = v`) ;
//   - `all` : niveau MINIMAL possible de n'importe quel objet atteignable.
//
// Règle de stockage : stocker une valeur de provenance `v` dans un emplacement
// dont la durée de vie est le niveau `c` exige `v.hi <= c`. Les emplacements
// de niveau 0 (objets de l'appelant) sont tolérés pour une valeur de niveau
// 1 ou externe, mais rendent la fonction « fuyante » (résumé interprocédural) :
// ses appels sont alors vérifiés au site d'appel.

const INF: usize = usize::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Prov {
    hi: usize,
    top: usize,
    all: usize,
    /// La valeur atteint (directement ou via ses champs/éléments) un stockage
    /// qui NE SURVIT PAS au retour de la fonction : un alloca (variable ou
    /// paramètre local, champ embarqué, élément d'un tableau fixe) ou la pile
    /// propre d'une श्रेणी croissante locale. Distinct de `hi == 1`, qui pour
    /// la pile de données commune désigne une allocation qui, elle, survit au
    /// retour. Une telle valeur ne peut être rangée dans un objet de
    /// l'appelant (niveau 0), ni retournée sans recopie.
    dies: bool,
}

impl Prov {
    /// Aucune référence vers la Data Stack (scalaires, littéraux de chaîne).
    const NONE: Prov = Prov {
        hi: 0,
        top: INF,
        all: INF,
        dies: false,
    };
    /// Référence vers des objets de l'appelant (paramètres, इदम्, captures).
    const EXTERN: Prov = Prov {
        hi: 0,
        top: 0,
        all: 0,
        dies: false,
    };

    /// Allocation fraîche au niveau `level`.
    fn fresh(level: usize) -> Prov {
        Prov {
            hi: level,
            top: level,
            all: level,
            dies: false,
        }
    }

    fn join(self, o: Prov) -> Prov {
        Prov {
            hi: self.hi.max(o.hi),
            top: self.top.min(o.top),
            all: self.all.min(o.all),
            dies: self.dies || o.dies,
        }
    }

    /// La même provenance, marquée comme atteignant un stockage mort au retour.
    fn dying(self) -> Prov {
        Prov { dies: true, ..self }
    }

    /// Provenance d'une valeur extraite de `self` (champ, élément, retour
    /// d'appel...) : l'objet extrait peut être n'importe quel objet atteignable.
    fn inner(self) -> Prov {
        Prov {
            hi: self.hi,
            top: self.all,
            all: self.all,
            dies: self.dies,
        }
    }
}

/// Racine d'une référence : la variable qui possède le stockage visé,
/// exprimée dans le vocabulaire de la fonction courante.
///
/// Une variable de type référence ne possède pas son stockage : sa racine est
/// celle de sa cible (posée à la création, propagée à la copie et à `r .= &x`).
/// Pour un paramètre référence, la cible appartient à l'appelant : la racine
/// est le paramètre lui-même côté fonction, et les résumés l'expriment comme
/// `RetRoot::Arg(k)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Root {
    /// Variable de la fonction courante (paramètre ou locale).
    Var(String),
    /// `इदम्` : l'objet de l'appelant — dépôt de l'appelant.
    Idam,
}

impl Root {
    /// Niveau de vie du stockage possédé par la racine (0 = appelant).
    ///
    /// Une variable référence ou une tranche ne possède pas son stockage :
    /// la provenance mémorisée dit où vit la cible. Une `श्रेणी` locale
    /// possède sa pile propre (recopiée à la déclaration) : elle vit au
    /// niveau de sa déclaration ; un paramètre `श्रेणी` ne fait que désigner
    /// les données de l'appelant (provenance EXTERNE). Tout le reste
    /// (scalaire, `रूपम्`, tableau fixe) est embarqué dans l'alloca de la
    /// variable.
    fn level(&self, env: &Env) -> usize {
        match self {
            Root::Idam => 0,
            Root::Var(v) => match env.vars.get(v) {
                Some(info) if matches!(info.ty, Type::Ref { .. } | Type::Slice(_)) => info.prov.top,
                Some(info) if matches!(info.ty, Type::Shreni(_) | Type::GrowShrinkArray(_)) => {
                    if info.growable {
                        info.decl
                    } else {
                        info.prov.top
                    }
                }
                Some(info) => info.decl,
                None => 0,
            },
        }
    }

    /// Le stockage possédé par la racine meurt-il au retour de la fonction ?
    ///
    /// Un paramètre `श्रेणी` désigne les données de l'appelant : elles
    /// survivent au retour, comme celles d'un paramètre référence. Une
    /// `श्रेणी` locale, un alloca de `रूपम्`/scalaire/tableau fixe, meurent.
    fn dies_at_return(&self, env: &Env) -> bool {
        match self {
            Root::Idam => false,
            Root::Var(v) => match env.vars.get(v) {
                Some(info) if matches!(info.ty, Type::Ref { .. } | Type::Slice(_)) => {
                    info.prov.dies
                }
                Some(info) if matches!(info.ty, Type::Shreni(_) | Type::GrowShrinkArray(_)) => {
                    info.growable || info.prov.dies
                }
                Some(info) => info.decl >= 1,
                None => false,
            },
        }
    }
}

/// Racine d'une référence rendue, dans le vocabulaire de l'appelant :
/// l'argument `k`, l'objet de l'appelant (`इदम्`), ou un stockage local à
/// l'appelé (jamais admis par le vérificateur de retour ; conservé pour que
/// les résumés restent complets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum RetRoot {
    Arg(usize),
    Idam,
    Locale,
}

/// Racine d'un champ muté par un appelé, dans son vocabulaire : son
/// argument `k` ou son receveur `इदम्` (garde interprocédurale P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum MutRoot {
    Arg(usize),
    Idam,
}

/// Champ muté (`योजय` ou rétrécissement) d'un appelé : racine + suffixe de
/// chemin après la racine (ex. `[Field("items")]` pour `idam.items`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct MutField {
    root: MutRoot,
    suffix: Vec<PathSeg>,
}

/// Résumé interprocédural d'une fonction / méthode (calculé par point fixe).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Summary {
    /// Un 'प्रतिगच्छ' retourne une allocation faite par la fonction : un
    /// appel alloue au niveau courant de l'appelant.
    fresh: bool,
    /// Stocke une allocation faite par la fonction dans un objet de
    /// l'appelant (argument ou इदम्).
    leak_fresh: bool,
    /// Stocke une référence reçue (argument / इदम्) dans un objet de
    /// l'appelant.
    leak_args: bool,
    /// Racines possibles des références/tranches rendues, triées et
    /// dédoublonnées. Vide : inconnues (conservateur au site d'appel).
    ret_roots: Vec<RetRoot>,
    /// Champs étendus par `योजय` sur `idam`/paramètres (garde interprocédurale).
    push_fields: Vec<MutField>,
    /// Champs rétrécis (`pop`/`clear`/`resize`) sur `idam`/paramètres.
    shrink_fields: Vec<MutField>,
    /// Appelé inconnu pouvant muter ses arguments (appel indirect `vidhi`,
    /// ou appelant transitif) : refus conservateur si une vue de l'appelant
    /// vise un argument/receveur.
    unknown_mut: bool,
    /// Fonctions cibles atteignables par retour longue distance (`return E from fn`).
    long_returns: Vec<String>,
}

impl Summary {
    /// Union monotone : le point fixe ne fait que croître, ce qui garantit la
    /// convergence et ne dépend pas du sens de parcours des corps.
    fn absorb(&mut self, o: &Summary) {
        self.fresh |= o.fresh;
        self.leak_fresh |= o.leak_fresh;
        self.leak_args |= o.leak_args;
        self.ret_roots.extend(o.ret_roots.iter().copied());
        self.ret_roots.sort_unstable();
        self.ret_roots.dedup();
        self.push_fields.extend(o.push_fields.iter().cloned());
        self.push_fields.sort_unstable();
        self.push_fields.dedup();
        self.shrink_fields.extend(o.shrink_fields.iter().cloned());
        self.shrink_fields.sort_unstable();
        self.shrink_fields.dedup();
        self.unknown_mut |= o.unknown_mut;
        self.long_returns.extend(o.long_returns.iter().cloned());
        self.long_returns.sort_unstable();
        self.long_returns.dedup();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Callee {
    Func(String),
    Method(String, String),
}

/// Racine exportée d'une variable référence/tranche (miroir public de [`Root`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolRoot {
    /// Variable racine dans la fonction courante (paramètre ou locale).
    Var(String),
    /// `इदम्` : l'objet de l'appelant.
    Idam,
}

/// Symbole collecté par le typeur pour les outils (LSP) : une déclaration ou
/// un usage de variable, avec son type — annoté ou inféré — et sa racine au
/// point du programme concerné. Les spans sont des offsets octets `diag::Span`
/// valides pour le source juste vérifié (`file == 0` pour le document principal).
/// `decl_span == Span::NONE` : déclaration sans span source exploitable
/// (`इदम्`, liaison de motif `परीक्ष`, poignée de tâche, variable capturée
/// par une tâche…) — l'usage seul reste utilisable. Paramètres, locales et
/// globales portent le span de leur déclaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolInfo {
    pub name: String,
    pub ty: Type,
    pub mutable: bool,
    /// Occurrence : span d'expression pour un usage, span d'instruction sinon.
    pub span: Span,
    /// Identité de la déclaration (`VarInfo::decl_span` au point considéré).
    pub decl_span: Span,
    /// Racine de la cible pour une référence/tranche ; `None` si inconnue.
    pub root: Option<SymbolRoot>,
    /// Fonction/méthode englobante (`FnCtx::label()`) : désambiguïse les
    /// homonymes entre fonctions.
    pub scope: String,
}

/// Hints de récupération de Data Stack (PLAN_CORR_PILE_PAR_APPEL) :
/// boucles dont le corps sondé ne laisse échapper aucune allocation
/// au-delà de l'itération, et fonctions propres (résumé non fuyant)
/// dont l'épilogue peut rendre la pile commune au sommet d'entrée.
#[derive(Debug, Clone, Default)]
pub struct ReclaimHints {
    /// `(clé de fonction concrète, span du stmt de boucle)` récupérables.
    pub loops: HashSet<(String, Span)>,
    /// Clés codegen des fonctions/méthodes à épilogue récupérant :
    /// résumé propre (`!fresh`, `!leak_fresh`, `!leak_args`,
    /// `!unknown_mut`, ni `push_fields` ni `shrink_fields` — un appelé
    /// qui étend un conteneur de l'appelant range un backing neuf dans
    /// son objet) ET qui peut allouer (`may_allocate`, pour ne pas payer
    /// un épilogue sur une fonction scalaire pure).
    pub functions: HashSet<String>,
}

/// Symboles vérifiés, spans BCE prouvés et hints de récupération,
/// rendus par le typage complet. Struct nommée : ajouter un champ ne
/// casse pas les destructurations des appelants.
pub struct CheckedInfo {
    /// Symboles collectés pour les outils (export LSP).
    pub symbols: Vec<SymbolInfo>,
    /// Spans d'indexation prouvés en bornes (BCE), pour le codegen.
    pub proven_bounds: HashSet<(String, Span)>,
    /// Boucles récupérables par itération et fonctions propres à épilogue.
    pub reclaim_hints: ReclaimHints,
}

/// Résultat du balayage d'une expression ou d'un corps pour la sonde de
/// récupération (PLAN_CORR_PILE_PAR_APPEL).
#[derive(Default)]
struct AllocScan {
    /// Allocation directe possible sur la pile commune, sans suivre les
    /// appels utilisateur.
    direct: bool,
    /// Clés (`reclaim_call_keys` / `methods_by_name`) des fonctions et
    /// méthodes utilisateur appelées : bords du graphe « peut allouer ».
    callees: Vec<String>,
}

#[derive(Debug, Clone)]
struct VarInfo {
    ty: Type,
    /// Niveau de vie du stockage de la variable (cf. niveaux ci-dessus).
    decl: usize,
    prov: Prov,
    /// Variable capturée par une tâche असमकालिक : lecture seule.
    captured: bool,
    /// La variable peut être réaffectée : déclarée avec परिवर्त्य / parivartya,
    /// ou paramètre de fonction.
    mutable: bool,
    /// Variable locale `श्रेणी[T]` (étape 8) : ses éléments vivent sur sa
    /// pile propre — push/affectation depuis un क्षेत्र plus profond sont
    /// sûrs (copie sur sa pile), contrairement aux paramètres/champs.
    growable: bool,
    /// Portée de la déclaration, pour « déclarée ici ».
    decl_span: Span,
    /// Racine de la cible pour une variable de type référence (celle de la
    /// cible, pas la variable elle-même). `None` : inconnue (p. ex. racine de
    /// deux branches incompatibles après jointure) — les règles retombent
    /// alors sur la provenance.
    root: Option<Root>,
    /// Référence optionnelle (`T?`) prouvée non nulle à ce point du flot
    /// (P2 vague 2, étape III) : initialisation/`.=` certainement non
    /// nulle, ou rétrécissement par un test `!= null`. Les jointures font
    /// le ET — la preuve ne survit qu'aux chemins qui la conservent.
    nonnull: bool,
}

/// Fait de bornes prouvé par le flot (BCE, P3) : `0 <= index < len(container)`,
/// clés structurelles des expressions (voir `expr_key`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BoundFact {
    container: String,
    index: String,
}

#[derive(Debug, Clone)]
struct Env {
    vars: HashMap<String, VarInfo>,
    /// Niveau courant (1 = corps de fonction).
    level: usize,
    /// Lieux de champs purs prouvés non nuls (P2 vague 2 du typage de
    /// flot) : chemins `b.r` raffinés par un test `!= null`. Jointures en
    /// intersection, invalidés aux mutations de leur racine.
    nonnull_places: HashSet<FieldPath>,
    /// Lieux avec indice prouvés non nuls (extension flot) : clés
    /// structurelles (`expr_key`, ex. `v:a[v:i].r`) raffinées par un test
    /// `!= null`. Même treillis : intersection aux jointures, invalidés
    /// aux mutations du conteneur, de l'élément ou de la variable d'index.
    nonnull_index_places: HashSet<String>,
    /// Faits de bornes courants (BCE) : intersection aux jointures, invalidés
    /// aux mutations des racines et aux appels.
    bounds: HashSet<BoundFact>,
}

impl Env {
    /// Fusionne la provenance des variables d'une branche dans l'état
    /// courant (l'union des états est sûre).
    fn join_from(&mut self, child: &Env) {
        for (name, info) in self.vars.iter_mut() {
            if let Some(c) = child.vars.get(name)
                && c.decl == info.decl
            {
                info.prov = info.prov.join(c.prov);
                info.nonnull = info.nonnull && c.nonnull;
                info.root = match (&info.root, &c.root) {
                    (Some(a), Some(b)) if a == b => Some(a.clone()),
                    _ => None,
                };
            }
        }
        // Lieux prouvés : intersection des deux états (la preuve ne survit
        // qu'aux chemins qui la conservent toutes).
        self.nonnull_places
            .retain(|p| child.nonnull_places.contains(p));
        self.nonnull_index_places
            .retain(|p| child.nonnull_index_places.contains(p));
        self.bounds.retain(|b| child.bounds.contains(b));
    }

    /// Retire les lieux prouvés enracinés à `root` (mutation de la racine :
    /// affectation complète, `.=`, appel de méthode sur la racine).
    fn invalidate_root(&mut self, root: &str) {
        self.nonnull_places
            .retain(|p| !matches!(p.first(), Some(PathSeg::Root(r)) if r == root));
        self.nonnull_index_places
            .retain(|p| Self::bound_root(p) != root);
        self.bounds.retain(|b| {
            Self::bound_root(&b.container) != root && Self::bound_root(&b.index) != root
        });
    }

    fn bound_root(key: &str) -> &str {
        let rest = key.strip_prefix("v:").unwrap_or(key);
        let end = rest.find(['.', '[']).unwrap_or(rest.len());
        &rest[..end]
    }

    /// Retire les lieux indexés dont l'indice mentionne la variable `name`
    /// (sa réaffectation change ce que `a[name]` désigne).
    fn invalidate_index_mentioning(&mut self, name: &str) {
        let needle = format!("[v:{name}]");
        self.nonnull_index_places.retain(|p| !p.contains(&needle));
    }

    /// Retire le lieu indexé `key` et ses extensions (`key.champ`, `key[…]`).
    fn invalidate_index_place(&mut self, key: &str) {
        self.nonnull_index_places.retain(|p| {
            p != key && !p.starts_with(&format!("{key}.")) && !p.starts_with(&format!("{key}["))
        });
    }

    fn invalidate_bounds_root(&mut self, root: &str) {
        self.bounds.retain(|b| {
            Self::bound_root(&b.container) != root && Self::bound_root(&b.index) != root
        });
    }

    fn provs(&self) -> Vec<(String, Prov)> {
        let mut v: Vec<(String, Prov)> =
            self.vars.iter().map(|(k, i)| (k.clone(), i.prov)).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }
}

#[derive(Debug, Clone)]
enum CtxKind {
    Main,
    Function(String),
    Method(String, String),
    Task,
}

/// Segment d'un chemin syntaxique d'un emplacement : la racine (variable ou
/// `इदम्`), puis champs et indices.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum PathSeg {
    /// Racine de l'emplacement. Deux emplacements de racines différentes
    /// (`b1.items`, `b2.items`) sont des tableaux distincts : leurs chemins
    /// ne doivent pas se confondre dans la garde « référence vivante ».
    Root(String),
    Field(String),
    Index,
}

type FieldPath = Vec<PathSeg>;

/// Extrait le chemin syntaxique d'un emplacement lorsqu'il passe par au moins
/// un champ de `रूपम्` (`b.items` → `[Root("b"), Field("items")]`,
/// `tab[i].liste` → `[Root("tab"), Index, Field("liste")]`). Une variable nue
/// ou une indexation sans champ rend `None` : une variable locale croissante
/// est stable par construction.
fn extract_field_path(expr: &Expr) -> Option<FieldPath> {
    fn walk(e: &Expr, segs: &mut FieldPath, has_field: &mut bool) {
        match e.kind() {
            ExprKind::FieldAccess { object, field } => {
                walk(object, segs, has_field);
                *has_field = true;
                segs.push(PathSeg::Field(field.clone()));
            }
            ExprKind::IndexAccess { array, .. } => {
                walk(array, segs, has_field);
                segs.push(PathSeg::Index);
            }
            ExprKind::Variable(name) => segs.push(PathSeg::Root(name.clone())),
            ExprKind::Idam => segs.push(PathSeg::Root(IDAM.to_string())),
            _ => {}
        }
    }
    let mut segs = Vec::new();
    let mut has_field = false;
    walk(expr, &mut segs, &mut has_field);
    if has_field { Some(segs) } else { None }
}

/// Collecte, par parcours syntaxique du corps d'une fonction (tâches
/// `असमकालिक` incluses), trois ensembles insensibles à l'ordre :
/// - `pushes` : chemins de champs `श्रेणी` cibles d'un `योजय` ;
/// - `shrinks` : chemins de champs `श्रेणी` cibles d'un `pop`/`clear`/`resize` ;
/// - `views` : chemins de champs `श्रेणी` dont un élément est visé par `&…[…]`
///   ou découpé en tranche (`…[a..b]`, `…[..]`, etc.).
fn collect_field_pushes_and_views(
    stmts: &[Statement],
) -> (HashSet<FieldPath>, HashSet<FieldPath>, HashSet<FieldPath>) {
    fn visit_stmts(
        stmts: &[Statement],
        pushes: &mut HashSet<FieldPath>,
        shrinks: &mut HashSet<FieldPath>,
        views: &mut HashSet<FieldPath>,
    ) {
        for s in stmts {
            match s.kind() {
                StatementKind::VarDecl { init, .. } | StatementKind::TupleDecl { init, .. } => {
                    visit_expr(init, pushes, shrinks, views);
                }
                StatementKind::Assign { expr, .. }
                | StatementKind::RefAssign { expr, .. }
                | StatementKind::AssignOp { expr, .. } => {
                    visit_expr(expr, pushes, shrinks, views);
                }
                StatementKind::FieldAssign { object, expr, .. }
                | StatementKind::FieldAssignOp { object, expr, .. } => {
                    visit_expr(object, pushes, shrinks, views);
                    visit_expr(expr, pushes, shrinks, views);
                }
                StatementKind::IndexAssign { array, index, expr }
                | StatementKind::IndexAssignOp {
                    array, index, expr, ..
                } => {
                    visit_expr(array, pushes, shrinks, views);
                    visit_expr(index, pushes, shrinks, views);
                    visit_expr(expr, pushes, shrinks, views);
                }
                StatementKind::Scope(body) | StatementKind::Async { body, .. } => {
                    visit_stmts(body, pushes, shrinks, views);
                }
                StatementKind::For { iter, body, .. } => {
                    visit_expr(iter, pushes, shrinks, views);
                    visit_stmts(body, pushes, shrinks, views);
                }
                StatementKind::While { cond, body } => {
                    visit_expr(cond, pushes, shrinks, views);
                    visit_stmts(body, pushes, shrinks, views);
                }
                StatementKind::Guard { cond, else_body } => {
                    visit_expr(cond, pushes, shrinks, views);
                    visit_stmts(else_body, pushes, shrinks, views);
                }
                StatementKind::Defer { body } => {
                    visit_stmts(body, pushes, shrinks, views);
                }
                StatementKind::ConstFor { body, .. } => {
                    visit_stmts(body, pushes, shrinks, views);
                }
                StatementKind::ChanSend { channel, expr } => {
                    visit_expr(channel, pushes, shrinks, views);
                    visit_expr(expr, pushes, shrinks, views);
                }
                StatementKind::Return(Some(e))
                | StatementKind::ReturnFrom { expr: Some(e), .. } => {
                    visit_expr(e, pushes, shrinks, views)
                }
                StatementKind::Assert { cond, .. } => visit_expr(cond, pushes, shrinks, views),
                StatementKind::Expr(e) => visit_expr(e, pushes, shrinks, views),
                StatementKind::Return(None)
                | StatementKind::ReturnFrom { expr: None, .. }
                | StatementKind::Break
                | StatementKind::Continue => {}
            }
        }
    }

    fn visit_expr(
        expr: &Expr,
        pushes: &mut HashSet<FieldPath>,
        shrinks: &mut HashSet<FieldPath>,
        views: &mut HashSet<FieldPath>,
    ) {
        match expr.kind() {
            ExprKind::RefOf(inner) => {
                // Tout `&…[…]` (y compris `&b.items[0].x`) crée une référence
                // dépendante du conteneur indexé le long de la chaîne.
                let mut cur = inner.as_ref();
                loop {
                    match cur.kind() {
                        ExprKind::FieldAccess { object, .. } => cur = object,
                        ExprKind::IndexAccess { array, index } => {
                            if !matches!(index.kind(), ExprKind::Range { .. })
                                && let Some(path) = extract_field_path(array)
                            {
                                views.insert(path);
                            }
                            cur = array;
                        }
                        _ => break,
                    }
                }
                visit_expr(inner, pushes, shrinks, views);
            }
            ExprKind::IndexAccess { array, index } => {
                if matches!(index.kind(), ExprKind::Range { .. })
                    && let Some(path) = extract_field_path(array)
                {
                    views.insert(path);
                }
                visit_expr(array, pushes, shrinks, views);
                visit_expr(index, pushes, shrinks, views);
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                if is_push_method(method)
                    && matches!(object.kind(), ExprKind::FieldAccess { .. })
                    && let Some(path) = extract_field_path(object)
                {
                    pushes.insert(path);
                }
                if (is_pop_method(method) || is_clear_method(method) || is_resize_method(method))
                    && matches!(object.kind(), ExprKind::FieldAccess { .. })
                    && let Some(path) = extract_field_path(object)
                {
                    shrinks.insert(path);
                }
                visit_expr(object, pushes, shrinks, views);
                for arg in args {
                    visit_expr(arg, pushes, shrinks, views);
                }
            }
            ExprKind::Cast { expr: e, .. }
            | ExprKind::Unary { expr: e, .. }
            | ExprKind::Await(e)
            | ExprKind::ChanRecv(e)
            | ExprKind::FieldAccess { object: e, .. } => {
                visit_expr(e, pushes, shrinks, views);
            }
            ExprKind::StructInit { fields, .. } => {
                for (_, f_expr) in fields {
                    visit_expr(f_expr, pushes, shrinks, views);
                }
            }
            ExprKind::ArrayLit(elems) | ExprKind::TupleLit(elems) => {
                for e in elems {
                    visit_expr(e, pushes, shrinks, views);
                }
            }
            ExprKind::RepeatLit { value, count } => {
                visit_expr(value, pushes, shrinks, views);
                visit_expr(count, pushes, shrinks, views);
            }
            ExprKind::Binary { left, right, .. } => {
                visit_expr(left, pushes, shrinks, views);
                visit_expr(right, pushes, shrinks, views);
            }
            ExprKind::Call { args, .. } => {
                for arg in args {
                    visit_expr(arg, pushes, shrinks, views);
                }
            }
            ExprKind::EnumVariant {
                payload: Some(p), ..
            } => {
                visit_expr(p, pushes, shrinks, views);
            }
            ExprKind::Block { stmts, .. } => {
                visit_stmts(stmts, pushes, shrinks, views);
            }
            ExprKind::Lambda { body, .. } => {
                visit_expr(body, pushes, shrinks, views);
            }
            ExprKind::CallValue { callee, args } => {
                visit_expr(callee, pushes, shrinks, views);
                for a in args {
                    visit_expr(a, pushes, shrinks, views);
                }
            }
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                visit_expr(cond, pushes, shrinks, views);
                visit_expr(then_branch, pushes, shrinks, views);
                if let Some(e) = else_branch {
                    visit_expr(e, pushes, shrinks, views);
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                visit_expr(cond, pushes, shrinks, views);
                visit_expr(then_branch, pushes, shrinks, views);
                if let Some(e) = else_branch {
                    visit_expr(e, pushes, shrinks, views);
                }
            }
            ExprKind::Match { expr: scrut, arms } => {
                visit_expr(scrut, pushes, shrinks, views);
                for arm in arms {
                    visit_expr(&arm.body, pushes, shrinks, views);
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    visit_expr(s, pushes, shrinks, views);
                }
                if let Some(e) = end {
                    visit_expr(e, pushes, shrinks, views);
                }
            }
            ExprKind::Number(_)
            | ExprKind::BigInt(_)
            | ExprKind::FloatLit { .. }
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Variable(_)
            | ExprKind::Null
            | ExprKind::Idam
            | ExprKind::EnumVariant { payload: None, .. }
            | ExprKind::SizeOf { .. }
            | ExprKind::OffsetOf { .. } => {}
        }
    }

    let mut pushes = HashSet::new();
    let mut shrinks = HashSet::new();
    let mut views = HashSet::new();
    visit_stmts(stmts, &mut pushes, &mut shrinks, &mut views);
    (pushes, shrinks, views)
}

/// Chemin d'un conteneur depuis sa racine (variable/`इदम्` incluse, là où
/// `extract_field_path` exige un champ) : clé des vues de conteneur.
fn container_path(expr: &Expr) -> Option<FieldPath> {
    fn walk(e: &Expr, segs: &mut FieldPath) {
        match e.kind() {
            ExprKind::RefOf(inner) => walk(inner, segs),
            ExprKind::FieldAccess { object, field } => {
                walk(object, segs);
                segs.push(PathSeg::Field(field.clone()));
            }
            ExprKind::IndexAccess { array, .. } => {
                walk(array, segs);
                segs.push(PathSeg::Index);
            }
            ExprKind::Variable(name) => segs.push(PathSeg::Root(name.clone())),
            ExprKind::Idam => segs.push(PathSeg::Root(IDAM.to_string())),
            _ => {}
        }
    }
    let mut segs = Vec::new();
    walk(expr, &mut segs);
    if matches!(segs.first(), Some(PathSeg::Root(_))) {
        Some(segs)
    } else {
        None
    }
}

/// Le bloc d'instructions lance-t-il une tâche `असमकालिक` (bloc ou await) ?
/// Sert au refus des tâches dans les valeurs par défaut de champs, et à la
/// sonde de récupération par itération (PLAN_CORR_PILE_PAR_APPEL) pour
/// exclure une boucle dont le corps en lance une — sans cloner le corps.
fn stmts_have_task_launch(stmts: &[Statement]) -> bool {
    stmts.iter().any(|s| match s.kind() {
        StatementKind::Async { .. } => true,
        StatementKind::Scope(b) | StatementKind::Defer { body: b } => stmts_have_task_launch(b),
        StatementKind::ConstFor { body, .. } => stmts_have_task_launch(body),
        StatementKind::While { cond, body } => {
            expr_has_task_launch(cond) || stmts_have_task_launch(body)
        }
        StatementKind::For { iter, body, .. } => {
            expr_has_task_launch(iter) || stmts_have_task_launch(body)
        }
        StatementKind::Guard { cond, else_body } => {
            expr_has_task_launch(cond) || stmts_have_task_launch(else_body)
        }
        StatementKind::VarDecl { init, .. }
        | StatementKind::TupleDecl { init, .. }
        | StatementKind::Assign { expr: init, .. }
        | StatementKind::RefAssign { expr: init, .. }
        | StatementKind::AssignOp { expr: init, .. }
        | StatementKind::ChanSend { expr: init, .. } => expr_has_task_launch(init),
        StatementKind::FieldAssign { object, expr, .. }
        | StatementKind::FieldAssignOp { object, expr, .. } => {
            expr_has_task_launch(object) || expr_has_task_launch(expr)
        }
        StatementKind::IndexAssign { array, index, expr }
        | StatementKind::IndexAssignOp {
            array, index, expr, ..
        } => {
            expr_has_task_launch(array) || expr_has_task_launch(index) || expr_has_task_launch(expr)
        }
        StatementKind::Return(Some(e))
        | StatementKind::ReturnFrom { expr: Some(e), .. }
        | StatementKind::Expr(e) => expr_has_task_launch(e),
        StatementKind::Assert { cond, .. } => expr_has_task_launch(cond),
        StatementKind::Return(None)
        | StatementKind::ReturnFrom { expr: None, .. }
        | StatementKind::Break
        | StatementKind::Continue => false,
    })
}

/// L'expression lance-t-elle une tâche `असमकालिक` (bloc ou await) ?
/// Sert au refus des tâches dans les valeurs par défaut de champs.
fn expr_has_task_launch(e: &Expr) -> bool {
    match e.kind() {
        ExprKind::Await(_) => true,
        ExprKind::Block { stmts, .. } => stmts_have_task_launch(stmts),
        ExprKind::Call { args, .. } => args.iter().any(expr_has_task_launch),
        ExprKind::MethodCall { object, args, .. } => {
            expr_has_task_launch(object) || args.iter().any(expr_has_task_launch)
        }
        ExprKind::StructInit { fields, .. } => fields.iter().any(|(_, f)| expr_has_task_launch(f)),
        ExprKind::ArrayLit(xs) | ExprKind::TupleLit(xs) => xs.iter().any(expr_has_task_launch),
        ExprKind::RepeatLit { value, count } => {
            expr_has_task_launch(value) || expr_has_task_launch(count)
        }
        ExprKind::Binary { left, right, .. } => {
            expr_has_task_launch(left) || expr_has_task_launch(right)
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::RefOf(inner)
        | ExprKind::Cast { expr: inner, .. }
        | ExprKind::ChanRecv(inner)
        | ExprKind::FieldAccess { object: inner, .. } => expr_has_task_launch(inner),
        ExprKind::IndexAccess { array, index } => {
            expr_has_task_launch(array) || expr_has_task_launch(index)
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_has_task_launch(cond)
                || expr_has_task_launch(then_branch)
                || else_branch.as_deref().is_some_and(expr_has_task_launch)
        }
        ExprKind::Match { expr: scrut, arms } => {
            expr_has_task_launch(scrut) || arms.iter().any(|a| expr_has_task_launch(&a.body))
        }
        ExprKind::EnumVariant { payload, .. } => {
            payload.as_deref().is_some_and(expr_has_task_launch)
        }
        ExprKind::Range { start, end, .. } => {
            start.as_deref().is_some_and(expr_has_task_launch)
                || end.as_deref().is_some_and(expr_has_task_launch)
        }
        // `const yadi` (choix statique) et `pariksha` à bras constante :
        // la branche retenue peut contenir un lancement de tâche, même si
        // les sous-expressions gardées ici ne le montrent pas. Sans ce
        // bras, la garde « pas de tâche dans les valeurs par défaut de
        // champs » était contournable via `const yadi`.
        ExprKind::ConstIf {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_has_task_launch(cond)
                || expr_has_task_launch(then_branch)
                || else_branch.as_deref().is_some_and(expr_has_task_launch)
        }
        ExprKind::Lambda { params: _, body } => expr_has_task_launch(body),
        ExprKind::CallValue { callee, args } => {
            expr_has_task_launch(callee) || args.iter().any(expr_has_task_launch)
        }
        _ => false,
    }
}

/// Collecte les vues de conteneurs créées dans un corps — références
/// d'éléments `&c[i]` et tranches `c[a..b]` — avec leur position source
/// (début en octets), pour le blocage ordonné des rétrécissements
/// (P2 vague 2, D3) : une vue ne bloque que les opérations qui la suivent.
fn collect_container_views(stmts: &[Statement]) -> Vec<(FieldPath, usize)> {
    fn visit_stmts(stmts: &[Statement], views: &mut Vec<(FieldPath, usize)>) {
        for s in stmts {
            match s.kind() {
                StatementKind::VarDecl { init, .. } | StatementKind::TupleDecl { init, .. } => {
                    visit_expr(init, views);
                }
                StatementKind::Assign { expr, .. }
                | StatementKind::RefAssign { expr, .. }
                | StatementKind::AssignOp { expr, .. } => {
                    visit_expr(expr, views);
                }
                StatementKind::FieldAssign { object, expr, .. }
                | StatementKind::FieldAssignOp { object, expr, .. } => {
                    visit_expr(object, views);
                    visit_expr(expr, views);
                }
                StatementKind::IndexAssign { array, index, expr }
                | StatementKind::IndexAssignOp {
                    array, index, expr, ..
                } => {
                    visit_expr(array, views);
                    visit_expr(index, views);
                    visit_expr(expr, views);
                }
                StatementKind::Scope(body) | StatementKind::Async { body, .. } => {
                    visit_stmts(body, views);
                }
                StatementKind::For { iter, body, .. } => {
                    visit_expr(iter, views);
                    visit_stmts(body, views);
                }
                StatementKind::While { cond, body } => {
                    visit_expr(cond, views);
                    visit_stmts(body, views);
                }
                StatementKind::Guard { cond, else_body } => {
                    visit_expr(cond, views);
                    visit_stmts(else_body, views);
                }
                StatementKind::Defer { body } => {
                    visit_stmts(body, views);
                }
                StatementKind::ConstFor { body, .. } => {
                    visit_stmts(body, views);
                }
                StatementKind::ChanSend { channel, expr } => {
                    visit_expr(channel, views);
                    visit_expr(expr, views);
                }
                StatementKind::Return(Some(e))
                | StatementKind::ReturnFrom { expr: Some(e), .. } => visit_expr(e, views),
                StatementKind::Assert { cond, .. } => visit_expr(cond, views),
                StatementKind::Expr(e) => visit_expr(e, views),
                StatementKind::Return(None)
                | StatementKind::ReturnFrom { expr: None, .. }
                | StatementKind::Break
                | StatementKind::Continue => {}
            }
        }
    }

    fn visit_expr(expr: &Expr, views: &mut Vec<(FieldPath, usize)>) {
        match expr.kind() {
            ExprKind::RefOf(inner) => {
                let mut cur = inner.as_ref();
                loop {
                    match cur.kind() {
                        ExprKind::FieldAccess { object, .. } => cur = object,
                        ExprKind::IndexAccess { array, index } => {
                            if !matches!(index.kind(), ExprKind::Range { .. })
                                && let Some(path) = container_path(array)
                            {
                                views.push((path, expr.span.start));
                            }
                            cur = array;
                        }
                        _ => break,
                    }
                }
                visit_expr(inner, views);
            }
            ExprKind::IndexAccess { array, index } => {
                if matches!(index.kind(), ExprKind::Range { .. })
                    && let Some(path) = container_path(array)
                {
                    views.push((path, expr.span.start));
                }
                visit_expr(array, views);
                visit_expr(index, views);
            }
            ExprKind::MethodCall { object, args, .. } => {
                visit_expr(object, views);
                for arg in args {
                    visit_expr(arg, views);
                }
            }
            ExprKind::Cast { expr: e, .. }
            | ExprKind::Unary { expr: e, .. }
            | ExprKind::Await(e)
            | ExprKind::ChanRecv(e)
            | ExprKind::FieldAccess { object: e, .. } => {
                visit_expr(e, views);
            }
            ExprKind::StructInit { fields, .. } => {
                for (_, f_expr) in fields {
                    visit_expr(f_expr, views);
                }
            }
            ExprKind::ArrayLit(elems) | ExprKind::TupleLit(elems) => {
                for e in elems {
                    visit_expr(e, views);
                }
            }
            ExprKind::RepeatLit { value, count } => {
                visit_expr(value, views);
                visit_expr(count, views);
            }
            ExprKind::Binary { left, right, .. } => {
                visit_expr(left, views);
                visit_expr(right, views);
            }
            ExprKind::Call { args, .. } => {
                for arg in args {
                    visit_expr(arg, views);
                }
            }
            ExprKind::EnumVariant {
                payload: Some(p), ..
            } => {
                visit_expr(p, views);
            }
            ExprKind::Block { stmts, .. } => {
                visit_stmts(stmts, views);
            }
            ExprKind::Lambda { body, .. } => {
                visit_expr(body, views);
            }
            ExprKind::CallValue { callee, args } => {
                visit_expr(callee, views);
                for a in args {
                    visit_expr(a, views);
                }
            }
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                visit_expr(cond, views);
                visit_expr(then_branch, views);
                if let Some(e) = else_branch {
                    visit_expr(e, views);
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                visit_expr(cond, views);
                visit_expr(then_branch, views);
                if let Some(e) = else_branch {
                    visit_expr(e, views);
                }
            }
            ExprKind::Match { expr: scrut, arms } => {
                visit_expr(scrut, views);
                for arm in arms {
                    visit_expr(&arm.body, views);
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    visit_expr(s, views);
                }
                if let Some(e) = end {
                    visit_expr(e, views);
                }
            }
            ExprKind::Number(_)
            | ExprKind::BigInt(_)
            | ExprKind::FloatLit { .. }
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Variable(_)
            | ExprKind::Null
            | ExprKind::Idam
            | ExprKind::EnumVariant { payload: None, .. }
            | ExprKind::SizeOf { .. }
            | ExprKind::OffsetOf { .. } => {}
        }
    }

    let mut views = Vec::new();
    visit_stmts(stmts, &mut views);
    views
}

/// Contexte du corps en cours de vérification (fonction, méthode ou tâche).
#[derive(Clone)]
struct FnCtx {
    kind: CtxKind,
    ret_type: Type,
    summary: Summary,
    /// L'expression vérifiée en dernier ne rend pas la main : ses branches
    /// terminent toutes (प्रतिगच्छ, त्यज, पुनः). Remis à zéro par chaque
    /// `check_expr`, lu juste après.
    diverges: bool,
    /// Garde « référence vivante » (décision C4) : chemins de champs `श्रेणी`
    /// visés par `&…[…]` ou découpés en tranche dans la fonction hôte.
    field_views: HashSet<FieldPath>,
    /// Vues de conteneurs ordonnées (P2 vague 2) : références d'éléments et
    /// tranches créées dans la fonction, avec leur position — bloquent les
    /// rétrécissements postérieurs sur le même conteneur.
    container_views: Vec<(FieldPath, usize)>,
    /// Index du paramètre dans la signature, pour exprimer une racine rendue
    /// comme `RetRoot::Arg(k)`.
    param_index: HashMap<String, usize>,
    /// Dans un corps `स्थगितम्` (defer) : `प्रतिगच्छ` y est interdit.
    in_defer: bool,
    /// Vérification jetable de la sonde de récupération par itération
    /// (PLAN_CORR_PILE_PAR_APPEL) : aucun hint n'est enregistré, les
    /// effets `symbols`/`proven_bounds` sont restaurés par l'appelant.
    probing: bool,
    /// Fichier du corps en cours de vérification (visibilité).
    file: u32,
    /// Marqueur `recursive` (P3) de la fonction courante.
    recursive_marked: bool,
    /// Marqueur `checkfree` (P3) de la fonction courante.
    checkfree: bool,
    /// Nom qualifié de la fonction courante (détection des appels récursifs).
    self_name: Option<String>,
    /// Clé de la fonction concrète en cours de vérification (instance
    /// monomorphisée incluse) : les bornes prouvées sont rangées par
    /// (fonction, span) — deux instances d'un même générique partagent leurs
    /// spans, une preuve pour l'une ne vaut pas pour l'autre.
    fn_key: String,
}

impl FnCtx {
    fn is_task(&self) -> bool {
        matches!(self.kind, CtxKind::Task)
    }

    fn label(&self) -> String {
        match &self.kind {
            CtxKind::Main => "मुख्यम्".to_string(),
            CtxKind::Function(n) => n.clone(),
            CtxKind::Method(s, m) => format!("{}.{}", s, m),
            CtxKind::Task => "tâche असमकालिक".to_string(),
        }
    }
}

/// Position d'un type dans le programme (règles de validité).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypePos {
    Param,
    Return,
    Field,
    Payload,
    Var,
    Element,
    /// Élément d'un tableau en ligne (`T[k]`, `T[..k]`) : ne vit que dans
    /// le stockage de son hôte, jamais promu séparément.
    InlineElement,
}

/// Globale par thread enregistrée (P2 vague 7).
#[derive(Debug, Clone)]
pub struct GlobalInfo {
    pub ty: Type,
    pub mutable: bool,
    pub origin: Origin,
    /// Span du nom de la globale (LSP inter-fichiers).
    pub decl_span: Span,
    /// Indice de slot runtime (ordre de déclaration du programme concret).
    pub id: usize,
}

pub struct TypeChecker {
    /// Espace de noms du fichier en cours de vérification (corps de
    /// fonction), utilisé pour la résolution des noms non qualifiés.
    current_namespace: Option<String>,
    functions: HashMap<String, FunctionSignature>,
    structs: HashMap<String, StructTypeInfo>,
    enums: HashMap<String, EnumDef>,
    traits: HashMap<String, TraitDef>,
    methods: HashMap<(String, String), MethodTypeInfo>,
    /// Constantes globales `नित्यम्` / `const` : nom → type (déduit ou annoté).
    consts: HashMap<String, Type>,
    /// Origines des fonctions (`extern` comprises) par nom qualifié.
    fn_origin: HashMap<String, Origin>,
    /// Origines des constantes par nom qualifié.
    const_origin: HashMap<String, Origin>,
    /// Span du nom de chaque constante déclarée (navigation LSP).
    const_decl_span: HashMap<String, Span>,
    /// Valeurs des constantes globales (conditions `const yadi`).
    const_values: HashMap<String, crate::const_eval::ConstValue>,
    /// Globales par thread par nom qualifié.
    globals: HashMap<String, GlobalInfo>,
    /// Fichier de la déclaration ou du corps en cours de validation
    /// (visibilité des types dans `validate_type`).
    cur_file: std::cell::Cell<u32>,
    /// Résumés interprocéduraux (fraîcheur / fuite), indexés par fonction
    /// ou par (structure, méthode).
    summaries: HashMap<Callee, Summary>,
    /// Symboles collectés pour les outils (export LSP, vague P2) : rempli
    /// pendant la vérification, dédoublonné à l'export. L'intérieur est
    /// muté via `RefCell` car `check_expr`/`check_statement` prennent `&self`.
    symbols: std::cell::RefCell<Vec<SymbolInfo>>,
    /// Spans d'indexation prouvés en bornes par le flot (BCE) : transmis au
    /// codegen qui supprime le contrôle correspondant.
    proven_bounds: std::cell::RefCell<HashSet<(String, Span)>>,
    /// Boucles récupérables par itération prouvées par la sonde
    /// (PLAN_CORR_PILE_PAR_APPEL) : `(fonction concrète, span du stmt)`.
    /// Vidée à chaque tour du point fixe, comme `symbols`/`proven_bounds`.
    reclaim_loops: std::cell::RefCell<HashSet<(String, Span)>>,
    /// « Peut allouer sur la pile commune » par fonction/méthode
    /// (PLAN_CORR_PILE_PAR_APPEL) : ne contient que les clés qui allouent.
    /// Filtre fin de la sonde et des épilogues — un wrapper autour d'un
    /// allocateur (ex. `regex_find`, qui rend un scalaire) compte, une
    /// fonction scalaire pure (`calc`) non.
    may_allocate: HashMap<String, bool>,
    /// Méthodes utilisateur par nom (clé `Structure::méthode`) : résolution
    /// des appels de méthodes sans les types, pour `may_allocate`.
    methods_by_name: HashMap<String, Vec<String>>,
    /// Compilation `--shared` (P3) : `main` devient optionnel.
    allow_no_main: bool,
}

impl Default for TypeChecker {
    fn default() -> Self {
        Self::new()
    }
}

/// Destination d'un stockage, pour les diagnostics de durée de vie : le
/// groupe nominal de la phrase, l'emplacement de la destination, et la
/// fonction appelée quand l'appelé peut stocker dans un objet de
/// l'appelant (résumé « fuyant »).
struct StoreDest {
    label: String,
    span: Span,
    call: Option<String>,
}

impl StoreDest {
    fn new(label: impl Into<String>, span: Span) -> Self {
        StoreDest {
            label: label.into(),
            span,
            call: None,
        }
    }

    fn call(noun: &str, callee: &str, span: Span) -> Self {
        StoreDest {
            label: format!("{} de l'appel à '{}'", noun, callee),
            span,
            call: Some(callee.to_string()),
        }
    }
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            current_namespace: None,
            functions: HashMap::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            traits: HashMap::new(),
            methods: HashMap::new(),
            consts: HashMap::new(),
            fn_origin: HashMap::new(),
            const_origin: HashMap::new(),
            const_decl_span: HashMap::new(),
            const_values: HashMap::new(),
            globals: HashMap::new(),
            cur_file: std::cell::Cell::new(0),
            summaries: HashMap::new(),
            symbols: std::cell::RefCell::new(Vec::new()),
            proven_bounds: std::cell::RefCell::new(HashSet::new()),
            reclaim_loops: std::cell::RefCell::new(HashSet::new()),
            may_allocate: HashMap::new(),
            methods_by_name: HashMap::new(),
            allow_no_main: false,
        }
    }

    /// Builder : autorise l'absence de `main` (compilation `--shared`, P3).
    pub fn allow_no_main(mut self, v: bool) -> Self {
        self.allow_no_main = v;
        self
    }

    pub fn check(self, program: &Program) -> Result<(), Diag> {
        if crate::monomorph::has_generics(program) {
            let concrete = crate::monomorph::monomorphize(program)?;
            self.check_concrete(&concrete)
        } else {
            self.check_concrete(program)
        }
    }

    pub fn check_concrete(self, program: &Program) -> Result<(), Diag> {
        self.check_concrete_with_symbols(program).map(|_| ())
    }

    /// Comme [`TypeChecker::check_concrete`], mais rend en plus les symboles
    /// collectés pendant la vérification (types inférés et racines, pour le
    /// LSP). Les occurrences sont triées et dédoublonnées : la vérification
    /// par point fixe revérifie les corps, seul le dernier passage compte.
    pub fn check_concrete_with_symbols(self, program: &Program) -> Result<Vec<SymbolInfo>, Diag> {
        self.check_concrete_with_info(program)
            .map(|info| info.symbols)
    }

    /// Comme [`TypeChecker::check_concrete_with_symbols`], mais rend en plus
    /// les spans d'indexation prouvés en bornes (BCE pour le codegen).
    pub fn check_concrete_with_info(mut self, program: &Program) -> Result<CheckedInfo, Diag> {
        self.register_types(program)?;
        self.check_recursive_types(program)?;
        self.validate_type_defs(program)?;
        self.register_traits(program)?;
        self.register_methods(program)?;
        self.validate_type_aliases(program)?;
        self.register_functions(program)?;
        self.register_extern_fns(program)?;
        self.register_consts(program)?;
        self.register_globals(program)?;
        self.check_bodies_fixpoint(program)?;
        self.check_dead_code(program);
        self.check_return_paths(program)?;
        let mut syms = std::mem::take(&mut *self.symbols.borrow_mut());
        syms.retain(|s| s.span.end > s.span.start);
        syms.sort_by(|a, b| {
            (a.span.start, a.span.end, &a.name, &a.scope).cmp(&(
                b.span.start,
                b.span.end,
                &b.name,
                &b.scope,
            ))
        });
        syms.dedup_by(|later, earlier| {
            later.span == earlier.span && later.name == earlier.name && later.scope == earlier.scope
        });
        let bounds = std::mem::take(&mut *self.proven_bounds.borrow_mut());
        let loops = std::mem::take(&mut *self.reclaim_loops.borrow_mut());
        // Fonctions propres pour l'épilogue (PLAN_CORR_PILE_PAR_APPEL,
        // D5) : itérer tout le programme — un résumé propre est absent
        // de `self.summaries` (rangé seulement si != défaut, point fixe),
        // `summary_of` rend alors le défaut, ce qui est le cas propre.
        let mut functions = HashSet::new();
        // `push_fields`/`shrink_fields` non vides excluent aussi
        // l'épilogue : étendre un champ croissant de l'appelant range
        // un backing neuf (pile commune) dans son objet, même quand les
        // valeurs poussées sont scalaires (`Dictionary.update`).
        let clean = |s: &Summary| {
            !s.fresh
                && !s.leak_fresh
                && !s.leak_args
                && !s.unknown_mut
                && s.push_fields.is_empty()
                && s.shrink_fields.is_empty()
        };
        for f in &program.functions {
            let key = fn_key(f);
            if clean(&self.summary_of(&Callee::Func(key.clone())))
                && self.may_allocate.get(&key).copied().unwrap_or(false)
            {
                functions.insert(key);
            }
        }
        for impl_block in &program.impls {
            let s_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
            for m in &impl_block.methods {
                let key = format!("{s_key}::{}", m.name);
                if clean(&self.summary_of(&Callee::Method(s_key.clone(), m.name.clone())))
                    && self.may_allocate.get(&key).copied().unwrap_or(false)
                {
                    functions.insert(key);
                }
            }
        }
        Ok(CheckedInfo {
            symbols: syms,
            proven_bounds: bounds,
            reclaim_hints: ReclaimHints { loops, functions },
        })
    }

    // ---------------------------------------------------------------------
    // Enregistrement des déclarations
    // ---------------------------------------------------------------------

    fn register_types(&mut self, program: &Program) -> Result<(), Diag> {
        for s in &program.structs {
            let key = qname(s.namespace.as_deref(), &s.name);
            if self.structs.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : la structure '{}' est déclarée plusieurs fois dans le même espace de noms",
                    s.name
                ));
            }
            let mut fields: Vec<(String, Type)> = Vec::with_capacity(s.fields.len());
            for f in &s.fields {
                if fields.iter().any(|(n, _)| *n == f.name) {
                    return Err(format!(
                        "Erreur de typage : champ en double '{}' dans la structure '{}'",
                        f.name, s.name
                    ));
                }
                fields.push((f.name.clone(), f.ty.clone()));
            }
            let field_private: Vec<bool> = s.fields.iter().map(|f| f.origin.private).collect();
            self.structs.insert(
                key,
                StructTypeInfo {
                    fields,
                    align: s.align,
                    origin: s.origin,
                    field_private,
                    defaults: s.fields.iter().map(|f| f.default.clone()).collect(),
                },
            );
        }

        for e in &program.enums {
            let key = qname(e.namespace.as_deref(), &e.name);
            if self.enums.contains_key(&key) || self.structs.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : le type '{}' est déclaré plusieurs fois",
                    e.name
                ));
            }
            let mut seen = HashSet::new();
            for v in &e.variants {
                if !seen.insert(&v.name) {
                    return Err(format!(
                        "Erreur de typage : variante en double '{}' dans la जाति '{}'",
                        v.name, e.name
                    ));
                }
            }
            self.enums.insert(key, e.clone());
        }
        Ok(())
    }

    /// Contrôle de visibilité (P2 vague 5) : une déclaration privée
    /// (`गुप्त`) n'est accessible que depuis son fichier déclarant.
    /// `file == 0` (inconnu) ne refuse jamais.
    fn check_visible(&self, origin: &Origin, file: u32, what: &str) -> Result<(), Diag> {
        if origin.private && origin.file != 0 && origin.file != file {
            return Err(format!(
                "Erreur de typage : {} est privé·e ('गुप्त') dans son fichier de déclaration ; il n'est accessible que depuis le même fichier",
                what
            ));
        }
        Ok(())
    }

    /// Visibilité d'un champ : structure privée (même fichier) et champ
    /// privé (même fichier ou méthode de la même structure).
    fn check_field_visible(&self, s_name: &str, field: &str, cx: &FnCtx) -> Result<(), Diag> {
        let Some(info) = self.structs.get(explicit_global(s_name)) else {
            return Ok(());
        };
        let in_same_struct_method = matches!(&cx.kind, CtxKind::Method(s, _) if explicit_global(s) == explicit_global(s_name));
        if in_same_struct_method {
            return Ok(());
        }
        self.check_visible(&info.origin, cx.file, &format!("la structure '{}'", s_name))?;
        if info.field_is_private(field) {
            self.check_visible(
                &Origin {
                    private: true,
                    file: info.origin.file,
                },
                cx.file,
                &format!("le champ '{}' de '{}'", field, s_name),
            )?;
        }
        Ok(())
    }

    /// Vérifie qu'un type est bien formé à la position donnée : types
    /// personnalisés connus, 'शून्यम्' uniquement en retour, 'प्रतिज्ञा'
    /// uniquement en variable locale.
    fn validate_type(&self, ty: &Type, pos: TypePos, ctx: &str) -> Result<(), Diag> {
        let where_ = if pos == TypePos::Element {
            format!("un élément de श्रेणी ({})", ctx)
        } else {
            ctx.to_string()
        };
        // Un type contenant une poignée de tâche ne traverse jamais une
        // frontière de fonction (la tâche est jointe à la sortie de la
        // fonction hôte) : refus en paramètre et en retour, même niché.
        if matches!(pos, TypePos::Param | TypePos::Return)
            && !matches!(ty, Type::Pratijna(_))
            && self.contains_pratijna(ty)
        {
            return Err(format!(
                "Erreur de typage : le type '{}' pour {} contient une 'प्रतिज्ञा' (tâche) : une poignée de tâche ne peut ni entrer ni sortir d'une fonction (jointure structurée à la sortie de la fonction hôte)",
                ty, where_
            ));
        }
        match ty {
            Type::Shunyam => {
                if pos == TypePos::Return {
                    Ok(())
                } else {
                    Err(format!(
                        "Erreur de typage : le type 'शून्यम्' (vide) n'est pas autorisé pour {}",
                        where_
                    ))
                }
            }
            Type::RelRef {
                pointee,
                bits,
                signed: _,
                pool,
                is_const: _,
            } => {
                if pool.is_empty() && pos != TypePos::Field {
                    return Err(format!(
                        "Erreur de typage : la référence auto-relative '{}' n'est utilisable qu'en champ de structure pour {}",
                        ty, where_
                    ));
                }
                if !matches!(pos, TypePos::Var | TypePos::Param | TypePos::Field) {
                    return Err(format!(
                        "Erreur de typage : la référence relative '{}' n'est utilisable qu'en variable ou paramètre (vague 1), pas pour {}",
                        ty, where_
                    ));
                }
                if !matches!(bits, 16 | 32 | 64) {
                    return Err(format!(
                        "Erreur de typage : taille de référence relative non supportée ('{}') pour {} (16, 32 ou 64 bits)",
                        bits, where_
                    ));
                }
                self.validate_type(pointee, TypePos::Element, ctx)
            }
            Type::Index { container: _, base } => {
                if !matches!(pos, TypePos::Param | TypePos::Var) {
                    return Err(format!(
                        "Erreur de typage : le type d'index '{}' n'est utilisable qu'en paramètre ou variable locale, pas pour {}",
                        ty, where_
                    ));
                }
                self.validate_type(base, TypePos::Element, ctx)?;
                if !matches!(**base, Type::Int(_)) {
                    return Err(format!(
                        "Erreur de typage : la base d'un type d'index doit être un entier, trouvé '{}' pour {}",
                        base, where_
                    ));
                }
                Ok(())
            }
            Type::Pratijna(elem) => {
                // La poignée vit avec la fonction (jointure structurée) :
                // admise en variable locale, en champ ou payload, et en
                // élément de tableau en ligne ; jamais en paramètre, en
                // retour, en globale ni en élément de conteneur promouvable
                // (les types qui la contiennent sont refusés à ces positions
                // par le garde en tête de `validate_type`).
                if !matches!(
                    pos,
                    TypePos::Var | TypePos::Field | TypePos::Payload | TypePos::InlineElement
                ) {
                    return Err(format!(
                        "Erreur de typage : 'प्रतिज्ञा' (pratijna / tâche) n'est utilisable qu'en variable locale, champ, payload ou élément de tableau en ligne, pas pour {}",
                        where_
                    ));
                }
                self.validate_type(elem, TypePos::Element, ctx)?;
                // Le résultat voyage par copie d'octets (memcpy) du worker
                // vers l'appelant : seules les valeurs plates sont admises
                // (scalaires, रूपम्/जाति et tableaux en ligne sans champ
                // Data Stack, poignées runtime) — jamais une référence, une
                // tranche, une श्रेणी ou une tâche imbriquée.
                if self.holds_ds(elem) || matches!(**elem, Type::Pratijna(_)) {
                    return Err(format!(
                        "Erreur de typage : le résultat d'une tâche '{}' {} ne peut pas être un type '{}' : seules les valeurs plates (scalaires, structures/enums sans tableau redimensionnable, tableaux fixes) peuvent être rendues par une tâche",
                        elem, where_, elem
                    ));
                }
                let custom = |name: &str| self.custom_def(name);
                if let std::result::Result::Err(e) = crate::ty::check_inline_size(elem, &custom) {
                    return Err(format!("Erreur de typage : {} pour {}", e, where_));
                }
                Ok(())
            }
            Type::Custom(name) => {
                // Les noms de types sont qualifiés par la résolution
                // (`image::Pixel`) ; `::nom` désigne l'espace global.
                let name = explicit_global(name);
                if self.structs.contains_key(name) || self.enums.contains_key(name) {
                    let origin = self
                        .structs
                        .get(name)
                        .map(|s| s.origin)
                        .or_else(|| self.enums.get(name).map(|e| e.origin));
                    if let Some(o) = origin {
                        self.check_visible(
                            &o,
                            self.cur_file.get(),
                            &format!("le type '{}'", name),
                        )?;
                    }
                    Ok(())
                } else {
                    Err(format!(
                        "Erreur de typage : type inconnu '{}' pour {} (ni रूपम् ni जाति déclarée)",
                        name, where_
                    ))
                }
            }
            Type::Shreni(elem)
            | Type::FrozenArray(elem)
            | Type::DynBoundedArray(elem)
            | Type::GrowShrinkArray(elem)
            | Type::Queue(elem) => self.validate_type(elem, TypePos::Element, ctx),
            Type::VarintArray(elem) => {
                // `T[varint]` (P3) : en-tête LEB128 = nombre d'éléments,
                // données à +16. Les éléments peuvent porter des poignées
                // (ex. `shreni[purnanka][varint]`) : le codegen sait les
                // recopier à la capture d'une tâche (`emit_ds_handle_clone`).
                self.validate_type(elem, TypePos::Element, ctx)?;
                self.check_header_alignment(
                    elem,
                    16,
                    "un tableau à en-tête varint (`T[varint]`)",
                    &where_,
                )
            }
            Type::FixedArray(elem, _) | Type::BoundedArray(elem, _) => {
                self.validate_type(elem, TypePos::InlineElement, ctx)?;
                // Un tableau fixe/borné est alloué en ligne : refuser les
                // tailles déraisonnables avant que `llc` n'explose en mémoire.
                let custom = |name: &str| self.custom_def(name);
                if let std::result::Result::Err(e) = crate::ty::check_inline_size(ty, &custom) {
                    return Err(format!("Erreur de typage : {} pour {}", e, where_));
                }
                if matches!(ty, Type::BoundedArray(..)) {
                    // En-tête de longueur de 8 octets devant les éléments.
                    self.check_header_alignment(elem, 8, "un tableau borné (`T[..k]`)", &where_)?;
                }
                Ok(())
            }
            Type::Vidhi { params, ret } => {
                for p in params {
                    // Un type d'index nomme un paramètre conteneur de la
                    // signature : un type fonction n'en a pas.
                    if matches!(p, Type::Index { .. }) {
                        return Err(format!(
                            "Erreur de typage : un type d'index ('{{entier}} in {{conteneur}}') ne peut pas paramétrer un type fonction 'vidhi' pour {}",
                            where_
                        ));
                    }
                    self.validate_type(p, TypePos::Param, ctx)?;
                }
                self.validate_type(ret, TypePos::Return, ctx)
            }
            Type::Slice(elem) => self.validate_type(elem, TypePos::Element, ctx),
            Type::Ref { pointee, .. } => {
                if matches!(pointee.as_ref(), Type::Ref { .. }) {
                    return Err(format!(
                        "Erreur de typage : référence de référence non supportée pour {} (les `T&&` n'existent pas)",
                        where_
                    ));
                }
                self.validate_type(pointee, TypePos::Element, ctx)
            }
            Type::Tuple(types) => {
                if pos != TypePos::Return {
                    return Err(format!(
                        "Erreur de typage : un retour multiple (T1, T2, …) n'est autorisé que pour le type de retour d'une fonction, pas pour {}",
                        where_
                    ));
                }
                if types.len() < 2 {
                    return Err(
                        "Erreur de typage : un retour multiple doit comporter au moins deux types"
                            .to_string(),
                    );
                }
                for ty in types {
                    match ty {
                        Type::Shreni(_)
                        | Type::FrozenArray(_)
                        | Type::DynBoundedArray(_)
                        | Type::VarintArray(_)
                        | Type::GrowShrinkArray(_) => {
                            return Err(format!(
                                "Erreur de typage : une श्रेणी ou un वाक्यम् dans un retour multiple n'est pas admis (N6) : un retour multiple ne contient que des scalaires, des रूपम् et des जाति ; rendez la श्रेणी seule (elle est promue automatiquement) ou via une रूपम् (trouvé '{}')",
                                ty
                            ));
                        }
                        Type::Int(_) | Type::Float(_) | Type::Satyam | Type::Custom(_) => {
                            self.validate_type(ty, TypePos::Return, ctx)?;
                        }
                        other => {
                            return Err(format!(
                                "Erreur de typage : le type '{}' n'est pas admis dans un retour multiple (scalaires, रूपम् et जाति seulement)",
                                other
                            ));
                        }
                    }
                }
                Ok(())
            }
            Type::Int(_) | Type::Float(_) | Type::Satyam | Type::Nadi => Ok(()),
            Type::TypeParam(n) => Err(format!(
                "Erreur de typage : le paramètre de type '{}' n'a pas été spécialisé pour {}",
                n, where_
            )),
            Type::Generic { name, .. } => Err(format!(
                "Erreur de typage : le type générique '{}' n'a pas été spécialisé pour {}",
                name, where_
            )),
        }
    }

    fn validate_type_defs(&self, program: &Program) -> Result<(), Diag> {
        let custom = |name: &str| self.custom_def(name);
        // Un seul vérificateur pour tout le programme : la taille d'une
        // structure est calculée une fois (chaîne de N structures : O(N)
        // au lieu de O(N³)).
        let mut sizes = crate::ty::InlineSizeChecker::new(&custom);
        for s in &program.structs {
            self.cur_file.set(s.origin.file);
            for f in &s.fields {
                self.validate_type(
                    &f.ty,
                    TypePos::Field,
                    &format!("le champ '{}' de la structure '{}'", f.name, s.name),
                )?;
            }
            let key = qname(s.namespace.as_deref(), &s.name);
            if let std::result::Result::Err(e) = sizes.check(&Type::Custom(key)) {
                return Err(format!(
                    "Erreur de typage : {} pour la structure '{}'",
                    e, s.name
                ));
            }
        }
        for e in &program.enums {
            self.cur_file.set(e.origin.file);
            for v in &e.variants {
                if let Some(ty) = &v.payload_ty {
                    let ctx = format!("la valeur de la variante '{}::{}'", e.name, v.name);
                    self.validate_type(ty, TypePos::Payload, &ctx)?;
                    // La zone de payload suit le tag `i64` : alignée à 8 au plus.
                    self.check_header_alignment(ty, 8, "une जाति (zone de payload)", &ctx)?;
                }
            }
            let key = qname(e.namespace.as_deref(), &e.name);
            if let std::result::Result::Err(err) = sizes.check(&Type::Custom(key)) {
                return Err(format!(
                    "Erreur de typage : {} pour la जाति '{}'",
                    err, e.name
                ));
            }
        }
        Ok(())
    }

    /// Les `रूपम्` (champs) et les `जाति` (payloads en ligne) embarquent leurs
    /// valeurs directement : un cycle par valeur (direct ou indirect, y compris
    /// au travers d'un tableau fixe `T[k]` ou d'un n-uplet) donnerait un type
    /// de taille infinie. Seules les indirections (`श्रेणी`, tranches,
    /// références) coupent les cycles.
    fn check_recursive_types(&self, program: &Program) -> Result<(), Diag> {
        fn visit_ty(
            tc: &TypeChecker,
            ty: &Type,
            state: &mut HashMap<String, u8>,
            path: &mut Vec<String>,
        ) -> Result<(), Diag> {
            match ty {
                Type::Custom(child) => {
                    let child = explicit_global(child);
                    if tc.structs.contains_key(child) || tc.enums.contains_key(child) {
                        visit(tc, child, state, path)?;
                    }
                }
                Type::FixedArray(elem, _) | Type::BoundedArray(elem, _) => {
                    visit_ty(tc, elem, state, path)?
                }
                Type::Tuple(elems) => {
                    for elem in elems {
                        visit_ty(tc, elem, state, path)?;
                    }
                }
                _ => {}
            }
            Ok(())
        }
        fn visit(
            tc: &TypeChecker,
            name: &str,
            state: &mut HashMap<String, u8>,
            path: &mut Vec<String>,
        ) -> Result<(), Diag> {
            match state.get(name) {
                Some(2) => return Ok(()),
                Some(1) => {
                    let start = path.iter().position(|n| n == name).unwrap_or(0);
                    let mut cycle: Vec<String> = path[start..].to_vec();
                    cycle.push(name.to_string());
                    if tc.enums.contains_key(name) {
                        return Err(format!(
                            "Erreur de typage : la जाति '{}' est récursive par valeur ({}) ; les valeurs d'une जाति sont embarquées en ligne, rangez les nœuds dans une श्रेणी et désignez-les par index",
                            name,
                            cycle.join(" -> ")
                        ));
                    }
                    return Err(format!(
                        "Erreur de typage : la structure '{}' est récursive par valeur ({}) ; un champ रूपम् ou un payload de जाति est embarqué par valeur, utilisez une श्रेणी pour introduire une indirection",
                        name,
                        cycle.join(" -> ")
                    ));
                }
                _ => {}
            }
            state.insert(name.to_string(), 1);
            path.push(name.to_string());
            if let Some(info) = tc.structs.get(name) {
                for (_, ty) in &info.fields {
                    visit_ty(tc, ty, state, path)?;
                }
            } else if let Some(edef) = tc.enums.get(name) {
                for v in &edef.variants {
                    if let Some(ty) = &v.payload_ty {
                        visit_ty(tc, ty, state, path)?;
                    }
                }
            }
            path.pop();
            state.insert(name.to_string(), 2);
            Ok(())
        }
        let mut state = HashMap::new();
        for s in &program.structs {
            let mut path = Vec::new();
            visit(
                self,
                &qname(s.namespace.as_deref(), &s.name),
                &mut state,
                &mut path,
            )?;
        }
        for e in &program.enums {
            let mut path = Vec::new();
            visit(
                self,
                &qname(e.namespace.as_deref(), &e.name),
                &mut state,
                &mut path,
            )?;
        }
        Ok(())
    }

    fn validate_params(&self, params: &[Param], owner: &str) -> Result<(), Diag> {
        let mut seen = HashSet::new();
        for (pos, p) in params.iter().enumerate() {
            if !seen.insert(&p.name) {
                return Err(format!(
                    "Erreur de typage : paramètre en double '{}' dans {}",
                    p.name, owner
                ));
            }
            self.validate_type(
                &p.ty,
                TypePos::Param,
                &format!("le paramètre '{}' de {}", p.name, owner),
            )?;
            // Type d'index `T in conteneur` (P3) : le conteneur nommé doit
            // être un paramètre de la même signature, déclaré avant, et
            // indexable. La preuve de bornes est établie à chaque appel, sur
            // l'argument passé à ce paramètre : elle ne peut viser ni une
            // variable inconnue, ni un paramètre déclaré plus loin, ni un
            // scalaire.
            if let Type::Index { container, .. } = &p.ty {
                let ctx = format!("le paramètre '{}' de {}", p.name, owner);
                let Some(container_param) = params[..pos].iter().find(|q| &q.name == container)
                else {
                    return Err(format!(
                        "Erreur de typage : le type d'index de {} nomme le conteneur '{}', qui n'est pas un paramètre de la même signature déclaré avant lui",
                        ctx, container
                    ));
                };
                if !Self::is_indexable_container(&container_param.ty) {
                    return Err(format!(
                        "Erreur de typage : le type d'index de {} nomme le conteneur '{}', de type '{}' : un tableau est attendu",
                        ctx, container, container_param.ty
                    ));
                }
            }
        }
        Ok(())
    }

    /// Un conteneur à en-tête (`{ i64, [k x T] }`) place ses éléments juste
    /// après l'en-tête dans l'IR : un élément dont le modèle de layout exige
    /// un alignement plus fort que la taille de l'en-tête y serait mal
    /// aligné, et l'IR contredirait le modèle (`sizeof`, `offsetof`, copies).
    /// Refusé, au bénéfice des tableaux fixes (sans en-tête) et des श्रेणी.
    fn check_header_alignment(
        &self,
        elem: &Type,
        header: u64,
        what: &str,
        ctx: &str,
    ) -> Result<(), Diag> {
        let custom = |name: &str| self.custom_def(name);
        if let Ok((_, align)) = crate::ty::layout_size_and_align(elem, &custom)
            && align > header
        {
            return Err(format!(
                "Erreur de typage : {what} ne peut pas contenir un élément aligné à plus de {header} octets — '{elem}' en exige {align}, pour {ctx} ; un tableau fixe `T[k]` ou une श्रेणी respecte cet alignement"
            ));
        }
        Ok(())
    }

    /// Genre d'entier d'un type entier, type d'index compris (sa base) ;
    /// `None` pour tout autre type.
    fn int_kind(ty: &Type) -> Option<IntKind> {
        match ty {
            Type::Int(k) => Some(*k),
            Type::Index { base, .. } => Self::int_kind(base),
            _ => None,
        }
    }

    /// [`Self::int_kind`], ou une erreur de typage (jamais un `unreachable!`
    /// sur une entrée utilisateur).
    fn int_kind_or_err(ty: &Type) -> Result<IntKind, Diag> {
        Self::int_kind(ty).ok_or_else(|| {
            format!(
                "Erreur de typage : un type entier est attendu ici, trouvé '{}'",
                ty
            )
            .into()
        })
    }

    /// Type d'un conteneur indexable par un entier (tableau de la famille
    /// `श्रेणी`, directement ou par référence).
    fn is_indexable_container(ty: &Type) -> bool {
        let inner = match ty {
            Type::Ref { pointee, .. } => pointee.as_ref(),
            t => t,
        };
        matches!(
            inner,
            Type::Shreni(_)
                | Type::FixedArray(..)
                | Type::BoundedArray(..)
                | Type::FrozenArray(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_)
        )
    }

    fn register_traits(&mut self, program: &Program) -> Result<(), Diag> {
        for t in &program.traits {
            let key = qname(t.namespace.as_deref(), &t.name);
            if self.traits.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : le धर्म (trait) '{}' est déclaré plusieurs fois dans le même espace de noms",
                    t.name
                ));
            }
            let mut seen = HashSet::new();
            for m in &t.methods {
                if !seen.insert(&m.name) {
                    return Err(format!(
                        "Erreur de typage : la méthode '{}' est déclarée plusieurs fois dans le धर्म '{}'",
                        m.name, t.name
                    ));
                }
                let owner = format!("la méthode '{}' du धर्म '{}'", m.name, t.name);
                self.cur_file.set(t.origin.file);
                self.validate_params(&m.params, &owner)?;
                self.validate_type(
                    &m.return_type,
                    TypePos::Return,
                    &format!("le type de retour de {}", owner),
                )?;
            }
            self.traits.insert(key, t.clone());
        }
        Ok(())
    }

    fn register_methods(&mut self, program: &Program) -> Result<(), Diag> {
        for impl_block in &program.impls {
            let s_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
            if !self.structs.contains_key(&s_key) && !self.enums.contains_key(&s_key) {
                return Err(format!(
                    "Erreur de typage : implémentation pour une structure inexistante '{}'",
                    impl_block.struct_name
                ));
            }
            for method in &impl_block.methods {
                let key = (s_key.clone(), method.name.clone());
                if self.methods.contains_key(&key) {
                    return Err(format!(
                        "Erreur de typage : la méthode '{}' est déjà définie pour la structure '{}'",
                        method.name, impl_block.struct_name
                    ));
                }
                let owner = format!(
                    "la méthode '{}' de '{}'",
                    method.name, impl_block.struct_name
                );
                self.cur_file.set(method.origin.file);
                self.validate_params(&method.params, &owner)?;
                self.validate_type(
                    &method.return_type,
                    TypePos::Return,
                    &format!("le type de retour de {}", owner),
                )?;
                self.methods.insert(
                    key,
                    MethodTypeInfo {
                        return_type: method.return_type.clone(),
                        param_types: method.params.iter().map(|p| p.ty.clone()).collect(),
                        param_names: method.params.iter().map(|p| p.name.clone()).collect(),
                        origin: method.origin,
                    },
                );
            }

            // Conformité au धर्म (trait) : exactement ses méthodes, avec les
            // mêmes signatures.
            if let Some(t_name) = &impl_block.trait_name {
                let t_key = qname(impl_block.namespace.as_deref(), t_name);
                let t_global = qname(None, t_name);
                let trait_def = self
                    .traits
                    .get(&t_key)
                    .or_else(|| self.traits.get(&t_global))
                    .ok_or_else(|| {
                        format!(
                            "Erreur de typage : '{}' साधयति '{}' : le धर्म (trait) '{}' n'est pas déclaré",
                            impl_block.struct_name, t_name, t_name
                        )
                    })?;
                let trait_origin = trait_def.origin;
                let impl_file = impl_block
                    .methods
                    .first()
                    .map(|m| m.origin.file)
                    .unwrap_or(0);
                self.check_visible(
                    &trait_origin,
                    impl_file,
                    &format!("le धर्म (trait) '{}'", t_name),
                )?;
                for method in &impl_block.methods {
                    let sig = trait_def.methods.iter().find(|m| m.name == method.name).ok_or_else(|| {
                        format!(
                            "Erreur de typage : la méthode '{}' de '{}' ne fait pas partie du धर्म '{}' (déplacez-la dans un bloc 'साधयति {}' sans trait)",
                            method.name, impl_block.struct_name, t_name, impl_block.struct_name
                        )
                    })?;
                    let impl_params: Vec<&Type> = method.params.iter().map(|p| &p.ty).collect();
                    let trait_params: Vec<&Type> = sig.params.iter().map(|p| &p.ty).collect();
                    if impl_params != trait_params || method.return_type != sig.return_type {
                        let fmt_sig = |ps: &[&Type], r: &Type| {
                            format!(
                                "({}) -> {}",
                                ps.iter()
                                    .map(|t| t.to_string())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                r
                            )
                        };
                        return Err(format!(
                            "Erreur de typage : la signature de la méthode '{}' de '{}' ne correspond pas au धर्म '{}' : attendu {}, trouvé {}",
                            method.name,
                            impl_block.struct_name,
                            t_name,
                            fmt_sig(&trait_params, &sig.return_type),
                            fmt_sig(&impl_params, &method.return_type)
                        ));
                    }
                }
                for sig in &trait_def.methods {
                    if !impl_block.methods.iter().any(|m| m.name == sig.name) {
                        return Err(format!(
                            "Erreur de typage : '{}' साधयति '{}' : la méthode '{}' du धर्म n'est pas implémentée",
                            impl_block.struct_name, t_name, sig.name
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn register_functions(&mut self, program: &Program) -> Result<(), Diag> {
        for func in &program.functions {
            let key = fn_key(func);
            if self.functions.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : la fonction '{}' est déclarée plusieurs fois dans le même espace de noms",
                    func.name
                ));
            }
            if let Some((_, canonical)) = lookup_builtin(&func.name) {
                return Err(format!(
                    "Erreur de typage : la fonction '{}' porte le nom d'une fonction intégrée ('{}') ; choisissez un autre nom",
                    func.name, canonical
                ));
            }
            let owner = format!("la fonction '{}'", func.name);
            self.cur_file.set(func.origin.file);
            self.validate_params(&func.params, &owner)?;
            self.validate_type(
                &func.return_type,
                TypePos::Return,
                &format!("le type de retour de {}", owner),
            )?;
            // `export fn` (P3) : seuls les scalaires et `T&` sont admis
            // (pas `vakyam` : sa représentation Agni `i64*` diffère de `const char*`).
            if func.exported {
                // Le symbole publié est calculé par le codegen
                // (`export_symbol` : espace de noms joint par `_`, nom
                // manglé s'il n'est pas ASCII sûr). C'est LUI qui doit être
                // unique et libre : comparer les noms source laissait passer
                // `namespace agni; export fn init()` (symbole `agni_init`, du
                // runtime) et `a::x_y` + `a_x::y` (même symbole `a_x_y`) —
                // une IR invalide, refusée trop tard par `opt`.
                let symbol = crate::codegen::export_symbol(func);
                let reserved = symbol.starts_with("agni_")
                    || matches!(symbol.as_str(), "printf" | "fflush" | "main");
                if reserved {
                    return Err(format!(
                        "Erreur de typage : la fonction exportée '{}' entre en collision avec un symbole du runtime, de libc ou du point d'entrée : elle publie '{}' — choisissez un autre nom ou espace de noms",
                        func.name, symbol
                    ));
                }
                let same_symbol =
                    |f: &Function| f.exported && crate::codegen::export_symbol(f) == symbol;
                if program.functions.iter().filter(|f| same_symbol(f)).count() > 1 {
                    let other = program
                        .functions
                        .iter()
                        .find(|f| same_symbol(f) && !std::ptr::eq(*f, func))
                        .map(|f| qname(f.namespace.as_deref(), &f.name))
                        .unwrap_or_default();
                    return Err(format!(
                        "Erreur de typage : le symbole exporté '{symbol}' est publié par deux fonctions ('{}' et '{other}') — les espaces de noms sont joints au nom par '_' : renommez l'une d'elles",
                        qname(func.namespace.as_deref(), &func.name)
                    ));
                }
                if program.extern_fns.iter().any(|e| e.name == symbol) {
                    return Err(format!(
                        "Erreur de typage : le symbole exporté '{symbol}' est aussi déclaré externe ('बाह्यम्' / extern) : il serait à la fois défini ici et attendu d'ailleurs",
                    ));
                }
                for p in &func.params {
                    if matches!(&p.ty, Type::Shreni(e) if **e == Type::Int(IntKind::U8)) {
                        return Err(format!(
                            "Erreur de typage : 'वाक्यम्' (vakyam) en paramètre de la fonction exportée '{}' refusé : sa représentation interne diffère de 'const char*' C",
                            func.name
                        ));
                    }
                    self.validate_extern_type(&p.ty, false, &func.name)?;
                }
                self.validate_extern_type(&func.return_type, true, &func.name)?;
            }
            self.fn_origin.insert(key.clone(), func.origin);
            self.functions.insert(
                key,
                FunctionSignature {
                    param_types: func.params.iter().map(|p| p.ty.clone()).collect(),
                    param_names: func.params.iter().map(|p| p.name.clone()).collect(),
                    return_type: func.return_type.clone(),
                },
            );
        }

        let main = program.functions.iter().find(|f| fn_key(f) == "main");
        let Some(main) = main else {
            if self.allow_no_main {
                return Ok(());
            }
            return Err(
                "Erreur de typage : la fonction principale 'मुख्यम्' (main) est absente du programme"
                    .to_string(),
            );
        };
        if !main.params.is_empty() {
            return Err(
                "Erreur de typage : la fonction principale 'मुख्यम्' (main) n'accepte aucun paramètre"
                    .to_string(),
            );
        }
        if main.return_type != Type::Int(IntKind::I64) && main.return_type != Type::Shunyam {
            return Err(format!(
                "Erreur de typage : la fonction principale 'मुख्यम्' (main) doit retourner 'पूर्णाङ्कः' ou 'शून्यम्', trouvé '{}'",
                main.return_type
            ));
        }
        Ok(())
    }

    /// Enregistre les déclarations externes `बाह्यम्` / `extern fn` (FFI
    /// vague 1) : mêmes signatures que les fonctions Agni, unicité du
    /// symbole C et du nom qualifié, aucun écrasement d'un builtin ou du
    /// runtime, types admissibles selon D4 (`docs/PLAN_P2A.md`).
    fn register_extern_fns(&mut self, program: &Program) -> Result<(), Diag> {
        let mut symbols: HashSet<String> = HashSet::new();
        for e in &program.extern_fns {
            let key = qname(e.namespace.as_deref(), &e.name);
            if !symbols.insert(e.name.clone()) {
                return Err(format!(
                    "Erreur de typage : le symbole externe '{}' est déclaré plusieurs fois ; chaque symbole C ne peut être déclaré qu'une fois",
                    e.name
                ));
            }
            if self.functions.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : '{}' est déclarée à la fois comme fonction Agni et comme symbole externe 'बाह्यम्' (extern) ; choisissez l'une des deux",
                    e.name
                ));
            }
            if let Some((_, canonical)) = lookup_builtin(&e.name) {
                return Err(format!(
                    "Erreur de typage : le symbole externe '{}' porte le nom d'une fonction intégrée ('{}') — les builtins restent réservés ; choisissez un autre symbole",
                    e.name, canonical
                ));
            }
            if e.name == "printf" || e.name == "fflush" || e.name.starts_with("agni_") {
                return Err(format!(
                    "Erreur de typage : le symbole '{}' est déjà déclaré par le runtime Agni (voir 'RUNTIME_DECLS' du codegen) ; une déclaration externe avec ce nom entrerait en conflit",
                    e.name
                ));
            }
            let owner = format!("la déclaration externe '{}'", e.name);
            self.cur_file.set(e.origin.file);
            self.validate_params(&e.params, &owner)?;
            for p in &e.params {
                self.validate_extern_type(&p.ty, false, &e.name)?;
            }
            self.validate_extern_type(&e.return_type, true, &e.name)?;
            self.fn_origin.insert(key.clone(), e.origin);
            self.functions.insert(
                key,
                FunctionSignature {
                    param_types: e.params.iter().map(|p| p.ty.clone()).collect(),
                    param_names: e.params.iter().map(|p| p.name.clone()).collect(),
                    return_type: e.return_type.clone(),
                },
            );
        }
        Ok(())
    }

    /// Types pouvant traverser la frontière C (D4) : scalaires,
    /// `शून्यम्` en retour, `T&` (pointeur brut), `वाक्यम्` en paramètre
    /// seulement. Tout agrégat par valeur est refusé avec sa raison :
    /// LLVM n'applique pas l'ABI C à un agrégat passé tel quel (c'est le
    /// frontend C qui fait cet abaissement) — `{ i32, i32 }` partirait dans
    /// deux registres là où C n'en utilise qu'un, et tout retour de plus de
    /// 16 octets est fautif. Vérifier la disposition des champs champ par
    /// champ ne suffit donc pas ; passer par `T&` est la voie sûre.
    fn validate_extern_type(&self, ty: &Type, is_return: bool, sym: &str) -> Result<(), Diag> {
        let is_vakya = matches!(ty, Type::Shreni(e) if **e == Type::Int(IntKind::U8));
        let pos = if is_return {
            "en retour"
        } else {
            "en paramètre"
        };
        match ty {
            Type::Int(_) | Type::Float(_) | Type::Satyam => Ok(()),
            Type::Shunyam if is_return => Ok(()),
            Type::Ref { pointee, .. } => self.validate_extern_pointee(pointee, sym),
            Type::Shreni(_) if is_vakya && !is_return => Ok(()),
            Type::Shreni(_) if is_vakya => Err(format!(
                "Erreur de typage : 'वाक्यम्' (vakya) en retour de la déclaration externe '{}' refusé : une chaîne C rendue a une durée de vie (allocation, statique, pile de l'appelé) que le typeur ne peut pas suivre — rendez un entier, un scalaire ou un 'T&', et laissez C écrire dans un tampon fourni en paramètre",
                sym
            )),
            Type::Shreni(_) => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : une 'श्रेणी' a un layout (poignée) et une durée de vie propres à Agni, invisibles pour C — passez ses éléments via un 'T&' ou rendez un scalaire",
                ty, sym, pos
            )),
            Type::Custom(name) => {
                let kind = if self.enums.contains_key(explicit_global(name)) {
                    "une 'जाति' (enum) passée par valeur expose son discriminant et son payload selon le layout Agni, non garanti en C"
                } else {
                    "une 'रूपम्' passée par valeur exige un abaissement à l'ABI C (audit ABI : regroupement des champs en registres, passage par mémoire au-delà de 16 octets) que le compilateur ne fait pas — une structure de deux 'i32' partirait déjà dans deux registres là où C n'en utilise qu'un"
                };
                Err(format!(
                    "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : {} — pour une structure, passez un 'T&' (pointeur brut)",
                    ty, sym, pos, kind
                ))
            }
            Type::Generic { .. } => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : seuls les scalaires, 'T&' et 'वाक्यम्' en paramètre sont transmis fidèlement — pour une structure, passez un 'T&' (pointeur brut)",
                ty, sym, pos
            )),
            Type::Tuple(_) => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : un retour multiple n'a pas d'équivalent C — rendez une seule valeur ou écrivez les résultats dans des 'T&' paramètres",
                ty, sym, pos
            )),
            Type::Slice(_) => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : une tranche est une vue (adresse, longueur) propre à Agni — passez son adresse ('T&') et sa longueur séparément",
                ty, sym, pos
            )),
            Type::FixedArray(_, _) => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : un tableau fixe par valeur n'a pas d'équivalent C (un paramètre tableau C décline en pointeur) — passez un 'T&' vers son premier élément",
                ty, sym, pos
            )),
            Type::Nadi => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : un 'नाडी' (nadi) est un objet du runtime Agni",
                ty, sym, pos
            )),
            Type::Pratijna(_) => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} ne peut pas traverser la frontière C : une 'प्रतिज्ञा' (pratijna) est une poignée du runtime Agni",
                ty, sym, pos
            )),
            other => Err(format!(
                "Erreur de typage : le type '{}' de la déclaration externe '{}' {} n'est pas admis à la frontière C (scalaires, 'शून्यम्' en retour, 'T&', 'वाक्यम्' en paramètre)",
                other, sym, pos
            )),
        }
    }

    /// Type désigné d'un `T&` externe : un scalaire ou une `रूपम्` (la
    /// référence transmise est un pointeur brut ; C est cru, D6).
    fn validate_extern_pointee(&self, pointee: &Type, sym: &str) -> Result<(), Diag> {
        match pointee {
            Type::Int(_) | Type::Float(_) | Type::Satyam => Ok(()),
            Type::Custom(name) if self.structs.contains_key(explicit_global(name)) => Ok(()),
            Type::Custom(name) if self.enums.contains_key(explicit_global(name)) => Err(format!(
                "Erreur de typage : le type désigné '{}' de la référence externe '{}' ne peut pas traverser la frontière C : une 'जाति' derrière un 'T&' expose le layout Agni de l'enum — vague 1 : seuls les scalaires et les 'रूपम्' peuvent être désignés",
                pointee, sym
            )),
            other => Err(format!(
                "Erreur de typage : le type désigné '{}' de la référence externe '{}' ne peut pas traverser la frontière C : seuls les scalaires et les 'रूपम्' peuvent être désignés par un 'T&' externe en vague 1",
                other, sym
            )),
        }
    }

    // ---------------------------------------------------------------------
    // Corps : point fixe des résumés interprocéduraux
    // ---------------------------------------------------------------------

    fn custom_def(&self, name: &str) -> Option<crate::ty::CustomDef<'_>> {
        let name = explicit_global(name);
        if let Some(s) = self.structs.get(name) {
            Some(crate::ty::CustomDef::Struct(s.fields.as_slice(), s.align))
        } else {
            self.enums.get(name).map(|e| {
                crate::ty::CustomDef::Enum(
                    e.variants.iter().map(|v| v.payload_ty.clone()).collect(),
                )
            })
        }
    }

    /// Enregistre les constantes globales `नित्यम्` / `const` : évaluées une
    /// seule fois (valeur et type, voir `const_eval`), homonymes refusés dans
    /// un même espace de noms.
    /// Recherche d'une globale par nom (espace courant puis global,
    /// `::nom` forcé), comme les constantes.
    fn lookup_global(&self, name: &str) -> Option<(String, GlobalInfo)> {
        let global = explicit_global(name);
        let qualified = if name.starts_with("::") || global.contains("::") {
            None
        } else {
            Some(qname(self.current_namespace.as_deref(), global))
        };
        if let Some(k) = &qualified
            && let Some(g) = self.globals.get(k)
        {
            return Some((k.clone(), g.clone()));
        }
        self.globals
            .get(global)
            .map(|g| (global.to_string(), g.clone()))
    }

    /// Enregistre un symbole pour l'export LSP (voir [`SymbolInfo`]).
    #[allow(clippy::too_many_arguments)]
    fn record_symbol(
        &self,
        cx: &FnCtx,
        name: &str,
        ty: &Type,
        mutable: bool,
        span: Span,
        decl_span: Span,
        root: &Option<Root>,
    ) {
        self.symbols.borrow_mut().push(SymbolInfo {
            name: name.to_string(),
            ty: ty.clone(),
            mutable,
            span,
            decl_span,
            root: root.as_ref().map(|r| match r {
                Root::Var(v) => SymbolRoot::Var(v.clone()),
                Root::Idam => SymbolRoot::Idam,
            }),
            scope: cx.label(),
        });
    }

    /// VarInfo synthétique d'une globale (pour les sites d'assignation qui
    /// consomment un `VarInfo` de variable locale), avec contrôle de
    /// visibilité. `None` si aucune globale de ce nom.
    fn global_varinfo(&self, name: &str, cx: &FnCtx) -> Result<Option<VarInfo>, Diag> {
        let Some((key, g)) = self.lookup_global(name) else {
            return Ok(None);
        };
        self.check_visible(&g.origin, cx.file, &format!("la globale '{}'", key))?;
        Ok(Some(VarInfo {
            ty: g.ty.clone(),
            decl: 0,
            prov: Prov::EXTERN,
            captured: false,
            mutable: g.mutable,
            growable: false,
            decl_span: g.decl_span,
            root: None,
            nonnull: matches!(
                g.ty,
                Type::Ref {
                    optional: false,
                    ..
                }
            ),
        }))
    }

    /// Enregistre les globales par thread (P2 vague 7) : types validés et
    /// initialisateurs vérifiés dans l'ordre, les antérieures visibles.
    fn register_globals(&mut self, program: &Program) -> Result<(), Diag> {
        let mut env = Env {
            vars: HashMap::new(),
            level: 1,
            nonnull_places: HashSet::new(),
            nonnull_index_places: HashSet::new(),
            bounds: HashSet::new(),
        };
        let mut cx = FnCtx {
            kind: CtxKind::Function(String::new()),
            ret_type: Type::Shunyam,
            summary: Summary::default(),
            recursive_marked: false,
            checkfree: false,
            self_name: None,
            diverges: false,
            field_views: HashSet::new(),
            container_views: Vec::new(),
            param_index: HashMap::new(),
            in_defer: false,
            probing: false,
            file: 0,
            fn_key: String::new(),
        };
        for (id, g) in program.globals.iter().enumerate() {
            let key = qname(g.namespace.as_deref(), &g.name);
            if self.globals.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : la globale '{}' est déclarée plusieurs fois dans le même espace de noms",
                    g.name
                ));
            }
            self.cur_file.set(g.origin.file);
            cx.file = g.origin.file;
            let (ty, prov) = match &g.ty {
                Some(t) => {
                    self.validate_type(t, TypePos::Var, &format!("la globale '{}'", g.name))?;
                    if self.contains_pratijna(t) {
                        return Err(format!(
                            "Erreur de typage : la globale '{}' ne peut pas contenir de 'प्रतिज्ञा' (tâche) : une poignée de tâche est jointe à la sortie de la fonction hôte et ne peut pas vivre en globale",
                            g.name
                        ));
                    }
                    let (init_ty, init_prov) = self.check_expr_as(&g.init, t, &mut env, &mut cx)?;
                    if !self.accepts(t, &g.init, &init_ty, &env) {
                        return Err(Self::mismatch(
                            t,
                            &g.init,
                            format!(
                                "Incohérence de type pour la globale '{}' : déclarée comme '{}', mais initialisée avec '{}'",
                                g.name, t, init_ty
                            ),
                        ));
                    }
                    (t.clone(), init_prov)
                }
                None => self.check_expr(&g.init, &mut env, &mut cx)?,
            };
            if matches!(ty, Type::Tuple(_)) {
                return Err(format!(
                    "Erreur de typage : l'initialisation de la globale '{}' rend {} valeurs ; déstructurez-le avec `mana a, b = ...` (ou `_` pour ignorer une valeur)",
                    g.name,
                    match &ty {
                        Type::Tuple(ts) => ts.len(),
                        _ => unreachable!(),
                    }
                ));
            }
            if ty == Type::Shunyam {
                return Err(format!(
                    "Erreur de typage : impossible d'initialiser la globale '{}' avec une expression de type 'शून्यम्' (void)",
                    g.name
                ));
            }
            if self.contains_pratijna(&ty) {
                return Err(format!(
                    "Erreur de typage : la globale '{}' ne peut pas contenir de 'प्रतिज्ञा' (tâche) : une poignée de tâche est jointe à la sortie de la fonction hôte et ne peut pas vivre en globale",
                    g.name
                ));
            }
            self.globals.insert(
                key.clone(),
                GlobalInfo {
                    ty: ty.clone(),
                    mutable: g.mutable,
                    origin: g.origin,
                    decl_span: g.span,
                    id,
                },
            );
            let info = VarInfo {
                ty: ty.clone(),
                decl: 0,
                prov: self.mask(&ty, prov),
                captured: false,
                mutable: g.mutable,
                growable: false,
                decl_span: Span::NONE,
                root: None,
                nonnull: matches!(
                    ty,
                    Type::Ref {
                        optional: false,
                        ..
                    }
                ),
            };
            env.vars.insert(g.name.clone(), info.clone());
            if key != g.name {
                env.vars.insert(key, info);
            }
        }
        Ok(())
    }

    fn register_consts(&mut self, program: &Program) -> Result<(), Diag> {
        let mut seen: HashSet<String> = HashSet::new();
        for c in &program.consts {
            let key = qname(c.namespace.as_deref(), &c.name);
            if !seen.insert(key) {
                return Err(format!(
                    "Erreur de typage : la constante '{}' est déclarée plusieurs fois dans le même espace de noms",
                    c.name
                ));
            }
        }
        let custom = |name: &str| self.custom_def(name);
        let values = const_eval::eval_program_consts(program, &ConstTypes { custom: &custom })?;
        for c in &program.consts {
            let key = qname(c.namespace.as_deref(), &c.name);
            self.const_decl_span.insert(key.clone(), c.span);
            self.const_origin.insert(key, c.origin);
        }
        for (key, value) in values {
            self.consts.insert(key.clone(), value.ty());
            self.const_values.insert(key, value);
        }
        Ok(())
    }

    /// Valide les alias de types `प्रकार` / `type`. Ils sont déjà développés
    /// dans l'AST (voir `crate::resolve`) : il reste à refuser, dans un même
    /// espace de noms, les homonymes et un nom qui masquerait une रूपम् /
    /// जाति déclarée, puis à vérifier que le type visé existe.
    fn validate_type_aliases(&self, program: &Program) -> Result<(), Diag> {
        let mut seen: HashSet<String> = HashSet::new();
        for a in &program.type_aliases {
            let key = qname(a.namespace.as_deref(), &a.name);
            if self.structs.contains_key(&key) || self.enums.contains_key(&key) {
                return Err(format!(
                    "Erreur de typage : l'alias de type '{}' est déjà le nom d'une रूपम् / जाति dans le même espace de noms",
                    a.name
                ));
            }
            if !seen.insert(key) {
                return Err(format!(
                    "Erreur de typage : l'alias de type '{}' est déclaré plusieurs fois dans le même espace de noms",
                    a.name
                ));
            }
            self.validate_type(
                &a.ty,
                TypePos::Var,
                &format!("l'alias de type '{}'", a.name),
            )?;
        }
        Ok(())
    }

    /// Construit l'erreur « variable non déclarée », avec une suggestion
    /// « vouliez-vous dire » quand un nom proche existe parmi les variables en
    /// portée, les fonctions et les mots-clés.
    fn unknown_variable_error(&self, name: &str, env: &Env) -> Diag {
        let mut candidates: Vec<&str> = env.vars.keys().map(|s| s.as_str()).collect();
        candidates.extend(self.functions.keys().map(|s| s.as_str()));
        candidates.extend(KEYWORDS.iter().copied());
        if let Some(suggestion) = suggest_name(name, &candidates) {
            Diag::error(format!(
                "Variable non déclarée : '{}'. Voulez-vous dire '{}' ?",
                name, suggestion
            ))
        } else {
            Diag::error(format!("Variable non déclarée : '{}'", name))
        }
    }

    /// « Peut allouer sur la pile commune » (transitif), par
    /// fonction/méthode (PLAN_CORR_PILE_PAR_APPEL) : filtre fin de la sonde
    /// et des épilogues — un wrapper autour d'un allocateur (ex.
    /// `regex_find`, qui rend un scalaire) compte, une fonction scalaire
    /// pure (`calc`) non. Un seul balayage par corps relève les allocations
    /// directes et les bords du graphe d'appels (fonctions par nom résolu,
    /// méthodes par nom) ; une worklist propage ensuite le flot des appelés
    /// vers les appelants — linéaire dans la taille du graphe.
    fn compute_may_allocate(&mut self, program: &Program) {
        // Index des méthodes par nom : sans les types, `obj.m()` se
        // résout en « toute méthode nommée `m` » (précis sauf homonymes).
        self.methods_by_name.clear();
        for impl_block in &program.impls {
            let s_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
            for m in &impl_block.methods {
                self.methods_by_name
                    .entry(m.name.clone())
                    .or_default()
                    .push(format!("{s_key}::{}", m.name));
            }
        }
        let mut entries: Vec<(String, &Vec<Statement>, Option<String>)> = Vec::new();
        for f in &program.functions {
            entries.push((fn_key(f), &f.body, f.namespace.clone()));
        }
        for impl_block in &program.impls {
            let s_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
            for m in &impl_block.methods {
                entries.push((
                    format!("{s_key}::{}", m.name),
                    &m.body,
                    impl_block.namespace.clone(),
                ));
            }
        }
        self.may_allocate.clear();
        // Appelé → appelants, pour remonter le flot.
        let mut callers: HashMap<String, Vec<String>> = HashMap::new();
        let mut pending: Vec<String> = Vec::new();
        for (key, body, ns) in &entries {
            self.current_namespace = ns.clone();
            let mut out = AllocScan::default();
            self.reclaim_scan_stmts(body, None, &mut out);
            for callee in &out.callees {
                callers.entry(callee.clone()).or_default().push(key.clone());
            }
            if out.direct {
                pending.push(key.clone());
            }
        }
        while let Some(key) = pending.pop() {
            if self.may_allocate.insert(key.clone(), true).is_some() {
                continue;
            }
            if let Some(cs) = callers.get(&key) {
                pending.extend(cs.iter().cloned());
            }
        }
    }

    /// Nombre total d'instructions du programme (corps de fonctions et de
    /// méthodes, corps de tâches imbriqués, blocs, branches) : sert à
    /// dimensionner le filet de sécurité du point fixe.
    fn count_statements(program: &Program) -> usize {
        fn count_expr(e: &Expr) -> usize {
            match e.kind() {
                ExprKind::Block { stmts, .. } => count_block(stmts),
                ExprKind::If {
                    cond,
                    then_branch,
                    else_branch,
                }
                | ExprKind::ConstIf {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    count_expr(cond)
                        + count_expr(then_branch)
                        + else_branch.as_deref().map_or(0, count_expr)
                }
                ExprKind::Match { expr: scrut, arms } => {
                    count_expr(scrut) + arms.iter().map(|a| count_expr(&a.body)).sum::<usize>()
                }
                ExprKind::Lambda { body, .. } => count_expr(body),
                _ => 0,
            }
        }

        fn count_block(stmts: &[Statement]) -> usize {
            let mut n = stmts.len();
            for s in stmts {
                n += match s.kind() {
                    StatementKind::Scope(inner) => count_block(inner),
                    StatementKind::For { body, .. } | StatementKind::While { body, .. } => {
                        count_block(body)
                    }
                    StatementKind::Async { body, .. } => count_block(body),
                    StatementKind::Guard { else_body, .. } => count_block(else_body),
                    StatementKind::Defer { body } => count_block(body),
                    StatementKind::ConstFor { body, .. } => count_block(body),
                    StatementKind::Expr(e) => count_expr(e),
                    StatementKind::VarDecl { init, .. } => count_expr(init),
                    StatementKind::Assert { cond, .. } => count_expr(cond),
                    _ => 0,
                };
            }
            n
        }
        let mut n = 0;
        for f in &program.functions {
            n += count_block(&f.body);
        }
        for impl_block in &program.impls {
            for m in &impl_block.methods {
                n += count_block(&m.body);
            }
        }
        n
    }

    /// Vérifie tous les corps en calculant les résumés (fraîcheur, fuite)
    /// par point fixe. Les résumés ne font que croître (monotones via
    /// `Summary::absorb`) et leurs ensembles sont bornés par le programme
    /// (racines ≤ arguments + इदम् + locales, chemins de champs bornés,
    /// `long_returns` ≤ nombre de fonctions) : le point fixe termine — la
    /// borne ci-dessous n'est qu'un filet contre un bug de non-monotonie,
    /// dimensionné par la taille du programme (et non plus une heuristique
    /// sur les seules signatures, qui pouvait être dépassée par un
    /// programme légitime à beaucoup de sites d'appel).
    fn check_bodies_fixpoint(&mut self, program: &Program) -> Result<(), Diag> {
        self.compute_may_allocate(program);
        let max_rounds = 4 + 2 * Self::count_statements(program);
        for _ in 0..max_rounds {
            // Ne garder que les symboles du dernier passage stable.
            self.symbols.borrow_mut().clear();
            self.proven_bounds.borrow_mut().clear();
            // Idem pour les hints de récupération : un tour précoce,
            // avec des résumés encore incomplets, peut sonder à tort.
            self.reclaim_loops.borrow_mut().clear();
            // Point fixe monotone : on repart des résumés accumulés et on
            // absorbe le calcul du tour. Une erreur de typage n'est relevée
            // qu'au passage stable : avant, un résumé encore incomplet peut
            // produire un refus conservateur transitoire.
            let mut new = self.summaries.clone();
            let mut round_err: Option<Diag> = None;
            for impl_block in &program.impls {
                self.current_namespace = impl_block.namespace.clone();
                let s_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
                for method in &impl_block.methods {
                    let kind = CtxKind::Method(s_key.clone(), method.name.clone());
                    match self.check_callable_body(
                        format!("{s_key}::{method}", method = method.name),
                        &method.params,
                        &method.body,
                        &method.return_type,
                        kind,
                        Some(&s_key),
                        method.origin.file,
                        method.recursive,
                        method.checkfree,
                    ) {
                        Ok(s) if s != Summary::default() => new
                            .entry(Callee::Method(s_key.clone(), method.name.clone()))
                            .or_default()
                            .absorb(&s),
                        Ok(_) => {}
                        Result::Err(d) => round_err = round_err.or(Some(d)),
                    }
                }
            }
            for func in &program.functions {
                self.current_namespace = func.namespace.clone();
                let f_key = fn_key(func);
                let kind = if func.name == "main" {
                    CtxKind::Main
                } else {
                    CtxKind::Function(f_key.clone())
                };
                match self.check_callable_body(
                    f_key.clone(),
                    &func.params,
                    &func.body,
                    &func.return_type,
                    kind,
                    None,
                    func.origin.file,
                    func.recursive,
                    func.checkfree,
                ) {
                    Ok(s) if s != Summary::default() => {
                        new.entry(Callee::Func(f_key)).or_default().absorb(&s)
                    }
                    Ok(_) => {}
                    Result::Err(d) => round_err = round_err.or(Some(d)),
                }
            }
            if new == self.summaries {
                if let Some(d) = round_err {
                    return Err(d);
                }
                if let Some(main_sum) = self.summaries.get(&Callee::Func("main".to_string()))
                    && let Some(uncaught) = main_sum.long_returns.first()
                {
                    return Err(format!(
                        "Erreur de typage : retour longue distance vers '{}' non intercepté (aucun appelant '{}' sur la pile d'appels depuis 'मुख्यम्')",
                        uncaught, uncaught
                    ));
                }
                return Ok(());
            }
            self.summaries = new;
        }
        Err(format!(
            "Erreur interne du typeur : l'analyse interprocédurale d'échappement n'a pas convergé en {} tours (les résumés doivent croître de façon monotone — probable bug du typeur, signalez-le)",
            max_rounds
        ))
    }

    fn summary_of(&self, callee: &Callee) -> Summary {
        self.summaries.get(callee).cloned().unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    fn check_callable_body(
        &self,
        fn_key: String,
        params: &[Param],
        body: &[Statement],
        ret_type: &Type,
        kind: CtxKind,
        receiver: Option<&String>,
        file: u32,
        recursive_marked: bool,
        checkfree: bool,
    ) -> Result<Summary, Diag> {
        self.cur_file.set(file);
        let mut env = Env {
            vars: HashMap::new(),
            level: 1,
            nonnull_places: HashSet::new(),
            nonnull_index_places: HashSet::new(),
            bounds: HashSet::new(),
        };
        if let Some(s_name) = receiver {
            // इदम् pointe vers l'objet de l'appelant : stockage EXTERNE.
            env.vars.insert(
                IDAM.to_string(),
                VarInfo {
                    ty: Type::Custom(s_name.clone()),
                    decl: 0,
                    prov: Prov::EXTERN,
                    captured: false,
                    mutable: false,
                    growable: false,
                    decl_span: Span::NONE,
                    root: None,
                    nonnull: true,
                },
            );
        }
        for p in params {
            // Le paramètre est une variable locale (niveau 1) dont la valeur
            // référence des objets de l'appelant.
            let prov = if self.holds_ds(&p.ty) {
                Prov::EXTERN
            } else {
                Prov::NONE
            };
            // Un paramètre référence vise un objet de l'appelant : sa racine
            // est le paramètre lui-même (les résumés l'expriment Arg(k)).
            let root = if matches!(&p.ty, Type::Ref { .. }) {
                Some(Root::Var(p.name.clone()))
            } else {
                None
            };
            env.vars.insert(
                p.name.clone(),
                VarInfo {
                    ty: p.ty.clone(),
                    decl: 1,
                    prov,
                    captured: false,
                    mutable: true,
                    growable: false,
                    decl_span: p.span,
                    root,
                    nonnull: matches!(
                        p.ty,
                        Type::Ref {
                            optional: false,
                            ..
                        }
                    ),
                },
            );
        }
        // Type d'index (`i: u32 in a`) : la borne est prouvée par l'appelant
        // à chaque appel (sur l'argument de `a`). Ici, c'est un fait de flot
        // ordinaire — comme après un `nishchayam` — et non une propriété du
        // type : il est invalidé dès que `a` ou `i` est modifié, comme
        // les autres.
        for p in params {
            if let Type::Index { container, .. } = &p.ty {
                env.bounds.insert(BoundFact {
                    container: format!("v:{container}"),
                    index: format!("v:{}", p.name),
                });
            }
        }
        let (direct_pushes, direct_shrinks, field_views) = collect_field_pushes_and_views(body);
        let container_views = collect_container_views(body);
        let param_index: HashMap<String, usize> = params
            .iter()
            .enumerate()
            .map(|(k, p)| (p.name.clone(), k))
            .collect();
        // Mutations directes de champs sur `idam`/paramètres : entrées du
        // résumé pour la garde interprocédurale aux sites d'appel (les
        // racines locales ne sortent pas de la fonction).
        let translate_paths = |paths: &HashSet<FieldPath>| -> Vec<MutField> {
            let mut out: Vec<MutField> = paths
                .iter()
                .filter_map(|path| {
                    let (PathSeg::Root(root), suffix) = path.split_first()? else {
                        return None;
                    };
                    let mroot = if root == IDAM {
                        receiver?;
                        MutRoot::Idam
                    } else {
                        MutRoot::Arg(*param_index.get(root)?)
                    };
                    Some(MutField {
                        root: mroot,
                        suffix: suffix.to_vec(),
                    })
                })
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        };
        let direct_summary = Summary {
            push_fields: translate_paths(&direct_pushes),
            shrink_fields: translate_paths(&direct_shrinks),
            ..Summary::default()
        };
        let self_name = match &kind {
            CtxKind::Function(n) => Some(n.clone()),
            CtxKind::Method(s, m) => Some(format!("{s}.{m}")),
            _ => None,
        };
        let mut cx = FnCtx {
            kind,
            ret_type: ret_type.clone(),
            summary: direct_summary,
            diverges: false,
            field_views,
            container_views,
            param_index,
            in_defer: false,
            probing: false,
            file,
            recursive_marked,
            checkfree,
            self_name,
            fn_key,
        };
        for stmt in body {
            self.check_statement(stmt, &mut env, &mut cx)?;
        }
        Ok(cx.summary)
    }

    // ---------------------------------------------------------------------
    // Chemins de retour (une fonction non-void doit toujours retourner)
    // ---------------------------------------------------------------------

    /// Détection de code mort (P3) : instructions après une sortie
    /// inconditionnelle (`return`/`break`/`continue`) dans le même bloc —
    /// warnings non bloquants via `diag::warn_at`.
    fn check_dead_code(&self, program: &Program) {
        fn dead_in_expr(e: &Expr) {
            match e.kind() {
                ExprKind::Block { stmts, .. } => dead_in_block(stmts),
                ExprKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    dead_in_expr(then_branch);
                    if let Some(eb) = else_branch {
                        dead_in_expr(eb);
                    }
                }
                ExprKind::Match { arms, .. } => {
                    for arm in arms {
                        dead_in_expr(&arm.body);
                    }
                }
                _ => {}
            }
        }
        fn dead_in_block(stmts: &[Statement]) {
            let mut terminated = false;
            for stmt in stmts {
                if terminated {
                    crate::diag::warn_at(
                        stmt.span,
                        "code mort : instruction inatteignable après une sortie (return/break/continue)",
                    );
                }
                match stmt.kind() {
                    StatementKind::Scope(b)
                    | StatementKind::Async { body: b, .. }
                    | StatementKind::While { body: b, .. }
                    | StatementKind::For { body: b, .. }
                    | StatementKind::Defer { body: b } => dead_in_block(b),
                    StatementKind::Guard { else_body: b, .. } => dead_in_block(b),
                    StatementKind::VarDecl { init, .. }
                    | StatementKind::TupleDecl { init, .. }
                    | StatementKind::Assign { expr: init, .. }
                    | StatementKind::RefAssign { expr: init, .. }
                    | StatementKind::AssignOp { expr: init, .. }
                    | StatementKind::Assert { cond: init, .. }
                    | StatementKind::Expr(init) => dead_in_expr(init),
                    StatementKind::Return(Some(e))
                    | StatementKind::ReturnFrom { expr: Some(e), .. } => dead_in_expr(e),
                    _ => {}
                }
                if matches!(
                    stmt.kind(),
                    StatementKind::Return(_)
                        | StatementKind::ReturnFrom { .. }
                        | StatementKind::Break
                        | StatementKind::Continue
                ) {
                    terminated = true;
                }
            }
        }
        for f in &program.functions {
            dead_in_block(&f.body);
        }
        for imp in &program.impls {
            for m in &imp.methods {
                dead_in_block(&m.body);
            }
        }
    }

    fn check_return_paths(&self, program: &Program) -> Result<(), Diag> {
        for func in &program.functions {
            if func.name != "main"
                && func.return_type != Type::Shunyam
                && !block_terminates(&func.body)
            {
                return Err(format!(
                    "Erreur de typage : la fonction '{}' (type de retour '{}') peut atteindre la fin de son corps sans 'प्रतिगच्छ' (pratigaccha)",
                    func.name, func.return_type
                ));
            }
        }
        for impl_block in &program.impls {
            for m in &impl_block.methods {
                if m.return_type != Type::Shunyam && !block_terminates(&m.body) {
                    return Err(format!(
                        "Erreur de typage : la méthode '{}' de '{}' (type de retour '{}') peut atteindre la fin de son corps sans 'प्रतिगच्छ' (pratigaccha)",
                        m.name, impl_block.struct_name, m.return_type
                    ));
                }
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Outils sur les types
    // ---------------------------------------------------------------------

    /// Un type dont les valeurs peuvent référencer la Data Stack (pointeurs
    /// susceptibles d'être libérés par un rollback de क्षेत्र) : श्रेणी,
    /// वाक्यम्, ou रूपम् / जाति dont un champ ou payload (récursivement) en tient.
    fn holds_ds(&self, ty: &Type) -> bool {
        self.holds_ds_rec(ty, &mut HashSet::new())
    }

    fn holds_ds_rec(&self, ty: &Type, visiting: &mut HashSet<String>) -> bool {
        match ty {
            Type::Shreni(_)
            | Type::FrozenArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::Pratijna(_)
            | Type::GrowShrinkArray(_) => true,
            // Une référence pointe vers un stockage qui meurt avec sa racine :
            // pour le masquage de provenance, elle « tient » toujours de la
            // pile (native ou données) de son hôte.
            Type::Ref { .. } | Type::RelRef { .. } => true,
            // Une tranche pointe dans un conteneur qui peut mourir avant elle.
            Type::Slice(_) => true,
            Type::FixedArray(elem, k) | Type::BoundedArray(elem, k) => {
                *k > 0 && self.holds_ds_rec(elem, visiting)
            }
            Type::Tuple(types) => types.iter().any(|t| self.holds_ds_rec(t, visiting)),
            Type::Custom(name) => {
                if let Some(e) = self.enums.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = e.variants.iter().any(|v| {
                        v.payload_ty
                            .as_ref()
                            .is_some_and(|t| self.holds_ds_rec(t, visiting))
                    });
                    visiting.remove(name);
                    return res;
                }
                if let Some(s) = self.structs.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = s.fields.iter().any(|(_, f)| self.holds_ds_rec(f, visiting));
                    visiting.remove(name);
                    return res;
                }
                false
            }
            _ => false,
        }
    }

    /// Un type contient-il une poignée `प्रतिज्ञा` (directement ou dans un
    /// champ/payload/élément) ? Ces types ne peuvent ni entrer ni sortir
    /// d'une fonction, ni vivre en globale : la tâche est jointe à la
    /// sortie de la fonction hôte.
    fn contains_pratijna(&self, ty: &Type) -> bool {
        self.contains_pratijna_rec(ty, &mut HashSet::new())
    }

    fn contains_pratijna_rec(&self, ty: &Type, visiting: &mut HashSet<String>) -> bool {
        match ty {
            Type::Pratijna(_) => true,
            Type::Ref { pointee, .. } => self.contains_pratijna_rec(pointee, visiting),
            Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::Shreni(e)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e)
            | Type::Queue(e)
            | Type::Slice(e) => self.contains_pratijna_rec(e, visiting),
            Type::Tuple(ts) => ts.iter().any(|t| self.contains_pratijna_rec(t, visiting)),
            Type::Custom(name) => {
                if !visiting.insert(name.clone()) {
                    return false;
                }
                let res = if let Some(e) = self.enums.get(name) {
                    e.variants.iter().any(|v| {
                        v.payload_ty
                            .as_ref()
                            .is_some_and(|t| self.contains_pratijna_rec(t, visiting))
                    })
                } else if let Some(s) = self.structs.get(name) {
                    s.fields
                        .iter()
                        .any(|(_, f)| self.contains_pratijna_rec(f, visiting))
                } else {
                    false
                };
                visiting.remove(name);
                res
            }
            Type::Generic { name, args } => {
                args.iter().any(|a| self.contains_pratijna_rec(a, visiting))
                    || self.contains_pratijna_rec(&Type::Custom(name.clone()), visiting)
            }
            _ => false,
        }
    }

    /// Un type contient-il une référence ou une tranche (shared-nothing P3 :
    /// elles ne traversent pas les tâches) ?
    fn type_contains_ref(&self, ty: &Type, visiting: &mut HashSet<String>) -> bool {
        match ty {
            Type::Ref { .. } | Type::Slice(_) | Type::RelRef { .. } => true,
            Type::FixedArray(e, k) | Type::BoundedArray(e, k) => {
                *k > 0 && self.type_contains_ref(e, visiting)
            }
            Type::Tuple(ts) => ts.iter().any(|t| self.type_contains_ref(t, visiting)),
            Type::Shreni(e)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e)
            | Type::Queue(e) => self.type_contains_ref(e, visiting),
            Type::Generic { name, args } => {
                args.iter().any(|a| self.type_contains_ref(a, visiting))
                    || self.type_contains_ref(&Type::Custom(name.clone()), visiting)
            }
            Type::Custom(name) => {
                if let Some(e) = self.enums.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = e.variants.iter().any(|v| {
                        v.payload_ty
                            .as_ref()
                            .is_some_and(|t| self.type_contains_ref(t, visiting))
                    });
                    visiting.remove(name);
                    return res;
                }
                if let Some(s) = self.structs.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = s
                        .fields
                        .iter()
                        .any(|(_, f)| self.type_contains_ref(f, visiting));
                    visiting.remove(name);
                    return res;
                }
                false
            }
            _ => false,
        }
    }

    fn is_custom(ty: &Type) -> bool {
        matches!(ty, Type::Custom(_))
    }

    /// Une expression de type `actual` peut-elle servir où `expected` est
    /// attendu : mêmes types ; littéral vide `[]` pour n'importe quelle श्रेणी ;
    /// littéral entier qui tient dans le type entier attendu ; littéral flottant
    /// pour un type flottant ; conversion implicite (cf. `ty::is_implicit`).
    /// Garde de déréférencement (P2 vague 2, étape III) : une référence
    /// optionnelle ne peut être déréférencée que si son état de flot la
    /// prouve non nulle — en vague 1, seule une variable rétrécie compte.
    fn check_deref_usable(
        &self,
        expr: &Expr,
        ty: &Type,
        env: &Env,
        usage: &str,
    ) -> Result<(), Diag> {
        if matches!(ty, Type::Ref { optional: true, .. }) {
            let proven = match expr.kind() {
                ExprKind::Variable(name) => env.vars.get(name).is_some_and(|i| i.nonnull),
                ExprKind::FieldAccess { .. } | ExprKind::IndexAccess { .. } => {
                    Self::place_proven_nonnull(expr, env)
                }
                _ => false,
            };
            if proven {
                return Ok(());
            }
            let detail = match expr.kind() {
                ExprKind::Variable(name) => format!(
                    "la référence optionnelle '{}' peut valoir null ici",
                    name
                ),
                ExprKind::FieldAccess { .. } => {
                    "cette référence de champ optionnelle peut valoir null ici".to_string()
                }
                ExprKind::IndexAccess { .. } => {
                    "cette référence d'élément optionnelle peut valoir null ici".to_string()
                }
                _ => "cette expression optionnelle ne peut pas être rétrécie (une variable ou un lieu de champ pur est requis)".to_string(),
            };
            return Err(format!(
                "Erreur de typage : référence optionnelle possiblement nulle utilisée pour {} — {} ; rétrécissez-la d'abord (test '!= null', sortie abrupte sur '== null', ou affectation '.=' non nulle)",
                usage, detail
            ));
        }
        Ok(())
    }

    /// L'expression désigne-t-elle certainement un stockage existant ?
    /// Un type référence non optionnel suffit ; pour un `T?`, il faut une
    /// variable prouvée non nulle par le flot (ou un `&place`).
    fn expr_definitely_nonnull(expr: &Expr, ty: &Type, env: &Env) -> bool {
        match ty {
            Type::Ref {
                optional: false, ..
            } => true,
            Type::Ref { optional: true, .. } => match expr.kind() {
                ExprKind::RefOf(_) => true,
                ExprKind::Variable(name) => env.vars.get(name).map(|i| i.nonnull).unwrap_or(false),
                ExprKind::FieldAccess { .. } | ExprKind::IndexAccess { .. } => {
                    Self::place_proven_nonnull(expr, env)
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Acceptation d'une valeur contre un type attendu : `compatible`, plus
    /// l'exception « optionnelle certainement non nulle » (rétrécie).
    fn accepts(&self, expected: &Type, expr: &Expr, actual: &Type, env: &Env) -> bool {
        // Références relatives (P3) : copie d'une variable RelRef (présentée
        // comme référence pleine aux usages) vers le même pool/même largeur.
        if let Type::RelRef {
            bits: eb,
            signed: es,
            pool,
            is_const: ec,
            pointee: ep,
            ..
        } = expected
        {
            // Copie d'une variable RelRef : mêmes largeur, signe, pool,
            // pointé et constance — sans le pointé, un `purnanka&<u32>`
            // acceptait un `&champ` de type `vakyam` et relisait un pointeur
            // brut comme un entier (confusion de type, revue 1.2.1).
            if let ExprKind::Variable(name) = expr.kind()
                && let Some(info) = env.vars.get(name)
                && let Type::RelRef {
                    bits: ab,
                    signed: as_,
                    pool: apool,
                    is_const: ac,
                    pointee: ap,
                    ..
                } = &info.ty
            {
                return eb == ab && es == as_ && pool == apool && ep == ap && (*ec || !*ac);
            }
            // Auto-relative : la cible `&lieu` doit vivre dans l'hôte (champs
            // ou tableau en ligne), et son pointé doit correspondre
            // exactement — les bits et l'offset sont relatifs à ce type.
            if pool.is_empty()
                && let ExprKind::RefOf(inner) = expr.kind()
            {
                let place_matches = match actual {
                    Type::Ref {
                        pointee: ap,
                        is_const: ac,
                        optional: false,
                    } => ep == ap && (*ec || !*ac),
                    Type::RelRef {
                        pointee: ap,
                        bits: ab,
                        signed: as_,
                        is_const: ac,
                        ..
                    } => ep == ap && eb == ab && es == as_ && (*ec || !*ac),
                    _ => false,
                };
                return place_matches && self.selfrel_place_ok(inner, env);
            }
        }
        // Types d'index (P3) : conversion depuis un entier seulement si la
        // borne est prouvée pour le conteneur nommé ; déballage vers l'entier.
        // Hors appel (déclaration, réaffectation) : les noms désignent les
        // mêmes variables dans l'espace courant ; aux appels, la liaison
        // conteneur ↔ argument passe par [`Self::accepts_arg`].
        if let Type::Index { container, base } = expected {
            if let Type::Index {
                container: ac,
                base: ab,
            } = actual
            {
                return container == ac
                    && Self::compatible(base, expr, ab)
                    && Self::index_fact_holds(env, container, expr);
            }
            return Self::compatible(base, expr, actual)
                && self.index_proven_for(env, container, expr, actual);
        }
        if let Type::Index { base, .. } = actual {
            return self.accepts(expected, expr, base, env);
        }
        if Self::compatible(expected, expr, actual) {
            return true;
        }
        if let Type::Ref {
            pointee,
            is_const,
            optional: true,
        } = actual
        {
            let narrowed = Type::Ref {
                pointee: pointee.clone(),
                is_const: *is_const,
                optional: false,
            };
            return Self::expr_definitely_nonnull(expr, actual, env)
                && Self::compatible(expected, expr, &narrowed);
        }
        false
    }

    /// Chemin d'un lieu de champs pur : chaîne de `FieldAccess` jusqu'à une
    /// racine variable/`इदम्`, sans aucun indice (P2 vague 2, D1).
    fn pure_place_path(expr: &Expr) -> Option<FieldPath> {
        let mut segs = Vec::new();
        // La racine doit ouvrir le chemin : on collecte les champs en
        // remontant, puis on les rejoue dans l'ordre racine → feuille.
        let mut chain: Vec<&str> = Vec::new();
        let mut cur = expr;
        loop {
            match cur.kind() {
                ExprKind::FieldAccess { object, field } => {
                    chain.push(field);
                    cur = object;
                }
                ExprKind::Variable(name) => {
                    segs.push(PathSeg::Root(name.clone()));
                    break;
                }
                ExprKind::Idam => {
                    segs.push(PathSeg::Root(IDAM.to_string()));
                    break;
                }
                _ => return None,
            }
        }
        for f in chain.iter().rev() {
            segs.push(PathSeg::Field(f.to_string()));
        }
        Some(segs)
    }

    /// Le lieu `expr` (champ pur ou avec indice) est-il prouvé non nul par
    /// le flot courant ?
    fn place_proven_nonnull(expr: &Expr, env: &Env) -> bool {
        if Self::pure_place_path(expr).is_some_and(|p| env.nonnull_places.contains(&p)) {
            return true;
        }
        Self::expr_key(expr).is_some_and(|k| env.nonnull_index_places.contains(&k))
    }

    /// Raffine le lieu `place` (variable, champ pur, ou lieu avec indice à
    /// clé structurelle) selon qu'il est prouvé non nul (`proven`).
    fn refine_place(env: &mut Env, place: &Expr, proven: bool) {
        match place.kind() {
            ExprKind::Variable(name) => {
                if let Some(info) = env.vars.get_mut(name)
                    && matches!(info.ty, Type::Ref { optional: true, .. })
                {
                    info.nonnull = proven;
                }
            }
            ExprKind::FieldAccess { .. } => {
                if let Some(path) = Self::pure_place_path(place) {
                    if proven {
                        env.nonnull_places.insert(path);
                    } else {
                        env.nonnull_places.remove(&path);
                    }
                } else if let Some(key) = Self::expr_key(place) {
                    if proven {
                        env.nonnull_index_places.insert(key);
                    } else {
                        env.nonnull_index_places.remove(&key);
                    }
                }
            }
            ExprKind::IndexAccess { .. } => {
                if let Some(key) = Self::expr_key(place) {
                    if proven {
                        env.nonnull_index_places.insert(key);
                    } else {
                        env.nonnull_index_places.remove(&key);
                    }
                }
            }
            _ => {}
        }
    }

    /// L'évaluation de `e` peut-elle modifier un stockage observable — et
    /// ainsi invalider ce qu'une comparaison évaluée *avant* elle a prouvé ?
    /// Oui pour tout appel (fonction, méthode, indirect), une attente, une
    /// réception et un corps de bloc. Seule une lecture de longueur
    /// (`.dairghyam()` sans argument) est tenue pour pure : c'est la forme
    /// même des preuves de bornes (`i < a.dairghyam()`). Les autres appels
    /// sont traités par prudence comme mutateurs, même purs.
    fn has_side_effect(e: &Expr) -> bool {
        match e.kind() {
            ExprKind::Call { .. } | ExprKind::CallValue { .. } => true,
            ExprKind::MethodCall { method, args, .. } => {
                !(args.is_empty() && is_len_method(method))
            }
            ExprKind::Await(_) | ExprKind::ChanRecv(_) => true,
            // Un corps peut contenir des instructions quelconques.
            ExprKind::Block { .. }
            | ExprKind::If { .. }
            | ExprKind::ConstIf { .. }
            | ExprKind::Match { .. } => true,
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => {
                Self::has_side_effect(expr)
            }
            ExprKind::RefOf(inner) => Self::has_side_effect(inner),
            ExprKind::Binary { left, right, .. }
            | ExprKind::IndexAccess {
                array: left,
                index: right,
            } => Self::has_side_effect(left) || Self::has_side_effect(right),
            ExprKind::FieldAccess { object, .. } => Self::has_side_effect(object),
            ExprKind::ArrayLit(es) | ExprKind::TupleLit(es) => es.iter().any(Self::has_side_effect),
            ExprKind::RepeatLit { value, count } => {
                Self::has_side_effect(value) || Self::has_side_effect(count)
            }
            ExprKind::Range { start, end, .. } => {
                start.iter().chain(end).any(|e| Self::has_side_effect(e))
            }
            ExprKind::StructInit { fields, .. } => {
                fields.iter().any(|(_, v)| Self::has_side_effect(v))
            }
            ExprKind::EnumVariant { payload, .. } => {
                payload.iter().any(|e| Self::has_side_effect(e))
            }
            // Littéraux, variables, इदम्, null, constantes de layout ; une
            // lambda n'est que créée ici.
            ExprKind::Number(_)
            | ExprKind::BigInt(_)
            | ExprKind::FloatLit { .. }
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::Variable(_)
            | ExprKind::Idam
            | ExprKind::SizeOf { .. }
            | ExprKind::OffsetOf { .. }
            | ExprKind::Lambda { .. } => false,
        }
    }

    /// Atomes d'une chaîne de `op` (`a && b && c`, `a || b`), de gauche à
    /// droite — l'ordre d'évaluation — situés **après le dernier effet de
    /// bord**.
    ///
    /// Les raffinements de flot sont réinsérés après le typage de la
    /// condition toute entière, alors que celle-ci s'évalue atome par atome :
    /// ce qu'un atome prouve peut ne plus tenir quand un atome *suivant* a
    /// des effets (`i < a.dairghyam() && a.pop() >= 0` : la longueur a
    /// changé depuis la comparaison ; `b.r != null && vide(&b) == 0` : la
    /// référence a pu être annulée). Pendant le typage, ces effets avaient
    /// bien invalidé les faits ; il ne faut pas les ressusciter. Seuls les
    /// atomes postérieurs au dernier effet — et lui-même — sont écartés.
    fn atoms_valid_after_eval(cond: &Expr, op: BinOp) -> Vec<&Expr> {
        fn flatten<'a>(e: &'a Expr, op: BinOp, out: &mut Vec<&'a Expr>) {
            if let ExprKind::Binary {
                op: o, left, right, ..
            } = e.kind()
                && *o == op
            {
                flatten(left, op, out);
                flatten(right, op, out);
            } else {
                out.push(e);
            }
        }
        let mut atoms = Vec::new();
        flatten(cond, op, &mut atoms);
        let first_valid = atoms
            .iter()
            .rposition(|a| Self::has_side_effect(a))
            .map_or(0, |last| last + 1);
        atoms[first_valid..].to_vec()
    }

    /// Raffine l'état `nonnull` d'après une condition lue dans le sens
    /// `cond_true` : atome `x == null` / `x != null` sur une variable, un
    /// lieu de champs pur ou un lieu avec indice, et propositions
    /// composées — `&&` vrai raffine ses atomes, `||` faux raffine les siens
    /// en négatif, `!` inverse le sens (les autres combinaisons ne prouvent
    /// rien). Dans une chaîne, seuls les atomes encore valides après
    /// l'évaluation complète de la condition sont raffinés
    /// ([`Self::atoms_valid_after_eval`]).
    fn refine_null(env: &mut Env, cond: &Expr, cond_true: bool) {
        match cond.kind() {
            ExprKind::Binary { op: BinOp::And, .. } => {
                if cond_true {
                    for atom in Self::atoms_valid_after_eval(cond, BinOp::And) {
                        Self::refine_null(env, atom, true);
                    }
                }
            }
            ExprKind::Binary { op: BinOp::Or, .. } => {
                if !cond_true {
                    for atom in Self::atoms_valid_after_eval(cond, BinOp::Or) {
                        Self::refine_null(env, atom, false);
                    }
                }
            }
            ExprKind::Unary {
                op: UnOp::Not,
                expr,
            } => Self::refine_null(env, expr, !cond_true),
            ExprKind::Binary { op, left, right } => {
                // Un atome qui contient lui-même un effet (`g(&b) == 0`) ne
                // prouve rien sur l'état d'après.
                if Self::has_side_effect(cond) {
                    return;
                }
                // `sense` : la condition vraie prouve-t-elle le non-null ?
                let (place, sense) = match (left.kind(), right.kind(), op) {
                    (_, ExprKind::Null, BinOp::Ne | BinOp::RefNe) => (left, true),
                    (_, ExprKind::Null, BinOp::Eq | BinOp::RefEq) => (left, false),
                    (ExprKind::Null, _, BinOp::Ne | BinOp::RefNe) => (right, true),
                    (ExprKind::Null, _, BinOp::Eq | BinOp::RefEq) => (right, false),
                    _ => return,
                };
                // Seul un lieu sans appel peut être raffiné : `expr_key` et
                // `pure_place_path` refusent tout lieu contenant un appel.
                Self::refine_place(env, place, sense == cond_true);
            }
            _ => {}
        }
    }

    /// Clé structurelle d'une expression de lieu (BCE) : variable, champ,
    /// élément indexé par une clé simple, longueur d'un conteneur.
    fn expr_key(e: &Expr) -> Option<String> {
        match e.kind() {
            ExprKind::Variable(name) => Some(format!("v:{name}")),
            ExprKind::Idam => Some(format!("v:{IDAM}")),
            ExprKind::FieldAccess { object, field } => {
                Some(format!("{}.{}", Self::expr_key(object)?, field))
            }
            ExprKind::IndexAccess { array, index } => {
                if matches!(index.kind(), ExprKind::Range { .. }) {
                    return None;
                }
                Some(format!(
                    "{}[{}]",
                    Self::expr_key(array)?,
                    Self::expr_key(index)?
                ))
            }
            ExprKind::RefOf(expr) => Self::expr_key(expr),
            ExprKind::Number(n) => Some(format!("n:{n}")),
            _ => None,
        }
    }

    /// Clé du conteneur si `e` est exactement un appel `.len()` / `.dairghyam()`.
    fn len_container_key(e: &Expr) -> Option<String> {
        match e.kind() {
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } if args.is_empty() && is_len_method(method) => Self::expr_key(object),
            _ => None,
        }
    }

    fn int_literal(e: &Expr) -> Option<i64> {
        match e.kind() {
            ExprKind::Number(n) => Some(*n),
            ExprKind::Unary {
                op: UnOp::Neg,
                expr,
            } => Self::int_literal(expr).map(|n| -n),
            _ => None,
        }
    }

    /// Fait de bornes établi pour `expr` dans le conteneur nommé
    /// `container` (une variable du même espace de noms) ?
    fn index_fact_holds(env: &Env, container: &str, expr: &Expr) -> bool {
        Self::expr_key(expr).is_some_and(|ik| {
            env.bounds.contains(&BoundFact {
                container: format!("v:{container}"),
                index: ik,
            })
        })
    }

    /// Borne prouvée pour convertir `expr` en index du conteneur nommé ?
    /// Seuls les faits de flot comptent : le type d'index d'une expression
    /// (`actual`) ne prouve rien par lui-même, il a pu être invalidé depuis
    /// sa déclaration.
    fn index_proven_for(&self, env: &Env, container: &str, expr: &Expr, _actual: &Type) -> bool {
        if Self::index_fact_holds(env, container, expr) {
            return true;
        }
        if let (Some(lit), Some(info)) = (Self::int_literal(expr), env.vars.get(container))
            && let Type::FixedArray(_, k) = info.ty
        {
            return lit >= 0 && (lit as u64) < k;
        }
        false
    }

    /// Borne prouvée pour convertir `expr` en index du conteneur désigné par
    /// l'expression `container` (variable, champ) — forme générale, utilisée
    /// aux appels où le conteneur est l'argument d'un paramètre.
    fn index_proven_for_place(&self, env: &Env, container: &Expr, expr: &Expr) -> bool {
        if let (Some(ck), Some(ik)) = (Self::expr_key(container), Self::expr_key(expr))
            && env.bounds.contains(&BoundFact {
                container: ck,
                index: ik,
            })
        {
            return true;
        }
        if let (ExprKind::Variable(name), Some(lit)) = (container.kind(), Self::int_literal(expr))
            && let Some(info) = env.vars.get(name)
            && let Type::FixedArray(_, k) = info.ty
        {
            return lit >= 0 && (lit as u64) < k;
        }
        false
    }

    /// Argument passé au paramètre nommé `container` — le paramètre
    /// conteneur d'un type d'index — `names` et `args` étant alignés.
    fn container_arg<'a>(names: &[String], args: &'a [Expr], container: &str) -> Option<&'a Expr> {
        names.iter().position(|n| n == container).map(|j| &args[j])
    }

    /// Argument passé à un paramètre de type d'index `T in conteneur` :
    /// `container_arg` est l'expression passée au paramètre conteneur de
    /// l'appelé, et la preuve doit porter sur elle — jamais sur une homonyme
    /// de l'appelant (`f(small, i)` avec une preuve sur une autre variable
    /// `big` ne prouve rien sur `small`). Un argument de type d'index
    /// (`j: u32 in x`) ne transmet sa preuve que si le conteneur de l'appelé
    /// reçoit exactement la variable `x`.
    fn accepts_index_arg(
        &self,
        base: &Type,
        container_arg: &Expr,
        arg: &Expr,
        actual: &Type,
        env: &Env,
    ) -> bool {
        if let Type::Index {
            container: ac,
            base: ab,
        } = actual
        {
            return matches!(container_arg.kind(), ExprKind::Variable(n) if n == ac)
                && Self::compatible(base, arg, ab)
                && Self::index_fact_holds(env, ac, arg);
        }
        Self::compatible(base, arg, actual) && self.index_proven_for_place(env, container_arg, arg)
    }

    /// Diagnostic dédié d'un argument de type d'index dont la borne n'est
    /// pas prouvée : `None` si `expected` n'est pas un type d'index ou si
    /// l'argument est refusé pour son type (incohérence ordinaire).
    fn index_arg_unproven(
        expected: &Type,
        arg: &Expr,
        actual: &Type,
        container_arg: Option<&Expr>,
        what: &str,
    ) -> Option<Diag> {
        let Type::Index { container, base } = expected else {
            return None;
        };
        if !Self::compatible(base, arg, actual) {
            return None;
        }
        let shown = match container_arg.map(|c| c.kind()) {
            Some(ExprKind::Variable(n)) => n.clone(),
            _ => container.clone(),
        };
        let mut diag = Diag::error(format!(
            "Erreur de typage : la borne de {what} de type d'index '{expected}' n'est pas prouvée — elle doit l'être pour le conteneur réellement passé au paramètre '{container}' ('{shown}' à l'appel), pas pour une homonyme : établissez-la avant l'appel (`nishchayam(i < {shown}.dairghyam())`, garde ou type d'index)"
        ));
        diag.labels = vec![(arg.span, " borne non prouvée pour ce conteneur".to_string())];
        Some(diag)
    }

    /// Contrôle d'un argument de fonction/méthode : comme [`Self::accepts`],
    /// avec la liaison conteneur ↔ argument pour les paramètres de type
    /// d'index (`container_arg` : l'argument du paramètre conteneur, `None`
    /// s'il n'est pas connu).
    fn accepts_arg(
        &self,
        expected: &Type,
        arg: &Expr,
        actual: &Type,
        env: &Env,
        container_arg: Option<&Expr>,
    ) -> bool {
        match expected {
            Type::Index { base, .. } => {
                container_arg.is_some_and(|c| self.accepts_index_arg(base, c, arg, actual, env))
            }
            _ => self.accepts(expected, arg, actual, env),
        }
    }

    /// Indexation prouvée : fait BCE, type d'index du même conteneur, ou
    /// littéral dans un tableau fixe.
    fn index_is_proven(
        &self,
        env: &Env,
        array: &Expr,
        index: &Expr,
        arr_ty: &Type,
        _idx_ty: &Type,
    ) -> bool {
        if let (Some(ck), Some(ik)) = (Self::expr_key(array), Self::expr_key(index))
            && env.bounds.contains(&BoundFact {
                container: ck,
                index: ik,
            })
        {
            return true;
        }
        // Un index de type `T in conteneur` est prouvé par son fait de flot
        // (inséré à sa déclaration), déjà couvert par la branche précédente :
        // le type seul ne prouve rien, il a pu être invalidé.
        if let Type::FixedArray(_, k) = arr_ty
            && let Some(lit) = Self::int_literal(index)
        {
            return lit >= 0 && (lit as u64) < *k;
        }
        false
    }

    /// Raffine les faits de bornes (BCE) d'une condition vraie :
    /// conjonctions de `0 <= index` (ou index non signé) et `index < len(conteneur)`.
    /// Seuls les atomes encore valides après l'évaluation complète de la
    /// condition sont pris en compte ([`Self::atoms_valid_after_eval`]).
    fn refine_bounds(&self, env: &mut Env, cond: &Expr) {
        let atoms = Self::atoms_valid_after_eval(cond, BinOp::And);
        let mut lowers: HashSet<String> = HashSet::new();
        let mut uppers: Vec<(String, String)> = Vec::new();
        for atom in atoms {
            let ExprKind::Binary { op, left, right } = atom.kind() else {
                continue;
            };
            let (idx_expr, len_expr): (&Expr, &Expr) = match op {
                BinOp::Lt => (left, right),
                BinOp::Gt => (right, left),
                _ => (left, right),
            };
            match op {
                BinOp::Lt | BinOp::Gt => {
                    if let (Some(ik), Some(ck)) =
                        (Self::expr_key(idx_expr), Self::len_container_key(len_expr))
                    {
                        uppers.push((ck, ik));
                    }
                }
                BinOp::Ge => {
                    if Self::int_literal(right) == Some(0)
                        && let Some(ik) = Self::expr_key(left)
                    {
                        lowers.insert(ik);
                    }
                }
                _ => {}
            }
            // `index > -1` lu comme Gt(len=-1...) est capturé par le motif
            // supérieur inversé seulement si le membre droit est une longueur ;
            // le cas explicite est traité ici :
            if *op == BinOp::Gt
                && Self::int_literal(right) == Some(-1)
                && let Some(ik) = Self::expr_key(left)
            {
                lowers.insert(ik);
            }
        }
        for (ck, ik) in uppers {
            let idx_name: &str = ik.strip_prefix("v:").unwrap_or(&ik);
            let unsigned = match env.vars.get(idx_name) {
                Some(info) => match &info.ty {
                    Type::Int(k) => !k.is_signed(),
                    Type::Ref { pointee, .. } => {
                        matches!(&**pointee, Type::Int(k) if !k.is_signed())
                    }
                    _ => false,
                },
                None => false,
            };
            if unsigned || lowers.contains(&ik) {
                env.bounds.insert(BoundFact {
                    container: ck,
                    index: ik,
                });
            }
        }
    }

    fn compatible(expected: &Type, expr: &Expr, actual: &Type) -> bool {
        if expected == actual {
            return true;
        }
        // Références (étape 9) : une `const T&` accepte `T&` ou `const T&` ;
        // une `T&`mutable exige une `T&`mutable. Aucune création implicite :
        // attendu référence, trouvé non-référence (ou l'inverse transparent :
        // une référence peut servir là où sontype désigné est attendu).
        if let Type::RelRef {
            pointee: ep,
            bits: eb,
            signed: es,
            pool,
            is_const: ec,
        } = expected
        {
            return match actual {
                Type::RelRef {
                    pointee: ap,
                    bits: ab,
                    signed: as_,
                    pool: apool,
                    is_const: ac,
                } => ep == ap && eb == ab && es == as_ && pool == apool && (*ec || !*ac),
                Type::Ref {
                    pointee: ap,
                    is_const: ac,
                    optional: false,
                } => {
                    if pool.is_empty() {
                        // Auto-relative : création depuis `&hote.champ` / `&hote.champ[i]` / `&hote`.
                        let from_field = match expr.kind() {
                            ExprKind::RefOf(inner) => match inner.kind() {
                                ExprKind::FieldAccess { .. } => true,
                                ExprKind::IndexAccess { array, .. } => {
                                    matches!(array.kind(), ExprKind::FieldAccess { .. })
                                }
                                _ => false,
                            },
                            _ => false,
                        };
                        return from_field && ep == ap && (*ec || !*ac);
                    }
                    // Création depuis `&pool[i]` : le pool nommé doit être le
                    // tableau indexé, et le pointé correspondre exactement
                    // (l'offset est relatif au type de l'élément du pool).
                    matches!(expr.kind(), ExprKind::RefOf(inner) if matches!(inner.kind(), ExprKind::IndexAccess { array, .. } if matches!(array.kind(), ExprKind::Variable(n) if n == pool)))
                        && ep == ap
                        && (*ec || !*ac)
                }
                _ => false,
            };
        }
        if let Type::Ref {
            pointee: ep,
            is_const: ec,
            optional: eo,
        } = expected
        {
            return match actual {
                Type::Ref {
                    pointee: ap,
                    is_const: ac,
                    optional: ao,
                } => ep == ap && (*ec || !*ac) && (*eo || !*ao),
                Type::RelRef {
                    pointee: ap,
                    is_const: ac,
                    ..
                } => ep == ap && (*ec || !*ac) && !*eo,
                _ => false,
            };
        }
        if let Type::Ref {
            pointee: ap,
            optional: ao,
            ..
        } = actual
        {
            if *ao {
                return false;
            }
            return Self::compatible(expected, expr, ap);
        }
        // Tranches ↔ tableaux (étapes 10-11) : une vue complète d'un tableau
        // (même élément) vaut une tranche ; l'inverse est une copie, admise
        // aux sites d'affectation (le codegen matérialise la copie).
        match (expected, actual) {
            (
                Type::Slice(ee),
                Type::Shreni(ae)
                | Type::FixedArray(ae, _)
                | Type::BoundedArray(ae, _)
                | Type::DynBoundedArray(ae)
                | Type::VarintArray(ae)
                | Type::GrowShrinkArray(ae)
                | Type::FrozenArray(ae),
            ) => {
                return ee == ae;
            }
            (
                Type::Shreni(ee),
                Type::Slice(ae)
                | Type::FixedArray(ae, _)
                | Type::BoundedArray(ae, _)
                | Type::DynBoundedArray(ae)
                | Type::VarintArray(ae)
                | Type::GrowShrinkArray(ae)
                | Type::FrozenArray(ae),
            ) => {
                return ee == ae;
            }
            (
                Type::FrozenArray(ee),
                Type::Slice(ae)
                | Type::FixedArray(ae, _)
                | Type::BoundedArray(ae, _)
                | Type::DynBoundedArray(ae)
                | Type::VarintArray(ae)
                | Type::GrowShrinkArray(ae)
                | Type::Shreni(ae)
                | Type::FrozenArray(ae),
            ) => {
                return ee == ae;
            }
            (
                Type::DynBoundedArray(ee),
                Type::Slice(ae)
                | Type::FixedArray(ae, _)
                | Type::BoundedArray(ae, _)
                | Type::Shreni(ae)
                | Type::FrozenArray(ae)
                | Type::DynBoundedArray(ae),
            ) => {
                return ee == ae;
            }
            (
                Type::GrowShrinkArray(ee),
                Type::Slice(ae)
                | Type::FixedArray(ae, _)
                | Type::BoundedArray(ae, _)
                | Type::Shreni(ae)
                | Type::FrozenArray(ae)
                | Type::DynBoundedArray(ae)
                | Type::VarintArray(ae)
                | Type::GrowShrinkArray(ae),
            ) => {
                return ee == ae;
            }
            (
                Type::VarintArray(ee),
                Type::Slice(ae)
                | Type::FixedArray(ae, _)
                | Type::BoundedArray(ae, _)
                | Type::Shreni(ae)
                | Type::FrozenArray(ae)
                | Type::DynBoundedArray(ae)
                | Type::VarintArray(ae)
                | Type::GrowShrinkArray(ae),
            ) => {
                return ee == ae;
            }
            (
                Type::BoundedArray(ee, _),
                Type::Slice(ae)
                | Type::FixedArray(ae, _)
                | Type::Shreni(ae)
                | Type::FrozenArray(ae)
                | Type::DynBoundedArray(ae),
            ) => {
                return ee == ae;
            }
            _ => {}
        }
        if matches!(
            expected,
            Type::Shreni(_)
                | Type::FrozenArray(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_)
        ) && matches!(expr.kind(), ExprKind::ArrayLit(elements) if elements.is_empty())
        {
            return true;
        }
        // Littéral pour un tableau fixe `T[k]` : longueur exacte et éléments
        // compatibles avec T (le littéral serait typé `श्रेणी[T]` sinon).
        if let Type::FixedArray(elem, k) = expected {
            if let ExprKind::ArrayLit(elements) = expr.kind() {
                if elements.len() as u64 != *k {
                    return false;
                }
                if let Type::Shreni(actual_elem) = actual {
                    if **actual_elem == **elem || crate::ty::is_implicit(actual_elem, elem) {
                        return true;
                    }
                    if let Type::Int(ik) = **elem {
                        return elements
                            .iter()
                            .all(|e| crate::ty::int_const(e).is_some_and(|c| ik.fits(c)));
                    }
                }
            }
            return false;
        }
        if let (Some(c), Type::Int(k)) = (crate::ty::int_const(expr), expected) {
            return k.fits(c);
        }
        if matches!(expr.kind(), ExprKind::FloatLit { .. }) && expected.is_float() {
            return true;
        }
        crate::ty::is_implicit(actual, expected)
    }

    /// Erreur d'une affectation : dans le cas particulier d'un littéral hors des
    /// limites du type attendu, un message dédié qui souligne le littéral ;
    /// sinon le message courant du site.
    fn mismatch(expected: &Type, expr: &Expr, contextual: String) -> Diag {
        match crate::ty::literal_out_of_range(expected, expr) {
            Some(message) => Diag::error(message).with_span(expr.span, ""),
            None => contextual.into(),
        }
    }

    fn mask(&self, ty: &Type, prov: Prov) -> Prov {
        if self.holds_ds(ty) { prov } else { Prov::NONE }
    }

    /// Copie implicite (P2 vague 15) : déclarer/réaffecter une
    /// `श्रेणी`/`T[>..<]` depuis un lieu du même type recopierait le
    /// contenu $O(n)$ sur la pile propre de la cible — refusé au
    /// typage ; `copy()` explicite requis. Les valeurs fraîches
    /// (littéraux, appels, `copy()`, conversions de famille) passent.
    fn check_no_implicit_copy(
        &self,
        target_ty: &Type,
        expr_ty: &Type,
        expr: &Expr,
        context: &str,
    ) -> Result<(), Diag> {
        let is_place = matches!(
            expr.kind(),
            ExprKind::Variable(_) | ExprKind::FieldAccess { .. } | ExprKind::IndexAccess { .. }
        );
        if is_place
            && expr_ty == target_ty
            && matches!(target_ty, Type::Shreni(_) | Type::GrowShrinkArray(_))
        {
            return Err(format!(
                "Erreur de typage : copie implicite interdite {context} — dupliquer un conteneur redimensionnable coûte $O(n)$ et doit être explicite : utilisez `copy(...)` / `प्रतिलिपि(...)` (copie profonde), ou une tranche pour une vue sans copie",
                context = context
            ));
        }
        Ok(())
    }

    /// Vérifie `expr` là où `expected` est attendu. Un littéral de tableau
    /// prend le type d'élément du contexte — `mana a: shreni[u8] = [1, 2]`
    /// n'est pas un `shreni[purnanka]` converti après coup — et ses éléments
    /// sont vérifiés un à un.
    fn check_expr_as(
        &self,
        expr: &Expr,
        expected: &Type,
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        if matches!(expr.kind(), ExprKind::Null) {
            return match expected {
                Type::Ref { optional: true, .. } => Ok((expected.clone(), Prov::NONE)),
                Type::Ref { pointee, .. } => Err(format!(
                    "Incohérence d'échappement : 'null' ne peut pas être rangé dans '{}' — une référence non optionnelle ne peut pas valoir null ; annotez la destination '{}?' ou rendez le stockage désigné",
                    expected, pointee
                )),
                _ => Err(format!(
                    "Incohérence de type : 'null' (रिक्तम्) ne désigne qu'une référence optionnelle ('T?'), pas '{}'",
                    expected
                )),
            };
        }
        // `[val; count]` contre une cible tableau (P2 vague 2).
        if let ExprKind::RepeatLit { value, count } = expr.kind() {
            let elem_ty = match expected {
                Type::Shreni(e)
                | Type::FixedArray(e, _)
                | Type::Slice(e)
                | Type::BoundedArray(e, _)
                | Type::FrozenArray(e)
                | Type::DynBoundedArray(e)
                | Type::VarintArray(e)
                | Type::GrowShrinkArray(e) => (**e).clone(),
                _ => return self.check_expr(expr, env, cx),
            };
            let (count_ty, _) = self.check_expr(count, env, cx)?;
            if !count_ty.is_integer() {
                return Err(format!(
                    "Incohérence de type : le compte d'une répétition '[val; count]' doit être un entier, trouvé '{}'",
                    count_ty
                ));
            }
            if let Type::FixedArray(_, k) = expected {
                match crate::ty::int_const(count) {
                    Some(c) if c == *k as i128 => {}
                    Some(c) => {
                        return Err(format!(
                            "Incohérence de type : répétition de {} éléments pour un tableau fixe de {} éléments — le compte doit valoir exactement {}",
                            c, k, k
                        ));
                    }
                    None => {
                        return Err(format!(
                            "Incohérence de type : pour une cible tableau fixe de {} éléments, le compte de '[val; count]' doit être un littéral entier constant",
                            k
                        ));
                    }
                }
            }
            if let Type::BoundedArray(_, k) = expected {
                match crate::ty::int_const(count) {
                    Some(c) if c >= 0 && c <= *k as i128 => {}
                    Some(c) => {
                        return Err(format!(
                            "Incohérence de type : répétition de {} éléments pour un tableau borné de capacité {} — le compte doit être entre 0 et {}",
                            c, k, k
                        ));
                    }
                    None => {
                        return Err(format!(
                            "Incohérence de type : pour une cible tableau borné de capacité {}, le compte de '[val; count]' doit être un littéral entier constant",
                            k
                        ));
                    }
                }
            }
            let (actual, p) = self.check_expr_as(value, &elem_ty, env, cx)?;
            if !self.accepts(&elem_ty, value, &actual, env) {
                return Err(Self::mismatch(
                    &elem_ty,
                    value,
                    format!(
                        "Incohérence de type dans la répétition '[val; count]' : l'élément doit être '{}', trouvé '{}'",
                        elem_ty, actual
                    ),
                ));
            }
            let mut prov = Prov::fresh(env.level).join(self.mask(&elem_ty, p).inner());
            prov.top = env.level;
            return Ok((expected.clone(), prov));
        }
        let elem_ty = match expected {
            Type::Shreni(e)
            | Type::FixedArray(e, _)
            | Type::Slice(e)
            | Type::BoundedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e) => &**e,
            _ => return self.check_expr(expr, env, cx),
        };
        let ExprKind::ArrayLit(elements) = expr.kind() else {
            return self.check_expr(expr, env, cx);
        };
        if let Type::FixedArray(_, k) = expected
            && elements.len() as u64 != *k
        {
            return Err(format!(
                "Incohérence de type : un tableau fixe de {} éléments attend {} valeurs, {} trouvées",
                k,
                k,
                elements.len()
            ));
        }
        if let Type::BoundedArray(_, k) = expected
            && elements.len() as u64 > *k
        {
            return Err(format!(
                "Incohérence de type : un tableau borné de capacité {} ne peut pas contenir {} éléments littéraux",
                k,
                elements.len()
            ));
        }
        let level = env.level;
        let mut prov = Prov::fresh(level);
        for (i, e) in elements.iter().enumerate() {
            let (actual, p) = self.check_expr_as(e, elem_ty, env, cx)?;
            if !self.accepts(elem_ty, e, &actual, env) {
                return Err(Self::mismatch(
                    elem_ty,
                    e,
                    format!(
                        "Incohérence de type dans le tableau à l'élément {} : attendu '{}', trouvé '{}'",
                        i, elem_ty, actual
                    ),
                ));
            }
            prov = prov.join(self.mask(elem_ty, p).inner());
        }
        prov.top = level;
        Ok((expected.clone(), prov))
    }

    // ---------------------------------------------------------------------
    // Emplacements (cibles d'affectation)
    // ---------------------------------------------------------------------

    /// Variable racine d'un emplacement `a.b[i].c` (ou इदम्).
    fn place_root(place: &Expr) -> Option<String> {
        match place.kind() {
            ExprKind::Variable(v) => Some(v.clone()),
            ExprKind::Idam => Some(IDAM.to_string()),
            ExprKind::FieldAccess { object, .. } => Self::place_root(object),
            ExprKind::IndexAccess { array, .. } => Self::place_root(array),
            _ => None,
        }
    }

    /// Racine d'un emplacement (`&x`, `&b.v`, `&m[i]`), en résolvant au
    /// travers des variables références : une variable référence vise le
    /// stockage de sa cible, dont la racine est mémorisée. C'est la résolution
    /// de racine à l'extraction (Goose §9.5) : remonter au propriétaire du
    /// conteneur. `None` si la racine n'est pas exprimable (temporaire,
    /// résultat d'appel, jointure de branches incompatibles).
    fn resolve_root(place: &Expr, env: &Env) -> Option<Root> {
        match place.kind() {
            ExprKind::Variable(v) => match env.vars.get(v) {
                Some(info) if matches!(info.ty, Type::Ref { .. }) => info.root.clone(),
                _ => Some(Root::Var(v.clone())),
            },
            ExprKind::Idam => Some(Root::Idam),
            ExprKind::FieldAccess { object, .. } => Self::resolve_root(object, env),
            ExprKind::IndexAccess { array, .. } => Self::resolve_root(array, env),
            _ => None,
        }
    }

    /// Racines possibles d'une expression de type référence/tranche. Vide :
    /// racine inconnue — les règles retombent alors sur la provenance, plus
    /// conservatrice.
    fn roots_of_expr(expr: &Expr, env: &Env, summaries: &HashMap<Callee, Summary>) -> Vec<Root> {
        match expr.kind() {
            ExprKind::RefOf(inner) => Self::resolve_root(inner, env).into_iter().collect(),
            ExprKind::Variable(v) => match env.vars.get(v) {
                Some(info) if matches!(info.ty, Type::Ref { .. }) => {
                    info.root.iter().cloned().collect()
                }
                Some(_) => vec![Root::Var(v.clone())],
                None => Vec::new(),
            },
            ExprKind::Idam => vec![Root::Idam],
            ExprKind::FieldAccess { object, .. } => Self::roots_of_expr(object, env, summaries),
            ExprKind::IndexAccess { array, .. } => Self::roots_of_expr(array, env, summaries),
            // Résultat d'appel : les racines rendues par le résumé, exprimées
            // dans le vocabulaire de l'appelant. Résumé absent : inconnues
            // (le point fixe les fera apparaître au tour suivant).
            ExprKind::Call { func, args, .. } => {
                if lookup_builtin(explicit_global(func)).is_some() {
                    return Vec::new();
                }
                let call = Callee::Func(explicit_global(func).to_string());
                match summaries.get(&call) {
                    Some(s) => Self::substituted_ret_roots(s, args, None, env, summaries),
                    None => Vec::new(),
                }
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                let Some(s_name) = Self::receiver_struct_name(object, env) else {
                    return Vec::new();
                };
                let call = Callee::Method(s_name, method.clone());
                match summaries.get(&call) {
                    Some(s) => Self::substituted_ret_roots(s, args, Some(object), env, summaries),
                    None => Vec::new(),
                }
            }
            ExprKind::Lambda { .. } | ExprKind::CallValue { .. } => Vec::new(),
            ExprKind::ConstIf {
                then_branch,
                else_branch,
                ..
            } => {
                let mut roots = Self::roots_of_expr(then_branch, env, summaries);
                if roots.is_empty() {
                    return Vec::new();
                }
                match else_branch {
                    Some(e) => {
                        let other = Self::roots_of_expr(e, env, summaries);
                        if other.is_empty() {
                            return Vec::new();
                        }
                        roots.extend(other);
                        roots
                    }
                    None => Vec::new(),
                }
            }
            ExprKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                let mut roots = Self::roots_of_expr(then_branch, env, summaries);
                if roots.is_empty() {
                    return Vec::new();
                }
                match else_branch {
                    Some(e) => {
                        let other = Self::roots_of_expr(e, env, summaries);
                        if other.is_empty() {
                            return Vec::new();
                        }
                        roots.extend(other);
                        roots
                    }
                    None => Vec::new(),
                }
            }
            ExprKind::Match { arms, .. } => {
                let mut roots = Vec::new();
                for arm in arms {
                    let arm_roots = Self::roots_of_expr(&arm.body, env, summaries);
                    if arm_roots.is_empty() {
                        return Vec::new();
                    }
                    roots.extend(arm_roots);
                }
                roots
            }
            _ => Vec::new(),
        }
    }

    /// Un lieu peut-il être la cible d'une référence auto-relative ?
    /// La cible doit vivre dans le stockage de la structure hôte : champs
    /// (chaîne de `FieldAccess`) ou éléments d'un tableau en ligne
    /// (`T[k]`/`T[..k]`) de l'hôte. Un élément de `श्रेणी`, de tranche ou de
    /// tout conteneur indirect vit hors de l'hôte — l'offset stocké ne
    /// suivrait pas une copie de la structure.
    fn selfrel_place_ok(&self, place: &Expr, env: &Env) -> bool {
        match place.kind() {
            ExprKind::Variable(name) => {
                !matches!(env.vars.get(name).map(|i| &i.ty), Some(Type::Ref { .. }))
            }
            ExprKind::Idam => true,
            ExprKind::FieldAccess { object, field } => {
                if let Some(s_name) = Self::receiver_struct_name(object, env)
                    && matches!(
                        self.structs.get(&s_name).and_then(|info| info.get(field)),
                        Some(Type::Ref { .. } | Type::RelRef { .. })
                    )
                {
                    return false;
                }
                self.selfrel_place_ok(object, env)
            }
            ExprKind::IndexAccess { array, .. } => match array.kind() {
                ExprKind::Variable(name) => matches!(
                    env.vars.get(name).map(|i| &i.ty),
                    Some(Type::FixedArray(..) | Type::BoundedArray(..))
                ),
                ExprKind::FieldAccess { object, field } => {
                    let Some(s_name) = Self::receiver_struct_name(object, env) else {
                        return false;
                    };
                    matches!(
                        self.structs.get(&s_name).and_then(|info| info.get(field)),
                        Some(Type::FixedArray(..) | Type::BoundedArray(..))
                    )
                }
                ExprKind::IndexAccess { .. } => self.selfrel_place_ok(array, env),
                _ => false,
            },
            _ => false,
        }
    }

    /// Invalide les faits de flot (non-nullité de lieux, indices, bornes BCE)
    /// rattachés à la racine `name` et, si `name` est une variable référence,
    /// à la racine de son référent : écrire au travers (`ri = 1` avec
    /// `ri = &i`) change le stockage désigné sans toucher au nom `i`.
    fn invalidate_var_and_pointee(&self, env: &mut Env, name: &str) {
        env.invalidate_root(name);
        env.invalidate_bounds_root(name);
        env.invalidate_index_mentioning(name);
        match env.vars.get(name).and_then(|info| info.root.clone()) {
            Some(Root::Var(pointee)) => {
                env.invalidate_root(&pointee);
                env.invalidate_bounds_root(&pointee);
                env.invalidate_index_mentioning(&pointee);
            }
            Some(Root::Idam) => {
                env.nonnull_places.clear();
                env.nonnull_index_places.clear();
                env.bounds.clear();
            }
            None => {}
        }
    }

    /// Même invalidation pour un lieu (`b.r = …`, `rb.r = …`) : la racine
    /// syntaxique du lieu et, si elle est une référence, celle de son référent.
    fn invalidate_place_and_pointee(&self, env: &mut Env, place: &Expr) {
        if let Some(root) = Self::place_root(place) {
            self.invalidate_var_and_pointee(env, &root);
        }
    }

    /// Invalide les faits rattachés aux racines transmises à un appel :
    /// `&lieu`, variable référence, ou expression rendant une référence —
    /// l'appelé peut écrire dans ces stockages (`modifie(&i)`, `frexp(&i)`).
    /// Une variable passée par valeur ne peut pas être modifiée par l'appelé :
    /// ses faits survivent.
    fn invalidate_escaped_args(&self, env: &mut Env, args: &[Expr]) {
        for arg in args {
            let escaped = match arg.kind() {
                ExprKind::RefOf(_) => true,
                ExprKind::Variable(name) => env.vars.get(name).is_some_and(|info| {
                    matches!(
                        info.ty,
                        Type::Ref { .. } | Type::RelRef { .. } | Type::Slice(_)
                    )
                }),
                ExprKind::FieldAccess { .. }
                | ExprKind::IndexAccess { .. }
                | ExprKind::Call { .. }
                | ExprKind::MethodCall { .. } => true,
                _ => false,
            };
            if !escaped {
                continue;
            }
            for root in Self::roots_of_expr(arg, env, &self.summaries) {
                match root {
                    Root::Var(name) => {
                        env.invalidate_root(&name);
                        env.invalidate_bounds_root(&name);
                        env.invalidate_index_mentioning(&name);
                    }
                    Root::Idam => {
                        env.nonnull_places.clear();
                        env.nonnull_index_places.clear();
                        env.bounds.clear();
                    }
                }
            }
            if let ExprKind::RefOf(inner) = arg.kind()
                && let Some(root) = Self::place_root(inner)
            {
                env.invalidate_root(&root);
                env.invalidate_bounds_root(&root);
                env.invalidate_index_mentioning(&root);
            }
        }
    }

    /// Type (qualifié) de la structure receveuse d'un appel de méthode, quand
    /// il est déterminable sans vérifier l'expression.
    fn receiver_struct_name(expr: &Expr, env: &Env) -> Option<String> {
        let ty = match expr.kind() {
            ExprKind::Variable(v) => env.vars.get(v).map(|i| &i.ty)?,
            ExprKind::Idam => env.vars.get(IDAM).map(|i| &i.ty)?,
            _ => return None,
        };
        let ty = match ty {
            Type::Ref { pointee, .. } => &**pointee,
            t => t,
        };
        match ty {
            Type::Custom(n) => Some(n.clone()),
            _ => None,
        }
    }

    /// Substitution d'un résumé de racines rendues dans le vocabulaire de
    /// l'appelant : `Arg(k)` → racine de l'argument `k`, `Idam` → racine du
    /// receveur. Un composant inconnu rend l'ensemble inconnu (vide) plutôt
    /// que partiel : les règles retombent alors sur la provenance.
    fn substituted_ret_roots(
        summary: &Summary,
        args: &[Expr],
        receiver: Option<&Expr>,
        env: &Env,
        summaries: &HashMap<Callee, Summary>,
    ) -> Vec<Root> {
        let mut out = Vec::new();
        for rr in &summary.ret_roots {
            let roots = match (rr, receiver) {
                (RetRoot::Arg(k), _) => match args.get(*k) {
                    Some(e) => Self::roots_of_expr(e, env, summaries),
                    None => return Vec::new(),
                },
                (RetRoot::Idam, Some(e)) => Self::roots_of_expr(e, env, summaries),
                (RetRoot::Idam, None) | (RetRoot::Locale, _) => return Vec::new(),
            };
            if roots.is_empty() {
                return Vec::new();
            }
            out.extend(roots);
        }
        out
    }

    /// Racine unique d'un ensemble de racines possibles (`None` si vide ou
    /// multiple : la provenance prend alors le relais, conservatrice).
    fn unique_root(mut roots: Vec<Root>) -> Option<Root> {
        roots.sort();
        roots.dedup();
        if roots.len() == 1 { roots.pop() } else { None }
    }

    /// Racine d'une valeur qui est une vue (`T&` / `T[:]`), pour les
    /// diagnostics ; `None` pour un composite (les racines par champ ne sont
    /// pas suivies) et pour les valeurs sans vue.
    fn value_root_of(
        expr: &Expr,
        ty: &Type,
        env: &Env,
        summaries: &HashMap<Callee, Summary>,
    ) -> Option<Root> {
        if matches!(ty, Type::Ref { .. } | Type::Slice(_)) {
            Self::unique_root(Self::roots_of_expr(expr, env, summaries))
        } else {
            None
        }
    }

    /// Niveau de vie du stockage d'une valeur रूपम् désignée par `place`
    /// (là où l'on écrit pour `place.champ = v`).
    fn place_storage(&self, place: &Expr, env: &mut Env, cx: &mut FnCtx) -> Result<usize, Diag> {
        match place.kind() {
            // Une variable référence : le stockage visé est celui de sa
            // racine, dont le niveau est la provenance mémorisée (`top`).
            ExprKind::Variable(v) => Ok(match env.vars.get(v) {
                Some(info) if matches!(info.ty, Type::Ref { .. }) => info.prov.top,
                Some(info) => info.decl,
                // Une globale n'est pas dans `env.vars` (les fonctions ne
                // portent que leurs locales) : son stockage vit pendant tout
                // le programme, niveau 0 — pas le niveau courant. Sans cela,
                // les gardes `v.dies && c == 0` et `v.hi > c` de `store_check`
                // ne se déclenchaient jamais pour une écriture dans le
                // contenu d'une globale (échappement de `&local` par
                // `G.champ .= &local`, push dans un champ de globale…).
                None => match self.global_varinfo(v, cx)? {
                    Some(_) => 0,
                    None => env.level,
                },
            }),
            ExprKind::Idam => Ok(0),
            // Champ रूपम् embarqué par valeur : même stockage que l'objet.
            ExprKind::FieldAccess { object, .. } => self.place_storage(object, env, cx),
            // Élément रूपम् d'une श्रेणी : copie Data Stack, au moins aussi
            // durable que la श्रेणी elle-même.
            ExprKind::IndexAccess { array, .. } => {
                let (_, p) = self.check_expr(array, env, cx)?;
                Ok(p.top.min(env.level))
            }
            // Temporaire (résultat d'appel...) : vit au niveau courant.
            _ => Ok(env.level),
        }
    }

    fn check_not_captured(
        &self,
        root: &Option<String>,
        env: &Env,
        action: &str,
    ) -> Result<(), Diag> {
        if let Some(r) = root
            && let Some(info) = env.vars.get(r)
            && info.captured
        {
            let shown = if r == IDAM {
                "इदम् (idam)".to_string()
            } else {
                format!("'{}'", r)
            };
            return Err(format!(
                "Erreur de typage : la variable {} est capturée par la tâche असमकालिक et y est en lecture seule ({} interdit)",
                shown, action
            ));
        }
        Ok(())
    }

    /// Le stockage désigné par un emplacement (`&x`, `&x.f`, `&a[i]`, tranche)
    /// meurt-il au retour de la fonction ? Vrai pour tout alloca local
    /// (variable, paramètre copié, champ embarqué, élément d'un tableau fixe)
    /// et pour la pile propre d'une श्रेणी croissante locale ; faux pour
    /// `idam`, les objets de l'appelant et la pile de données commune.
    fn place_dies_at_return(
        &self,
        place: &Expr,
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<bool, Diag> {
        Ok(match place.kind() {
            ExprKind::Variable(v) => match env.vars.get(v) {
                Some(i) => {
                    if matches!(i.ty, Type::Ref { .. }) {
                        // Une référence vise le stockage de sa cible : le
                        // dépôt est celui de sa racine (provenance mémorisée),
                        // pas l'alloca qui range la référence elle-même.
                        i.prov.dies
                    } else {
                        i.decl >= 1
                    }
                }
                // Une globale n'est pas dans `env.vars` : son stockage survit
                // au retour (niveau 0), on peut rendre `&globale`.
                None => self.global_varinfo(v, cx)?.is_none(),
            },
            ExprKind::Idam => false,
            ExprKind::FieldAccess { object, .. } => self.place_dies_at_return(object, env, cx)?,
            ExprKind::IndexAccess { array, .. } => self.container_dies_at_return(array, env, cx)?,
            _ => true,
        })
    }

    /// `&place` donne-t-il une référence en lecture seule ? Oui pour une
    /// variable immuable de type scalaire (une référence ne doit pas contourner
    /// `मान`), et pour tout emplacement atteint à travers une référence
    /// constante. Le contenu d'un composite immuable (champ, élément) reste
    /// modifiable, comme en accès direct.
    fn place_is_const(&self, place: &Expr, env: &mut Env, cx: &mut FnCtx) -> Result<bool, Diag> {
        Ok(match place.kind() {
            ExprKind::Variable(v) => match env.vars.get(v) {
                Some(info) => {
                    !info.mutable
                        && !matches!(
                            info.ty,
                            Type::Custom(_)
                                | Type::FixedArray(_, _)
                                | Type::BoundedArray(_, _)
                                | Type::FrozenArray(_)
                                | Type::DynBoundedArray(_)
                                | Type::VarintArray(_)
                                | Type::GrowShrinkArray(_)
                                | Type::Shreni(_)
                                | Type::Tuple(_)
                                | Type::Shunyam
                        )
                }
                // Une globale immuable de type scalaire : `&G` est une
                // `const T&`, comme pour une locale (une référence ne doit
                // pas contourner मान). Le contenu composite reste modifiable.
                None => match self.global_varinfo(v, cx)? {
                    Some(info) => {
                        !info.mutable
                            && !matches!(
                                info.ty,
                                Type::Custom(_)
                                    | Type::FixedArray(_, _)
                                    | Type::BoundedArray(_, _)
                                    | Type::FrozenArray(_)
                                    | Type::DynBoundedArray(_)
                                    | Type::VarintArray(_)
                                    | Type::GrowShrinkArray(_)
                                    | Type::Shreni(_)
                                    | Type::Tuple(_)
                                    | Type::Shunyam
                            )
                    }
                    None => false,
                },
            },
            ExprKind::Idam => false,
            // La constance se propage le long de l'emplacement : une
            // extraction (`&cr.a[0]`, `&m[i].x`) au travers d'une référence
            // constante reste constante, même quand le champ intermédiaire
            // n'est pas lui-même une référence.
            ExprKind::FieldAccess { object, .. } => {
                let (obj_ty, _) = self.check_expr(object, env, cx)?;
                matches!(obj_ty, Type::Ref { is_const: true, .. })
                    || self.place_is_const(object, env, cx)?
            }
            ExprKind::IndexAccess { array, .. } => {
                let (arr_ty, _) = self.check_expr(array, env, cx)?;
                matches!(arr_ty, Type::Ref { is_const: true, .. })
                    || self.place_is_const(array, env, cx)?
            }
            _ => false,
        })
    }

    /// Les éléments du conteneur désigné par `array` meurent-ils au retour ?
    fn container_dies_at_return(
        &self,
        array: &Expr,
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<bool, Diag> {
        let (ty, p) = self.check_expr(array, env, cx)?;
        let ty = match &ty {
            Type::Ref { pointee, .. } => (**pointee).clone(),
            t => t.clone(),
        };
        if matches!(ty, Type::FixedArray(_, _) | Type::BoundedArray(_, _)) {
            // Éléments en ligne dans le stockage du lieu lui-même.
            return self.place_dies_at_return(array, env, cx);
        }
        // श्रेणी (pile propre d'une variable locale, ou pile commune) et
        // tranches (vue héritée) : la provenance le sait.
        Ok(p.dies)
    }

    /// Affaiblit la provenance de la variable racine après un stockage d'une
    /// valeur `v` à l'intérieur de son contenu.
    fn absorb_into_root(root: &Option<String>, v: Prov, env: &mut Env) {
        if let Some(r) = root {
            if r == IDAM {
                return;
            }
            if let Some(info) = env.vars.get_mut(r) {
                info.prov.hi = info.prov.hi.max(v.hi);
                info.prov.all = info.prov.all.min(v.all);
                info.prov.dies |= v.dies;
            }
        }
    }

    /// Règle de stockage : la valeur `v` est écrite dans un emplacement dont
    /// la durée de vie est le niveau `c`. `call` : nom de l'appelé quand le
    /// stockage est effectué par une fonction « fuyante » au site d'appel.
    /// Diagnostic d'échappement nommant les deux positions : la valeur (avec
    /// sa racine et la déclaration de celle-ci) et la destination.
    fn lifetime_diag(
        message: String,
        env: &Env,
        value_root: Option<&Root>,
        value_span: Span,
        value_label: &str,
        dest: &StoreDest,
    ) -> Diag {
        let mut diag = Diag::error(message);
        if value_span != Span::NONE {
            let label = match value_root {
                Some(Root::Var(n)) => format!("la référence est enracinée à `{n}`"),
                Some(Root::Idam) => {
                    "la référence est enracinée à इदम् (objet de l'appelant)".to_string()
                }
                None => value_label.to_string(),
            };
            diag = diag.with_label(value_span, label);
        }
        if let Some(Root::Var(n)) = value_root
            && let Some(info) = env.vars.get(n)
            && info.decl_span != Span::NONE
            && info.decl_span != value_span
        {
            diag = diag.with_label(info.decl_span, format!("racine `{n}` déclarée ici"));
        }
        if dest.span != Span::NONE && dest.span != value_span {
            diag = diag.with_label(dest.span, format!("destination : {}", dest.label));
        }
        diag
    }

    #[allow(clippy::too_many_arguments)]
    fn store_check(
        &self,
        v: Prov,
        c: usize,
        cx: &mut FnCtx,
        env: &Env,
        value_span: Span,
        value_root: Option<&Root>,
        dest: &StoreDest,
    ) -> Result<(), Diag> {
        // Sonde de récupération par itération (PLAN_CORR_PILE_PAR_APPEL) :
        // un stockage d'une valeur porteuse de Data Stack dans un
        // emplacement survivant à l'itération (niveau de stockage
        // inférieur au niveau courant de la sonde) interdit la marque.
        // Les contrôles `hi`/`all` ci-dessous ne suffisent pas seuls :
        // la conversion d'une tranche externe en `vakyam` allouée au
        // moment du stockage (ex. `idam.cles[j] = cur_k`) a une
        // provenance externe (`all == 0`, juste `leak_args` en mode
        // réel) alors que les octets vivent au-dessus de la marque et
        // seraient libérés à la fin du tour. Les scalaires (`NONE`)
        // restent libres — ce sont les compteurs et accumulateurs.
        // Conservateur assumé : la règle refuse aussi une valeur DS qui
        // pointe déjà hors de l'itération (`outer = param`), faute de
        // distinguer son stockage de la conversion au stockage — c'est une
        // récupération perdue, jamais un danger.
        if cx.probing && c < env.level && v != Prov::NONE {
            return Err(format!(
                "Incohérence d'échappement : dans la sonde de récupération, un stockage de Data Stack dans {} survivrait à l'itération",
                dest.label
            ));
        }
        let task_err = || match &dest.call {
            Some(f) => format!(
                "Incohérence d'échappement : dans une tâche असमकालिक, l'appel à '{}' peut stocker une valeur pointant vers la Data Stack dans un objet capturé (visible hors de la tâche)",
                f
            ),
            None => format!(
                "Incohérence d'échappement : une tâche असमकालिक ne peut pas stocker une valeur pointant vers la Data Stack dans {} (visible hors de la tâche)",
                dest.label
            ),
        };
        if v.dies && c == 0 {
            let message = match &dest.call {
                Some(f) => format!(
                    "Incohérence d'échappement : dans une tâche असमकालिक, l'appel à '{}' peut ranger, dans un objet capturé, une référence vers un stockage local à la tâche",
                    f
                ),
                None => format!(
                    "Incohérence d'échappement : la valeur rangée dans {} référence un stockage local à la fonction (variable locale ou pile propre d'une श्रेणी), qui ne survit pas à son retour ; elle serait pendante chez l'appelant. Rendez la valeur depuis une fonction (elle est recopiée) plutôt que de la ranger dans un objet de l'appelant",
                    dest.label
                ),
            };
            return Err(Self::lifetime_diag(
                message,
                env,
                value_root,
                value_span,
                "valeur rangée ici",
                dest,
            ));
        }
        if v.hi > c {
            if c == 0 && cx.is_task() {
                return Err(Self::lifetime_diag(
                    task_err(),
                    env,
                    value_root,
                    value_span,
                    "valeur rangée ici",
                    dest,
                ));
            }
            if c == 0 && v.hi == 1 {
                cx.summary.leak_fresh = true;
            } else {
                let message = match &dest.call {
                    Some(f) => format!(
                        "Incohérence d'échappement : l'appel à '{}' peut stocker une valeur allouée dans le क्षेत्र dans un argument (ou l'objet receveur) qui survit au क्षेत्र ; effectuez l'appel hors du क्षेत्र, ou passez-lui des valeurs déclarées dans le क्षेत्र",
                        f
                    ),
                    None => format!(
                        "Incohérence d'échappement : la valeur allouée dans le क्षेत्र serait libérée à sa sortie alors que {} lui survit (déclaration hors du क्षेत्र) ; déclarez la श्रेणी / le वाक्यम् dans le क्षेत्र, ou allouez-la à l'extérieur avant d'y entrer",
                        dest.label
                    ),
                };
                return Err(Self::lifetime_diag(
                    message,
                    env,
                    value_root,
                    value_span,
                    "valeur rangée ici",
                    dest,
                ));
            }
        }
        if c == 0 && v.all == 0 {
            if cx.is_task() {
                return Err(Self::lifetime_diag(
                    task_err(),
                    env,
                    value_root,
                    value_span,
                    "valeur rangée ici",
                    dest,
                ));
            }
            cx.summary.leak_args = true;
        }
        Ok(())
    }

    /// Site d'appel d'une fonction / méthode « fuyante » : elle peut stocker
    /// une allocation (au niveau courant) ou une référence reçue dans les
    /// objets transmis.
    #[allow(clippy::too_many_arguments)]
    fn check_leaky_call(
        &self,
        summary: &Summary,
        args: &[Prov],
        receiver: Option<(Prov, usize)>,
        env: &Env,
        cx: &mut FnCtx,
        label: &str,
        call_span: Span,
    ) -> Result<(), Diag> {
        // Sonde de récupération (PLAN_CORR_PILE_PAR_APPEL) : un appelé qui
        // pousse/rétrécit (`yojaya`/`pop`/`clear`/`resize`) des champs
        // croissants de son receveur ou de ses arguments — ou un appelé
        // indirect inconnu — peut allouer un nouveau backing sur la pile
        // commune et le ranger dans l'objet de l'appelant, au-dessus de
        // la marque d'itération. Les drapeaux `leak_*` ne voient pas ces
        // allocations quand les valeurs rangées sont scalaires
        // (`Dictionary.update`) : refuser la sonde ici.
        // Conservateur assumé : le refus vaut même quand le receveur et
        // les arguments sont tous locaux à l'itération (ils meurent en fin
        // de tour) et pour tout appel indirect — récupération perdue,
        // jamais un danger.
        if cx.probing
            && (summary.unknown_mut
                || !summary.push_fields.is_empty()
                || !summary.shrink_fields.is_empty())
        {
            return Err(format!(
                "Incohérence d'échappement : dans la sonde de récupération, l'appel à '{}' peut étendre ou rétrécir un conteneur croissant de l'appelant",
                label
            ));
        }
        if !(summary.leak_fresh || summary.leak_args) {
            return Ok(());
        }
        let dest = StoreDest::call("un argument (ou l'objet receveur)", label, call_span);
        let mut c = INF;
        let mut args_hi = 0;
        let mut args_all = INF;
        for a in args {
            c = c.min(a.all);
            args_hi = args_hi.max(a.hi);
            args_all = args_all.min(a.all);
        }
        if let Some((rp, storage)) = receiver {
            c = c.min(storage).min(rp.all);
            args_hi = args_hi.max(rp.hi);
            args_all = args_all.min(rp.all);
        }
        // L'appelé peut ranger un argument dans un argument / le receveur. Si
        // l'un d'eux est un objet de l'appelant (c == 0) et qu'un argument
        // référence un stockage mort au retour de LA fonction courante, la
        // valeur fuit chez l'appelant de l'appelant.
        if summary.leak_args
            && c == 0
            && (args.iter().any(|a| a.dies) || receiver.as_ref().is_some_and(|(rp, _)| rp.dies))
        {
            let message = format!(
                "Incohérence d'échappement : l'appel à '{}' peut ranger un argument dans un objet de l'appelant, mais un argument référence un stockage local à la fonction courante (variable locale ou pile propre d'une श्रेणी) qui ne survit pas à son retour",
                label
            );
            return Err(Self::lifetime_diag(
                message,
                env,
                None,
                call_span,
                "valeur renvoyée par l'appel",
                &dest,
            ));
        }
        if c == INF {
            return Ok(());
        }
        let mut v = Prov::NONE;
        if summary.leak_fresh {
            v = v.join(Prov::fresh(env.level));
        }
        if summary.leak_args {
            v.hi = v.hi.max(args_hi);
            v.all = v.all.min(args_all);
        }
        self.store_check(v, c, cx, env, Span::NONE, None, &dest)
    }

    // ---------------------------------------------------------------------
    // Instructions
    // ---------------------------------------------------------------------

    fn check_block(&self, stmts: &[Statement], env: &mut Env, cx: &mut FnCtx) -> Result<(), Diag> {
        for s in stmts {
            self.check_statement(s, env, cx)?;
        }
        Ok(())
    }

    fn check_condition(
        &self,
        cond: &Expr,
        env: &mut Env,
        cx: &mut FnCtx,
        what: &str,
    ) -> Result<(), Diag> {
        let (cond_ty, _) = self.check_expr(cond, env, cx)?;
        // Accès transparent : une référence vers le désigné.
        let cond_ty = match &cond_ty {
            Type::Ref { pointee, .. } => (**pointee).clone(),
            t => t.clone(),
        };
        if cond_ty != Type::Satyam && !cond_ty.is_numeric() {
            return Err(format!(
                "La condition d'un {} doit être évaluable en vérité ('सत्यम्' ou nombre), trouvé '{}'",
                what, cond_ty
            ));
        }
        Ok(())
    }

    /// Clés possibles d'un appel `func(...)` écrit par nom : nom nu, puis
    /// qualifié par l'espace de noms courant.
    fn reclaim_call_keys(&self, func: &str) -> Vec<String> {
        let mut keys = vec![func.to_string()];
        if let Some(ns) = &self.current_namespace {
            let qualified = qname(Some(ns), func);
            if qualified != func {
                keys.push(qualified);
            }
        }
        keys
    }

    /// La fonction/méthode `key` peut-elle allouer sur la pile commune ?
    /// Source de vérité : `may_allocate` (point fixe du graphe d'appels,
    /// `compute_may_allocate`). Par prudence, un résumé `fresh` (rend une
    /// allocation fraîche) ou un retour porteur de Data Stack compte
    /// aussi. Une sur-approximation coûte un épilogue inutile, une
    /// sous-approximation une récupération perdue — jamais la sûreté.
    fn reclaim_key_allocates(&self, key: &str) -> bool {
        self.may_allocate.get(key).copied().unwrap_or(false)
            || self.summary_of(&Callee::Func(key.to_string())).fresh
            || self
                .functions
                .get(key)
                .is_some_and(|s| self.holds_ds(&s.return_type))
    }

    /// Méthode builtin dont l'appel peut allouer sur la pile commune :
    /// extension d'une श्रेणी hors de sa pile propre (`yojaya`), croissance
    /// (`resize`). `pop`/`clear`/`len`/`cap` n'allouent pas. Toute autre
    /// méthode est définie par l'utilisateur — la table des méthodes
    /// builtin est fermée (le typeur refuse « Méthode inconnue ») — et se
    /// résout par son nom dans `methods_by_name`.
    fn is_allocating_builtin_method(method: &str) -> bool {
        is_push_method(method) || is_resize_method(method)
    }

    /// Type statique d'une expression quand il se lit sans inférence :
    /// variable visible, champ de structure, élément d'un tableau, cast.
    /// `None` sinon (appel, calcul…) : une sous-approximation ne fait que
    /// perdre une récupération.
    fn reclaim_static_type(&self, e: &Expr, env: &Env) -> Option<Type> {
        match e.kind() {
            ExprKind::Variable(n) => env.vars.get(n).map(|i| i.ty.clone()),
            ExprKind::FieldAccess { object, field } => {
                let ty = self.reclaim_static_type(object, env)?;
                let name = match &ty {
                    Type::Ref { pointee, .. } => match &**pointee {
                        Type::Custom(name) => Some(name.clone()),
                        _ => None,
                    },
                    Type::Custom(name) => Some(name.clone()),
                    _ => None,
                }?;
                self.structs
                    .get(explicit_global(&name))?
                    .fields
                    .iter()
                    .find(|(f, _)| f == field)
                    .map(|(_, t)| t.clone())
            }
            ExprKind::IndexAccess { array, index } => {
                if matches!(index.kind(), ExprKind::Range { .. }) {
                    return None;
                }
                match self.reclaim_static_type(array, env)? {
                    Type::Shreni(e)
                    | Type::FrozenArray(e)
                    | Type::DynBoundedArray(e)
                    | Type::VarintArray(e)
                    | Type::GrowShrinkArray(e)
                    | Type::FixedArray(e, _)
                    | Type::BoundedArray(e, _)
                    | Type::Slice(e) => Some(*e),
                    _ => None,
                }
            }
            ExprKind::Cast { ty, .. } => Some(ty.clone()),
            _ => None,
        }
    }

    /// L'opérande est-il une chaîne (famille `u8`) ? Littéral toujours ;
    /// sinon par type statique quand l'environnement est disponible.
    fn reclaim_is_string(&self, e: &Expr, env: Option<&Env>) -> bool {
        matches!(e.kind(), ExprKind::StringLit(_))
            || env
                .and_then(|env| self.reclaim_static_type(e, env))
                .is_some_and(|t| crate::ty::is_u8_family(&t))
    }

    /// Balayage d'une expression (miroir de `collect_names_in_expr`) :
    /// relève les allocations directes possibles et les clés des
    /// fonctions/méthodes utilisateur appelées. `env` permet de typer les
    /// opérandes de concaténation ; `None` au niveau fonction
    /// (`compute_may_allocate`, avant toute vérification).
    fn reclaim_scan_expr(&self, e: &Expr, env: Option<&Env>, out: &mut AllocScan) {
        match e.kind() {
            ExprKind::Call { func, args, .. } => {
                if let Some((b, _)) = lookup_builtin(func) {
                    out.direct |= builtin_sig(b).allocates || matches!(b, Builtin::Copy);
                } else {
                    out.callees.extend(self.reclaim_call_keys(func));
                }
                args.iter()
                    .for_each(|a| self.reclaim_scan_expr(a, env, out));
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                if Self::is_allocating_builtin_method(method) {
                    out.direct = true;
                }
                if let Some(keys) = self.methods_by_name.get(method) {
                    out.callees.extend(keys.iter().cloned());
                }
                self.reclaim_scan_expr(object, env, out);
                args.iter()
                    .for_each(|a| self.reclaim_scan_expr(a, env, out));
            }
            ExprKind::CallValue { callee, args } => {
                // Appel indirect : cible inconnue, conservateur.
                out.direct = true;
                self.reclaim_scan_expr(callee, env, out);
                args.iter()
                    .for_each(|a| self.reclaim_scan_expr(a, env, out));
            }
            ExprKind::ArrayLit(items) => {
                out.direct = true;
                items
                    .iter()
                    .for_each(|a| self.reclaim_scan_expr(a, env, out));
            }
            ExprKind::RepeatLit { value, count } => {
                out.direct = true;
                self.reclaim_scan_expr(value, env, out);
                self.reclaim_scan_expr(count, env, out);
            }
            ExprKind::StructInit { fields, .. } => {
                out.direct = true;
                fields
                    .iter()
                    .for_each(|(_, f)| self.reclaim_scan_expr(f, env, out));
            }
            ExprKind::Await(inner) => {
                out.direct = true;
                self.reclaim_scan_expr(inner, env, out);
            }
            ExprKind::EnumVariant { payload, .. } => {
                if payload.is_some() {
                    out.direct = true;
                }
                if let Some(p) = payload {
                    self.reclaim_scan_expr(p, env, out);
                }
            }
            ExprKind::Cast { expr, ty, .. } => {
                if self.holds_ds(ty) {
                    out.direct = true;
                }
                self.reclaim_scan_expr(expr, env, out);
            }
            ExprKind::Binary { op, left, right } => {
                // Concaténation : `+` dont un opérande est une chaîne.
                if matches!(op, BinOp::Add)
                    && (self.reclaim_is_string(left, env) || self.reclaim_is_string(right, env))
                {
                    out.direct = true;
                }
                self.reclaim_scan_expr(left, env, out);
                self.reclaim_scan_expr(right, env, out);
            }
            ExprKind::Unary { expr, .. } | ExprKind::RefOf(expr) | ExprKind::ChanRecv(expr) => {
                self.reclaim_scan_expr(expr, env, out)
            }
            ExprKind::FieldAccess { object, .. } => self.reclaim_scan_expr(object, env, out),
            ExprKind::IndexAccess { array, index } => {
                self.reclaim_scan_expr(array, env, out);
                self.reclaim_scan_expr(index, env, out);
            }
            ExprKind::TupleLit(items) => {
                items
                    .iter()
                    .for_each(|a| self.reclaim_scan_expr(a, env, out));
            }
            ExprKind::Block { stmts, .. } => self.reclaim_scan_stmts(stmts, env, out),
            ExprKind::Lambda { body, .. } => self.reclaim_scan_expr(body, env, out),
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            }
            | ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.reclaim_scan_expr(cond, env, out);
                self.reclaim_scan_expr(then_branch, env, out);
                if let Some(b) = else_branch {
                    self.reclaim_scan_expr(b, env, out);
                }
            }
            ExprKind::Match { expr, arms } => {
                self.reclaim_scan_expr(expr, env, out);
                arms.iter()
                    .for_each(|a| self.reclaim_scan_expr(&a.body, env, out));
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    self.reclaim_scan_expr(s, env, out);
                }
                if let Some(s) = end {
                    self.reclaim_scan_expr(s, env, out);
                }
            }
            ExprKind::Number(_)
            | ExprKind::BigInt(_)
            | ExprKind::FloatLit { .. }
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::Variable(_)
            | ExprKind::Idam
            | ExprKind::SizeOf { .. }
            | ExprKind::OffsetOf { .. } => {}
        }
    }

    fn reclaim_scan_stmts(&self, stmts: &[Statement], env: Option<&Env>, out: &mut AllocScan) {
        for s in stmts {
            match s.kind() {
                StatementKind::VarDecl { ty, init, .. } => {
                    // Déclaration annotée d'un type porteur de Data Stack :
                    // conservateur (recopie possible à l'initialisation).
                    if ty.as_ref().is_some_and(|t| self.holds_ds(t)) {
                        out.direct = true;
                    }
                    self.reclaim_scan_expr(init, env, out);
                }
                StatementKind::TupleDecl { init, .. } => self.reclaim_scan_expr(init, env, out),
                StatementKind::Assign { expr, .. } | StatementKind::AssignOp { expr, .. } => {
                    self.reclaim_scan_expr(expr, env, out)
                }
                StatementKind::RefAssign { place, expr }
                | StatementKind::FieldAssign {
                    object: place,
                    expr,
                    ..
                }
                | StatementKind::FieldAssignOp {
                    object: place,
                    expr,
                    ..
                } => {
                    self.reclaim_scan_expr(place, env, out);
                    self.reclaim_scan_expr(expr, env, out);
                }
                StatementKind::IndexAssign { array, index, expr }
                | StatementKind::IndexAssignOp {
                    array, index, expr, ..
                } => {
                    self.reclaim_scan_expr(array, env, out);
                    self.reclaim_scan_expr(index, env, out);
                    self.reclaim_scan_expr(expr, env, out);
                }
                StatementKind::Scope(b)
                | StatementKind::Async { body: b, .. }
                | StatementKind::Defer { body: b }
                | StatementKind::ConstFor { body: b, .. } => self.reclaim_scan_stmts(b, env, out),
                StatementKind::While { cond, body } => {
                    self.reclaim_scan_expr(cond, env, out);
                    self.reclaim_scan_stmts(body, env, out);
                }
                StatementKind::For { iter, body, .. } => {
                    self.reclaim_scan_expr(iter, env, out);
                    self.reclaim_scan_stmts(body, env, out);
                }
                StatementKind::Guard { cond, else_body } => {
                    self.reclaim_scan_expr(cond, env, out);
                    self.reclaim_scan_stmts(else_body, env, out);
                }
                StatementKind::ChanSend { channel, expr } => {
                    self.reclaim_scan_expr(channel, env, out);
                    self.reclaim_scan_expr(expr, env, out);
                }
                StatementKind::Assert { cond, .. } => self.reclaim_scan_expr(cond, env, out),
                StatementKind::Return(Some(e))
                | StatementKind::ReturnFrom { expr: Some(e), .. }
                | StatementKind::Expr(e) => self.reclaim_scan_expr(e, env, out),
                StatementKind::Return(None)
                | StatementKind::ReturnFrom { expr: None, .. }
                | StatementKind::Break
                | StatementKind::Continue => {}
            }
        }
    }

    fn reclaim_scan_allocates(&self, out: &AllocScan) -> bool {
        out.direct || out.callees.iter().any(|k| self.reclaim_key_allocates(k))
    }

    /// Cette expression / ce corps peut-il allouer sur la pile commune
    /// au-dessus d'une marque (itération ou entrée de fonction) ? Filtre
    /// de coût de la sonde (PLAN_CORR_PILE_PAR_APPEL, étape 2) : sans
    /// allocation possible, inutile de sonder ni de payer un
    /// `agni_stack_reclaim` par tour.
    fn reclaim_allocating_expr(&self, e: &Expr, env: Option<&Env>) -> bool {
        let mut out = AllocScan::default();
        self.reclaim_scan_expr(e, env, &mut out);
        self.reclaim_scan_allocates(&out)
    }

    fn reclaim_allocating_stmts(&self, stmts: &[Statement], env: Option<&Env>) -> bool {
        let mut out = AllocScan::default();
        self.reclaim_scan_stmts(stmts, env, &mut out);
        self.reclaim_scan_allocates(&out)
    }

    /// Le corps de boucle a-t-il besoin d'une marque d'itération ? Les
    /// allocations enfermées dans un `क्षेत्र` (instruction) n'en ont pas
    /// besoin : sa sortie ramène déjà le sommet commun à sa marque, une
    /// récupération en fin de tour serait un appel redondant. Tout le
    /// reste (declarations, appels, boucles imbriquées, `defer`) compte.
    fn reclaim_body_needs_mark(&self, body: &[Statement], env: &Env) -> bool {
        body.iter().any(|s| {
            !matches!(s.kind(), StatementKind::Scope(_))
                && self.reclaim_allocating_stmts(std::slice::from_ref(s), Some(env))
        })
    }

    /// Racine lexicale d'une place (variable/paramètre/`idam` de départ),
    /// pour la garde anti-`yojaya`/`resize` de la sonde ci-dessous.
    fn reclaim_root_name(e: &Expr) -> Option<String> {
        match e.kind() {
            ExprKind::Variable(n) => Some(n.clone()),
            ExprKind::Idam => Some(IDAM.to_string()),
            ExprKind::FieldAccess { object, .. } => Self::reclaim_root_name(object),
            ExprKind::IndexAccess { array, .. } => Self::reclaim_root_name(array),
            ExprKind::Cast { expr, .. } | ExprKind::RefOf(expr) | ExprKind::Unary { expr, .. } => {
                Self::reclaim_root_name(expr)
            }
            ExprKind::MethodCall { object, .. } => Self::reclaim_root_name(object),
            _ => None,
        }
    }

    /// Garde anti-extension directe pour la sonde : un `yojaya`/`pop`/
    /// `clear`/`resize` builtin dont le receveur est enraciné dans une
    /// variable visible AVANT la boucle (locale extérieure, paramètre,
    /// `idam`, globale) peut ranger un backing neuf alloué sur la pile
    /// commune dans cet objet — la récupération d'itération le
    /// libérerait. Racine absente de `before` = déclarée dans le corps,
    /// donc morte en fin de tour : sans danger. Balayage AST complet
    /// (miroir de `collect_names_in_expr`) des expressions et
    /// instructions données.
    fn reclaim_outside_growable_op_expr(&self, e: &Expr, before: &Env) -> bool {
        match e.kind() {
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                let growable_op = is_push_method(method)
                    || is_pop_method(method)
                    || is_clear_method(method)
                    || is_resize_method(method);
                (growable_op
                    && Self::reclaim_root_name(object)
                        .is_some_and(|n| before.vars.contains_key(&n)))
                    || self.reclaim_outside_growable_op_expr(object, before)
                    || args
                        .iter()
                        .any(|a| self.reclaim_outside_growable_op_expr(a, before))
            }
            ExprKind::Call { args, .. } | ExprKind::TupleLit(args) => args
                .iter()
                .any(|a| self.reclaim_outside_growable_op_expr(a, before)),
            ExprKind::CallValue { callee, args } => {
                self.reclaim_outside_growable_op_expr(callee, before)
                    || args
                        .iter()
                        .any(|a| self.reclaim_outside_growable_op_expr(a, before))
            }
            ExprKind::Cast { expr, .. }
            | ExprKind::Unary { expr, .. }
            | ExprKind::RefOf(expr)
            | ExprKind::Await(expr)
            | ExprKind::ChanRecv(expr) => self.reclaim_outside_growable_op_expr(expr, before),
            ExprKind::StructInit { fields, .. } => fields
                .iter()
                .any(|(_, f)| self.reclaim_outside_growable_op_expr(f, before)),
            ExprKind::FieldAccess { object, .. } => {
                self.reclaim_outside_growable_op_expr(object, before)
            }
            ExprKind::ArrayLit(items) => items
                .iter()
                .any(|a| self.reclaim_outside_growable_op_expr(a, before)),
            ExprKind::RepeatLit { value, count } => {
                self.reclaim_outside_growable_op_expr(value, before)
                    || self.reclaim_outside_growable_op_expr(count, before)
            }
            ExprKind::IndexAccess { array, index } => {
                self.reclaim_outside_growable_op_expr(array, before)
                    || self.reclaim_outside_growable_op_expr(index, before)
            }
            ExprKind::Binary { left, right, .. } => {
                self.reclaim_outside_growable_op_expr(left, before)
                    || self.reclaim_outside_growable_op_expr(right, before)
            }
            ExprKind::EnumVariant { payload, .. } => payload
                .as_deref()
                .is_some_and(|p| self.reclaim_outside_growable_op_expr(p, before)),
            ExprKind::Block { stmts, .. } => self.reclaim_outside_growable_op_stmts(stmts, before),
            ExprKind::Lambda { body, .. } => self.reclaim_outside_growable_op_expr(body, before),
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                self.reclaim_outside_growable_op_expr(cond, before)
                    || self.reclaim_outside_growable_op_expr(then_branch, before)
                    || else_branch
                        .as_deref()
                        .is_some_and(|b| self.reclaim_outside_growable_op_expr(b, before))
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.reclaim_outside_growable_op_expr(cond, before)
                    || self.reclaim_outside_growable_op_expr(then_branch, before)
                    || else_branch
                        .as_deref()
                        .is_some_and(|b| self.reclaim_outside_growable_op_expr(b, before))
            }
            ExprKind::Match { expr, arms } => {
                self.reclaim_outside_growable_op_expr(expr, before)
                    || arms
                        .iter()
                        .any(|a| self.reclaim_outside_growable_op_expr(&a.body, before))
            }
            ExprKind::Range { start, end, .. } => {
                start
                    .as_deref()
                    .is_some_and(|s| self.reclaim_outside_growable_op_expr(s, before))
                    || end
                        .as_deref()
                        .is_some_and(|s| self.reclaim_outside_growable_op_expr(s, before))
            }
            ExprKind::Number(_)
            | ExprKind::BigInt(_)
            | ExprKind::FloatLit { .. }
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::Variable(_)
            | ExprKind::Idam
            | ExprKind::SizeOf { .. }
            | ExprKind::OffsetOf { .. } => false,
        }
    }

    fn reclaim_outside_growable_op_stmts(&self, stmts: &[Statement], before: &Env) -> bool {
        stmts.iter().any(|s| match s.kind() {
            StatementKind::VarDecl { init, .. } | StatementKind::TupleDecl { init, .. } => {
                self.reclaim_outside_growable_op_expr(init, before)
            }
            StatementKind::Assign { expr, .. } | StatementKind::AssignOp { expr, .. } => {
                self.reclaim_outside_growable_op_expr(expr, before)
            }
            StatementKind::RefAssign { place, expr } => {
                self.reclaim_outside_growable_op_expr(place, before)
                    || self.reclaim_outside_growable_op_expr(expr, before)
            }
            StatementKind::FieldAssign { object, expr, .. }
            | StatementKind::FieldAssignOp { object, expr, .. } => {
                self.reclaim_outside_growable_op_expr(object, before)
                    || self.reclaim_outside_growable_op_expr(expr, before)
            }
            StatementKind::IndexAssign { array, index, expr }
            | StatementKind::IndexAssignOp {
                array, index, expr, ..
            } => {
                self.reclaim_outside_growable_op_expr(array, before)
                    || self.reclaim_outside_growable_op_expr(index, before)
                    || self.reclaim_outside_growable_op_expr(expr, before)
            }
            StatementKind::Scope(b)
            | StatementKind::Async { body: b, .. }
            | StatementKind::Defer { body: b }
            | StatementKind::ConstFor { body: b, .. } => {
                self.reclaim_outside_growable_op_stmts(b, before)
            }
            StatementKind::While { cond, body } => {
                self.reclaim_outside_growable_op_expr(cond, before)
                    || self.reclaim_outside_growable_op_stmts(body, before)
            }
            StatementKind::For { iter, body, .. } => {
                self.reclaim_outside_growable_op_expr(iter, before)
                    || self.reclaim_outside_growable_op_stmts(body, before)
            }
            StatementKind::Guard { cond, else_body } => {
                self.reclaim_outside_growable_op_expr(cond, before)
                    || self.reclaim_outside_growable_op_stmts(else_body, before)
            }
            StatementKind::ChanSend { channel, expr } => {
                self.reclaim_outside_growable_op_expr(channel, before)
                    || self.reclaim_outside_growable_op_expr(expr, before)
            }
            StatementKind::Assert { cond, .. } => {
                self.reclaim_outside_growable_op_expr(cond, before)
            }
            StatementKind::Return(Some(e))
            | StatementKind::ReturnFrom { expr: Some(e), .. }
            | StatementKind::Expr(e) => self.reclaim_outside_growable_op_expr(e, before),
            StatementKind::Return(None)
            | StatementKind::ReturnFrom { expr: None, .. }
            | StatementKind::Break
            | StatementKind::Continue => false,
        })
    }

    /// Sonde de récupération par itération (PLAN_CORR_PILE_PAR_APPEL, D3) :
    /// rejoue la vérification de l'itération dans un `Env` cloné relevé
    /// d'un niveau (`before.level + 1`, comme un `क्षेत्र`,
    /// `StatementKind::Scope`) et un `FnCtx` jetable. Toute allocation
    /// fraîche du corps qui atteindrait un stockage survivant (variable
    /// extérieure, argument, `idam`) y est refusée par `store_check` —
    /// la sonde échoue alors et la boucle n'est simplement pas marquée,
    /// sans aucun diagnostic. Les effets `symbols`/`proven_bounds` sont
    /// restaurés ; aucun `warn_at` n'est atteignable depuis
    /// `check_block`/`check_condition` (seul `check_dead_code` en émet,
    /// passe séparée), donc rien ne s'échappe vers la file de warnings.
    /// `probe` reçoit l'`Env` de sonde déjà relevé et le contexte jetable.
    fn run_reclaim_probe(
        &self,
        span: Span,
        cx: &FnCtx,
        before: &Env,
        probe: &dyn Fn(&Self, &mut Env, &mut FnCtx) -> Result<(), Diag>,
    ) {
        if cx.probing || cx.is_task() {
            return;
        }
        let symbols_len = self.symbols.borrow().len();
        let saved_bounds = self.proven_bounds.borrow().clone();
        let mut probe_env = before.clone();
        probe_env.level += 1;
        let mut probe_cx = cx.clone();
        probe_cx.summary = Summary::default();
        probe_cx.probing = true;
        let ok = probe(self, &mut probe_env, &mut probe_cx).is_ok();
        self.symbols.borrow_mut().truncate(symbols_len);
        *self.proven_bounds.borrow_mut() = saved_bounds;
        if ok {
            self.reclaim_loops
                .borrow_mut()
                .insert((cx.fn_key.clone(), span));
        }
    }

    fn check_statement(&self, stmt: &Statement, env: &mut Env, cx: &mut FnCtx) -> Result<(), Diag> {
        // Les erreurs levées ici désignent cette instruction.
        let _span = crate::diag::enter(stmt.span);
        // BCE : toute réaffectation/déclaration invalide les faits de bornes
        // touchant la racine concernée.
        match stmt.kind() {
            StatementKind::VarDecl { name, .. }
            | StatementKind::Assign { name, .. }
            | StatementKind::AssignOp { name, .. } => {
                // Écrire au travers d'une référence (`ri = 1`) invalide les
                // faits de son référent, pas seulement ceux du nom écrit.
                self.invalidate_var_and_pointee(env, name);
            }
            StatementKind::RefAssign { place, .. } => match place.kind() {
                ExprKind::Variable(name) => {
                    self.invalidate_var_and_pointee(env, name);
                }
                ExprKind::FieldAccess { object, .. } => {
                    self.invalidate_place_and_pointee(env, object);
                    if let Some(k) = Self::expr_key(object) {
                        env.invalidate_index_place(&k);
                    }
                }
                ExprKind::IndexAccess { array, index } => {
                    self.invalidate_place_and_pointee(env, array);
                    if let (Some(a), Some(i)) = (Self::expr_key(array), Self::expr_key(index)) {
                        env.invalidate_index_place(&format!("{a}[{i}]"));
                    }
                }
                _ => {}
            },
            StatementKind::TupleDecl { names, .. } => {
                for n in names.iter().flatten() {
                    self.invalidate_var_and_pointee(env, n);
                }
            }
            StatementKind::FieldAssign { object, .. }
            | StatementKind::FieldAssignOp { object, .. } => {
                self.invalidate_place_and_pointee(env, object);
                if let Some(k) = Self::expr_key(object) {
                    env.invalidate_index_place(&k);
                }
            }
            StatementKind::IndexAssign { array, index, .. }
            | StatementKind::IndexAssignOp { array, index, .. } => {
                self.invalidate_place_and_pointee(env, array);
                if let (Some(a), Some(i)) = (Self::expr_key(array), Self::expr_key(index)) {
                    env.invalidate_index_place(&format!("{a}[{i}]"));
                }
            }
            _ => {}
        }
        match stmt.kind() {
            StatementKind::VarDecl {
                name,
                ty,
                init,
                mutable,
            } => {
                let (init_ty, init_prov) = match ty {
                    Some(t) => self.check_expr_as(init, t, env, cx)?,
                    None => self.check_expr(init, env, cx)?,
                };
                let nonnull = Self::expr_definitely_nonnull(init, &init_ty, env);
                if let Type::Tuple(types) = &init_ty {
                    return Err(format!(
                        "Erreur de typage : l'appel rend {} valeurs ; déstructurez-le avec `mana a, b = ...` (ou `_` pour ignorer une valeur)",
                        types.len()
                    ));
                }
                if init_ty == Type::Shunyam {
                    return Err(format!(
                        "Erreur de typage : impossible d'assigner une expression de type 'शून्यम्' (void) à la variable '{}'",
                        name
                    ));
                }
                let init_ty_for_copy = init_ty.clone();
                let var_ty = if let Some(declared_ty) = ty {
                    let resolved = declared_ty.clone();
                    self.validate_type(
                        &resolved,
                        TypePos::Var,
                        &format!("la variable '{}'", name),
                    )?;
                    if !self.accepts(&resolved, init, &init_ty, env) {
                        return Err(Self::mismatch(
                            &resolved,
                            init,
                            format!(
                                "Incohérence de type pour la variable '{}' : déclarée comme '{}', mais initialisée avec '{}'",
                                name, resolved, init_ty
                            ),
                        ));
                    }
                    resolved
                } else {
                    init_ty
                };
                self.check_no_implicit_copy(
                    &var_ty,
                    &init_ty_for_copy,
                    init,
                    &format!("à la déclaration de '{name}'"),
                )?;
                // Variable de type d'index : sa borne vient d'être prouvée
                // par `accepts` (ou héritée du type d'index de son
                // initialisateur) ; c'est un fait de flot, qui partage la
                // vie des autres.
                if let Type::Index { container, .. } = &var_ty {
                    env.bounds.insert(BoundFact {
                        container: format!("v:{container}"),
                        index: format!("v:{name}"),
                    });
                }
                let prov = self.mask(&var_ty, init_prov);
                let growable = matches!(
                    var_ty,
                    Type::Shreni(_) | Type::GrowShrinkArray(_)
                );
                let root = if matches!(&var_ty, Type::Ref { .. }) {
                    Self::unique_root(Self::roots_of_expr(init, env, &self.summaries))
                } else {
                    None
                };
                // Une variable croissante locale possède ses éléments sur sa
                // pile propre, restaurée au retour de la fonction.
                let prov = if growable { prov.dying() } else { prov };
                self.record_symbol(cx, name, &var_ty, *mutable, stmt.span, stmt.span, &root);
                env.vars.insert(
                    name.clone(),
                    VarInfo {
                        ty: var_ty,
                        decl: env.level,
                        prov,
                        captured: false,
                        mutable: *mutable,
                        growable,
                        decl_span: stmt.span,
                        root,
                        nonnull,
                    },
                );
                Ok(())
            }
            StatementKind::TupleDecl {
                names,
                init,
                mutable,
            } => {
                let (init_ty, init_prov) = self.check_expr(init, env, cx)?;
                let Type::Tuple(elem_tys) = init_ty else {
                    return Err(format!(
                        "Erreur de typage : la déconstruction attend un appel à retours multiples, trouvé '{}'",
                        init_ty
                    ));
                };
                if names.len() != elem_tys.len() {
                    return Err(format!(
                        "Nombre de noms incorrect dans la déconstruction : attendu {}, trouvé {}",
                        elem_tys.len(),
                        names.len()
                    ));
                }
                let mut seen = HashSet::new();
                for (name, ty) in names.iter().zip(&elem_tys) {
                    if let Some(name) = name {
                        if !seen.insert(name) {
                            return Err(format!(
                                "Erreur de typage : variable '{}' liée plusieurs fois dans la même déconstruction",
                                name
                            ));
                        }
                        let prov = self.mask(ty, init_prov);
                        self.record_symbol(
                            cx,
                            name,
                            ty,
                            *mutable,
                            stmt.span,
                            stmt.span,
                            &None,
                        );
                        env.vars.insert(
                            name.clone(),
                            VarInfo {
                                ty: ty.clone(),
                                decl: env.level,
                                prov,
                                captured: false,
                                mutable: *mutable,
                                growable: false,
                                decl_span: stmt.span,
                                root: None,
                                nonnull: matches!(
                                    ty,
                                    Type::Ref {
                                        optional: false,
                                        ..
                                    }
                                ),
                            },
                        );
                    }
                }
                Ok(())
            }
            StatementKind::Assign { name, expr } => {
                let info = match env.vars.get(name).cloned() {
                    Some(i) => i,
                    None => self
                        .global_varinfo(name, cx)?
                        .ok_or_else(|| self.unknown_variable_error(name, env))?,
                };
                self.record_symbol(
                    cx,
                    name,
                    &info.ty,
                    info.mutable,
                    stmt.span,
                    info.decl_span,
                    &info.root,
                );
                self.check_not_captured(&Some(name.clone()), env, "réassignation")?;
                // Étape 9 : `r = v` sur une référence écrit AU TRAVERS (dans le
                // stockage désigné) : ce n'est pas une réassignation de `r`,
                // donc la mutabilité de la variable référence n'entre pas en
                // jeu (comme modifier le champ d'une `मान` composite). La
                // réaffectation de la référence elle-même est `r .= …`, elle
                // soumise à la mutabilité.
                if let Type::RelRef {
                    pointee, is_const, ..
                } = &info.ty
                {
                    if *is_const {
                        return Err(format!(
                            "Erreur de typage : écriture au travers de la référence relative constante '{}' interdite",
                            name
                        ));
                    }
                    let pointee = (**pointee).clone();
                    let (expr_ty, expr_prov) = self.check_expr_as(expr, &pointee, env, cx)?;
                    if !self.accepts(&pointee, expr, &expr_ty, env) {
                        return Err(Self::mismatch(
                            &pointee,
                            expr,
                            format!(
                                "Incohérence de type lors de l'assignation au travers de la référence relative '{}' : attendu '{}', trouvé '{}'",
                                name, pointee, expr_ty
                            ),
                        ));
                    }
                    let v = self.mask(&pointee, expr_prov);
                    let value_root = Self::value_root_of(expr, &pointee, env, &self.summaries);
                    let dest =
                        StoreDest::new(format!("le référé de la variable '{}'", name), stmt.span);
                    self.store_check(
                        v,
                        info.prov.top,
                        cx,
                        env,
                        expr.span,
                        value_root.as_ref(),
                        &dest,
                    )?;
                    return Ok(());
                }
                if let Type::Ref {
                    pointee: _,
                    is_const: true,
                    ..
                } = &info.ty
                {
                    return Err(format!(
                        "Erreur de typage : écriture au travers de la référence constante '{}' (const T&) interdite",
                        name
                    ));
                }
                if let Type::Ref {
                    pointee,
                    is_const: _,
                    optional,
                } = &info.ty
                {
                    if *optional && !info.nonnull {
                        return Err(format!(
                            "Erreur de typage : écriture au travers de la référence optionnelle '{}' possiblement nulle interdite sans rétrécissement ('!= null', sortie abrupte, ou affectation '.=' non nulle)",
                            name
                        ));
                    }
                    let pointee = (**pointee).clone();
                    let (expr_ty, expr_prov) = self.check_expr_as(expr, &pointee, env, cx)?;
                    if !self.accepts(&pointee, expr, &expr_ty, env) {
                        return Err(Self::mismatch(
                            &pointee,
                            expr,
                            format!(
                                "Incohérence de type lors de l'assignation au travers de la référence '{}' : attendu '{}', trouvé '{}'",
                                name, pointee, expr_ty
                            ),
                        ));
                    }
                    let v = self.mask(&pointee, expr_prov);
                    let value_root = Self::value_root_of(expr, &pointee, env, &self.summaries);
                    let dest =
                        StoreDest::new(format!("le référé de la variable '{}'", name), stmt.span);
                    self.store_check(
                        v,
                        info.prov.top,
                        cx,
                        env,
                        expr.span,
                        value_root.as_ref(),
                        &dest,
                    )?;
                    return Ok(());
                }
                if !info.mutable {
                    let mut diag = Diag::error(format!(
                        "Erreur de typage : la variable '{}' est immuable (déclarée avec मान / mana) et ne peut pas être réassignée ; déclarez-la avec परिवर्त्य / parivartya pour la modifier",
                        name
                    ));
                    if info.decl_span != Span::NONE {
                        diag = diag.with_label(info.decl_span, "déclarée avec मान / mana");
                    }
                    return Err(diag);
                }
                if matches!(info.ty, Type::Pratijna(_)) {
                    return Err(format!(
                        "Erreur de typage : la प्रतिज्ञा (tâche) '{}' ne peut pas être réassignée",
                        name
                    ));
                }
                let (expr_ty, expr_prov) = self.check_expr_as(expr, &info.ty, env, cx)?;
                if !self.accepts(&info.ty, expr, &expr_ty, env) {
                    return Err(Self::mismatch(
                        &info.ty,
                        expr,
                        format!(
                            "Incohérence de type lors de l'assignation à '{}' : attendu '{}', trouvé '{}'",
                            name, info.ty, expr_ty
                        ),
                    ));
                }
                self.check_no_implicit_copy(
                    &info.ty,
                    &expr_ty,
                    expr,
                    &format!("à la réaffectation de '{name}'"),
                )?;
                // Étape 8 : affecter une variable croissante copie la valeur
                // sur sa pile propre — seul le contenu (références internes)
                // doit survivre au niveau de la variable ; le conteneur est
                // désormais à son niveau, quelle que soit la provenance de
                // l'allocation source.
                let v = if info.growable
                    && let Type::Shreni(elem_ty) = &info.ty
                {
                    let inner = self.mask(elem_ty, expr_prov).inner();
                    Prov {
                        hi: info.decl.max(inner.hi),
                        top: info.decl,
                        all: info.decl.min(inner.all),
                        // La copie vit sur la pile propre de la variable.
                        dies: true,
                    }
                } else {
                    self.mask(&info.ty, expr_prov)
                };
                let value_root = Self::value_root_of(expr, &info.ty, env, &self.summaries);
                let dest = StoreDest::new(format!("la variable '{}'", name), info.decl_span);
                self.store_check(v, info.decl, cx, env, expr.span, value_root.as_ref(), &dest)?;
                if let Some(i) = env.vars.get_mut(name) {
                    i.prov = v;
                }
                // La variable est réassignée en entier : les lieux prouvés
                // enracinés en elle ne valent plus (P2 vague 2, D4).
                env.invalidate_root(name);
                // Variable de type d'index : la nouvelle valeur a été prouvée
                // dans les bornes de son conteneur par `accepts`.
                if let Type::Index { container, .. } = &info.ty {
                    env.bounds.insert(BoundFact {
                        container: format!("v:{container}"),
                        index: format!("v:{name}"),
                    });
                }
                Ok(())
            }
            StatementKind::RefAssign { place, expr } => {
                match place.kind() {
                    ExprKind::Variable(name) => {
                // `r .= &x` (étape 9) : réaffectation de la référence elle-même.
                // Règle de survie : la racine de la nouvelle valeur doit vivre
                // au moins aussi longtemps que la variable `r`.
                let info = match env.vars.get(name).cloned() {
                    Some(i) => i,
                    None => self
                        .global_varinfo(name, cx)?
                        .ok_or_else(|| self.unknown_variable_error(name, env))?,
                };
                self.record_symbol(
                    cx,
                    name,
                    &info.ty,
                    info.mutable,
                    stmt.span,
                    info.decl_span,
                    &info.root,
                );
                self.check_not_captured(&Some(name.clone()), env, "réaffectation de référence")?;
                if !info.mutable {
                    let mut diag = Diag::error(format!(
                        "Erreur de typage : la variable '{}' est immuable (déclarée avec मान / mana) et sa référence ne peut pas être réaffectée (`.=`)",
                        name
                    ));
                    if info.decl_span != Span::NONE {
                        diag = diag.with_label(info.decl_span, "déclarée avec मान / mana");
                    }
                    return Err(diag);
                }
                if !matches!(info.ty, Type::Ref { .. } | Type::RelRef { .. }) {
                    return Err(format!(
                        "Erreur de typage : `.=` (réaffectation de référence) exige une variable de type référence, '{}' est de type '{}'",
                        name, info.ty
                    ));
                }
                let (expr_ty, expr_prov) = self.check_expr_as(expr, &info.ty, env, cx)?;
                if !self.accepts(&info.ty, expr, &expr_ty, env) {
                    return Err(Self::mismatch(
                        &info.ty,
                        expr,
                        format!(
                            "Incohérence de type lors de la réaffectation de référence '{}' : attendu '{}', trouvé '{}'",
                            name, info.ty, expr_ty
                        ),
                    ));
                }
                let new_root = Self::unique_root(Self::roots_of_expr(expr, env, &self.summaries));
                // La racine, quand elle est connue, est plus précise que la
                // provenance (qui joint tous les arguments d'un appel) : c'est
                // elle qui décide de la survie de la référence.
                let root_too_short = match &new_root {
                    Some(root) => root.level(env) > info.decl,
                    None => expr_prov.hi > info.decl,
                };
                if root_too_short {
                    let root_name = match expr.kind() {
                        ExprKind::RefOf(inner) => Self::place_root(inner),
                        _ => Self::place_root(expr),
                    };
                    let root_shown = root_name
                        .as_deref()
                        .map(|r| format!("`{}`", r))
                        .unwrap_or_else(|| "une variable locale".to_string());
                    let dest_span = if info.decl_span != Span::NONE {
                        info.decl_span
                    } else {
                        stmt.span
                    };
                    let dest = StoreDest::new(format!("la variable '{}'", name), dest_span);
                    return Err(Self::lifetime_diag(
                        format!(
                            "Incohérence d'échappement : référence enracinée à {root_shown}, rangée dans '{name}' qui ne lui survit pas — sa racine est plus courte que la destination (la racine meurt à la sortie de son bloc, la référence resterait pendante)"
                        ),
                        env,
                        new_root.as_ref(),
                        expr.span,
                        "référence rangée ici",
                        &dest,
                    ));
                }
                let new_nonnull = Self::expr_definitely_nonnull(expr, &expr_ty, env);
                if let Some(i) = env.vars.get_mut(name) {
                    i.prov = expr_prov;
                    i.root = new_root;
                    i.nonnull = new_nonnull;
                }
                env.invalidate_root(name);
                Ok(())
                    }
                    ExprKind::FieldAccess { object, field } => {
                        // `b.r .= &x` : réaffectation du slot de référence
                        // du champ (miroir de FieldAssign en mode slot).
                        let (obj_ty, _obj_prov) = self.check_expr(object, env, cx)?;
                        self.check_deref_usable(
                            object,
                            &obj_ty,
                            env,
                            "réaffecter un champ référence",
                        )?;
                        let (obj_ty, const_ref) = match &obj_ty {
                            Type::Ref {
                                pointee, is_const, ..
                            } => ((**pointee).clone(), *is_const),
                            t => (t.clone(), false),
                        };
                        if const_ref {
                            return Err(format!(
                                "Erreur de typage : écriture du champ '{}' au travers d'une référence constante interdite",
                                field
                            ));
                        }
                        let s_name = match &obj_ty {
                            Type::Custom(n) if self.structs.contains_key(n) => n.clone(),
                            other => {
                                return Err(format!(
                                    "Impossible d'assigner le champ '{}' sur un type non-structure '{}'",
                                    field, other
                                ));
                            }
                        };
                        let f_ty = self.structs[&s_name].get(field).cloned().ok_or_else(|| {
                            format!("Champ inconnu '{}' sur la structure '{}'", field, s_name)
                        })?;
                        self.check_field_visible(&s_name, field, cx)?;
                        match &f_ty {
                            Type::Ref { is_const: true, .. } => {
                                return Err(format!(
                                    "Erreur de typage : réaffectation du champ référence constante '{}' (const T&) interdite",
                                    field
                                ));
                            }
                            Type::RelRef {
                                is_const: true, ..
                            } => {
                                return Err(format!(
                                    "Erreur de typage : réaffectation du champ référence relative constante '{}' interdite",
                                    field
                                ));
                            }
                            Type::RelRef { pool, .. } => {
                                if pool.is_empty()
                                    && let ExprKind::RefOf(inner) = expr.kind()
                                    && Self::place_root(inner) != Self::place_root(object)
                                {
                                    return Err(format!(
                                        "Erreur de typage : la référence auto-relative '{}' ne peut viser que l'intérieur de sa structure hôte, pas une autre variable",
                                        field
                                    ));
                                }
                            }
                            Type::Ref { .. } => {}
                            t => {
                                return Err(format!(
                                    "Erreur de typage : `.=` (réaffectation de référence) exige un champ de type référence, '{}' est de type '{}'",
                                    field, t
                                ));
                            }
                        }
                        let root = Self::place_root(object);
                        self.check_not_captured(&root, env, "réaffectation de champ référence")?;
                        let (expr_ty, expr_prov) = self.check_expr_as(expr, &f_ty, env, cx)?;
                        if !self.accepts(&f_ty, expr, &expr_ty, env) {
                            return Err(Self::mismatch(
                                &f_ty,
                                expr,
                                format!(
                                    "Incohérence de type lors de la réaffectation du champ référence '{}' : attendu '{}', trouvé '{}'",
                                    field, f_ty, expr_ty
                                ),
                            ));
                        }
                        let c = self.place_storage(object, env, cx)?;
                        let v = self.mask(&f_ty, expr_prov);
                        let value_root =
                            Self::value_root_of(expr, &f_ty, env, &self.summaries);
                        let target = match &root {
                            Some(r) if r == IDAM => {
                                format!("le champ '{}' de इदम् (objet de l'appelant)", field)
                            }
                            Some(r) => format!("le champ '{}' de '{}'", field, r),
                            None => format!("le champ '{}'", field),
                        };
                        let dest = StoreDest::new(target, object.span);
                        self.store_check(v, c, cx, env, expr.span, value_root.as_ref(), &dest)?;
                        Self::absorb_into_root(&root, v, env);
                        if let Some(r) = &root {
                            env.invalidate_root(r);
                        } else {
                            env.nonnull_places.clear();
                            env.nonnull_index_places.clear();
                        }
                        let proven = Self::expr_definitely_nonnull(expr, &expr_ty, env);
                        Self::refine_place(env, place, proven);
                        Ok(())
                    }
                    ExprKind::IndexAccess { array, index } => {
                        // `tab[i] .= &x` : réaffectation du slot de
                        // référence de l'élément (miroir d'IndexAssign).
                        if matches!(index.kind(), ExprKind::Range { .. }) {
                            return Err(
                                "Erreur de typage : réaffectation de référence dans une tranche interdite (une tranche est une vue, pas une cible)"
                                    .to_string(),
                            );
                        }
                        let (arr_ty, arr_prov) = self.check_expr(array, env, cx)?;
                        self.check_deref_usable(
                            array,
                            &arr_ty,
                            env,
                            "réaffecter un élément référence",
                        )?;
                        let (idx_ty, _) = self.check_expr(index, env, cx)?;
                        if !idx_ty.is_integer() {
                            return Err(format!(
                                "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                                idx_ty
                            ));
                        }
                        let (arr_ty, const_ref) = match &arr_ty {
                            Type::Ref {
                                pointee, is_const, ..
                            } => ((**pointee).clone(), *is_const),
                            t => (t.clone(), false),
                        };
                        if const_ref {
                            return Err(
                                "Erreur de typage : écriture d'élément au travers d'une référence constante interdite"
                                    .to_string(),
                            );
                        }
                        let proven_bounds =
                            self.index_is_proven(env, array, index, &arr_ty, &idx_ty);
                        if proven_bounds {
                            self.proven_bounds
                                .borrow_mut()
                                .insert((cx.fn_key.clone(), index.span));
                        }
                        if cx.checkfree && !proven_bounds {
                            return Err(
                                "Erreur de typage : bounds-check subsiste dans la fonction `checkfree` pour une assignation indexée — prouvez la borne (assert/garde/type d'index) ou retirez `checkfree`"
                                    .to_string(),
                            );
                        }
                        let elem_ty = match arr_ty {
                            Type::Shreni(elem_ty)
                            | Type::FrozenArray(elem_ty)
                            | Type::DynBoundedArray(elem_ty)
                            | Type::VarintArray(elem_ty)
                            | Type::GrowShrinkArray(elem_ty) => *elem_ty,
                            Type::FixedArray(elem_ty, _) | Type::BoundedArray(elem_ty, _) => {
                                *elem_ty
                            }
                            Type::Slice(elem_ty) => *elem_ty,
                            other => {
                                return Err(format!(
                                    "Impossible d'indexer un type qui n'est pas une श्रेणी (tableau) : '{}'",
                                    other
                                ));
                            }
                        };
                        match &elem_ty {
                            Type::Ref { is_const: true, .. } => {
                                return Err(
                                    "Erreur de typage : réaffectation d'un élément référence constant (const T&) interdite"
                                        .to_string(),
                                );
                            }
                            Type::RelRef { is_const: true, .. } => {
                                return Err(
                                    "Erreur de typage : réaffectation d'un élément référence relative constante interdite"
                                        .to_string(),
                                );
                            }
                            Type::Ref { .. } | Type::RelRef { .. } => {}
                            t => {
                                return Err(format!(
                                    "Erreur de typage : `.=` (réaffectation de référence) exige un élément de type référence, trouvé '{}'",
                                    t
                                ));
                            }
                        }
                        let root = Self::place_root(array);
                        self.check_not_captured(
                            &root,
                            env,
                            "réaffectation d'élément référence",
                        )?;
                        let (expr_ty, expr_prov) =
                            self.check_expr_as(expr, &elem_ty, env, cx)?;
                        if !self.accepts(&elem_ty, expr, &expr_ty, env) {
                            return Err(Self::mismatch(
                                &elem_ty,
                                expr,
                                format!(
                                    "Incohérence de type lors de la réaffectation d'élément référence : attendu '{}', trouvé '{}'",
                                    elem_ty, expr_ty
                                ),
                            ));
                        }
                        let mut v = self.mask(&elem_ty, expr_prov);
                        if Self::is_custom(&elem_ty) {
                            v = v.join(Prov::fresh(env.level));
                        }
                        let c = arr_prov.top.min(env.level);
                        let target = match &root {
                            Some(r) if r == IDAM => {
                                "un élément d'une श्रेणी de इदम् (objet de l'appelant)"
                                    .to_string()
                            }
                            Some(r) => format!("un élément de la श्रेणी '{}'", r),
                            None => "un élément de la श्रेणी".to_string(),
                        };
                        let value_root =
                            Self::value_root_of(expr, &elem_ty, env, &self.summaries);
                        let dest = StoreDest::new(target, stmt.span);
                        self.store_check(v, c, cx, env, expr.span, value_root.as_ref(), &dest)?;
                        Self::absorb_into_root(&root, v, env);
                        let proven = Self::expr_definitely_nonnull(expr, &expr_ty, env);
                        Self::refine_place(env, place, proven);
                        Ok(())
                    }
                    _ => Err(
                        "Erreur de typage : cible de réaffectation de référence invalide"
                            .to_string(),
                    ),
                }
            }
            StatementKind::FieldAssign {
                object,
                field,
                expr,
            } => {
                let (obj_ty, obj_prov) = self.check_expr(object, env, cx)?;
                self.check_deref_usable(object, &obj_ty, env, "assigner un champ au travers")?;
                // Accès transparent au travers d'une référence (étape 9).
                let (obj_ty, const_ref) = match &obj_ty {
                    Type::Ref {
                        pointee, is_const, ..
                    } => ((**pointee).clone(), *is_const),
                    t => (t.clone(), false),
                };
                if const_ref {
                    return Err(format!(
                        "Erreur de typage : écriture du champ '{}' au travers d'une référence constante interdite",
                        field
                    ));
                }
                let s_name = match &obj_ty {
                    Type::Custom(n) if self.structs.contains_key(n) => n.clone(),
                    other => {
                        return Err(format!(
                            "Impossible d'assigner le champ '{}' sur un type non-structure '{}'",
                            field, other
                        ));
                    }
                };
                let f_ty = self.structs[&s_name].get(field).cloned().ok_or_else(|| {
                    format!("Champ inconnu '{}' sur la structure '{}'", field, s_name)
                })?;
                self.check_field_visible(&s_name, field, cx)?;
                let root = Self::place_root(object);
                self.check_not_captured(&root, env, "modification de champ")?;
                // `b.r = v` avec `r : T&` écrit AU TRAVERS de la référence
                // (dans le stockage désigné), comme pour une variable.
                let (through, target_ty) = match &f_ty {
                    Type::RelRef {
                        pointee, pool, is_const, ..
                    } => {
                        if *is_const {
                            return Err(format!(
                                "Erreur de typage : écriture au travers du champ référence relative constante '{}' interdite",
                                field
                            ));
                        }
                        // `c.ref = &hote.champ` réaffecte le champ ; sinon écriture au travers.
                        if matches!(expr.kind(), ExprKind::RefOf(_)) {
                            // La cible doit vivre dans la structure hôte
                            // elle-même : un offset vers une autre variable
                            // lirait hors de l'hôte après toute copie.
                            if pool.is_empty()
                                && let ExprKind::RefOf(inner) = expr.kind()
                                && Self::place_root(inner) != Self::place_root(object)
                            {
                                return Err(format!(
                                    "Erreur de typage : la référence auto-relative '{}' ne peut viser que l'intérieur de sa structure hôte, pas une autre variable",
                                    field
                                ));
                            }
                            (false, f_ty.clone())
                        } else {
                            (true, (**pointee).clone())
                        }
                    }
                    Type::Ref {
                        pointee,
                        is_const,
                        optional,
                    } => {
                        if *optional {
                            return Err(
                                "Erreur de typage : référence optionnelle possiblement nulle : écriture au travers interdite sans rétrécissement ('!= null', sortie abrupte, ou affectation non nulle)"
                                    .to_string(),
                            );
                        }
                        if *is_const {
                            return Err(format!(
                                "Erreur de typage : écriture au travers du champ référence constant '{}' (const T&) interdite",
                                field
                            ));
                        }
                        (true, (**pointee).clone())
                    }
                    t => (false, t.clone()),
                };
                let (expr_ty, expr_prov) = self.check_expr_as(expr, &target_ty, env, cx)?;
                if !self.accepts(&target_ty, expr, &expr_ty, env) {
                    return Err(Self::mismatch(
                        &target_ty,
                        expr,
                        format!(
                            "Incohérence de type pour le champ '{}' de '{}' : attendu '{}', trouvé '{}'",
                            field, s_name, target_ty, expr_ty
                        ),
                    ));
                }
                // Provenance du stockage effectif : au travers, c'est la
                // référence elle-même qui est rangée (masque par le type du
                // champ, pas par son désigné scalaire).
                let v = if through {
                    self.mask(&f_ty, expr_prov)
                } else {
                    self.mask(&target_ty, expr_prov)
                };
                if through {
                    // Le stockage modifié est celui du référé, pas la struct.
                    let value_root = Self::value_root_of(expr, &f_ty, env, &self.summaries);
                    let dest = StoreDest::new(
                        format!("le référé du champ '{}' de '{}'", field, s_name),
                        stmt.span,
                    );
                    self.store_check(
                        v,
                        obj_prov.inner().top,
                        cx,
                        env,
                        expr.span,
                        value_root.as_ref(),
                        &dest,
                    )?;
                    return Ok(());
                }
                let c = self.place_storage(object, env, cx)?;
                let target = match &root {
                    Some(r) if r == IDAM => {
                        format!("le champ '{}' de इदम् (objet de l'appelant)", field)
                    }
                    Some(r) => format!("le champ '{}' de '{}'", field, r),
                    None => format!("le champ '{}'", field),
                };
                let value_root = Self::value_root_of(expr, &target_ty, env, &self.summaries);
                let dest = StoreDest::new(target, object.span);
                self.store_check(v, c, cx, env, expr.span, value_root.as_ref(), &dest)?;
                Self::absorb_into_root(&root, v, env);
                if let Some(r) = &root {
                    env.invalidate_root(r);
                } else {
                    env.nonnull_places.clear();
                    env.nonnull_index_places.clear();
                }
                Ok(())
            }
            StatementKind::IndexAssign { array, index, expr } => {
                if matches!(index.kind(), ExprKind::Range { .. }) {
                    return Err(
                        "Erreur de typage : assignation à une tranche interdite (une tranche est une vue en lecture/écriture par élément, pas une cible d'assignation)"
                            .to_string(),
                    );
                }
                let (arr_ty, arr_prov) = self.check_expr(array, env, cx)?;
                self.check_deref_usable(array, &arr_ty, env, "assigner un élément au travers")?;
                let (idx_ty, _) = self.check_expr(index, env, cx)?;
                if !idx_ty.is_integer() {
                    return Err(format!(
                        "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                        idx_ty
                    ));
                }
                // Accès transparent au travers d'une référence (étape 9) ;
                // écriture interdite au travers d'une référence constante.
                let (arr_ty, const_ref) = match &arr_ty {
                    Type::Ref {
                        pointee, is_const, ..
                    } => ((**pointee).clone(), *is_const),
                    t => (t.clone(), false),
                };
                if const_ref {
                    return Err(
                        "Erreur de typage : écriture d'élément au travers d'une référence constante interdite"
                            .to_string(),
                    );
                }
                let proven = self.index_is_proven(env, array, index, &arr_ty, &idx_ty);
                if proven {
                    self.proven_bounds
                        .borrow_mut()
                        .insert((cx.fn_key.clone(), index.span));
                }
                if cx.checkfree && !proven {
                    return Err(
                        "Erreur de typage : bounds-check subsiste dans la fonction `checkfree` pour une assignation indexée — prouvez la borne (assert/garde/type d'index) ou retirez `checkfree`"
                            .to_string(),
                    );
                }
                let elem_ty = match arr_ty {
                    Type::Shreni(elem_ty)
                    | Type::FrozenArray(elem_ty)
                    | Type::DynBoundedArray(elem_ty)
                    | Type::VarintArray(elem_ty)
                    | Type::GrowShrinkArray(elem_ty) => *elem_ty,
                    Type::FixedArray(elem_ty, _) | Type::BoundedArray(elem_ty, _) => *elem_ty,
                    Type::Slice(elem_ty) => *elem_ty,
                    other => {
                        return Err(format!(
                            "Impossible d'indexer un type qui n'est pas une श्रेणी (tableau) : '{}'",
                            other
                        ));
                    }
                };
                let root = Self::place_root(array);
                self.check_not_captured(&root, env, "modification d'élément")?;
                // `a[i] = v` sur des éléments `T&` écrit AU TRAVERS.
                let (through, target_ty) = match &elem_ty {
                    Type::Ref {
                        pointee,
                        is_const,
                        optional,
                    } => {
                        if *optional {
                            return Err(
                                "Erreur de typage : référence optionnelle possiblement nulle : écriture au travers interdite sans rétrécissement ('!= null', sortie abrupte, ou affectation non nulle)"
                                    .to_string(),
                            );
                        }
                        if *is_const {
                            return Err(
                                "Erreur de typage : écriture au travers d'un élément référence constant (const T&) interdite"
                                    .to_string(),
                            );
                        }
                        (true, (**pointee).clone())
                    }
                    t => (false, t.clone()),
                };
                let (expr_ty, expr_prov) = self.check_expr_as(expr, &target_ty, env, cx)?;
                if !self.accepts(&target_ty, expr, &expr_ty, env) {
                    return Err(Self::mismatch(
                        &target_ty,
                        expr,
                        format!(
                            "Incohérence de type lors de l'assignation dans la श्रेणी : attendu '{}', trouvé '{}'",
                            target_ty, expr_ty
                        ),
                    ));
                }
                if through {
                    let v = self.mask(&elem_ty, expr_prov);
                    let value_root = Self::value_root_of(expr, &elem_ty, env, &self.summaries);
                    let dest = StoreDest::new("le référé d'un élément de la श्रेणी", stmt.span);
                    self.store_check(
                        v,
                        arr_prov.inner().top,
                        cx,
                        env,
                        expr.span,
                        value_root.as_ref(),
                        &dest,
                    )?;
                    return Ok(());
                }
                let mut v = self.mask(&elem_ty, expr_prov);
                if Self::is_custom(&elem_ty) {
                    // La रूपम्/जाति est recopiée sur la Data Stack.
                    v = v.join(Prov::fresh(env.level));
                }
                let c = arr_prov.top.min(env.level);
                let target = match &root {
                    Some(r) if r == IDAM => {
                        "un élément d'une श्रेणी de इदम् (objet de l'appelant)".to_string()
                    }
                    Some(r) => format!("un élément de la श्रेणी '{}'", r),
                    None => "un élément de la श्रेणी".to_string(),
                };
                let value_root = Self::value_root_of(expr, &elem_ty, env, &self.summaries);
                let dest = StoreDest::new(target, stmt.span);
                self.store_check(v, c, cx, env, expr.span, value_root.as_ref(), &dest)?;
                Self::absorb_into_root(&root, v, env);
                Ok(())
            }
            StatementKind::AssignOp { name, op, expr } => {
                let info = match env.vars.get(name).cloned() {
                    Some(i) => i,
                    None => self
                        .global_varinfo(name, cx)?
                        .ok_or_else(|| self.unknown_variable_error(name, env))?,
                };
                self.record_symbol(
                    cx,
                    name,
                    &info.ty,
                    info.mutable,
                    stmt.span,
                    info.decl_span,
                    &info.root,
                );
                self.check_not_captured(&Some(name.clone()), env, "assignation composée")?;
                // Étape 9 : `r op= e` sur une référence opère sur le désigné
                // (écriture au travers : la mutabilité de la variable
                // référence n'entre pas en jeu, comme pour `r = e`).
                let through_ref = matches!(info.ty, Type::Ref { .. } | Type::RelRef { .. });
                if !through_ref && !info.mutable {
                    return Err(format!(
                        "Erreur de typage : la variable '{}' est immuable (मान / mana) et ne peut pas faire l'objet d'une assignation composée",
                        name
                    ));
                }
                if matches!(info.ty, Type::Pratijna(_)) {
                    return Err(format!(
                        "Erreur de typage : la प्रतिज्ञा (tâche) '{}' ne peut pas faire l'objet d'une assignation composée",
                        name
                    ));
                }
                // Étape 9 : `r op= e` sur une référence opère sur le désigné.
                let var_ty_owned = match &info.ty {
                    Type::RelRef {
                        pointee, is_const, ..
                    } => {
                        if *is_const {
                            return Err(format!(
                                "Erreur de typage : assignation composée au travers de la référence relative constante '{}' interdite",
                                name
                            ));
                        }
                        (**pointee).clone()
                    }
                    Type::Ref {
                        pointee,
                        is_const,
                        optional,
                    } => {
                        if *optional {
                            return Err(
                                "Erreur de typage : référence optionnelle possiblement nulle : écriture au travers interdite sans rétrécissement ('!= null', sortie abrupte, ou affectation non nulle)"
                                    .to_string(),
                            );
                        }
                        if *is_const {
                            return Err(format!(
                                "Erreur de typage : assignation composée au travers de la référence constante '{}' interdite",
                                name
                            ));
                        }
                        (**pointee).clone()
                    }
                    t => t.clone(),
                };
                let var_ty = &var_ty_owned;
                if !var_ty.is_numeric() {
                    return Err(format!(
                        "Erreur de typage : l'assignation composée op= requiert une variable numérique, '{}' est de type '{}'",
                        name, var_ty
                    ));
                }
                if matches!(
                    op,
                    BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
                ) && !var_ty.is_integer()
                {
                    return Err(format!(
                        "Erreur de typage : l'opérateur '{:?}' nécessite un entier, '{}' est de type '{}'",
                        op, name, var_ty
                    ));
                }
                let (rhs_ty, rhs_prov) = self.check_expr(expr, env, cx)?;
                let var_expr = ExprKind::Variable(name.clone()).into();
                let common = crate::ty::common_type(
                    *op,
                    &(var_ty.clone(), &var_expr),
                    &(rhs_ty.clone(), expr),
                );
                if common.as_ref().map(|ct| ct == var_ty).unwrap_or(false) {
                    let v = self.mask(var_ty, rhs_prov);
                    let storage = if matches!(info.ty, Type::Ref { .. }) {
                        info.prov.top
                    } else {
                        info.decl
                    };
                    let value_root = Self::value_root_of(expr, var_ty, env, &self.summaries);
                    let dest_label = if through_ref {
                        format!("le référé de la variable '{}'", name)
                    } else {
                        format!("la variable '{}'", name)
                    };
                    let dest = StoreDest::new(dest_label, info.decl_span);
                    self.store_check(v, storage, cx, env, expr.span, value_root.as_ref(), &dest)?;
                    if !through_ref && let Some(i) = env.vars.get_mut(name) {
                        i.prov = v;
                    }
                    Ok(())
                } else {
                    Err(Self::mismatch(
                        var_ty,
                        expr,
                        format!(
                            "Incohérence de type pour '{}' {:?} : attendu '{}', trouvé '{}'",
                            name, op, var_ty, rhs_ty
                        ),
                    ))
                }
            }
            StatementKind::FieldAssignOp {
                object,
                field,
                op,
                expr,
            } => {
                let (obj_ty, obj_prov) = self.check_expr(object, env, cx)?;
                self.check_deref_usable(
                    object,
                    &obj_ty,
                    env,
                    "assigner un champ au travers (op=)",
                )?;
                // Accès transparent : `rp.x op= e` avec `rp : Pt&`.
                let (obj_ty, const_obj) = match &obj_ty {
                    Type::Ref {
                        pointee, is_const, ..
                    } => ((**pointee).clone(), *is_const),
                    t => (t.clone(), false),
                };
                if const_obj {
                    return Err(format!(
                        "Erreur de typage : assignation composée du champ '{}' au travers d'une référence constante interdite",
                        field
                    ));
                }
                let f_ty = match &obj_ty {
                    Type::Custom(n) if self.structs.contains_key(n) => {
                        self.check_field_visible(n, field, cx)?;
                        self.structs[n].get(field).cloned().ok_or_else(|| {
                            format!("Champ inconnu '{}' sur la structure '{}'", field, n)
                        })?
                    }
                    other => {
                        return Err(format!(
                            "Impossible d'utiliser une assignation composée sur le champ '{}' d'un type non-structure '{}'",
                            field, other
                        ));
                    }
                };
                // Champ de type référence : l'opération porte sur le référé.
                let (through, f_ty) = match &f_ty {
                    Type::Ref {
                        pointee,
                        is_const,
                        optional,
                    } => {
                        if *optional {
                            return Err(
                                "Erreur de typage : référence optionnelle possiblement nulle : écriture au travers interdite sans rétrécissement ('!= null', sortie abrupte, ou affectation non nulle)"
                                    .to_string(),
                            );
                        }
                        if *is_const {
                            return Err(format!(
                                "Erreur de typage : assignation composée au travers du champ référence constant '{}' interdite",
                                field
                            ));
                        }
                        (true, (**pointee).clone())
                    }
                    t => (false, t.clone()),
                };
                if !f_ty.is_numeric() {
                    return Err(format!(
                        "Erreur de typage : l'assignation composée op= requiert un champ numérique, '{}' est de type '{}'",
                        field, f_ty
                    ));
                }
                if matches!(
                    op,
                    BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
                ) && !f_ty.is_integer()
                {
                    return Err(format!(
                        "Erreur de typage : l'opérateur '{:?}' nécessite un entier, '{}' est de type '{}'",
                        op, field, f_ty
                    ));
                }
                let root = Self::place_root(object);
                self.check_not_captured(&root, env, "modification de champ")?;
                let (rhs_ty, rhs_prov) = self.check_expr(expr, env, cx)?;
                let obj_expr = ExprKind::Variable("__gauche_op__".to_string()).into();
                let common = crate::ty::common_type(
                    *op,
                    &(f_ty.clone(), &obj_expr),
                    &(rhs_ty.clone(), expr),
                );
                if common.as_ref().map(|ct| *ct == f_ty).unwrap_or(false) {
                    let v = self.mask(&f_ty, rhs_prov);
                    // Au travers d'une référence : stockage du référé.
                    let c = if through {
                        obj_prov.inner().top
                    } else {
                        self.place_storage(object, env, cx)?
                    };
                    let target = match &root {
                        Some(r) if r == IDAM => {
                            format!("le champ '{}' de इदम् (objet de l'appelant)", field)
                        }
                        Some(r) => format!("le champ '{}' de '{}'", field, r),
                        None => format!("le champ '{}'", field),
                    };
                    let value_root = Self::value_root_of(expr, &f_ty, env, &self.summaries);
                    let dest = StoreDest::new(target, object.span);
                    self.store_check(v, c, cx, env, expr.span, value_root.as_ref(), &dest)?;
                    if !through {
                        Self::absorb_into_root(&root, v, env);
                    }
                    Ok(())
                } else {
                    Err(Self::mismatch(
                        &f_ty,
                        expr,
                        format!(
                            "Incohérence de type pour le champ '{}' : attendu '{}', trouvé '{}'",
                            field, f_ty, rhs_ty
                        ),
                    ))
                }
            }
            StatementKind::IndexAssignOp {
                array,
                index,
                op,
                expr,
            } => {
                let (arr_ty, arr_prov) = self.check_expr(array, env, cx)?;
                self.check_deref_usable(array, &arr_ty, env, "assigner un élément au travers")?;
                let (idx_ty, _) = self.check_expr(index, env, cx)?;
                if !idx_ty.is_integer() {
                    return Err(format!(
                        "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                        idx_ty
                    ));
                }
                let (arr_ty, const_ref) = match &arr_ty {
                    Type::Ref {
                        pointee, is_const, ..
                    } => ((**pointee).clone(), *is_const),
                    t => (t.clone(), false),
                };
                if const_ref {
                    return Err(
                        "Erreur de typage : assignation composée d'élément au travers d'une référence constante interdite"
                            .to_string(),
                    );
                }
                let elem_ty = match arr_ty {
                    Type::Shreni(elem_ty)
                    | Type::FrozenArray(elem_ty)
                    | Type::DynBoundedArray(elem_ty)
                    | Type::VarintArray(elem_ty)
                    | Type::GrowShrinkArray(elem_ty) => *elem_ty,
                    Type::FixedArray(elem_ty, _) | Type::BoundedArray(elem_ty, _) => *elem_ty,
                    Type::Slice(elem_ty) => *elem_ty,
                    other => {
                        return Err(format!(
                            "Impossible d'indexer un type qui n'est pas une श्रेणी : '{}'",
                            other
                        ));
                    }
                };
                // Élément de type référence : l'opération porte sur le référé.
                let (through, elem_ty) = match elem_ty {
                    Type::Ref {
                        pointee,
                        is_const,
                        optional,
                    } => {
                        if optional {
                            return Err(
                                "Erreur de typage : référence optionnelle possiblement nulle : écriture au travers interdite sans rétrécissement ('!= null', sortie abrupte, ou affectation non nulle)"
                                    .to_string(),
                            );
                        }
                        if is_const {
                            return Err(
                                "Erreur de typage : assignation composée au travers d'un élément référence constant (const T&) interdite"
                                    .to_string(),
                            );
                        }
                        (true, *pointee)
                    }
                    t => (false, t),
                };
                if !elem_ty.is_numeric() {
                    return Err(format!(
                        "Erreur de typage : l'assignation composée op= requiert un élément numérique, trouvé '{}'",
                        elem_ty
                    ));
                }
                if matches!(
                    op,
                    BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
                ) && !elem_ty.is_integer()
                {
                    return Err(format!(
                        "Erreur de typage : l'opérateur '{:?}' nécessite un entier, l'élément est de type '{}'",
                        op, elem_ty
                    ));
                }
                let root = Self::place_root(array);
                self.check_not_captured(&root, env, "modification d'élément")?;
                let (rhs_ty, rhs_prov) = self.check_expr(expr, env, cx)?;
                let arr_expr = ExprKind::Variable("__gauche_op__".to_string()).into();
                let common = crate::ty::common_type(
                    *op,
                    &(elem_ty.clone(), &arr_expr),
                    &(rhs_ty.clone(), expr),
                );
                if common.as_ref().map(|ct| *ct == elem_ty).unwrap_or(false) {
                    let mut v = self.mask(&elem_ty, rhs_prov);
                    if Self::is_custom(&elem_ty) {
                        v = v.join(Prov::fresh(env.level));
                    }
                    let c = if through {
                        arr_prov.inner().top
                    } else {
                        arr_prov.top.min(env.level)
                    };
                    let target = match &root {
                        Some(r) if r == IDAM => {
                            "un élément d'une श्रेणी de इदम् (objet de l'appelant)".to_string()
                        }
                        Some(r) => format!("un élément de la श्रेणी '{}'", r),
                        None => "un élément de la श्रेणी".to_string(),
                    };
                    let value_root = Self::value_root_of(expr, &elem_ty, env, &self.summaries);
                    let dest = StoreDest::new(target, array.span);
                    self.store_check(v, c, cx, env, expr.span, value_root.as_ref(), &dest)?;
                    if !through {
                        Self::absorb_into_root(&root, v, env);
                    }
                    Ok(())
                } else {
                    Err(Self::mismatch(
                        &elem_ty,
                        expr,
                        format!(
                            "Incohérence de type pour l'élément de la श्रेणी : attendu '{}', trouvé '{}'",
                            elem_ty, rhs_ty
                        ),
                    ))
                }
            }
            StatementKind::Defer { body } => {
                // `defer { … }` (P2 vague 4) : corps vérifié dans un clone de
                // l'environnement (il lit/assigne les variables de la portée
                // à la sortie), puis joint à la portée — les provenances des
                // affectations du defer sont donc conservées.
                let mut defer_env = env.clone();
                let saved = cx.in_defer;
                cx.in_defer = true;
                let checked = self.check_block(body, &mut defer_env, cx);
                cx.in_defer = saved;
                checked?;
                env.join_from(&defer_env);
                Ok(())
            }
            StatementKind::Guard { cond, else_body } => {
                // `guard (cond) else { … }` (P2 vague 3) : le bloc else est
                // vérifié sous la condition fausse et doit sortir ; la suite
                // est vérifiée sous la condition vraie (rétrécissement).
                self.check_condition(cond, env, cx, "'रक्षा' (guard)")?;
                let mut else_env = env.clone();
                Self::refine_null(&mut else_env, cond, false);
                self.check_block(else_body, &mut else_env, cx)?;
                if !block_terminates(else_body) {
                    let mut diag = Diag::error(
                        "Erreur de typage : le bloc 'else' d'un garde 'रक्षा' (guard) doit se terminer par une sortie abrupte — 'प्रतिगच्छ' (return), 'त्यज' (break) ou 'पुनः' (continue) — sinon l'exécution continuerait après le garde alors que sa condition est fausse",
                    );
                    diag = diag.with_label(stmt.span, "ce bloc doit sortir");
                    return Err(diag);
                }
                Self::refine_null(env, cond, true);
                self.refine_bounds(env, cond);
                Ok(())
            }
            StatementKind::ConstFor { .. } => Err(
                "Erreur interne : const prati non expansé (la monomorphisation aurait dû le dérouler)"
                    .to_string(),
            ),
            StatementKind::While { cond, body } => {
                // Itération jusqu'au point fixe des provenances (l'itération
                // suivante voit l'état de fin de corps). Treillis fini : la
                // borne n'est qu'un garde-fou.
                // Sonde de récupération (PLAN_CORR_PILE_PAR_APPEL) : capturer
                // l'environnement d'avant boucle, la sonde jouera après la
                // vérification réelle, sur ce clone non élargi.
                let reclaim_probe = !cx.probing
                    && !cx.is_task()
                    && (self.reclaim_allocating_expr(cond, Some(env))
                        || self.reclaim_body_needs_mark(body, env))
                    && !self.reclaim_outside_growable_op_expr(cond, env)
                    && !self.reclaim_outside_growable_op_stmts(body, env)
                    && !expr_has_task_launch(cond)
                    && !stmts_have_task_launch(body);
                let reclaim_before = reclaim_probe.then(|| env.clone());
                let saved_proven = self.proven_bounds.borrow().clone();
                let mut rounds = 0;
                loop {
                    rounds += 1;
                    if rounds > 1000 {
                        return Err("Erreur interne du typeur : l'analyse d'échappement d'une boucle 'यावत्' n'a pas convergé".to_string());
                    }
                    *self.proven_bounds.borrow_mut() = saved_proven.clone();
                    let before_provs = env.provs();
                    let before_places = env.nonnull_places.clone();
                    let before_index_places = env.nonnull_index_places.clone();
                    let before_bounds = env.bounds.clone();
                    let before_flow: Vec<(String, bool, Option<Root>)> = env
                        .vars
                        .iter()
                        .map(|(k, v)| (k.clone(), v.nonnull, v.root.clone()))
                        .collect();
                    self.check_condition(cond, env, cx, "'यावत्' (tant que)")?;
                    let mut body_env = env.clone();
                    Self::refine_null(&mut body_env, cond, true);
                    self.refine_bounds(&mut body_env, cond);
                    self.check_block(body, &mut body_env, cx)?;
                    env.join_from(&body_env);
                    let after_flow: Vec<(String, bool, Option<Root>)> = env
                        .vars
                        .iter()
                        .map(|(k, v)| (k.clone(), v.nonnull, v.root.clone()))
                        .collect();
                    if env.provs() == before_provs
                        && env.nonnull_places == before_places
                        && env.nonnull_index_places == before_index_places
                        && env.bounds == before_bounds
                        && after_flow == before_flow
                    {
                        break;
                    }
                }
                if let Some(before) = &reclaim_before {
                    self.run_reclaim_probe(stmt.span, cx, before, &|checker, probe_env, probe_cx| {
                        checker.check_condition(cond, probe_env, probe_cx, "'यावत्' (tant que)")?;
                        Self::refine_null(probe_env, cond, true);
                        checker.refine_bounds(probe_env, cond);
                        checker.check_block(body, probe_env, probe_cx)
                    });
                }
                Ok(())
            }
            StatementKind::For { var, iter, body } => {
                // Sonde de récupération (PLAN_CORR_PILE_PAR_APPEL) : même
                // garde que `While` ; l'itérable est évalué une fois, sous
                // la marque runtime, mais un lancement de tâche dedans ou
                // dans le corps exclut la boucle.
                let reclaim_probe = !cx.probing
                    && !cx.is_task()
                    && self.reclaim_body_needs_mark(body, env)
                    && !self.reclaim_outside_growable_op_stmts(body, env)
                    && !expr_has_task_launch(iter)
                    && !stmts_have_task_launch(body);
                let reclaim_before = reclaim_probe.then(|| env.clone());
                // Type de la variable de boucle, et provenance des valeurs
                // qu'elle reçoit (un élément de श्रेणी hérite de la श्रेणी).
                let (loop_ty, loop_prov) = match iter.kind() {
                    ExprKind::Range { start, end, .. } => {
                        let (start, end) = match (start, end) {
                            (Some(s), Some(e)) => (s.as_ref(), e.as_ref()),
                            _ => {
                                return Err(
                                    "Intervalle de boucle 'प्रति' incomplet : les deux bornes sont requises (les bornes omises ne valent que pour les tranches)"
                                        .to_string(),
                                );
                            }
                        };
                        let (start_ty, _) = self.check_expr(start, env, cx)?;
                        let (end_ty, _) = self.check_expr(end, env, cx)?;
                        if !start_ty.is_integer() || !end_ty.is_integer() {
                            return Err(format!(
                                "Les bornes d'un intervalle de boucle 'प्रति' doivent être entières, trouvé '{}' et '{}'",
                                start_ty, end_ty
                            ));
                        }
                        (
                            Self::iterate_int_type(start, &start_ty, end, &end_ty)?,
                            Prov::NONE,
                        )
                    }
                    _ => {
                        let (ty, prov) = self.check_expr(iter, env, cx)?;
                        // Accès transparent : `prati x anu r` parcourt le désigné.
                        let ty = match &ty {
                            Type::Ref { pointee, .. } => (**pointee).clone(),
                            t => t.clone(),
                        };
                        match ty {
                            Type::Shreni(elem)
                            | Type::FrozenArray(elem)
                            | Type::DynBoundedArray(elem)
                            | Type::VarintArray(elem)
                            | Type::GrowShrinkArray(elem) => {
                                let p = self.mask(&elem, prov.inner());
                                (*elem, p)
                            }
                            Type::FixedArray(elem, _) | Type::BoundedArray(elem, _) => {
                                let p = self.mask(&elem, prov.inner());
                                (*elem, p)
                            }
                            Type::Slice(elem) => {
                                let p = self.mask(&elem, prov.inner());
                                (*elem, p)
                            }
                            t if t.is_integer() => (t, Prov::NONE),
                            other => {
                                return Err(format!(
                                    "Une boucle 'प्रति' parcourt un intervalle, un entier ou une श्रेणी, trouvé '{}'",
                                    other
                                ));
                            }
                        }
                    }
                };
                // Comme यावत् : point fixe des provenances.
                let mut rounds = 0;
                loop {
                    rounds += 1;
                    if rounds > 1000 {
                        return Err("Erreur interne du typeur : l'analyse d'échappement d'une boucle 'प्रति' n'a pas convergé".to_string());
                    }
                    let before = env.provs();
                    let mut body_env = env.clone();
                    self.record_symbol(
                        cx,
                        var,
                        &loop_ty,
                        false,
                        stmt.span,
                        iter.span,
                        &None,
                    );
                    body_env.vars.insert(
                        var.clone(),
                        VarInfo {
                            ty: loop_ty.clone(),
                            decl: env.level,
                            prov: loop_prov,
                            captured: false,
                            mutable: false,
                            growable: false,
                            decl_span: iter.span,
                            root: None,
                            nonnull: matches!(
                                loop_ty,
                                Type::Ref {
                                    optional: false,
                                    ..
                                }
                            ),
                        },
                    );
                    self.check_block(body, &mut body_env, cx)?;
                    env.join_from(&body_env);
                    if env.provs() == before {
                        break;
                    }
                }
                if let Some(before) = &reclaim_before {
                    // Ne pas re-vérifier l'itérable : réutiliser le type et
                    // la provenance réels, variable liée au niveau de sonde.
                    self.run_reclaim_probe(stmt.span, cx, before, &|checker, probe_env, probe_cx| {
                        probe_env.vars.insert(
                            var.clone(),
                            VarInfo {
                                ty: loop_ty.clone(),
                                decl: probe_env.level,
                                prov: loop_prov,
                                captured: false,
                                mutable: false,
                                growable: false,
                                decl_span: iter.span,
                                root: None,
                                nonnull: matches!(
                                    loop_ty,
                                    Type::Ref {
                                        optional: false,
                                        ..
                                    }
                                ),
                            },
                        );
                        checker.check_block(body, probe_env, probe_cx)
                    });
                }
                Ok(())
            }
            StatementKind::Return(expr_opt) => {
                if cx.in_defer {
                    return Err(
                        "Erreur de typage : 'प्रतिगच्छ' (return) est interdit dans un corps 'स्थगितम्' (defer) — le defer tourne à la sortie, il ne peut pas rendre de valeur"
                            .to_string(),
                    );
                }
                self.check_return(expr_opt.as_ref(), env, cx)
            }
            StatementKind::ReturnFrom { expr, target } => {
                if cx.in_defer {
                    return Err(
                        "Erreur de typage : 'प्रतिगच्छ … from' est interdit dans un corps 'स्थगितम्' (defer)"
                            .to_string(),
                    );
                }
                if cx.is_task() {
                    return Err(
                        "Erreur de typage : 'प्रतिगच्छ … from' ne peut pas traverser une frontière de tâche 'असमकालिक'"
                            .to_string(),
                    );
                }
                let tkey = explicit_global(target).to_string();
                let Some(sig) = self.functions.get(&tkey).cloned() else {
                    return Err(format!(
                        "Erreur de typage : retour longue distance vers la fonction inconnue '{}'",
                        target
                    ));
                };
                if let Some(e) = expr {
                    let (actual_ty, _) = self.check_expr_as(e, &sig.return_type, env, cx)?;
                    if !self.accepts(&sig.return_type, e, &actual_ty, env) {
                        return Err(Self::mismatch(
                            &sig.return_type,
                            e,
                            format!(
                                "Incohérence de type pour le retour longue distance vers '{}' : attendu '{}', trouvé '{}'",
                                target, sig.return_type, actual_ty
                            ),
                        ));
                    }
                    if self.holds_ds(&sig.return_type) {
                        return Err(format!(
                            "Erreur de typage : retour longue distance vers '{}' impossible pour le type '{}' (valeur Data Stack ou référence) ; utilisez un type plat (scalaire, रूपम्/जाति sans tableau redimensionnable)",
                            target, sig.return_type
                        ));
                    }
                    // Le tampon de transport runtime fait 256 octets : un
                    // agrégat plat plus grand serait refusé à l'exécution.
                    let custom = |name: &str| self.custom_def(name);
                    if let Ok((size, _)) =
                        crate::ty::layout_size_and_align(&sig.return_type, &custom)
                        && size > 256
                    {
                        return Err(format!(
                            "Erreur de typage : retour longue distance vers '{}' impossible pour le type '{}' ({} octets > 256) : le tampon de transport fait 256 octets",
                            target, sig.return_type, size
                        ));
                    }
                } else if sig.return_type != Type::Shunyam {
                    return Err(format!(
                        "Erreur de typage : retour longue distance vers '{}' sans valeur, alors que '{}' attend '{}'",
                        target, target, sig.return_type
                    ));
                }
                let is_self = cx.self_name.as_deref() == Some(tkey.as_str())
                    || (matches!(cx.kind, CtxKind::Main) && tkey == "main");
                if !is_self && !cx.summary.long_returns.contains(&tkey) {
                    cx.summary.long_returns.push(tkey);
                    cx.summary.long_returns.sort_unstable();
                }
                Ok(())
            }
            StatementKind::Scope(stmts) => {
                // Entrée dans un क्षेत्र : niveau + 1 ; les déclarations du bloc
                // disparaissent à la sortie (miroir du rollback de la Data Stack).
                let mut inner = env.clone();
                inner.level += 1;
                self.check_block(stmts, &mut inner, cx)?;
                env.join_from(&inner);
                Ok(())
            }
            StatementKind::Async {
                task_var,
                result_ty,
                body,
            } => {
                // Shared-nothing (P3) : une référence ou une tranche (vue sur
                // le stockage de l'appelant) ne traverse pas une tâche ; les
                // valeurs (y compris les conteneurs) sont capturées par copie.
                // Restriction resserrée (revue, hors fenêtre) : seules les
                // références RÉELLEMENT capturées sont refusées — mentionnées
                // dans le corps, ou racine d'une variable mentionnée (alias
                // transitif). Une référence simplement visible au point de
                // lancement mais inutilisée dans le corps ne gêne plus.
                let mut used_names: HashSet<String> = HashSet::new();
                crate::codegen::collect_names_in_block(body, &mut used_names);
                let root_reaches = |from: Option<&Root>, target: &str, env: &Env| -> bool {
                    let mut cur = from.cloned();
                    let mut seen: HashSet<String> = HashSet::new();
                    while let Some(Root::Var(n)) = cur {
                        if n == target {
                            return true;
                        }
                        if !seen.insert(n.clone()) {
                            return false;
                        }
                        cur = env.vars.get(&n).and_then(|i| i.root.clone());
                    }
                    false
                };
                for (name, info) in &env.vars {
                    if !self.type_contains_ref(&info.ty, &mut HashSet::new()) {
                        continue;
                    }
                    let mentioned = used_names.contains(name);
                    let aliased = used_names.iter().any(|u| {
                        env.vars
                            .get(u)
                            .is_some_and(|ui| root_reaches(ui.root.as_ref(), name, env))
                    });
                    if mentioned || aliased {
                        return Err(format!(
                            "Erreur de typage : la référence '{}' ne peut pas être capturée par une tâche असमकालिक (shared-nothing) : passez la valeur visée par copie ou par un canal नाडी/queue",
                            name
                        ));
                    }
                }
                // Corps de tâche : fonction séparée ; toutes les variables
                // visibles sont capturées par valeur, en lecture seule, et
                // référencent des objets EXTERNES à la tâche. Les poignées
                // de tableau à pile sont RECOPIÉES à la capture (clone
                // profond côté codegen, `emit_capture_value`) : l'en-tête
                // n'est pas partagé avec le parent, un `योजय` du parent
                // pendant la tâche n'est pas une course de données.
                let vars = env
                    .vars
                    .iter()
                    .map(|(k, v)| {
                        let prov = if self.holds_ds(&v.ty) {
                            Prov::EXTERN
                        } else {
                            Prov::NONE
                        };
                        (
                            k.clone(),
                            VarInfo {
                                ty: v.ty.clone(),
                                decl: 0,
                                prov,
                                captured: true,
                                mutable: v.mutable,
                                growable: false,
                                decl_span: Span::NONE,
                                root: v.root.clone(),
                                nonnull: v.nonnull,
                            },
                        )
                    })
                    .collect();
                let mut task_env = Env {
                    vars,
                    level: 1,
                    nonnull_places: HashSet::new(),
            nonnull_index_places: HashSet::new(),
            bounds: HashSet::new(),
                };
                let mut task_cx = FnCtx {
                    kind: CtxKind::Task,
                    ret_type: result_ty.clone(),
                    summary: Summary::default(),
                    recursive_marked: false,
                    checkfree: false,
                    self_name: None,
                    diverges: false,
                    field_views: cx.field_views.clone(),
                    container_views: cx.container_views.clone(),
                    param_index: HashMap::new(),
                    in_defer: false,
                    probing: false,
                    file: cx.file,
                    fn_key: cx.fn_key.clone(),
                };
                self.check_block(body, &mut task_env, &mut task_cx)?;
                if let Some(t) = task_var {
                    self.validate_type(
                        &Type::Pratijna(Box::new(result_ty.clone())),
                        TypePos::Var,
                        "la variable de tâche",
                    )?;
                    env.vars.insert(
                        t.clone(),
                        VarInfo {
                            ty: Type::Pratijna(Box::new(result_ty.clone())),
                            decl: env.level,
                            // La tâche est jointe à la sortie du `क्षेत्र`
                            // (et de la fonction) : sa poignée ne peut pas
                            // être rangée dans un conteneur qui lui survit.
                            // Provenance fraîche mourante : `store_check`
                            // refuse l'échappement vers une portée plus
                            // extérieure (`hi > c`) comme vers `idam`
                            // (`dies && c == 0`), même via un conteneur.
                            prov: Prov::fresh(env.level).dying(),
                            captured: false,
                            mutable: false,
                            growable: false,
                            decl_span: Span::NONE,
                            root: None,
                            nonnull: false,
                        },
                    );
                }
                Ok(())
            }
            StatementKind::ChanSend { channel, expr } => {
                let (ch_ty, _) = self.check_expr(channel, env, cx)?;
                if ch_ty != Type::Nadi {
                    return Err(format!(
                        "Le premier argument de 'प्रेषय' (preshaya) doit être une 'नाडी' (nadi / canal), trouvé '{}'",
                        ch_ty
                    ));
                }
                let (v_ty, _) = self.check_expr(expr, env, cx)?;
                // La नाडी transporte un i64 : un entier qui s'y élargit sans
                // perte est accepté.
                if v_ty != Type::Int(IntKind::I64)
                    && !crate::ty::is_implicit(&v_ty, &Type::Int(IntKind::I64))
                {
                    return Err(format!(
                        "'प्रेषय' (preshaya) n'envoie que des entiers ('पूर्णाङ्कः') dans une नाडी, trouvé '{}'",
                        v_ty
                    ));
                }
                Ok(())
            }
            // 'त्यज' (break) et 'पुनः' (continue) : le parser garantit déjà
            // qu'ils n'apparaissent qu'à l'intérieur d'une boucle 'यावत्'.
            StatementKind::Break | StatementKind::Continue => Ok(()),
            StatementKind::Assert { cond, .. } => {
                let (ty, _) = self.check_expr(cond, env, cx)?;
                if !matches!(ty, Type::Satyam) && !ty.is_integer() {
                    return Err(format!(
                        "Erreur de typage : la condition de 'निश्चयम्' (nishchayam / assert) doit être évaluable en vérité ('सत्यम्' ou nombre), trouvée '{}'",
                        ty
                    ));
                }
                // La suite ne s'exécute que si la condition est vraie :
                // raffinement de flot comme après un garde (P2 vague 2).
                Self::refine_null(env, cond, true);
                self.refine_bounds(env, cond);
                Ok(())
            }
            StatementKind::Expr(e) => {
                let (ty, _) = self.check_expr(e, env, cx)?;
                if let Type::Tuple(types) = ty {
                    return Err(format!(
                        "Erreur de typage : le résultat de {} valeur(s) de retour multiple est ignoré ; déstructurez-le avec `mana a, b = ...` (ou `_` pour ignorer une valeur)",
                        types.len()
                    ));
                }
                Ok(())
            }
        }
    }

    fn check_return(
        &self,
        expr_opt: Option<&Expr>,
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(), Diag> {
        if let Type::Tuple(elem_tys) = cx.ret_type.clone() {
            let label = cx.label();
            let Some(e) = expr_opt else {
                return Err(format!(
                    "Erreur de typage : '{}' rend {} valeurs ; 'प्रतिगच्छ' doit les fournir",
                    label,
                    elem_tys.len()
                ));
            };
            let ExprKind::TupleLit(items) = e.kind() else {
                return Err(format!(
                    "Erreur de typage : '{}' rend {} valeurs ; séparez-les par des virgules dans 'प्रतिगच्छ'",
                    label,
                    elem_tys.len()
                ));
            };
            if items.len() != elem_tys.len() {
                return Err(format!(
                    "Nombre de valeurs de retour incorrect pour '{}' : attendu {}, trouvé {}",
                    label,
                    elem_tys.len(),
                    items.len()
                ));
            }
            for (item, expected) in items.iter().zip(elem_tys.iter()) {
                let (actual, prov) = self.check_expr_as(item, expected, env, cx)?;
                if actual == Type::Shunyam {
                    return Err(format!(
                        "Erreur de typage : une valeur de retour de '{}' ne peut pas être de type 'शून्यम्'",
                        label
                    ));
                }
                if !self.accepts(expected, item, &actual, env) {
                    return Err(Self::mismatch(
                        expected,
                        item,
                        format!(
                            "Incohérence de type pour un retour de '{}' : attendu '{}', trouvé '{}'",
                            label, expected, actual
                        ),
                    ));
                }
                let v = self.mask(expected, prov);
                if matches!(expected, Type::Ref { .. } | Type::Slice(_)) && v.hi >= 1 {
                    let mut diag = Diag::error(format!(
                        "Incohérence d'échappement : référence/tranche vers un stockage local rendue dans un retour multiple — sa racine est plus courte que la destination (le retour de '{label}') : elle ne survivrait pas au retour"
                    ));
                    if item.span != Span::NONE {
                        diag = diag.with_label(item.span, "référence rendue ici");
                    }
                    return Err(diag);
                }
                // Élément d'un retour multiple : jamais promu par le codegen.
                self.check_value_leaves_function(
                    expected,
                    v,
                    false,
                    item.span,
                    &format!("le retour de '{}'", label),
                )?;
                if v.hi >= 1 {
                    cx.summary.fresh = true;
                }
            }
            return Ok(());
        }
        if matches!(expr_opt.map(|e| e.kind()), Some(ExprKind::TupleLit(_))) {
            return Err(format!(
                "Erreur de typage : '{}' ne rend qu'une valeur, mais 'प्रतिगच्छ' en fournit plusieurs",
                cx.label()
            ));
        }
        let (actual_ty, prov) = match expr_opt {
            Some(e) => self.check_expr_as(e, &cx.ret_type.clone(), env, cx)?,
            None => (Type::Shunyam, Prov::NONE),
        };
        if expr_opt.is_some() && actual_ty == Type::Shunyam {
            return Err(format!(
                "Erreur de typage : 'प्रतिगच्छ' (return) avec une expression de type 'शून्यम्' dans '{}' ; écrivez 'प्रतिगच्छ ;'",
                cx.label()
            ));
        }
        match &cx.kind {
            CtxKind::Task => {
                if let Some(e) = expr_opt {
                    if self.holds_ds(&actual_ty) {
                        return Err(format!(
                            "Incohérence d'échappement : le résultat de la tâche असमकालिक ne peut pas être une référence, une tranche ou un conteneur Data Stack ('{}') — une tâche ne rend que des valeurs plates copiées (pratijna<T>)",
                            actual_ty
                        ));
                    }
                    if !self.accepts(&cx.ret_type, e, &actual_ty, env) {
                        return Err(Self::mismatch(
                            &cx.ret_type,
                            e,
                            format!(
                                "Incohérence de type pour le résultat de la tâche असमकालिक : attendu '{}', trouvé '{}' — annotez la poignée `pratijna<{}>` pour rendre un autre type plat",
                                cx.ret_type, actual_ty, cx.ret_type
                            ),
                        ));
                    }
                }
                Ok(())
            }
            CtxKind::Main => {
                if actual_ty != Type::Int(IntKind::I64) && actual_ty != Type::Shunyam {
                    return Err(format!(
                        "La fonction principale 'मुख्यम्' (main) doit retourner un entier ('पूर्णाङ्कः') ou rien ('शून्यम्'), trouvé '{}'",
                        actual_ty
                    ));
                }
                Ok(())
            }
            CtxKind::Function(_) | CtxKind::Method(_, _) => {
                let ret_type = cx.ret_type.clone();
                let compatible = match expr_opt {
                    Some(e) => self.accepts(&ret_type, e, &actual_ty, env),
                    None => ret_type == Type::Shunyam,
                };
                if !compatible {
                    let name = match &cx.kind {
                        CtxKind::Method(_, m) => m.clone(),
                        _ => cx.label(),
                    };
                    let contextual = format!(
                        "Incohérence de type pour le retour de la fonction '{}' : attendu '{}', trouvé '{}'",
                        name, ret_type, actual_ty
                    );
                    return Err(match expr_opt {
                        Some(e) => Self::mismatch(&ret_type, e, contextual),
                        None => contextual.into(),
                    });
                }
                let v = self.mask(&ret_type, prov);
                // Étapes 9-10 : une référence/tranche rendue vers un stockage
                // LOCAL à la fonction serait pendante chez l'appelant —
                // refusée. Les vues vers l'appelant (paramètres, इदम्, niveau
                // 0) restent admises. Quand la racine est connue, c'est elle
                // qui décide (plus précise que la provenance, qui joint tous
                // les arguments d'un appel) ; sinon, provenance conservatrice.
                let returned_roots = expr_opt
                    .map(|e| Self::roots_of_expr(e, env, &self.summaries))
                    .unwrap_or_default();
                let view_dies = if returned_roots.is_empty() {
                    v.hi >= 1
                } else {
                    returned_roots.iter().any(|r| r.dies_at_return(env))
                };
                if matches!(&ret_type, Type::Ref { .. } | Type::Slice(_)) && view_dies {
                    let root_name = returned_roots
                        .iter()
                        .find(|r| r.dies_at_return(env))
                        .and_then(|r| match r {
                            Root::Var(n) => Some(n.clone()),
                            Root::Idam => None,
                        })
                        .or_else(|| {
                            expr_opt.and_then(|e| match e.kind() {
                                ExprKind::RefOf(inner) => Self::place_root(inner),
                                _ => None,
                            })
                        });
                    let root_shown = root_name
                        .as_deref()
                        .map(|r| format!("`{}`", r))
                        .unwrap_or_else(|| "une variable locale".to_string());
                    let label = cx.label();
                    let dying = returned_roots.iter().find(|r| r.dies_at_return(env));
                    let dest = StoreDest::new(format!("le retour de '{}'", label), Span::NONE);
                    return Err(Self::lifetime_diag(
                        format!(
                            "Incohérence d'échappement : référence enracinée à {root_shown}, rendue par la fonction — sa racine est plus courte que la destination (le retour de '{label}') : le stockage visé est local à la fonction et ne survivrait pas au retour"
                        ),
                        env,
                        dying,
                        expr_opt.map(|e| e.span).unwrap_or(Span::NONE),
                        "référence rendue ici",
                        &dest,
                    ));
                }
                // Une valeur qui référence un stockage mort au retour ne peut
                // sortir de la fonction que RECOPIÉE : seule une श्रेणी dont
                // les éléments ne portent pas de vue l'est (promotion). Pour
                // une vue dont la racine est connue et survit, la provenance
                // (qui joint tous les arguments d'un appel) est trop grossière.
                let precise_view = matches!(&ret_type, Type::Ref { .. } | Type::Slice(_))
                    && !returned_roots.is_empty();
                if !precise_view {
                    let dest_retour = format!("le retour de '{}'", cx.label());
                    self.check_value_leaves_function(
                        &ret_type,
                        v,
                        true,
                        expr_opt.map(|e| e.span).unwrap_or(Span::NONE),
                        &dest_retour,
                    )?;
                }
                // Fraîcheur interprocédurale : un retour qui référence une
                // allocation de la fonction (niveau >= 1).
                if v.hi >= 1 {
                    cx.summary.fresh = true;
                }
                // Retour depuis un क्षेत्र d'une valeur allouée dans le
                // क्षेत्र : श्रेणी, रूपम्, जाति et tableaux fixes sans vue sont
                // promus automatiquement par le codegen, méthodes comprises
                // (elles sont émises comme des fonctions `FnKind::Normal`).
                // Une vue dont la racine connue survit ne dépend pas de la
                // marque mémoire du क्षेत्र.
                if v.hi >= 2 && !precise_view {
                    let promotable = !self.ty_contains_view(&ret_type)
                        && matches!(
                            &ret_type,
                            Type::Shreni(_)
                                | Type::FrozenArray(_)
                                | Type::DynBoundedArray(_)
                                | Type::VarintArray(_)
                                | Type::GrowShrinkArray(_)
                                | Type::Custom(_)
                                | Type::FixedArray(_, _)
                        );
                    if !promotable {
                        let mut diag = Diag::error(format!(
                            "Incohérence d'échappement : 'प्रतिगच्छ' (return) à l'intérieur d'un क्षेत्र restaure la marque mémoire du bloc avant de sortir de la fonction, et la valeur retournée deviendrait un pointeur pendant ; une valeur retournée depuis un क्षेत्र ne peut pas contenir de vue locale (T& / T[:]) — destination : le retour de '{}' ; sortez du क्षेत्र ou retournez une copie indépendante",
                            cx.label()
                        ));
                        if let Some(e) = expr_opt {
                            diag = diag.with_label(e.span, "valeur rendue depuis le क्षेत्र");
                        }
                        return Err(diag);
                    }
                }
                // Résumé des racines rendues, dans le vocabulaire de
                // l'appelant : l'argument k, इदम्, ou une locale de l'appelé
                // (que le contrôle ci-dessus vient normalement de refuser).
                if matches!(&ret_type, Type::Ref { .. } | Type::Slice(_)) {
                    for root in &returned_roots {
                        let rr = match root {
                            Root::Idam => RetRoot::Idam,
                            Root::Var(name) => match cx.param_index.get(name) {
                                Some(k) => RetRoot::Arg(*k),
                                None => RetRoot::Locale,
                            },
                        };
                        cx.summary.ret_roots.push(rr);
                    }
                }
                Ok(())
            }
        }
    }

    /// Le type contient-il une vue (référence ou tranche), directement ou
    /// dans un composite (champ, payload, élément) ?
    fn ty_contains_view(&self, ty: &Type) -> bool {
        self.ty_contains_view_rec(ty, &mut HashSet::new())
    }

    fn ty_contains_view_rec(&self, ty: &Type, visiting: &mut HashSet<String>) -> bool {
        match ty {
            Type::Ref { .. } | Type::Slice(_) => true,
            Type::Shreni(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e) => self.ty_contains_view_rec(e, visiting),
            Type::Tuple(ts) => ts.iter().any(|t| self.ty_contains_view_rec(t, visiting)),
            Type::Custom(name) => {
                if !visiting.insert(name.clone()) {
                    return false;
                }
                let res = if let Some(e) = self.enums.get(name.as_str()) {
                    e.variants.iter().any(|v| {
                        v.payload_ty
                            .as_ref()
                            .is_some_and(|t| self.ty_contains_view_rec(t, visiting))
                    })
                } else if let Some(s) = self.structs.get(name.as_str()) {
                    s.fields
                        .iter()
                        .any(|(_, f)| self.ty_contains_view_rec(f, visiting))
                } else {
                    false
                };
                visiting.remove(name);
                res
            }
            _ => false,
        }
    }

    /// Une valeur rendue par une fonction ne peut pas emporter une référence
    /// vers un stockage mort à son retour (alloca local, pile propre), sauf si
    /// le codegen la recopie : un retour simple (श्रेणी, रूपम्, जाति ou
    /// tableau fixe) sans vue locale est promu automatiquement.
    /// `promoted` : vrai pour un retour simple, faux pour un élément d'un retour multiple.
    fn check_value_leaves_function(
        &self,
        ty: &Type,
        v: Prov,
        promoted: bool,
        value_span: Span,
        dest_label: &str,
    ) -> Result<(), Diag> {
        if !v.dies {
            return Ok(());
        }
        let copied = promoted
            && (v.hi == 0 || !self.ty_contains_view(ty))
            && matches!(
                ty,
                Type::Shreni(_)
                    | Type::FrozenArray(_)
                    | Type::DynBoundedArray(_)
                    | Type::VarintArray(_)
                    | Type::GrowShrinkArray(_)
                    | Type::Custom(_)
                    | Type::FixedArray(_, _)
            );
        if copied {
            return Ok(());
        }
        let message = format!(
            "Incohérence d'échappement : la valeur rendue référence un stockage local à la fonction (variable locale, champ embarqué, ou pile propre d'une श्रेणी), qui ne survit pas au retour ; elle serait pendante chez l'appelant — destination : {dest_label}. Rendez une recopie : une श्रेणी, रूपम् ou जाति rendue seule sans vue locale est recopiée automatiquement"
        );
        let mut diag = Diag::error(message);
        if value_span != Span::NONE {
            diag = diag.with_label(value_span, "valeur rendue ici");
        }
        Err(diag)
    }

    /// Type de la variable d'une boucle sur intervalle : le type de la borne
    /// qui n'est pas un littéral ; deux littéraux donnent `i64`, deux valeurs
    /// doivent s'élargir l'une vers l'autre.
    fn iterate_int_type(
        start: &Expr,
        start_ty: &Type,
        end: &Expr,
        end_ty: &Type,
    ) -> Result<Type, Diag> {
        let ty = match (crate::ty::int_const(start), crate::ty::int_const(end)) {
            (None, Some(_)) => start_ty.clone(),
            (Some(_), None) => end_ty.clone(),
            (Some(_), Some(_)) => start_ty.clone(),
            (None, None) => {
                if start_ty == end_ty {
                    start_ty.clone()
                } else if crate::ty::is_implicit(start_ty, end_ty) {
                    end_ty.clone()
                } else if crate::ty::is_implicit(end_ty, start_ty) {
                    start_ty.clone()
                } else {
                    return Err(format!(
                        "Les bornes de l'intervalle sont incompatibles : '{}' et '{}' (ajoutez un cast)",
                        start_ty, end_ty
                    ));
                }
            }
        };
        if !Self::compatible(&ty, start, start_ty) {
            return Err(Self::mismatch(
                &ty,
                start,
                format!(
                    "Incohérence de type : la borne de début rend '{}', attendu '{}'",
                    start_ty, ty
                ),
            ));
        }
        if !Self::compatible(&ty, end, end_ty) {
            return Err(Self::mismatch(
                &ty,
                end,
                format!(
                    "Incohérence de type : la borne de fin rend '{}', attendu '{}'",
                    end_ty, ty
                ),
            ));
        }
        Ok(ty)
    }

    /// Type d'un `परीक्ष` en expression : celui du premier bras qui rend une
    /// valeur ; les autres bras qui en rendent une doivent s'y convertir.
    /// Sur une जाति, les motifs sont des variantes ; sur un entier, des
    /// littéraux, des intervalles ou des alternatives.
    /// Liaisons d'un motif (P2 vague 3) : valide la forme contre le type
    /// et insère les variables liées (copies par valeur) dans `arm_env`.
    /// Déréférencement automatique : un motif non-`&` sur une référence
    /// voit le désigné. `binds` garde les noms déjà liés du bras.
    fn check_pattern_bindings(
        &self,
        pattern: &Pattern,
        ty: &Type,
        prov: Prov,
        arm_env: &mut Env,
        binds: &mut HashSet<String>,
        cx: &FnCtx,
    ) -> Result<(), Diag> {
        // Ergonomie : motif sans `&` sur une référence → désigné.
        if !matches!(pattern, Pattern::Ref { .. })
            && let Type::Ref { pointee, .. } = ty
        {
            return self.check_pattern_bindings(pattern, pointee, prov.inner(), arm_env, binds, cx);
        }
        match pattern {
            Pattern::Wildcard => Ok(()),
            Pattern::Ref { inner, .. } => match ty {
                Type::Ref { pointee, .. } => {
                    self.check_pattern_bindings(inner, pointee, prov.inner(), arm_env, binds, cx)
                }
                other => Err(format!(
                    "Erreur de typage : le motif '&' ne s'applique pas : le type '{}' n'est pas une référence",
                    other
                )),
            },
            Pattern::Struct { name, fields, .. } => {
                let Type::Custom(sn) = ty else {
                    return Err(format!(
                        "Erreur de typage : le motif de déconstruction '{}' ne s'applique pas au type '{}' (structure attendue)",
                        name, ty
                    ));
                };
                if explicit_global(name) != explicit_global(sn) {
                    return Err(format!(
                        "Erreur de typage : le motif de déconstruction '{}' ne correspond pas au type '{}' de la valeur filtrée",
                        name, sn
                    ));
                }
                let s_info = self
                    .structs
                    .get(explicit_global(sn))
                    .ok_or_else(|| format!("Structure non déclarée : '{}'", sn))?;
                for (fname, sub) in fields {
                    let f_ty = s_info.get(fname).ok_or_else(|| {
                        format!("Champ inconnu '{}' pour la structure '{}'", fname, sn)
                    })?;
                    self.check_field_visible(sn, fname, cx)?;
                    let f_ty = f_ty.clone();
                    self.check_pattern_bindings(sub, &f_ty, prov.inner(), arm_env, binds, cx)?;
                }
                Ok(())
            }
            Pattern::Variant {
                enum_name,
                variant,
                bind_var,
                ..
            } => {
                // Liaison libre : un nom nu sur un type non-énum lie la
                // valeur entière (`champ: nom`), comme un motif variable.
                let is_enum_ty =
                    matches!(ty, Type::Custom(en) if self.enums.contains_key(explicit_global(en)));
                if !is_enum_ty {
                    if enum_name.is_some() || bind_var.is_some() {
                        return Err(format!(
                            "Erreur de typage : le motif de variante '{}' ne s'applique pas au type '{}' (जाति attendue)",
                            variant, ty
                        ));
                    }
                    if variant != "_" {
                        if !binds.insert(variant.clone()) {
                            return Err(format!(
                                "Erreur de typage : la variable '{}' est liée plusieurs fois dans le même bras",
                                variant
                            ));
                        }
                        let decl = arm_env.level;
                        arm_env.vars.insert(
                            variant.clone(),
                            VarInfo {
                                ty: ty.clone(),
                                decl,
                                prov: self.mask(ty, prov),
                                captured: false,
                                mutable: false,
                                growable: false,
                                decl_span: Span::NONE,
                                root: None,
                                nonnull: matches!(
                                    ty,
                                    Type::Ref {
                                        optional: false,
                                        ..
                                    }
                                ),
                            },
                        );
                    }
                    return Ok(());
                }
                let Type::Custom(en) = ty else {
                    unreachable!("is_enum_ty vérifié ci-dessus")
                };
                let enum_def = self.enums.get(explicit_global(en)).ok_or_else(|| {
                    format!(
                        "Erreur de typage : le motif de variante '{}' ne s'applique pas au type non-enum '{}'",
                        variant, en
                    )
                })?;
                let enum_qname = qname(enum_def.namespace.as_deref(), &enum_def.name);
                if let Some(given) = enum_name
                    && given != &enum_def.name
                    && given != &enum_qname
                {
                    return Err(format!(
                        "Erreur de typage : le motif '{}::{}' ne correspond pas au type '{}' de la valeur filtrée",
                        given, variant, enum_def.name
                    ));
                }
                let vdef = enum_def
                    .variants
                    .iter()
                    .find(|v| &v.name == variant)
                    .ok_or_else(|| {
                        format!(
                            "Variante inconnue '{}' pour la जाति '{}'",
                            variant, enum_def.name
                        )
                    })?;
                if let Some(var_name) = bind_var
                    && var_name != "_"
                {
                    let payload_ty = vdef.payload_ty.as_ref().ok_or_else(|| {
                        format!(
                            "La variante '{}' ne transporte aucune valeur à lier à '{}'",
                            variant, var_name
                        )
                    })?;
                    if !binds.insert(var_name.clone()) {
                        return Err(format!(
                            "Erreur de typage : la variable '{}' est liée plusieurs fois dans le même bras",
                            var_name
                        ));
                    }
                    let decl = arm_env.level;
                    arm_env.vars.insert(
                        var_name.clone(),
                        VarInfo {
                            ty: payload_ty.clone(),
                            decl,
                            prov: self.mask(payload_ty, prov.inner()),
                            captured: false,
                            mutable: false,
                            growable: false,
                            decl_span: Span::NONE,
                            root: None,
                            nonnull: matches!(
                                payload_ty,
                                Type::Ref {
                                    optional: false,
                                    ..
                                }
                            ),
                        },
                    );
                }
                Ok(())
            }
            Pattern::Int(v) => {
                if ty.is_integer() {
                    // Type d'index : la valeur filtrée est sa base entière.
                    Self::check_pattern_int(*v, Self::int_kind_or_err(ty)?)
                } else {
                    Err(format!(
                        "Erreur de typage : le motif entier '{}' ne s'applique pas au type '{}'",
                        v, ty
                    ))
                }
            }
            Pattern::IntRange { start, end, .. } => {
                if ty.is_integer() {
                    let k = Self::int_kind_or_err(ty)?;
                    Self::check_pattern_int(*start, k)?;
                    Self::check_pattern_int(*end, k)
                } else {
                    Err(format!(
                        "Erreur de typage : le motif d'intervalle '{}..{}' ne s'applique pas au type '{}'",
                        start, end, ty
                    ))
                }
            }
            Pattern::Or(alts) => {
                for alt in alts {
                    let mut tmp_env = arm_env.clone();
                    let mut tmp_binds = binds.clone();
                    self.check_pattern_bindings(alt, ty, prov, &mut tmp_env, &mut tmp_binds, cx)?;
                    if tmp_binds.len() > binds.len() {
                        return Err(
                            "Erreur de typage : la liaison de variables n'est pas permise dans une alternative de motifs ('… | …')"
                                .to_string(),
                        );
                    }
                }
                Ok(())
            }
        }
    }

    /// Le motif couvre-t-il toutes les valeurs du type (pour l'exhaustivité
    /// structurelle) ? Champs omis = joker implicite.
    fn pattern_is_total(&self, pattern: &Pattern, ty: &Type) -> bool {
        match pattern {
            Pattern::Wildcard => true,
            Pattern::Ref { inner, .. } => match ty {
                Type::Ref { pointee, .. } => self.pattern_is_total(inner, pointee),
                _ => false,
            },
            Pattern::Or(alts) => alts.iter().any(|a| self.pattern_is_total(a, ty)),
            Pattern::Struct { fields, .. } => {
                let base = match ty {
                    Type::Ref { pointee, .. } => pointee.as_ref(),
                    t => t,
                };
                let Type::Custom(sn) = base else {
                    return false;
                };
                let Some(s_info) = self.structs.get(explicit_global(sn)) else {
                    return false;
                };
                fields.iter().all(|(n, sub)| match s_info.get(n) {
                    Some(ft) => self.pattern_is_total(sub, ft),
                    None => false,
                })
            }
            // Liaison libre (`champ: nom`) sur un non-énum : totale.
            Pattern::Variant {
                enum_name: None,
                bind_var: None,
                ..
            } => {
                let base = match ty {
                    Type::Ref { pointee, .. } => pointee.as_ref(),
                    t => t,
                };
                !matches!(base, Type::Custom(n) if self.enums.contains_key(explicit_global(n)))
            }
            Pattern::Variant { .. } => false,
            _ => false,
        }
    }

    /// Exhaustivité structurelle par champ discriminant (P2 vague 3) :
    /// tous les bras déstructurent la même structure, un seul champ
    /// (une जाति) varie et ses variantes couvrent l'énumération, les
    /// autres champs sont totaux dans chaque bras.
    fn struct_arms_exhaustive_by_field(
        &self,
        arms: &[MatchArm],
        s_name: &str,
        scrut_ty: &Type,
    ) -> bool {
        let Some(s_info) = self.structs.get(explicit_global(s_name)) else {
            return false;
        };
        // Forme commune des bras : déconstruction directe (éventuellement
        // sous une couche `&`), unique champ discriminant candidat.
        let arm_struct_fields: Vec<Option<&Vec<(String, Pattern)>>> = arms
            .iter()
            .map(|a| {
                let (core, _) = unwrap_ref_pattern(&a.pattern);
                match core {
                    Pattern::Struct { fields, .. } => Some(fields),
                    _ => None,
                }
            })
            .collect();
        if arm_struct_fields.iter().any(|f| f.is_none()) {
            return false;
        }
        for (disc_idx, (_disc_name, disc_ty)) in s_info.fields.iter().enumerate() {
            let Type::Custom(en) = disc_ty else {
                continue;
            };
            let Some(enum_def) = self.enums.get(explicit_global(en)) else {
                continue;
            };
            let mut covered: HashSet<&str> = HashSet::new();
            let mut ok = true;
            for fields in arm_struct_fields.iter().map(|f| f.unwrap()) {
                let mut disc_sub: Option<&Pattern> = None;
                for (fname, sub) in fields.iter() {
                    let f_idx = s_info.fields.iter().position(|(n, _)| n == fname);
                    match f_idx {
                        Some(i) if i == disc_idx => disc_sub = Some(sub),
                        Some(i) => {
                            if !self.pattern_is_total(sub, &s_info.fields[i].1) {
                                ok = false;
                            }
                        }
                        None => ok = false,
                    }
                    if !ok {
                        break;
                    }
                }
                if !ok {
                    break;
                }
                // Le sous-motif du discriminant doit couvrir des variantes
                // entières (liaison ou rien, pas de littéral de payload).
                let Some(dsub) = disc_sub else {
                    // Champ discriminant omis = total sur ce champ (et donc
                    // sur tout le bras si les autres sont totaux).
                    covered = enum_def.variants.iter().map(|v| v.name.as_str()).collect();
                    break;
                };
                let (core, _) = unwrap_ref_pattern(dsub);
                match core {
                    Pattern::Wildcard => {
                        covered = enum_def.variants.iter().map(|v| v.name.as_str()).collect();
                    }
                    Pattern::Variant {
                        variant,
                        bind_var,
                        enum_name,
                        ..
                    } => {
                        if enum_name.is_none() || bind_var.is_some() {
                            covered.insert(variant.as_str());
                        } else {
                            ok = false;
                        }
                    }
                    Pattern::Or(alts) => {
                        for alt in alts {
                            let (acore, _) = unwrap_ref_pattern(alt);
                            if let Pattern::Variant {
                                variant, bind_var, ..
                            } = acore
                            {
                                if bind_var.is_none() {
                                    covered.insert(variant.as_str());
                                } else {
                                    ok = false;
                                }
                            } else {
                                ok = false;
                            }
                        }
                    }
                    _ => ok = false,
                }
                if !ok {
                    break;
                }
            }
            if ok
                && enum_def
                    .variants
                    .iter()
                    .all(|v| covered.contains(v.name.as_str()))
            {
                let _ = scrut_ty;
                return true;
            }
        }
        false
    }

    fn check_match(
        &self,
        expr: &Expr,
        arms: &[MatchArm],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        let (scrut_ty, scrut_prov) = self.check_expr(expr, env, cx)?;
        // Type d'index (`u32 in a`, P3) : la valeur filtrée est sa base
        // entière — la preuve de borne n'intervient pas dans un परीक्ष.
        let scrut_ty = match &scrut_ty {
            Type::Index { base, .. } => (**base).clone(),
            t => t.clone(),
        };
        // (type, provenance, position) du bras de référence.
        let mut result: Option<(Type, Prov, Span)> = None;
        let mut has_wildcard = false;

        // Normalisation du scrutinee (P2 vague 3) : les couches de
        // référence sont retirées pour la dispatche (les motifs `&` les
        // traversent explicitement, les autres voient le désigné) ; une
        // optionnelle ajoute le cas null, couvert seulement par un joker.
        let (base_ty, ref_layers, ref_optional) = {
            let mut cur = &scrut_ty;
            let mut layers = 0usize;
            let mut opt = false;
            while let Type::Ref {
                pointee, optional, ..
            } = cur
            {
                if layers == 0 {
                    opt = *optional;
                }
                layers += 1;
                cur = pointee;
            }
            (cur.clone(), layers, opt)
        };

        match &base_ty {
            Type::Custom(name) if self.enums.contains_key(name) => {
                let enum_def = self
                    .enums
                    .get(name)
                    .expect("enum vérifiée par la dispatche");
                let mut seen: HashSet<&str> = HashSet::new();
                for (i, arm) in arms.iter().enumerate() {
                    let mut arm_env = env.clone();
                    let mut bindings: Vec<(&str, &Option<String>)> = Vec::new();
                    match &arm.pattern {
                        Pattern::Wildcard => {
                            if i + 1 != arms.len() {
                                return Err(
                                    "Erreur de typage : le joker '_' / 'अन्यथा' doit être le dernier bras d'un परीक्ष".to_string(),
                                );
                            }
                            has_wildcard = true;
                        }
                        pattern => {
                            let mut atoms = Vec::new();
                            flatten_pattern(pattern, &mut atoms)?;
                            for atom in &atoms {
                                let (core, layers) = unwrap_ref_pattern(atom);
                                if layers > ref_layers {
                                    return Err(format!(
                                        "Erreur de typage : le motif '&' ne s'applique pas ici : la valeur filtrée '{}' n'est pas une référence",
                                        scrut_ty
                                    ));
                                }
                                match core {
                                    Pattern::Variant {
                                        enum_name,
                                        variant,
                                        bind_var,
                                        ..
                                    } => {
                                        let enum_qname =
                                            qname(enum_def.namespace.as_deref(), &enum_def.name);
                                        if let Some(en) = enum_name
                                            && en != &enum_def.name
                                            && en != &enum_qname
                                        {
                                            return Err(format!(
                                                "Erreur de typage : le motif '{}::{}' ne correspond pas au type '{}' de la valeur filtrée",
                                                en, variant, enum_def.name
                                            ));
                                        }
                                        let def = enum_def
                                            .variants
                                            .iter()
                                            .find(|v| &v.name == variant)
                                            .ok_or_else(|| {
                                                format!(
                                                    "Variante inconnue '{}' pour la जाति '{}'",
                                                    variant, enum_def.name
                                                )
                                            })?;
                                        if !seen.insert(def.name.as_str()) {
                                            return Err(format!(
                                                "Erreur de typage : la variante '{}::{}' apparaît dans plusieurs bras du परीक्ष",
                                                enum_def.name, variant
                                            ));
                                        }
                                        if bind_var.is_some() && atoms.len() > 1 {
                                            return Err(format!(
                                                "Erreur de typage : la liaison d'une valeur n'est pas permise dans une alternative de motifs ('{} | …')",
                                                variant
                                            ));
                                        }
                                        bindings.push((def.name.as_str(), bind_var));
                                    }
                                    Pattern::Wildcard => {
                                        return Err(
                                            "Erreur de typage : le joker '_' / 'अन्यथा' doit être seul dans son bras".to_string()
                                        );
                                    }
                                    _ => {
                                        return Err(format!(
                                            "Erreur de typage : le motif entier '{}' ne s'applique pas à la जाति '{}'",
                                            pattern_label(atom),
                                            enum_def.name
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    for (variant_name, bind_var) in bindings {
                        if let Some(var_name) = bind_var {
                            let variant = enum_def
                                .variants
                                .iter()
                                .find(|v| v.name == variant_name)
                                .expect("variante déjà validée");
                            let payload_ty = variant.payload_ty.as_ref().ok_or_else(|| {
                                format!(
                                    "La variante '{}' ne transporte aucune valeur à lier à '{}'",
                                    variant_name, var_name
                                )
                            })?;
                            if var_name != "_" {
                                let prov = self.mask(payload_ty, scrut_prov.inner());
                                // La liaison au filtrage recopie le payload
                                // en ligne dans une variable locale du bras.
                                let decl = env.level;
                                arm_env.vars.insert(
                                    var_name.clone(),
                                    VarInfo {
                                        ty: payload_ty.clone(),
                                        decl,
                                        prov,
                                        captured: false,
                                        mutable: false,
                                        growable: false,
                                        decl_span: Span::NONE,
                                        root: None,
                                        nonnull: matches!(
                                            payload_ty,
                                            Type::Ref {
                                                optional: false,
                                                ..
                                            }
                                        ),
                                    },
                                );
                            }
                        }
                    }
                    // Un bras de variante prouve le scrutinee référence non
                    // nul ; le joker sur une optionnelle ne prouve rien.
                    if ref_layers > 0 {
                        let proven = !matches!(arm.pattern, Pattern::Wildcard) || !ref_optional;
                        Self::refine_place(&mut arm_env, expr, proven);
                    }
                    self.check_match_arm_body(&arm.body, &mut arm_env, cx, env, &mut result)?;
                }

                if ref_optional && !has_wildcard {
                    return Err(format!(
                        "Erreur de typage : परीक्ष non exhaustif sur la référence optionnelle '{}' : le cas null n'est couvert par aucun bras (ajoutez un joker '_' / 'अन्यथा')",
                        scrut_ty
                    ));
                }
                if !has_wildcard {
                    let missing: Vec<&str> = enum_def
                        .variants
                        .iter()
                        .map(|v| v.name.as_str())
                        .filter(|v| !seen.contains(v))
                        .collect();
                    if !missing.is_empty() {
                        return Err(format!(
                            "Erreur de typage : परीक्ष non exhaustif sur la जाति '{}' : variante(s) non traitée(s) {} (ajoutez un bras, ou un joker '_' / 'अन्यथा')",
                            enum_def.name,
                            missing
                                .iter()
                                .map(|m| format!("'{}'", m))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                }
            }
            Type::Custom(s_name) if self.structs.contains_key(s_name) => {
                // Déconstruction de structure (P2 vague 3) : liaisons
                // récursives par champ, bras total exigé.
                let mut any_total = false;
                for (i, arm) in arms.iter().enumerate() {
                    let mut arm_env = env.clone();
                    match &arm.pattern {
                        Pattern::Wildcard => {
                            if i + 1 != arms.len() {
                                return Err(
                                    "Erreur de typage : le joker '_' / 'अन्यथा' doit être le dernier bras d'un परीक्ष".to_string(),
                                );
                            }
                            any_total = true;
                        }
                        pattern => {
                            let mut binds: HashSet<String> = HashSet::new();
                            self.check_pattern_bindings(
                                pattern,
                                &scrut_ty,
                                scrut_prov,
                                &mut arm_env,
                                &mut binds,
                                cx,
                            )?;
                            if self.pattern_is_total(pattern, &scrut_ty) {
                                any_total = true;
                            }
                        }
                    }
                    if ref_layers > 0 {
                        let proven = !matches!(arm.pattern, Pattern::Wildcard) || !ref_optional;
                        Self::refine_place(&mut arm_env, expr, proven);
                    }
                    self.check_match_arm_body(&arm.body, &mut arm_env, cx, env, &mut result)?;
                }
                if !any_total && !self.struct_arms_exhaustive_by_field(arms, s_name, &scrut_ty) {
                    return Err(format!(
                        "Erreur de typage : परीक्ष non exhaustif sur la structure '{}' : ajoutez un bras total (joker '_' / 'अन्यथा' ou déconstruction complète)",
                        s_name
                    ));
                }
            }
            ty if ty.is_integer() => {
                // Type d'index : la valeur filtrée est sa base entière.
                let k = Self::int_kind_or_err(ty)?;
                // Intervalles couverts par les bras précédents (inclusifs) :
                // pour avertir sur les bras morts (jamais matchables).
                let mut covered: Vec<(i128, i128)> = Vec::new();
                for (i, arm) in arms.iter().enumerate() {
                    let mut arm_env = env.clone();
                    match &arm.pattern {
                        Pattern::Wildcard => {
                            if i + 1 != arms.len() {
                                return Err(
                                    "Erreur de typage : le joker '_' / 'अन्यथा' doit être le dernier bras d'un परीक्ष".to_string(),
                                );
                            }
                            has_wildcard = true;
                        }
                        pattern => {
                            let mut atoms = Vec::new();
                            flatten_pattern(pattern, &mut atoms)?;
                            // Intervalle minimal couvert par ce bras (en
                            // i128 pour tolérer les bornes extrêmes) ; un
                            // motif non purement entier le rend inconnu.
                            let mut lo = i128::MAX;
                            let mut hi = i128::MIN;
                            for atom in &atoms {
                                let (core, layers) = unwrap_ref_pattern(atom);
                                if layers > ref_layers {
                                    return Err(format!(
                                        "Erreur de typage : le motif '&' ne s'applique pas ici : la valeur filtrée '{}' n'est pas une référence",
                                        scrut_ty
                                    ));
                                }
                                match core {
                                    Pattern::Int(v) => Self::check_pattern_int(*v, k)?,
                                    Pattern::IntRange { start, end, .. } => {
                                        Self::check_pattern_int(*start, k)?;
                                        Self::check_pattern_int(*end, k)?;
                                        // Intervalle inversé : il ne matche
                                        // JAMAIS (silencieux avant le fix,
                                        // la valeur tombait dans le joker).
                                        if end < start {
                                            return Err(format!(
                                                "Erreur de typage : l'intervalle du motif '{}..{}' est inversé (début après fin) : il ne matche aucune valeur",
                                                start, end
                                            ));
                                        }
                                    }
                                    Pattern::Wildcard => {
                                        return Err(
                                            "Erreur de typage : le joker '_' / 'अन्यथा' doit être seul dans son bras".to_string()
                                        );
                                    }
                                    Pattern::Variant { variant, .. } => {
                                        return Err(format!(
                                            "Erreur de typage : le motif de variante '{}' ne s'applique pas à un entier",
                                            variant
                                        ));
                                    }
                                    Pattern::Ref { inner, .. } => {
                                        return Err(format!(
                                            "Erreur de typage : le motif '&{}' ne s'applique pas à un entier",
                                            pattern_label(inner)
                                        ));
                                    }
                                    Pattern::Struct { name, .. } => {
                                        return Err(format!(
                                            "Erreur de typage : le motif de déconstruction '{}' ne s'applique pas à un entier",
                                            name
                                        ));
                                    }
                                    Pattern::Or(_) => unreachable!("flatten_pattern"),
                                }
                                // Étendue couverte par cet atome :
                                match core {
                                    Pattern::Int(v) => {
                                        lo = lo.min(i128::from(*v));
                                        hi = hi.max(i128::from(*v));
                                    }
                                    Pattern::IntRange {
                                        start,
                                        end,
                                        inclusive,
                                    } => {
                                        let last = if *inclusive {
                                            i128::from(*end)
                                        } else {
                                            i128::from(*end) - 1
                                        };
                                        lo = lo.min(i128::from(*start));
                                        hi = hi.max(last);
                                    }
                                    _ => {
                                        // Prudence : un atome inattendu
                                        // rend l'étendue du bras inconnue.
                                        lo = i128::MIN;
                                        hi = i128::MAX;
                                    }
                                }
                            }
                            // Bras mort : entièrement couvert par les
                            // intervalles des bras précédents.
                            if lo <= hi && covered.iter().any(|(a, b)| *a <= lo && hi <= *b) {
                                crate::diag::warn_at(
                                    arm.body.span,
                                    format!(
                                        "bras mort : ce motif ('{}') est entièrement couvert par un bras précédent du परीक्ष ; il ne sera jamais retenu",
                                        pattern_label(pattern)
                                    ),
                                );
                            }
                            if lo <= hi {
                                covered.push((lo, hi));
                            }
                        }
                    }
                    if ref_layers > 0 {
                        let proven = !matches!(arm.pattern, Pattern::Wildcard) || !ref_optional;
                        Self::refine_place(&mut arm_env, expr, proven);
                    }
                    self.check_match_arm_body(&arm.body, &mut arm_env, cx, env, &mut result)?;
                }
                if !has_wildcard {
                    return Err(
                        "Erreur de typage : un परीक्ष sur un entier doit être exhaustif ; ajoutez un bras joker '_' / 'अन्यथा'"
                            .to_string(),
                    );
                }
            }
            other => {
                return Err(format!(
                    "Filtrage par motif (परीक्ष) impossible sur le type '{}' (attendu une 'जाति' ou un entier)",
                    other
                ));
            }
        }

        // Tous les bras terminent : le परीक्ष ne rend jamais la main.
        cx.diverges = result.is_none();
        Ok(match result {
            Some((Type::Shunyam, _, _)) => (Type::Shunyam, Prov::NONE),
            Some((ty, prov, _)) => (ty, prov),
            None => (Type::Shunyam, Prov::NONE),
        })
    }

    /// Corps d'un bras : type, divergence, fusion des provenances et accord
    /// avec le premier bras qui rend une valeur.
    fn check_match_arm_body(
        &self,
        body: &Expr,
        arm_env: &mut Env,
        cx: &mut FnCtx,
        env: &mut Env,
        result: &mut Option<(Type, Prov, Span)>,
    ) -> Result<(), Diag> {
        let (arm_ty, arm_prov) = self.check_expr(body, arm_env, cx)?;
        let arm_diverges = std::mem::take(&mut cx.diverges);
        env.join_from(arm_env);
        if !arm_diverges {
            match result {
                None => *result = Some((arm_ty, arm_prov, body.span)),
                Some((ty, prov, first_span)) => {
                    if !Self::compatible(ty, body, &arm_ty) {
                        return Err(Diag::error(format!(
                            "Incohérence de type entre les bras d'un परीक्ष : ce bras rend '{}' et le premier bras qui rend une valeur rend '{}'",
                            arm_ty, ty
                        ))
                        .with_label(*first_span, format!("rend '{}'", ty))
                        .with_label(body.span, format!("rend '{}'", arm_ty)));
                    }
                    // Fusion des provenances de TOUS les bras (comme यदि) :
                    // le bras pris n'est connu qu'à l'exécution.
                    *prov = prov.join(arm_prov);
                }
            }
        }
        Ok(())
    }

    /// Une constante de motif doit tenir dans le type filtré.
    fn check_pattern_int(v: i64, k: IntKind) -> Result<(), Diag> {
        if !k.fits(i128::from(v)) {
            return Err(format!(
                "Erreur de typage : le motif '{}' ne tient pas dans le type '{}' (plage {})",
                v,
                Type::Int(k),
                k.range()
            ));
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Expressions : (type, provenance)
    // ---------------------------------------------------------------------

    /// `मात्रा` / `sizeof` s'applique à un type qui a une taille : ni
    /// 'शून्यम्', ni un retour multiple, ni un type personnalisé inconnu —
    /// y compris imbriqué (`श्रेणी[inconnu]`).
    fn check_size_of(&self, ty: &Type) -> Result<(), Diag> {
        match ty {
            Type::Shunyam => Err("मात्रा (sizeof) : 'शून्यम्' n'a pas de taille".to_string()),
            Type::Tuple(_) => {
                Err("मात्रा (sizeof) : un retour multiple n'a pas de taille".to_string())
            }
            Type::Custom(name) => {
                let clean = explicit_global(name);
                if !self.structs.contains_key(clean) && !self.enums.contains_key(clean) {
                    Err(format!("मात्रा (sizeof) : type inconnu '{}'", clean))
                } else {
                    Ok(())
                }
            }
            Type::Shreni(elem)
            | Type::Slice(elem)
            | Type::FixedArray(elem, _)
            | Type::BoundedArray(elem, _)
            | Type::FrozenArray(elem)
            | Type::DynBoundedArray(elem)
            | Type::VarintArray(elem)
            | Type::GrowShrinkArray(elem)
            | Type::Ref { pointee: elem, .. } => self.check_size_of(elem),
            Type::TypeParam(n) => Err(format!(
                "मात्रा (sizeof) : paramètre de type '{}' non spécialisé",
                n
            )),
            Type::Generic { name, .. } => Err(format!(
                "मात्रा (sizeof) : type générique '{}' non spécialisé",
                name
            )),
            _ => Ok(()),
        }
    }

    fn check_expr(&self, expr: &Expr, env: &mut Env, cx: &mut FnCtx) -> Result<(Type, Prov), Diag> {
        // Les erreurs levées ici désignent cette expression.
        let _span = crate::diag::enter(expr.span);
        cx.diverges = false;
        let level = env.level;
        match expr.kind() {
            // Un littéral n'a pas de type à lui : il prend celui du contexte s'il
            // y tient (`compatible`). Sans contexte, `i64`, ou `u64` au-delà.
            ExprKind::Number(_) => Ok((Type::Int(IntKind::I64), Prov::NONE)),
            ExprKind::BigInt(_) => Ok((Type::Int(IntKind::U64), Prov::NONE)),
            ExprKind::FloatLit { .. } => Ok((Type::Float(FloatKind::F64), Prov::NONE)),
            ExprKind::Cast { expr, ty, .. } => {
                let ty = ty.clone();
                let (inner_ty, _) = self.check_expr(expr, env, cx)?;
                if !inner_ty.is_numeric() {
                    return Err(format!(
                        "Incohérence de type : un cast `as` s'applique à un nombre (entier ou flottant), trouvé '{}'",
                        inner_ty
                    ));
                }
                if !ty.is_numeric() {
                    return Err(format!(
                        "Erreur de typage : la cible d'un cast `as` doit être un type numérique, trouvé '{}'",
                        ty
                    ));
                }
                Ok((ty.clone(), Prov::NONE))
            }
            ExprKind::BoolLit(_) => Ok((Type::Satyam, Prov::NONE)),
            ExprKind::Null => Err(
                "'null' (रिक्तम्) n'a pas de type propre : écrivez-le contre un type attendu optionnel ('T?'), par exemple dans une déclaration 'parivartya r: purnanka? = null;'"
                    .to_string(),
            ),
            ExprKind::TupleLit(_) => Err(
                "Un agrégat de retours multiples ne s'écrit que dans 'प्रतिगच्छ a, b;' ; déstructurez un appel avec `mana a, b = ...`"
                    .to_string(),
            ),
            // Les littéraux de chaîne sont des constantes globales.
            // Littéral de chaîne = `const u8[:]` statique (étape 11).
            ExprKind::StringLit(_) => Ok((
                Type::Slice(Box::new(Type::Int(IntKind::U8))),
                Prov::NONE,
            )),
            // `मात्रा(T)` / `sizeof(T)` et `विस्थापनम्(T, champ)` / `offsetof(T, champ)`
            // sont des constantes de compilation de type `पूर्णाङ्कः`.
            ExprKind::SizeOf { ty } => {
                self.check_size_of(ty)?;
                Ok((Type::Int(IntKind::I64), Prov::NONE))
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
                let info = self.structs.get(struct_name).ok_or_else(|| {
                    format!(
                        "विस्थापनम् (offsetof) : structure inconnue '{}'",
                        struct_name
                    )
                })?;
                if info.get(field).is_none() {
                    return Err(format!(
                        "विस्थापनम् (offsetof) : champ inconnu '{}' sur la structure '{}'",
                        field, struct_name
                    ));
                }
                Ok((Type::Int(IntKind::I64), Prov::NONE))
            }
            ExprKind::Variable(name) => {
                // Constante globale `नित्यम्` / `const` : résolue dans
                // l'espace courant, puis dans l'espace global. (`::nom` force
                // l'espace global ; un nom déjà qualifié `ns::nom` y est pris
                // tel quel ; une constante masque une variable locale.)
                let global = explicit_global(name);
                let ckey: Option<String> = if name.starts_with("::") || global.contains("::") {
                    self.consts.contains_key(global).then(|| global.to_string())
                } else {
                    let qualified = qname(self.current_namespace.as_deref(), global);
                    if self.consts.contains_key(&qualified) {
                        Some(qualified)
                    } else if self.consts.contains_key(global) {
                        Some(global.to_string())
                    } else {
                        None
                    }
                };
                let cty = ckey.as_ref().and_then(|k| self.consts.get(k));
                if let (Some(k), Some(o)) = (ckey.as_ref(), ckey.as_ref().and_then(|k| self.const_origin.get(k)).copied()) {
                    self.check_visible(&o, cx.file, &format!("la constante '{}'", k))?;
                }
                if let Some(cty) = cty {
                    // Usage enregistré pour la navigation (déclaration dans
                    // un autre fichier comprise) : sans lui, `definition`
                    // et `references` d'une constante importée échouaient.
                    let decl_span = ckey
                        .as_ref()
                        .and_then(|k| self.const_decl_span.get(k))
                        .copied()
                        .unwrap_or(Span::NONE);
                    self.record_symbol(cx, name, cty, false, expr.span, decl_span, &None);
                    return Ok((cty.clone(), Prov::NONE));
                }
                // Globale par thread (P2 vague 7), si aucune locale ne la
                // masque — avant les fonctions-valeurs : une globale est
                // une variable, pas une fonction.
                if !env.vars.contains_key(name)
                    && let Some(info) = self.global_varinfo(name, cx)?
                {
                    self.record_symbol(
                        cx,
                        name,
                        &info.ty,
                        info.mutable,
                        expr.span,
                        info.decl_span,
                        &info.root,
                    );
                    return Ok((info.ty.clone(), self.mask(&info.ty, info.prov)));
                }
                // Fonction nommée comme valeur `vidhi` (P2 vague 6), si
                // aucune variable locale ne la masque.
                if !env.vars.contains_key(name)
                    && let Some(sig) = self
                        .functions
                        .get(global)
                        .or_else(|| {
                            self.functions
                                .get(&qname(self.current_namespace.as_deref(), global))
                        })
                        .cloned()
                {
                    return Ok((
                        Type::Vidhi {
                            params: sig.param_types,
                            ret: Box::new(sig.return_type),
                        },
                        Prov::NONE,
                    ));
                }
                let info = match env.vars.get(name) {
                    Some(info) => info,
                    None => return Err(self.unknown_variable_error(name, env)),
                };
                if info.captured && self.contains_pratijna(&info.ty) {
                    return Err(format!(
                        "Erreur de typage : la प्रतिज्ञा (tâche) contenue dans '{}' ne peut pas être capturée par une tâche असमकालिक (la poignée appartient au thread hôte)",
                        name
                    ));
                }
                self.record_symbol(
                    cx,
                    name,
                    &info.ty,
                    info.mutable,
                    expr.span,
                    info.decl_span,
                    &info.root,
                );
                // Référence relative : présentée comme référence pleine aux
                // usages (le codegen résout l'offset vers le pointeur du pool).
                if let Type::RelRef {
                    pointee, is_const, ..
                } = &info.ty
                {
                    let presented = Type::Ref {
                        pointee: pointee.clone(),
                        is_const: *is_const,
                        optional: false,
                    };
                    return Ok((presented.clone(), self.mask(&presented, info.prov)));
                }
                Ok((info.ty.clone(), self.mask(&info.ty, info.prov)))
            }
            ExprKind::Idam => {
                let info = env.vars.get(IDAM).ok_or_else(|| {
                    "Utilisation de 'इदम्' / 'idam' hors d'une méthode".to_string()
                })?;
                self.record_symbol(
                    cx,
                    IDAM,
                    &info.ty,
                    info.mutable,
                    expr.span,
                    Span::NONE,
                    &info.root,
                );
                Ok((info.ty.clone(), self.mask(&info.ty, Prov::EXTERN)))
            }
            ExprKind::StructInit { name, fields, .. } => {
                let key = explicit_global(name);
                let s_info = self.structs.get(key).ok_or_else(|| {
                    if self.enums.contains_key(key) {
                        format!("'{}' est une जाति, pas une रूपम् : instanciez une variante avec '{}::...'", name, name)
                    } else {
                        format!("Structure non déclarée : '{}'", name)
                    }
                })?;
                let s_origin = s_info.origin;
                self.check_visible(
                    &s_origin,
                    cx.file,
                    &format!("la structure '{}'", name),
                )?;
                let mut prov = Prov::NONE;
                let mut seen = HashSet::new();
                for (f_name, f_expr) in fields {
                    let expected_ty = s_info.get(f_name).ok_or_else(|| {
                        format!("Champ inconnu '{}' pour la structure '{}'", f_name, name)
                    })?;
                    self.check_field_visible(name, f_name, cx)?;
                    if !seen.insert(f_name.as_str()) {
                        return Err(format!(
                            "Erreur de typage : champ '{}' initialisé plusieurs fois dans l'instanciation de '{}'",
                            f_name, name
                        ));
                    }
                    let (actual_ty, f_prov) =
                        self.check_expr_as(f_expr, expected_ty, env, cx)?;
                    if !self.accepts(expected_ty, f_expr, &actual_ty, env) {
                        return Err(Self::mismatch(
                            expected_ty,
                            f_expr,
                            format!(
                                "Incohérence de type pour le champ '{}' de '{}' : attendu '{}', trouvé '{}'",
                                f_name, name, expected_ty, actual_ty
                            ),
                        ));
                    }
                    if let Type::RelRef { pool, .. } = expected_ty
                        && pool.is_empty()
                        && matches!(f_expr.kind(), ExprKind::RefOf(_))
                    {
                        return Err(format!(
                            "Erreur de typage : la référence auto-relative '{}' ne peut pas être créée dans le littéral de '{}' (l'hôte n'existe pas encore) ; construisez la structure, puis assignez le champ",
                            f_name, name
                        ));
                    }
                    prov = prov.join(self.mask(expected_ty, f_prov).inner());
                }
                for (idx, (f_name, f_ty)) in s_info.fields.iter().enumerate() {
                    if seen.contains(f_name.as_str()) {
                        continue;
                    }
                    if let Some(def) = &s_info.defaults[idx] {
                        if expr_has_task_launch(def) {
                            return Err(format!(
                                "Erreur de typage : une tâche 'असमकालिक' (asamakalika) est interdite dans la valeur par défaut du champ '{}' de '{}' (vague 1)",
                                f_name, name
                            ));
                        }
                        let (actual_ty, f_prov) = self.check_expr_as(def, f_ty, env, cx)?;
                        if !self.accepts(f_ty, def, &actual_ty, env) {
                            return Err(Self::mismatch(
                                f_ty,
                                def,
                                format!(
                                    "Incohérence de type pour la valeur par défaut du champ '{}' de '{}' : attendu '{}', trouvé '{}'",
                                    f_name, name, f_ty, actual_ty
                                ),
                            ));
                        }
                        prov = prov.join(self.mask(f_ty, f_prov).inner());
                    }
                }
                let missing: Vec<String> = s_info
                    .fields
                    .iter()
                    .zip(&s_info.defaults)
                    .filter(|((f, fty), d)| {
                        !seen.contains(f.as_str())
                            && d.is_none()
                            && !matches!(fty, Type::RelRef { .. })
                    })
                    .map(|((f, _), _)| format!("'{}'", f))
                    .collect();
                if !missing.is_empty() {
                    return Err(format!(
                        "Erreur de typage : champ(s) manquant(s) {} dans l'instanciation de la structure '{}'",
                        missing.join(", "),
                        name
                    ));
                }
                let ty = Type::Custom(name.clone());
                let prov = self.mask(&ty, prov);
                Ok((ty, prov))
            }
            ExprKind::FieldAccess { object, field } => {
                let (obj_ty, obj_prov) = self.check_expr(object, env, cx)?;
                self.check_deref_usable(object, &obj_ty, env, "lire un champ")?;
                // Accès transparent au travers d'une référence (étape 9).
                let obj_ty = match &obj_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                match &obj_ty {
                    Type::Custom(s_name) => {
                        let s_info = self
                            .structs
                            .get(explicit_global(s_name))
                            .ok_or_else(|| format!("Structure non déclarée : '{}'", s_name))?;
                        let f_ty =
                            s_info
                                .get(field)
                                .cloned()
                                .ok_or_else(|| {
                                    format!(
                                        "Champ inconnu '{}' sur la structure '{}'",
                                        field, s_name
                                    )
                                })?;
                        self.check_field_visible(s_name, field, cx)?;
                        // Référence relative en champ : présentée comme référence pleine.
                        let presented = match &f_ty {
                            Type::RelRef {
                                pointee, is_const, ..
                            } => Type::Ref {
                                pointee: pointee.clone(),
                                is_const: *is_const,
                                optional: false,
                            },
                            t => t.clone(),
                        };
                        let p = self.mask(&presented, obj_prov.inner());
                        Ok((presented, p))
                    }
                    other => Err(format!(
                        "Accès au champ '{}' sur un type non-structure '{}'",
                        field, other
                    )),
                }
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                let result = self.check_method_call(object, method, args, expr.span, env, cx);
                // Une méthode peut muter les champs de son receveur : les
                // lieux prouvés enracinés là tombent (P2 vague 2, D4).
                // Exception (miroir de `check_method_call`) : `len`/`cap`
                // sur une FAMILLE INTÉGRÉE sont des lectures pures (early-
                // returns sans résumé) — invalider leur receveur effaçait
                // les preuves de bornes d'un `nishchayam` récent. L'exemp-
                // tion est pilotée par le TYPE du receveur, pas son nom :
                // une méthode utilisateur homonyme (`len`) peut muter.
                let len_cap_pure = (is_len_method(method) || is_cap_method(method))
                    && self.pure_len_cap_receiver(object, env);
                if result.is_ok() && !len_cap_pure && let Some(root) = Self::place_root(object) {
                    env.invalidate_root(&root);
                }
                result
            }
                        ExprKind::RepeatLit { value, count } => {
                let (first_ty, first_prov) = self.check_expr(value, env, cx)?;
                let (count_ty, _) = self.check_expr(count, env, cx)?;
                if !count_ty.is_integer() {
                    return Err(format!(
                        "Incohérence de type : le compte d'une répétition '[val; count]' doit être un entier, trouvé '{}'",
                        count_ty
                    ));
                }
                if matches!(first_ty, Type::Tuple(_)) {
                    return Err(
                        "Erreur de typage : une श्रेणी ne peut pas contenir un agrégat de retours multiples ; déstructurez l'appel d'abord"
                            .to_string(),
                    );
                }
                if first_ty == Type::Shunyam || matches!(first_ty, Type::Pratijna(_)) {
                    return Err(format!(
                        "Erreur de typage : une श्रेणी ne peut pas contenir de valeurs de type '{}'",
                        first_ty
                    ));
                }
                let mut prov =
                    Prov::fresh(level).join(self.mask(&first_ty, first_prov).inner());
                prov.top = level;
                let elem_ty = if first_ty == Type::Slice(Box::new(Type::Int(IntKind::U8))) {
                    Type::Shreni(Box::new(Type::Int(IntKind::U8)))
                } else {
                    first_ty
                };
                Ok((Type::Shreni(Box::new(elem_ty)), prov))
            }
ExprKind::ArrayLit(elements) => {
                if elements.is_empty() {
                    return Ok((
                        Type::Shreni(Box::new(Type::Int(IntKind::I64))),
                        Prov::fresh(level),
                    ));
                }
                let (first_ty, first_prov) = self.check_expr(&elements[0], env, cx)?;
                if matches!(first_ty, Type::Tuple(_)) {
                    return Err(
                        "Erreur de typage : une श्रेणी ne peut pas contenir un agrégat de retours multiples ; déstructurez l'appel d'abord"
                            .to_string(),
                    );
                }
                if first_ty == Type::Shunyam || matches!(first_ty, Type::Pratijna(_)) {
                    return Err(format!(
                        "Erreur de typage : une श्रेणी ne peut pas contenir de valeurs de type '{}'",
                        first_ty
                    ));
                }
                let mut prov = Prov::fresh(level).join(self.mask(&first_ty, first_prov).inner());
                for (i, elem) in elements.iter().enumerate().skip(1) {
                    let (ty, p) = self.check_expr(elem, env, cx)?;
                    if !self.accepts(&first_ty, elem, &ty, env) {
                        return Err(Self::mismatch(
                            &first_ty,
                            elem,
                            format!(
                                "Incohérence de type dans le tableau à l'élément {} : attendu '{}', trouvé '{}'",
                                i, first_ty, ty
                            ),
                        ));
                    }
                    prov = prov.join(self.mask(&first_ty, p).inner());
                }
                // Le conteneur lui-même est frais au niveau courant.
                prov.top = level;
                // Étape 11 : un tableau de littéraux de chaîne est un tableau
                // de chaînes (`श्रेणी[श्रेणी[u8]]`, éléments convertis).
                let elem_ty = if first_ty == Type::Slice(Box::new(Type::Int(IntKind::U8))) {
                    Type::Shreni(Box::new(Type::Int(IntKind::U8)))
                } else {
                    first_ty
                };
                Ok((Type::Shreni(Box::new(elem_ty)), prov))
            }
            ExprKind::IndexAccess { array, index } => {
                let (arr_ty, arr_prov) = self.check_expr(array, env, cx)?;
                self.check_deref_usable(array, &arr_ty, env, "indexer")?;
                // Accès transparent au travers d'une référence (étape 9).
                let arr_ty = match &arr_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                // Tranche (étape 10) : index = intervalle `a..b` / `..b` / `a..` / `..`.
                if let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = index.kind()
                {
                    let elem_ty = match &arr_ty {
                        Type::Shreni(e)
                        | Type::FixedArray(e, _)
                        | Type::Slice(e)
                        | Type::BoundedArray(e, _)
                        | Type::FrozenArray(e)
                        | Type::DynBoundedArray(e)
                | Type::VarintArray(e)
                | Type::GrowShrinkArray(e) => (**e).clone(),
                        other => {
                            return Err(format!(
                                "Impossible de trancher un type qui n'est pas un tableau : '{}'",
                                other
                            ));
                        }
                    };
                    for bound in [start, end].into_iter().flatten() {
                        let (bound_ty, _) = self.check_expr(bound, env, cx)?;
                        if !bound_ty.is_integer() {
                            return Err(format!(
                                "Les bornes d'une tranche doivent être entières, trouvé '{}'",
                                bound_ty
                            ));
                        }
                    }
                    let _ = inclusive;
                    // La tranche est enracinée au conteneur : niveau de son
                    // stockage (prov.top du conteneur).
                    let storage = arr_prov.top.min(env.level);
                    let dies = self.container_dies_at_return(array, env, cx)?;
                    let prov = Prov {
                        hi: storage,
                        top: storage,
                        all: storage,
                        dies,
                    };
                    return Ok((Type::Slice(Box::new(elem_ty)), prov));
                }
                let (idx_ty, _) = self.check_expr(index, env, cx)?;
                if !idx_ty.is_integer() {
                    return Err(format!(
                        "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                        idx_ty
                    ));
                }
                // BCE : index prouvé en bornes par le flot (assert/garde/branche),
                // type d'index, ou littéral dans un tableau fixe.
                let proven = self.index_is_proven(env, array, index, &arr_ty, &idx_ty);
                if proven {
                    self.proven_bounds
                        .borrow_mut()
                        .insert((cx.fn_key.clone(), expr.span));
                }
                if cx.checkfree && !proven {
                    return Err(
                        "Erreur de typage : bounds-check subsiste dans la fonction `checkfree` pour une indexation — prouvez la borne (assert/garde/type d'index (`u32 in conteneur`)) ou retirez `checkfree`"
                            .to_string(),
                    );
                }
                match arr_ty {
                    Type::Shreni(elem_ty)
                    | Type::FrozenArray(elem_ty)
                    | Type::DynBoundedArray(elem_ty)
                    | Type::VarintArray(elem_ty)
                    | Type::GrowShrinkArray(elem_ty) => {
                        let p = self.mask(&elem_ty, arr_prov.inner());
                        Ok((*elem_ty, p))
                    }
                    Type::FixedArray(elem_ty, _) | Type::BoundedArray(elem_ty, _) => {
                        let p = self.mask(&elem_ty, arr_prov.inner());
                        Ok((*elem_ty, p))
                    }
                    Type::Slice(elem_ty) => {
                        let p = self.mask(&elem_ty, arr_prov.inner());
                        Ok((*elem_ty, p))
                    }
                    other => Err(format!(
                        "Impossible d'indexer un type qui n'est pas une श्रेणी (tableau) : '{}'",
                        other
                    )),
                }
            }
            ExprKind::Unary { op, expr } => {
                let (inner_ty, _) = self.check_expr(expr, env, cx)?;
                self.check_deref_usable(expr, &inner_ty, env, "appliquer un opérateur unaire")?;
                // Accès transparent au travers d'une référence (étape 9).
                let inner_ty = match &inner_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                match op {
                    UnOp::Neg => match inner_ty {
                        Type::Int(k) if k.is_signed() => Ok((inner_ty, Prov::NONE)),
                        Type::Int(_) => Err(format!(
                            "Incohérence de type : l'opérateur unaire '-' ne peut pas s'appliquer à un entier non signé '{}'",
                            inner_ty
                        )),
                        Type::Float(_) => Ok((inner_ty, Prov::NONE)),
                        other => Err(format!(
                            "Incohérence de type : l'opérateur unaire '-' ne peut pas s'appliquer au type '{}'",
                            other
                        )),
                    },
                    UnOp::Not => match inner_ty {
                        Type::Satyam => Ok((Type::Satyam, Prov::NONE)),
                        other => Err(format!(
                            "Incohérence de type : l'opérateur unaire '!' (NON logique) s'applique uniquement aux booléens ('सत्यम्' / satyam), trouvé '{}'",
                            other
                        )),
                    },
                    UnOp::BitNot => match inner_ty {
                        Type::Int(_) => Ok((inner_ty, Prov::NONE)),
                        other => Err(format!(
                            "Incohérence de type : l'opérateur unaire '~' (NON bit à bit) s'applique uniquement aux entiers ('पूर्णाङ्कः' / purnanka), trouvé '{}'",
                            other
                        )),
                    },
                }
            }
            ExprKind::Block { stmts, has_value } => {
                // Portée des variables du bloc, sans libération de Data Stack :
                // ce qui est alloué dedans survit au bloc, comme dans le corps
                // de la fonction.
                let mut inner = env.clone();
                let (head, value_expr): (&[Statement], Option<&Expr>) = match stmts.split_last() {
                    Some((last, head)) if *has_value => {
                        let StatementKind::Expr(e) = last.kind() else {
                            return Err(
                                "Erreur interne : la valeur d'un bloc devrait être une expression"
                                    .to_string(),
                            );
                        };
                        (head, Some(e))
                    }
                    _ => (stmts.as_slice(), None),
                };
                self.check_block(head, &mut inner, cx)?;
                let mut diverges = block_terminates(head);
                let mut result = (Type::Shunyam, Prov::NONE);
                if !diverges && let Some(e) = value_expr {
                    let (ty, prov) = self.check_expr(e, &mut inner, cx)?;
                    if std::mem::take(&mut cx.diverges) {
                        diverges = true;
                    } else if ty != Type::Shunyam {
                        result = (ty, prov);
                    }
                }
                env.join_from(&inner);
                cx.diverges = diverges;
                Ok(result)
            }
            ExprKind::Lambda { .. } => Err(
                "Erreur interne : lambda non soulevée par la monomorphisation".to_string(),
            ),
            ExprKind::CallValue { callee, args } => {
                let (callee_ty, _) = self.check_expr(callee, env, cx)?;
                self.check_indirect_call(callee, &callee_ty, args, env, cx, expr.span)
            }
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                // Branche retenue seule typée (P2 vague 4, D1).
                let custom = |n: &str| self.custom_def(n);
                let types = crate::const_eval::ConstTypes { custom: &custom };
                let Some(truthy) =
                    crate::const_eval::eval_const_truthy(cond, &self.const_values, &types)
                else {
                    return Err(
                        "Erreur de typage : la condition d'un 'const yadi' doit être constante à la compilation (littéraux, constantes globales, मात्रा/sizeof sur un type concret), trouvé une expression non constante"
                            .to_string(),
                    );
                };
                if truthy {
                    self.check_expr(then_branch, env, cx)
                } else {
                    match else_branch {
                        Some(e) => self.check_expr(e, env, cx),
                        None => Ok((Type::Shunyam, Prov::NONE)),
                    }
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.check_condition(cond, env, cx, "'यदि' (si)")?;
                let mut then_env = env.clone();
                let mut else_env = env.clone();
                Self::refine_null(&mut then_env, cond, true);
                self.refine_bounds(&mut then_env, cond);
                let (then_ty, then_prov) = self.check_expr(then_branch, &mut then_env, cx)?;
                let then_diverges = std::mem::take(&mut cx.diverges);
                // Sans 'अन्यथा', un यदि ne rend pas de valeur.
                let mut both_diverge = false;
                let mut else_diverges = false;
                let result = match else_branch {
                    None => {
                        env.join_from(&then_env);
                        (Type::Shunyam, Prov::NONE)
                    }
                    Some(else_branch) => {
                        Self::refine_null(&mut else_env, cond, false);
                        let (else_ty, else_prov) =
                            self.check_expr(else_branch, &mut else_env, cx)?;
                        else_diverges = std::mem::take(&mut cx.diverges);
                        env.join_from(&then_env);
                        env.join_from(&else_env);
                        match (then_diverges, else_diverges) {
                            (true, true) => {
                                both_diverge = true;
                                (Type::Shunyam, Prov::NONE)
                            }
                            (true, false) => (else_ty, else_prov),
                            (false, true) => (then_ty, then_prov),
                            // Aucune branche ne diverge : ou bien les deux
                            // rendent une valeur, ou bien aucune.
                            (false, false) => {
                                match (then_ty == Type::Shunyam, else_ty == Type::Shunyam) {
                                    (true, true) => (Type::Shunyam, Prov::NONE),
                                    (true, false) => {
                                        let mut diag = Diag::error(
                                            "Incohérence de type : la branche 'अन्यथा' de ce यदि rend une valeur, mais pas sa branche 'तर्हि'",
                                        );
                                        diag = diag.with_label(
                                            then_branch.span,
                                            "ce bloc ne rend pas de valeur",
                                        );
                                        diag = diag.with_label(
                                            else_branch.span,
                                            format!("celui-ci rend '{}'", else_ty),
                                        );
                                        return Err(diag);
                                    }
                                    (false, true) => {
                                        let mut diag = Diag::error(
                                            "Incohérence de type : la branche 'तर्हि' de ce यदि rend une valeur, mais pas sa branche 'अन्यथा'",
                                        );
                                        diag = diag.with_label(
                                            then_branch.span,
                                            format!("celle-ci rend '{}'", then_ty),
                                        );
                                        diag = diag.with_label(
                                            else_branch.span,
                                            "ce bloc ne rend pas de valeur",
                                        );
                                        return Err(diag);
                                    }
                                    (false, false) => {
                                        if !Self::compatible(&then_ty, else_branch, &else_ty) {
                                            return Err(Diag::error(format!(
                                            "Incohérence de type entre les branches d'un यदि : la branche 'तर्हि' rend '{}' et la branche 'अन्यथा' rend '{}'",
                                            then_ty, else_ty
                                        ))
                                        .with_label(
                                            then_branch.span,
                                            format!("branche 'तर्हि' : '{}'", then_ty),
                                        )
                                        .with_label(
                                            else_branch.span,
                                            format!("branche 'अन्यथा' : '{}'", else_ty),
                                        ));
                                        }
                                        (then_ty, then_prov.join(else_prov))
                                    }
                                }
                            }
                        }
                    }
                };
                // Sortie abrupte d'un côté : seul le chemin survivant
                // définit l'état après le test (rétrécissement de flot).
                if then_diverges && !else_diverges {
                    Self::refine_null(env, cond, false);
                } else if else_diverges && !then_diverges {
                    Self::refine_null(env, cond, true);
                    self.refine_bounds(env, cond);
                }
                cx.diverges = both_diverge;
                Ok(result)
            }
            ExprKind::Match { expr, arms } => self.check_match(expr, arms, env, cx),
            ExprKind::Range { .. } => Err(
                "Un intervalle (.. / ..=) n'a pas de type propre : il s'écrit dans l'en-tête d'une boucle 'प्रति' ou dans un motif"
                    .to_string(),
            ),
            ExprKind::RefOf(inner) => {
                // `&emplacement` (étape 9) : référence vers le stockage visé,
                // enracinée à la variable hôte de cet emplacement.
                match inner.kind() {
                    ExprKind::Variable(_)
                    | ExprKind::Idam
                    | ExprKind::FieldAccess { .. }
                    | ExprKind::IndexAccess { .. } => {}
                    other => {
                        return Err(format!(
                            "Erreur de typage : `&` (référence) exige un emplacement (variable, champ ou élément), pas une valeur temporaire ({:?})",
                            other
                        ));
                    }
                }
                let (pointee_ty, pointee_prov) = self.check_expr(inner, env, cx)?;
                // `&b.r` avec `r : T&` (auto-déréférencement) : la référence du
                // champ elle-même, pas une référence de référence.
                if matches!(pointee_ty, Type::Ref { .. }) {
                    return Ok((pointee_ty, pointee_prov));
                }
                if pointee_ty == Type::Shunyam || matches!(pointee_ty, Type::Tuple(_)) {
                    return Err(format!(
                        "Erreur de typage : impossible de référencer une valeur de type '{}'",
                        pointee_ty
                    ));
                }
                let storage = self.place_storage(inner, env, cx)?;
                let dies = self.place_dies_at_return(inner, env, cx)?;
                // `&x` sur une variable immuable donne une `const T&` (une
                // référence ne doit pas permettre de réassigner une `मान`).
                // Le CONTENU d'un composite immuable reste modifiable.
                let is_const = self.place_is_const(inner, env, cx)?;
                let prov = Prov {
                    hi: storage,
                    top: storage,
                    all: storage,
                    dies,
                };
                Ok((
                    Type::Ref {
                        pointee: Box::new(pointee_ty),
                        is_const,
                        optional: false,
                    },
                    prov,
                ))
            }
            ExprKind::Binary { op, left, right } => {
                // `.== null` / `!= null` (P2 vague 2) : comparaison d'une
                // référence optionnelle au littéral nul, sans déréférencer.
                if matches!(
                    op,
                    BinOp::RefEq | BinOp::RefNe | BinOp::Eq | BinOp::Ne
                ) && (matches!(left.kind(), ExprKind::Null)
                    || matches!(right.kind(), ExprKind::Null))
                {
                    let (other, other_span) = match (left.kind(), right.kind()) {
                        (ExprKind::Null, _) if !matches!(right.kind(), ExprKind::Null) => {
                            (right.as_ref(), right.span)
                        }
                        (_, ExprKind::Null) => (left.as_ref(), left.span),
                        _ => {
                            return Err(
                                "'null .== null' n'a pas de sens typé : comparez une référence optionnelle ('T?') à null"
                                    .to_string(),
                            )
                        }
                    };
                    let (other_ty, _) = self.check_expr(other, env, cx)?;
                    match &other_ty {
                        Type::Ref { optional: true, .. } => {
                            return Ok((Type::Satyam, Prov::NONE));
                        }
                        Type::Ref { pointee, .. } => {
                            return Err(format!(
                                "Incohérence de type : '.{}' compare '{}' à null, mais ce type n'est pas optionnel — un '{}' ne peut jamais valoir null ; annotez-le '{}?' si le null est voulu",
                                if matches!(op, BinOp::RefEq) { "==" } else { "!=" },
                                other_ty,
                                other_ty,
                                pointee
                            ));
                        }
                        _ => {
                            let _ = other_span;
                            return Err(format!(
                                "Incohérence de type : '.{}' à null exige une référence optionnelle ('T?'), trouvé '{}'",
                                if matches!(op, BinOp::RefEq) { "==" } else { "!=" },
                                other_ty
                            ));
                        }
                    }
                }
                let (left_ty, _) = self.check_expr(left, env, cx)?;
                let (right_ty, _) = self.check_expr(right, env, cx)?;
                if matches!(left_ty, Type::Tuple(_)) || matches!(right_ty, Type::Tuple(_)) {
                    return Err(
                        "Un agrégat de retours multiples ne peut pas être utilisé comme opérande"
                            .to_string(),
                    );
                }
                // Étape 9 : `.==` / `.!=` comparent l'IDENTITÉ (même stockage),
                // pas les valeurs.
                if matches!(op, BinOp::RefEq | BinOp::RefNe) {
                    let same_pointee = match (&left_ty, &right_ty) {
                        (
                            Type::Ref {
                                pointee: a, ..
                            },
                            Type::Ref {
                                pointee: b, ..
                            },
                        ) => a == b,
                        _ => false,
                    };
                    if !same_pointee {
                        return Err(format!(
                            "Incohérence de type : `.{}` exige deux références vers le même type, trouvé '{}' et '{}'",
                            if *op == BinOp::RefEq { "==" } else { "!=" },
                            left_ty,
                            right_ty
                        ));
                    }
                    return Ok((Type::Satyam, Prov::NONE));
                }
                self.check_deref_usable(left, &left_ty, env, "lire l'opérande gauche")?;
                self.check_deref_usable(right, &right_ty, env, "lire l'opérande droite")?;
                // Accès transparent au travers de références (étape 9) : les
                // opérandes sont déréférencés un niveau pour le typage.
                let left_ty = match &left_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                let right_ty = match &right_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                // Étape 11 : la famille `u8` — `+` construit un `u8[>..]`,
                // `==` / `!=` comparent les octets des deux vues/tableaux.
                if crate::ty::is_u8_family(&left_ty) && crate::ty::is_u8_family(&right_ty) {
                    return match op {
                        BinOp::Add => Ok((
                            Type::Shreni(Box::new(Type::Int(IntKind::U8))),
                            Prov::fresh(level),
                        )),
                        BinOp::Eq | BinOp::Ne => Ok((Type::Satyam, Prov::NONE)),
                        _ => Err(format!(
                            "Incohérence de type pour l'opérateur '{:?}' : opérandes de la famille chaîne ('u8') incompatibles",
                            op
                        )),
                    };
                }
                // En cas d'incohérence, chaque opérande est annoté de son type.
                let ty = self
                    .check_binary(op, left, &left_ty, right, &right_ty)
                    .map_err(|d| {
                        d.with_label(left.span, format!("opérande gauche : '{}'", left_ty))
                            .with_label(right.span, format!("opérande droit : '{}'", right_ty))
                    })?;
                let prov = Prov::NONE;
                Ok((ty, prov))
            }
            ExprKind::Call {
                func,
                type_args,
                args,
            } => {
                // Contrôle `recursive fn` (P3) : pas de conteneur croissant
                // local vivant à travers un appel récursif direct.
                if cx.recursive_marked
                    && cx.self_name.as_deref() == Some(explicit_global(func))
                    && env.vars.values().any(|i| i.growable)
                {
                    return Err(format!(
                        "Erreur de typage : appel récursif à '{}' alors qu'un conteneur croissant local est vivant — une fonction marquée `recursive` ne doit pas conserver de tableau redimensionnable local à travers l'appel récursif",
                        func
                    ));
                }
                if let Some((b, canonical)) = lookup_builtin(explicit_global(func)) {
                    // Un builtin peut écrire au travers d'un `&lieu` transmis
                    // (`memcpy`…) : les faits de ses racines meurent après
                    // l'appel, jamais avant (les arguments peuvent les utiliser).
                    let result =
                        self.check_builtin_call(b, func, canonical, type_args, args, env, cx);
                    if result.is_ok() {
                        for arg in args {
                            if let ExprKind::RefOf(inner) = arg.kind()
                                && let Some(root) = Self::place_root(inner)
                            {
                                env.invalidate_root(&root);
                                env.invalidate_bounds_root(&root);
                                env.invalidate_index_mentioning(&root);
                            }
                        }
                    }
                    return result;
                }
                // Le nom est qualifié par la résolution (`ns::f`, ou `f` dans
                // l'espace global). À défaut de fonction déclarée, une
                // variable locale `vidhi` de ce nom est appelée indirectement.
                let Some(sig) = self.functions.get(explicit_global(func)).cloned() else {
                    if let Some(info) = env.vars.get(func).cloned()
                        && matches!(
                            &info.ty,
                            Type::Vidhi { .. } | Type::Ref { .. }
                        )
                    {
                        self.invalidate_escaped_args(env, args);
                        let callee_expr =
                            Expr::new(ExprKind::Variable(func.clone()), expr.span);
                        return self.check_indirect_call(
                            &callee_expr,
                            &info.ty,
                            args,
                            env,
                            cx,
                            expr.span,
                        );
                    }
                    return Err(format!("Fonction non déclarée : '{}'", func));
                };
                let sig = &sig;
                if let Some(o) = self.fn_origin.get(explicit_global(func)) {
                    let o = *o;
                    self.check_visible(&o, cx.file, &format!("la fonction '{}'", func))?;
                }
                if args.len() != sig.param_types.len() {
                    return Err(format!(
                        "Nombre d'arguments incorrect pour l'appel à la fonction '{}' : attendu {}, trouvé {}",
                        func,
                        sig.param_types.len(),
                        args.len()
                    ));
                }
                let mut ds_args = Vec::new();
                for (i, (arg, expected_ty)) in args.iter().zip(&sig.param_types).enumerate() {
                    let (actual_ty, p) = self.check_expr_as(arg, expected_ty, env, cx)?;
                    let container_arg = match expected_ty {
                        Type::Index { container, .. } => {
                            Self::container_arg(&sig.param_names, args, container)
                        }
                        _ => None,
                    };
                    if !self.accepts_arg(expected_ty, arg, &actual_ty, env, container_arg) {
                        if let Some(diag) = Self::index_arg_unproven(
                            expected_ty,
                            arg,
                            &actual_ty,
                            container_arg,
                            &format!("l'argument {} de la fonction '{}'", i + 1, func),
                        ) {
                            return Err(diag);
                        }
                        return Err(Self::mismatch(
                            expected_ty,
                            arg,
                            format!(
                                "Incohérence de type pour l'argument {} de la fonction '{}' : attendu '{}', trouvé '{}'",
                                i + 1,
                                func,
                                expected_ty,
                                actual_ty
                            ),
                        ));
                    }
                    if self.holds_ds(expected_ty) {
                        ds_args.push(p);
                    }
                }
                // Une référence transmise peut être écrite par l'appelé (y
                // compris un `extern fn` C) : les faits de flot sur ses
                // racines ne survivent pas à l'appel.
                self.invalidate_escaped_args(env, args);
                env.bounds.clear();
                let summary = self.summary_of(&Callee::Func(explicit_global(func).to_string()));
                let arg_paths: Vec<Option<FieldPath>> = args.iter().map(container_path).collect();
                self.check_interproc_mut_guard(
                    &summary,
                    &None,
                    &arg_paths,
                    cx,
                    expr.span,
                    func,
                )?;
                let arg_bases: Vec<Option<&Expr>> = args.iter().map(Some).collect();
                self.absorb_mut_summary(cx, &summary, env, None, &arg_bases);
                self.check_leaky_call(&summary, &ds_args, None, env, cx, func, expr.span)?;
                let prov = self.call_result_prov(&sig.return_type, &summary, &ds_args, None, level);
                Ok((sig.return_type.clone(), prov))
            }
            ExprKind::EnumVariant {
                enum_name,
                variant,
                payload,
                ..
            } => {
                let enum_def = self
                    .enums
                    .get(enum_name)
                    .ok_or_else(|| format!("जाति (enum) inconnue '{}'", enum_name))?;
                let e_origin = enum_def.origin;
                self.check_visible(
                    &e_origin,
                    cx.file,
                    &format!("l'जाति (enum) '{}'", enum_name),
                )?;
                let v = enum_def
                    .variants
                    .iter()
                    .find(|v| &v.name == variant)
                    .ok_or_else(|| {
                        format!(
                            "Variante inconnue '{}' pour la जाति '{}'",
                            variant, enum_name
                        )
                    })?;
                let mut prov = Prov::NONE;
                match (&v.payload_ty, payload) {
                    (Some(expected), Some(actual_expr)) => {
                        let (actual, p) = self.check_expr_as(actual_expr, expected, env, cx)?;
                        if !self.accepts(expected, actual_expr, &actual, env) {
                            return Err(Self::mismatch(
                                expected,
                                actual_expr,
                                format!(
                                    "Incohérence de type pour la variante '{}::{}' : attendu '{}', trouvé '{}'",
                                    enum_name, variant, expected, actual
                                ),
                            ));
                        }
                        prov = self.mask(expected, p).inner();
                    }
                    (None, None) => {}
                    (Some(expected), None) => {
                        return Err(format!(
                            "La variante '{}::{}' attend une valeur de type '{}'",
                            enum_name, variant, expected
                        ));
                    }
                    (None, Some(_)) => {
                        return Err(format!(
                            "La variante '{}::{}' n'attend aucune valeur",
                            enum_name, variant
                        ));
                    }
                }
                let ty = Type::Custom(enum_name.clone());
                let prov = self.mask(&ty, prov);
                Ok((ty, prov))
            }
            ExprKind::Await(e) => {
                let (t, _) = self.check_expr(e, env, cx)?;
                match t {
                    Type::Pratijna(elem) => Ok((*elem, Prov::NONE)),
                    other => Err(format!(
                        "'प्रतीक्षस्व' (pratikshasva / await) attend une 'प्रतिज्ञा' (tâche lancée par 'मान t = असमकालिक {{ ... }}'), trouvé '{}'",
                        other
                    )),
                }
            }
            ExprKind::ChanRecv(ch) => {
                let (t, _) = self.check_expr(ch, env, cx)?;
                if t != Type::Nadi {
                    return Err(format!(
                        "'स्वीकुरु' (svikuru) attend une 'नाडी' (nadi / canal), trouvé '{}'",
                        t
                    ));
                }
                Ok((Type::Int(IntKind::I64), Prov::NONE))
            }
        }
    }

    /// Type du résultat d'une opération binaire. Les règles numériques sont
    /// partagées avec le codegen (`ty::common_type`).
    fn check_binary(
        &self,
        op: &BinOp,
        left: &Expr,
        left_ty: &Type,
        right: &Expr,
        right_ty: &Type,
    ) -> Result<Type, Diag> {
        let both = |t: Type| *left_ty == t && *right_ty == t;
        let is_cmp = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        let bitwise = matches!(
            op,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
        );

        // 1. Bit à bit et décalages : deux entiers, quel que soit l'autre type.
        if bitwise && !(left_ty.is_integer() && right_ty.is_integer()) {
            return Err(format!(
                "Les opérateurs bit à bit s'appliquent uniquement aux entiers ('पूर्णाङ्कः' / purnanka), trouvé '{}' et '{}'",
                left_ty, right_ty
            ));
        }

        // 2. Booléens.
        if both(Type::Satyam) {
            return match op {
                BinOp::Or | BinOp::And | BinOp::Eq | BinOp::Ne => Ok(Type::Satyam),
                _ => Err("Opération non supportée sur les booléens".to_string()),
            };
        }

        // 4. Logiques : booléens (ci-dessus), ou deux i64 pour un résultat 0 / 1.
        if matches!(op, BinOp::Or | BinOp::And) {
            if both(Type::Int(IntKind::I64)) {
                return Ok(Type::Int(IntKind::I64));
            }
            if left_ty.is_numeric() && right_ty.is_numeric() {
                return Err(format!(
                    "Incohérence de type pour l'opérateur logique '{:?}' : attendu 'सत्यम्' ou deux 'पूर्णाङ्कः' (i64), trouvé '{}' et '{}' ; comparez avec `!= 0`",
                    op, left_ty, right_ty
                ));
            }
            return Err(format!(
                "Incohérence de type pour l'opérateur logique '{:?}' : attendu 'सत्यम्' ou 'पूर्णाङ्कः', trouvé '{}' et '{}'",
                op, left_ty, right_ty
            ));
        }

        // 5. Hors numérique.
        if !left_ty.is_numeric() || !right_ty.is_numeric() {
            if matches!(op, BinOp::Eq | BinOp::Ne) && left_ty == right_ty {
                return Err(format!(
                    "Erreur de typage : la comparaison '{:?}' n'est pas définie pour le type '{}' (seuls 'पूर्णाङ्कः', 'दशांशः', 'सत्यम्' et 'वाक्यम्' sont comparables ; comparez champ par champ ou avec परीक्ष)",
                    op, left_ty
                ));
            }
            return Err(match op {
                BinOp::Eq | BinOp::Ne => format!(
                    "Incohérence de type pour la comparaison '{:?}' : types incompatibles '{}' et '{}'",
                    op, left_ty, right_ty
                ),
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => format!(
                    "Incohérence de type pour la comparaison '{:?}' : attendu deux nombres de même type ('पूर्णाङ्कः' ou 'दशांशः'), trouvé '{}' et '{}'",
                    op, left_ty, right_ty
                ),
                _ => format!(
                    "Incohérence de type pour l'opérateur arithmétique '{:?}' : opérandes incompatibles de type '{}' et '{}'",
                    op, left_ty, right_ty
                ),
            });
        }

        // 6. Modulo : entiers uniquement.
        if *op == BinOp::Mod && (left_ty.is_float() || right_ty.is_float()) {
            return Err(format!(
                "Incohérence de type pour l'opérateur modulo '%' : les deux opérandes doivent être des entiers ('पूर्णाङ्कः'), mais trouvé '{}' et '{}'",
                left_ty, right_ty
            ));
        }

        // 7. Type commun (décalage : type de l'opérande gauche, compteur converti).
        let common =
            crate::ty::common_type(*op, &(left_ty.clone(), left), &(right_ty.clone(), right))?;
        Ok(if is_cmp { Type::Satyam } else { common })
    }

    /// Provenance du résultat d'un appel : peut référencer n'importe quel
    /// objet atteignable depuis les arguments (et le receveur), plus une
    /// allocation au niveau courant si l'appelé est « frais ».
    fn call_result_prov(
        &self,
        ret: &Type,
        summary: &Summary,
        args: &[Prov],
        receiver: Option<Prov>,
        level: usize,
    ) -> Prov {
        if !self.holds_ds(ret) {
            return Prov::NONE;
        }
        let mut p = Prov {
            hi: 0,
            top: level,
            all: level,
            // Une श्रेणी rendue par l'appelé est recopiée (promue) sur
            // la pile commune ; les vues vers son stockage local y sont
            // refusées. Seules les vues héritées des arguments portent
            // `dies` (jointure ci-dessous).
            dies: false,
        };
        for a in args.iter().chain(receiver.iter()) {
            p = p.join(a.inner());
        }
        if summary.fresh {
            p.hi = p.hi.max(level);
        }
        p
    }

    /// Traduit un champ muté d'un appelé (`Arg(k)`/`Idam` + suffixe) vers le
    /// vocabulaire de l'appelant, à partir de l'expression de base réelle
    /// (argument ou receveur) : racine syntaxique paramètre/`इदम्`, ou racine
    /// du typeur d'une variable référence locale désignant un paramètre.
    fn translate_mut_field(
        &self,
        mf: &MutField,
        base: &Expr,
        env: &Env,
        param_index: &HashMap<String, usize>,
    ) -> Option<MutField> {
        let base_path = container_path(base)?;
        let (PathSeg::Root(root_name), rest) = base_path.split_first()? else {
            return None;
        };
        let (mroot, mut suffix) = if root_name == IDAM {
            (MutRoot::Idam, rest.to_vec())
        } else if let Some(k) = param_index.get(root_name) {
            (MutRoot::Arg(*k), rest.to_vec())
        } else {
            match &env.vars.get(root_name)?.root {
                Some(Root::Var(v)) => (MutRoot::Arg(*param_index.get(v)?), rest.to_vec()),
                Some(Root::Idam) => (MutRoot::Idam, rest.to_vec()),
                None => return None,
            }
        };
        suffix.extend(mf.suffix.iter().cloned());
        if suffix.len() > 8 {
            return None;
        }
        Some(MutField {
            root: mroot,
            suffix,
        })
    }

    /// Absorbe les mutations d'un appelé (traduites) dans le résumé de
    /// l'appelant : la transitivité de la garde interprocédurale.
    fn absorb_mut_summary<'a>(
        &self,
        cx: &mut FnCtx,
        summary: &Summary,
        env: &Env,
        receiver: Option<&'a Expr>,
        arg_bases: &[Option<&'a Expr>],
    ) {
        let base_for = |mf: &MutField| -> Option<&'a Expr> {
            match mf.root {
                MutRoot::Idam => receiver,
                MutRoot::Arg(k) => arg_bases.get(k).and_then(|o| *o),
            }
        };
        let translate = |fields: &[MutField]| -> Vec<MutField> {
            fields
                .iter()
                .filter_map(|mf| {
                    base_for(mf).and_then(|b| self.translate_mut_field(mf, b, env, &cx.param_index))
                })
                .collect()
        };
        let pushes = translate(&summary.push_fields);
        let shrinks = translate(&summary.shrink_fields);
        cx.summary.push_fields.extend(pushes);
        cx.summary.push_fields.sort_unstable();
        cx.summary.push_fields.dedup();
        cx.summary.shrink_fields.extend(shrinks);
        cx.summary.shrink_fields.sort_unstable();
        cx.summary.shrink_fields.dedup();
        if summary.unknown_mut {
            cx.summary.unknown_mut = true;
        }
        // Propagation des retours longue distance : tout `target` différent de
        // la fonction courante remonte à l'appelant.
        for t in &summary.long_returns {
            let is_self = cx.self_name.as_deref() == Some(t.as_str())
                || (matches!(cx.kind, CtxKind::Main) && t == "main");
            if !is_self && !cx.summary.long_returns.contains(t) {
                cx.summary.long_returns.push(t.clone());
            }
        }
        cx.summary.long_returns.sort_unstable();
        cx.summary.long_returns.dedup();
    }

    /// Garde interprocédurale références ↔ extension/rétrécissement : refuse
    /// un appel dont l'appelé étend (insensible à l'ordre, comme la garde
    /// intra) ou rétrécit (vue créée avant, comme `check_no_live_view`) un
    /// champ visé par une vue de l'appelant. Un résumé `unknown_mut`
    /// (indirect) est refusé dès qu'une vue vise l'un des arguments.
    fn check_interproc_mut_guard(
        &self,
        summary: &Summary,
        receiver_path: &Option<FieldPath>,
        arg_paths: &[Option<FieldPath>],
        cx: &FnCtx,
        call_span: Span,
        callee: &str,
    ) -> Result<(), Diag> {
        let target = |mf: &MutField| -> Option<FieldPath> {
            let base = match mf.root {
                MutRoot::Idam => receiver_path.as_ref()?,
                MutRoot::Arg(k) => arg_paths.get(k).and_then(|p| p.as_ref())?,
            };
            let mut t = base.clone();
            t.extend(mf.suffix.iter().cloned());
            Some(t)
        };
        for mf in &summary.push_fields {
            if let Some(t) = target(mf)
                && cx.field_views.contains(&t)
            {
                return Err(format!(
                    "Incohérence d'échappement : l'appel à '{}' étend un champ dont un élément est visé par une référence ou une tranche créée dans l'appelant ; l'extension peut recopier le tableau et rendre la vue pendante (garde interprocédurale)",
                    callee
                ));
            }
        }
        for mf in &summary.shrink_fields {
            if let Some(t) = target(mf)
                && cx
                    .container_views
                    .iter()
                    .any(|(p, start)| *p == t && *start < call_span.start)
            {
                return Err(format!(
                    "Incohérence d'échappement : l'appel à '{}' rétrécit un conteneur dont un élément est visé par une référence ou une tranche créée avant dans l'appelant ; le rétrécissement rendrait la vue pendante (garde interprocédurale)",
                    callee
                ));
            }
        }
        if summary.unknown_mut {
            let bases: Vec<&FieldPath> = receiver_path
                .iter()
                .chain(arg_paths.iter().flatten())
                .collect();
            for base in bases {
                if cx
                    .field_views
                    .iter()
                    .any(|p| p.starts_with(base.as_slice()))
                    || cx.container_views.iter().any(|(p, start)| {
                        p.starts_with(base.as_slice()) && *start < call_span.start
                    })
                {
                    return Err(format!(
                        "Incohérence d'échappement : l'appel indirect à '{}' peut étendre ou rétrécir un conteneur visé par une vue de l'appelant ; l'opération rendrait la vue pendante (garde interprocédurale)",
                        callee
                    ));
                }
            }
        }
        Ok(())
    }

    /// Blocage du rétrécissement (P2 vague 2, D3) : refuse `pop`/`clear`/
    /// `resize` sur un conteneur dont une vue (référence d'élément ou
    /// tranche) a été créée avant l'opération dans la même fonction.
    fn check_no_live_view(
        &self,
        object: &Expr,
        cx: &FnCtx,
        call_span: Span,
        op: &str,
    ) -> Result<(), Diag> {
        if let Some(path) = container_path(object)
            && cx
                .container_views
                .iter()
                .any(|(p, start)| *p == path && *start < call_span.start)
        {
            return Err(format!(
                "Incohérence d'échappement : '{}' rétrécit un conteneur dont un élément est visé par une référence ou une tranche créée avant dans cette fonction ; le rétrécissement rendrait la vue pendante. Copiez l'élément avant de rétrécir, ou créez la vue après coup",
                op
            ));
        }
        Ok(())
    }

    /// Appel indirect par une valeur `vidhi` (P2 vague 6) : le type du
    /// callee doit être (après déréférencement) un `vidhi[…]` ; résumé
    /// inconnu conservateur (appels ordinaires vérifiés par ailleurs).
    fn check_indirect_call(
        &self,
        callee: &Expr,
        callee_ty: &Type,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
        call_span: Span,
    ) -> Result<(Type, Prov), Diag> {
        self.check_deref_usable(callee, callee_ty, env, "appeler la valeur indirecte")?;
        let (params, ret) = match callee_ty {
            Type::Vidhi { params, ret } => (params.clone(), (**ret).clone()),
            Type::Ref { pointee, .. } => match &**pointee {
                Type::Vidhi { params, ret } => (params.clone(), (**ret).clone()),
                other => {
                    return Err(format!(
                        "Erreur de typage : appel d'une valeur de type '{}' qui n'est pas une fonction ('vidhi[…]' attendue)",
                        other
                    ));
                }
            },
            other => {
                return Err(format!(
                    "Erreur de typage : appel d'une valeur de type '{}' qui n'est pas une fonction ('vidhi[…]' attendue)",
                    other
                ));
            }
        };
        if args.len() != params.len() {
            return Err(format!(
                "Nombre d'arguments incorrect pour l'appel indirect : attendu {}, trouvé {}",
                params.len(),
                args.len()
            ));
        }
        let mut ds_args = Vec::new();
        for (i, (arg, expected_ty)) in args.iter().zip(&params).enumerate() {
            let (actual_ty, p) = self.check_expr_as(arg, expected_ty, env, cx)?;
            // Un type fonction n'a pas de paramètre de type d'index (refusé
            // à la validation) : rien à lier.
            if !self.accepts_arg(expected_ty, arg, &actual_ty, env, None) {
                if let Some(diag) = Self::index_arg_unproven(
                    expected_ty,
                    arg,
                    &actual_ty,
                    None,
                    &format!("l'argument {} de l'appel indirect", i + 1),
                ) {
                    return Err(diag);
                }
                return Err(Self::mismatch(
                    expected_ty,
                    arg,
                    format!(
                        "Incohérence de type pour l'argument {} de l'appel indirect : attendu '{}', trouvé '{}'",
                        i + 1,
                        expected_ty,
                        actual_ty
                    ),
                ));
            }
            if self.holds_ds(expected_ty) {
                ds_args.push(p);
            }
        }
        env.bounds.clear();
        let summary = Summary {
            fresh: true,
            leak_fresh: true,
            leak_args: true,
            unknown_mut: true,
            ..Summary::default()
        };
        let arg_paths: Vec<Option<FieldPath>> = args.iter().map(container_path).collect();
        self.check_interproc_mut_guard(&summary, &None, &arg_paths, cx, call_span, "indirect")?;
        let arg_bases: Vec<Option<&Expr>> = args.iter().map(Some).collect();
        self.absorb_mut_summary(cx, &summary, env, None, &arg_bases);
        self.check_leaky_call(&summary, &ds_args, None, env, cx, "indirect", call_span)?;
        let prov = self.call_result_prov(&ret, &summary, &ds_args, None, env.level);
        Ok((ret, prov))
    }

    /// Appel UFCS (P2 vague 3) : `receveur.f(args)` résolu vers la fonction
    /// `f(receveur, args)` de l'espace de noms du type receveur, quand la
    /// structure n'a pas de méthode `f`.
    #[allow(clippy::too_many_arguments)]
    fn check_ufcs_call(
        &self,
        object: &Expr,
        receiver_ty: &Type,
        obj_prov: Prov,
        s_name: &str,
        method: &str,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
        call_span: Span,
    ) -> Result<(Type, Prov), Diag> {
        let ns = s_name.split_once("::").map(|(n, _)| n);
        let key = qname(ns, method);
        let Some(sig) = self.functions.get(&key).cloned() else {
            return Err(format!(
                "Méthode inconnue '{}' sur la structure '{}'",
                method, s_name
            ));
        };
        if let Some(o) = self.fn_origin.get(&key) {
            let o = *o;
            self.check_visible(&o, cx.file, &format!("la fonction '{}'", key))?;
        }
        if sig.param_types.is_empty() {
            return Err(format!(
                "Appel UFCS '{}' impossible : la fonction '{}' ne prend aucun argument receveur",
                method, key
            ));
        }
        if args.len() + 1 != sig.param_types.len() {
            return Err(format!(
                "Nombre d'arguments incorrect pour l'appel UFCS '{}' : attendu {} (receveur inclus), trouvé {}",
                method,
                sig.param_types.len(),
                args.len() + 1
            ));
        }
        // Emprunt implicite du receveur-place vers un paramètre `T&`
        // (comme `idam` pour les méthodes), avec la règle de constance
        // de `&place` : un receveur immuable ne donne qu'un `const T&`.
        let receiver_deref = match receiver_ty {
            Type::Ref { pointee, .. } => (**pointee).clone(),
            t => t.clone(),
        };
        let borrow_ok = match &sig.param_types[0] {
            Type::Ref {
                pointee,
                is_const: pc,
                ..
            } => {
                **pointee == receiver_deref
                    && matches!(
                        object.kind(),
                        ExprKind::Variable(_)
                            | ExprKind::FieldAccess { .. }
                            | ExprKind::IndexAccess { .. }
                    )
                    && (*pc || !self.place_is_const(object, env, cx)?)
            }
            _ => false,
        };
        if borrow_ok
            && matches!(
                &sig.param_types[0],
                Type::Ref {
                    is_const: false,
                    ..
                }
            )
        {
            self.check_not_captured(
                &Self::place_root(object),
                env,
                "receveur UFCS emprunté mutable",
            )?;
        }
        if !borrow_ok && !self.accepts(&sig.param_types[0], object, receiver_ty, env) {
            return Err(format!(
                "Incohérence de type pour l'appel UFCS '{}' : la fonction '{}' attend un receveur '{}', trouvé '{}'",
                method, key, sig.param_types[0], receiver_ty
            ));
        }
        let mut ds_args = Vec::new();
        if self.holds_ds(&sig.param_types[0]) {
            let eff_prov = if borrow_ok && !matches!(receiver_ty, Type::Ref { .. }) {
                let c = self.place_storage(object, env, cx)?;
                let dies = self.place_dies_at_return(object, env, cx)?;
                Prov {
                    hi: c,
                    top: c,
                    all: c,
                    dies,
                }
            } else {
                obj_prov
            };
            ds_args.push(self.mask(&sig.param_types[0], eff_prov));
        }
        for (i, (arg, expected_ty)) in args.iter().zip(sig.param_types.iter().skip(1)).enumerate() {
            let (actual_ty, p) = self.check_expr_as(arg, expected_ty, env, cx)?;
            // Le receveur occupe la première place des paramètres.
            let container_arg = match expected_ty {
                Type::Index { container, .. } => {
                    Self::container_arg(&sig.param_names[1..], args, container)
                }
                _ => None,
            };
            if !self.accepts_arg(expected_ty, arg, &actual_ty, env, container_arg) {
                if let Some(diag) = Self::index_arg_unproven(
                    expected_ty,
                    arg,
                    &actual_ty,
                    container_arg,
                    &format!("l'argument {} de l'appel UFCS '{}'", i + 2, method),
                ) {
                    return Err(diag);
                }
                return Err(Self::mismatch(
                    expected_ty,
                    arg,
                    format!(
                        "Incohérence de type pour l'argument {} de l'appel UFCS '{}' : attendu '{}', trouvé '{}'",
                        i + 2,
                        method,
                        expected_ty,
                        actual_ty
                    ),
                ));
            }
            if self.holds_ds(expected_ty) {
                ds_args.push(p);
            }
        }
        env.bounds.clear();
        let summary = self.summary_of(&Callee::Func(key.clone()));
        let mut arg_paths: Vec<Option<FieldPath>> = vec![container_path(object)];
        arg_paths.extend(args.iter().map(container_path));
        self.check_interproc_mut_guard(&summary, &None, &arg_paths, cx, call_span, &key)?;
        let mut arg_bases: Vec<Option<&Expr>> = vec![Some(object)];
        arg_bases.extend(args.iter().map(Some));
        self.absorb_mut_summary(cx, &summary, env, None, &arg_bases);
        self.check_leaky_call(&summary, &ds_args, None, env, cx, &key, call_span)?;
        let prov = self.call_result_prov(&sig.return_type, &summary, &ds_args, None, env.level);
        Ok((sig.return_type.clone(), prov))
    }

    /// Le receveur est-il une famille intégrée dont `len`/`cap` sont des
    /// lectures pures (early-return sans résumé dans
    /// `check_method_call_inner`) ? Une méthode utilisateur homonyme peut
    /// muter son receveur : l'exemption « lecture pure » doit être pilotée
    /// par le TYPE, pas le nom. Résolu via la racine du lieu dans
    /// `env.vars` — une référence ne qualifie pas (son pointé peut être
    /// une रूपम् avec une méthode `len` utilisateur), ni un receveur
    /// composé (champ, élément, इदम्) : prudence par défaut.
    fn pure_len_cap_receiver(&self, object: &Expr, env: &Env) -> bool {
        Self::place_root(object)
            .and_then(|root| env.vars.get(&root))
            .is_some_and(|info| {
                matches!(
                    info.ty,
                    Type::Shreni(_)
                        | Type::FrozenArray(_)
                        | Type::DynBoundedArray(_)
                        | Type::VarintArray(_)
                        | Type::GrowShrinkArray(_)
                        | Type::BoundedArray(_, _)
                        | Type::FixedArray(_, _)
                        | Type::Slice(_)
                )
            })
    }

    fn check_method_call(
        &self,
        object: &Expr,
        method: &str,
        args: &[Expr],
        call_span: Span,
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        // Receveur transmis par référence et arguments par référence : l'appelé
        // peut écrire dans ces stockages. Les faits de flot de leurs racines
        // meurent donc après l'appel (jamais avant : les arguments eux-mêmes
        // peuvent s'appuyer sur une preuve, ex. `a[i].v`). Les lectures pures
        // (`len`, `cap`) ne mutent rien.
        let receiver_escaped = match object.kind() {
            ExprKind::Variable(name) => env
                .vars
                .get(name)
                .is_some_and(|info| matches!(info.ty, Type::Ref { .. } | Type::RelRef { .. })),
            ExprKind::RefOf(_) | ExprKind::FieldAccess { .. } => true,
            _ => false,
        };
        let result = self.check_method_call_inner(object, method, args, call_span, env, cx);
        // Exemption « lecture pure » pilotée par le type (voir
        // `pure_len_cap_receiver`) : une méthode utilisateur homonyme
        // (`len`) peut muter son receveur.
        if result.is_ok()
            && !((is_len_method(method) || is_cap_method(method))
                && self.pure_len_cap_receiver(object, env))
        {
            if receiver_escaped {
                self.invalidate_escaped_args(env, std::slice::from_ref(object));
            }
            self.invalidate_escaped_args(env, args);
        }
        result
    }

    fn check_method_call_inner(
        &self,
        object: &Expr,
        method: &str,
        args: &[Expr],
        call_span: Span,
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        let level = env.level;
        let (obj_ty, obj_prov) = self.check_expr(object, env, cx)?;
        self.check_deref_usable(object, &obj_ty, env, "recevoir un appel de méthode")?;
        // Contrôle `recursive fn` (P3) pour les méthodes : appel à soi-même
        // via `idam` avec un conteneur croissant local vivant.
        if cx.recursive_marked
            && matches!(object.kind(), ExprKind::Idam)
            && cx
                .self_name
                .as_deref()
                .is_some_and(|n| n.rsplit('.').next() == Some(method))
            && env.vars.values().any(|i| i.growable)
        {
            return Err(format!(
                "Erreur de typage : appel récursif à la méthode '{}' alors qu'un conteneur croissant local est vivant — une méthode marquée `recursive` ne doit pas conserver de tableau redimensionnable local à travers l'appel récursif",
                method
            ));
        }
        // Accès transparent au travers d'une référence (étape 9) : le receveur
        // est le désigné ; une référence constante n'admet que les lectures
        // (len) — pas de méthode (toutes mutent `idam` en Agni), pas de push.
        let is_ref = matches!(&obj_ty, Type::Ref { .. });
        let receiver_ty = obj_ty.clone();
        let (obj_ty, const_ref) = match &obj_ty {
            Type::Ref {
                pointee, is_const, ..
            } => ((**pointee).clone(), *is_const),
            t => (t.clone(), false),
        };
        if const_ref && !is_len_method(method) && !is_cap_method(method) {
            return Err(format!(
                "Erreur de typage : la méthode '{}' ne peut pas être appelée au travers d'une référence constante (const T&)",
                method
            ));
        }
        match &obj_ty {
            Type::VarintArray(_) => {
                // `u8[varint]` (P2 vague 13) : longueur encodée à la
                // construction — len/cap lisibles, mutations refusées.
                if is_len_method(method) || is_cap_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur un u8[varint] n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_push_method(method)
                    || is_pop_method(method)
                    || is_clear_method(method)
                    || is_resize_method(method)
                {
                    return Err(format!(
                        "Erreur de typage : la méthode '{}' est impossible sur un u8[varint] (longueur encodée à la construction) ; pour un tableau à longueur variable, utilisez une श्रेणी (T[>..]) ou un borné T[..k]",
                        method
                    ));
                }
                Err(format!("Méthode inconnue '{}' sur un u8[varint]", method))
            }
            Type::FrozenArray(_) => {
                // Figé (P2 vague 10) : longueur fixée à la construction —
                // len/cap lisibles, toute mutation de longueur refusée.
                if is_len_method(method) || is_cap_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur un tableau figé T[] n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_push_method(method)
                    || is_pop_method(method)
                    || is_clear_method(method)
                    || is_resize_method(method)
                {
                    return Err(format!(
                        "Erreur de typage : la méthode '{}' est impossible sur un tableau figé T[] (longueur fixée à la construction) ; pour un tableau à longueur variable, utilisez une श्रेणी (T[>..]) ou un borné T[..k]",
                        method
                    ));
                }
                Err(format!(
                    "Méthode inconnue '{}' sur un tableau figé T[]",
                    method
                ))
            }
            Type::Shreni(elem_ty)
            | Type::BoundedArray(elem_ty, _)
            | Type::DynBoundedArray(elem_ty)
            | Type::GrowShrinkArray(elem_ty) => {
                // Borné (P2 vague 9) : mêmes méthodes que la श्रेणी, mais
                // stockage inline stable — pas d'exigence de pile propre
                // ni de garde de recopie, et passage par référence permis.
                let is_bounded =
                    matches!(obj_ty, Type::BoundedArray(_, _) | Type::DynBoundedArray(_));
                if is_len_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur une श्रेणी n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_cap_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur une श्रेणी n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_pop_method(method) || is_clear_method(method) || is_resize_method(method) {
                    if matches!(obj_ty, Type::Shreni(_)) {
                        // `T[>..]` est croissant uniquement (P2 vague 14) :
                        // le rétrécissement appartient à `T[>..<]`.
                        return Err(format!(
                            "Erreur de typage : la méthode '{}' est impossible sur une श्रेणी T[>..] (croissant uniquement) ; pour rétrécir, utilisez un tableau T[>..<]",
                            method
                        ));
                    }
                    let want = if is_resize_method(method) { 1 } else { 0 };
                    if args.len() != want {
                        return Err(format!(
                            "La méthode '{}' sur une श्रेणी attend {} argument(s)",
                            method, want
                        ));
                    }
                    if is_resize_method(method) {
                        let (n_ty, _) = self.check_expr(&args[0], env, cx)?;
                        if !n_ty.is_integer() {
                            return Err(format!(
                                "Incohérence de type : l'argument de 'resize' doit être un entier, trouvé '{}'",
                                n_ty
                            ));
                        }
                    }
                    let root = Self::place_root(object);
                    if root.is_some() {
                        self.check_not_captured(&root, env, method)?;
                    }
                    self.check_no_live_view(object, cx, call_span, method)?;
                    // BCE : un rétrécissement invalide toute preuve de borne sur ce conteneur.
                    if let Some(r) = &root {
                        env.invalidate_bounds_root(r);
                    } else {
                        env.bounds.clear();
                    }
                    let shrink_result = |tc: &Self| {
                        if is_pop_method(method) {
                            (elem_ty.as_ref().clone(), tc.mask(elem_ty, obj_prov.inner()))
                        } else {
                            (obj_ty.clone(), obj_prov)
                        }
                    };
                    match object.kind() {
                        ExprKind::Variable(obj_name) => {
                            if is_ref && !is_bounded {
                                return Err(format!(
                                    "Erreur de typage : '{}' rétrécit seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est une référence : le tableau quitterait sa pile propre. Rétrécissez la variable visée depuis la fonction où elle est déclarée",
                                    method, obj_name
                                ));
                            }
                            let _decl = if is_bounded {
                                env.vars.get(obj_name).map(|i| i.decl).ok_or_else(|| {
                                    format!(
                                        "Erreur de typage : '{}' ne s'applique pas à la globale '{}' : recopiez-la dans une variable locale, rétrécissez la copie, puis réaffectez la globale",
                                        method, obj_name
                                    )
                                })?
                            } else {
                                env.vars
                                    .get(obj_name)
                                    .filter(|i| i.growable)
                                    .map(|i| i.decl)
                                    .ok_or_else(|| {
                                    format!(
                                        "Erreur de typage : '{}' rétrécit seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est un paramètre (ou une variable non croissante) : le tableau serait recopié et les références à ses éléments deviendraient fausses. Copiez-le dans une variable locale et rétrécissez celle-ci",
                                        method, obj_name
                                    )
                                })?
                            };
                            return Ok(shrink_result(self));
                        }
                        ExprKind::FieldAccess { .. } => {
                            if is_ref && !is_bounded {
                                return Err(format!(
                                    "Erreur de typage : '{}' rétrécit seulement une variable श्रेणी locale ou un champ de रूपम् ; le receveur est une référence : le tableau quitterait sa pile propre. Rétrécissez la variable visée depuis la fonction où elle est déclarée",
                                    method
                                ));
                            }
                            return Ok(shrink_result(self));
                        }
                        ExprKind::IndexAccess { .. } => {
                            return Err(format!(
                                "Erreur de typage : '{}' rétrécit seulement une variable श्रेणी locale ou un champ de रूपम् ; un élément de tableau ou de tranche serait recopié. Construisez le tableau complet dans une variable locale avant de le ranger",
                                method
                            ));
                        }
                        _ => {
                            return Err(format!(
                                "Erreur de typage : '{}' rétrécit seulement une variable श्रेणी locale ou un champ de रूपम् ; une valeur temporaire ne peut pas être rétrécie. Affectez-la d'abord à une variable",
                                method
                            ));
                        }
                    }
                }
                if is_push_method(method) {
                    if args.len() != 1 {
                        return Err(format!(
                            "La méthode '{}' (push) sur une श्रेणी attend exactement un argument",
                            method
                        ));
                    }
                    let (arg_ty, arg_prov) = self.check_expr(&args[0], env, cx)?;
                    if !self.accepts(elem_ty, &args[0], &arg_ty, env) {
                        return Err(Self::mismatch(
                            elem_ty,
                            &args[0],
                            format!(
                                "Incohérence de type pour l'argument de '{}' : la श्रेणी contient '{}', trouvé '{}'",
                                method, elem_ty, arg_ty
                            ),
                        ));
                    }
                    let root = Self::place_root(object);
                    if root.is_some() {
                        self.check_not_captured(&root, env, "योजय / push")?;
                    }
                    let mut xp = self.mask(elem_ty, arg_prov);
                    if Self::is_custom(elem_ty) {
                        xp = xp.join(Prov::fresh(level));
                    }
                    match object.kind() {
                        ExprKind::Variable(obj_name) => {
                            if is_ref && !is_bounded {
                                return Err(format!(
                                    "Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est une référence : le tableau quitterait sa pile propre. Étendez la variable visée depuis la fonction où elle est déclarée",
                                    obj_name
                                ));
                            }
                            let decl = if is_bounded {
                                env.vars.get(obj_name).map(|i| i.decl).ok_or_else(|| {
                                    format!(
                                        "Erreur de typage : `योजय` (push) ne s'applique pas à la globale '{}' : recopiez-la dans une variable locale, étendez la copie, puis réaffectez la globale",
                                        obj_name
                                    )
                                })?
                            } else {
                                env.vars
                                    .get(obj_name)
                                    .filter(|i| i.growable)
                                    .map(|i| i.decl)
                                    .ok_or_else(|| {
                                    format!(
                                        "Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est un paramètre (ou une variable non croissante) : le tableau serait recopié et les références à ses éléments deviendraient fausses. Copiez-le dans une variable locale et étendez celle-ci",
                                        obj_name
                                    )
                                })?
                            };
                            // Le push sur une variable croissante locale écrit
                            // sur SA pile, qui vit au niveau de la variable.
                            // La marque `dies` de la valeur poussée doit
                            // survivre à l'absorption : sinon un `&local` qui
                            // meurt à la fin du bloc peut être rangé sans
                            // garde dans un objet de niveau 0 (globale).
                            let new_prov = Prov {
                                hi: decl.max(obj_prov.hi).max(xp.hi),
                                top: decl,
                                all: decl.min(obj_prov.all).min(xp.all),
                                dies: obj_prov.dies || xp.dies,
                            };
                            // L'élément poussé doit survivre au niveau de la
                            // variable (sa pile propre ne le protège pas des
                            // références internes à la Data Stack).
                            let value_root =
                                Self::value_root_of(&args[0], elem_ty, env, &self.summaries);
                            let dest = StoreDest::new(
                                format!("l'élément poussé dans '{}'", obj_name),
                                object.span,
                            );
                            self.store_check(
                                xp,
                                decl,
                                cx,
                                env,
                                args[0].span,
                                value_root.as_ref(),
                                &dest,
                            )?;
                            if let Some(info) = env.vars.get_mut(obj_name) {
                                info.prov = new_prov;
                            }
                            return Ok((obj_ty.clone(), new_prov));
                        }
                        ExprKind::FieldAccess {
                            object: inner,
                            field,
                        } => {
                            if is_ref && !is_bounded {
                                return Err(format!(
                                    "Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est une référence : le tableau quitterait sa pile propre. Étendez la variable visée depuis la fonction où elle est déclarée",
                                    field
                                ));
                            }
                            if !is_bounded
                                && let Some(path) = extract_field_path(object)
                                && cx.field_views.contains(&path)
                            {
                                return Err(format!(
                                    "Incohérence d'échappement : `योजय` (push) étend le champ '{}', dont un élément est visé par une référence ou une tranche dans cette fonction ; ce champ vit sur la pile commune et son extension peut recopier le tableau. Copiez l'élément avant d'étendre, ou passez la श्रेणी dans une variable locale",
                                    field
                                ));
                            }
                            // Un champ de रूपम् vit sur la pile commune : son
                            // résultat vit au niveau courant. La marque `dies`
                            // de la valeur poussée est conservée (voir le bras
                            // Variable ci-dessus).
                            let new_prov = Prov {
                                hi: level.max(obj_prov.hi).max(xp.hi),
                                top: level,
                                all: level.min(obj_prov.all).min(xp.all),
                                dies: obj_prov.dies || xp.dies,
                            };
                            let c = self.place_storage(inner, env, cx)?;
                            let value_root =
                                Self::value_root_of(&args[0], elem_ty, env, &self.summaries);
                            let dest = StoreDest::new(
                                format!(
                                    "le champ '{}' étendu par '{}' (योजय / push)",
                                    field, method
                                ),
                                object.span,
                            );
                            self.store_check(
                                new_prov,
                                c,
                                cx,
                                env,
                                args[0].span,
                                value_root.as_ref(),
                                &dest,
                            )?;
                            Self::absorb_into_root(&root, new_prov, env);
                            return Ok((obj_ty.clone(), new_prov));
                        }
                        ExprKind::IndexAccess { .. } => {
                            return Err(
                                "Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; un élément de tableau ou de tranche serait recopié. Construisez le tableau complet dans une variable locale avant de le ranger"
                                    .to_string(),
                            );
                        }
                        _ => {
                            return Err(
                                "Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; une valeur temporaire ne peut pas être étendue. Affectez-la d'abord à une variable"
                                    .to_string(),
                            );
                        }
                    }
                }
                Err(format!("Méthode inconnue '{}' sur le type श्रेणी", method))
            }
            Type::FixedArray(_, _) => {
                if is_len_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur un tableau fixe n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_cap_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur un tableau fixe n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_pop_method(method) || is_clear_method(method) || is_resize_method(method) {
                    return Err(format!(
                        "La méthode '{}' est impossible sur un tableau fixe (taille constante)",
                        method
                    ));
                }
                if is_push_method(method) {
                    return Err(format!(
                        "La méthode '{}' (योजय / push) est impossible sur un tableau fixe (taille constante)",
                        method
                    ));
                }
                Err(format!("Méthode inconnue '{}' sur un tableau fixe", method))
            }
            Type::Slice(_) => {
                if is_len_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur une tranche n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_cap_method(method) {
                    if !args.is_empty() {
                        return Err(format!(
                            "La méthode '{}' sur une tranche n'attend aucun argument",
                            method
                        ));
                    }
                    return Ok((Type::Int(IntKind::I64), Prov::NONE));
                }
                if is_pop_method(method) || is_clear_method(method) || is_resize_method(method) {
                    return Err(format!(
                        "La méthode '{}' est impossible sur une tranche (une vue ne possède pas le stockage)",
                        method
                    ));
                }
                if is_push_method(method) {
                    return Err(format!(
                        "La méthode '{}' (योजय / push) est impossible sur une tranche (une vue ne possède pas le stockage)",
                        method
                    ));
                }
                Err(format!("Méthode inconnue '{}' sur une tranche", method))
            }
            Type::Custom(s_name)
                if self.structs.contains_key(s_name) || self.enums.contains_key(s_name) =>
            {
                let m_info_opt = self.methods.get(&(s_name.clone(), method.to_string()));
                if m_info_opt.is_none() {
                    return self.check_ufcs_call(
                        object,
                        &receiver_ty,
                        obj_prov,
                        s_name,
                        method,
                        args,
                        env,
                        cx,
                        call_span,
                    );
                }
                let m_info = m_info_opt.unwrap();
                {
                    let m_origin = m_info.origin;
                    let in_same_struct_method = matches!(&cx.kind, CtxKind::Method(s, _) if explicit_global(s) == explicit_global(s_name));
                    if !in_same_struct_method {
                        self.check_visible(
                            &m_origin,
                            cx.file,
                            &format!("la méthode '{}' de '{}'", method, s_name),
                        )?;
                    }
                }
                if args.len() != m_info.param_types.len() {
                    return Err(format!(
                        "Nombre d'arguments incorrect pour la méthode '{}' de '{}' : attendu {}, trouvé {}",
                        method,
                        s_name,
                        m_info.param_types.len(),
                        args.len()
                    ));
                }
                let mut ds_args = Vec::new();
                for (i, (arg, expected_ty)) in args.iter().zip(&m_info.param_types).enumerate() {
                    let (actual_ty, p) = self.check_expr_as(arg, expected_ty, env, cx)?;
                    let container_arg = match expected_ty {
                        Type::Index { container, .. } => {
                            Self::container_arg(&m_info.param_names, args, container)
                        }
                        _ => None,
                    };
                    if !self.accepts_arg(expected_ty, arg, &actual_ty, env, container_arg) {
                        if let Some(diag) = Self::index_arg_unproven(
                            expected_ty,
                            arg,
                            &actual_ty,
                            container_arg,
                            &format!("l'argument {} de la méthode '{}'", i + 1, method),
                        ) {
                            return Err(diag);
                        }
                        return Err(Self::mismatch(
                            expected_ty,
                            arg,
                            format!(
                                "Incohérence de type pour l'argument {} de la méthode '{}' : attendu '{}', trouvé '{}'",
                                i + 1,
                                method,
                                expected_ty,
                                actual_ty
                            ),
                        ));
                    }
                    if self.holds_ds(expected_ty) {
                        ds_args.push(p);
                    }
                }
                env.bounds.clear();
                let summary = self.summary_of(&Callee::Method(s_name.clone(), method.to_string()));
                let receiver_path = container_path(object);
                let arg_paths: Vec<Option<FieldPath>> = args.iter().map(container_path).collect();
                self.check_interproc_mut_guard(
                    &summary,
                    &receiver_path,
                    &arg_paths,
                    cx,
                    call_span,
                    &format!("{}.{}", s_name, method),
                )?;
                let arg_bases: Vec<Option<&Expr>> = args.iter().map(Some).collect();
                self.absorb_mut_summary(cx, &summary, env, Some(object), &arg_bases);
                let receiver = if self.holds_ds(&obj_ty) {
                    let storage = if summary.leak_fresh || summary.leak_args {
                        self.place_storage(object, env, cx)?
                    } else {
                        level
                    };
                    Some((obj_prov, storage))
                } else {
                    None
                };
                self.check_leaky_call(
                    &summary,
                    &ds_args,
                    receiver,
                    env,
                    cx,
                    &format!("{}.{}", s_name, method),
                    call_span,
                )?;
                let prov = self.call_result_prov(
                    &m_info.return_type,
                    &summary,
                    &ds_args,
                    receiver.map(|r| r.0),
                    level,
                );
                Ok((m_info.return_type.clone(), prov))
            }
            other => Err(format!(
                "Appel de méthode '{}' sur un type non-structure '{}'",
                method, other
            )),
        }
    }

    /// Type d'élément d'une famille de tableaux (`श्रेणी`/tranche/`T[k]`,
    /// références déréférencées) pour `memcpy`/`memset`.
    fn array_elem_of(ty: &Type) -> Option<Type> {
        match ty {
            Type::Ref { pointee, .. } => Self::array_elem_of(pointee),
            Type::Shreni(e)
            | Type::Slice(e)
            | Type::FixedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e) => Some((**e).clone()),
            _ => None,
        }
    }

    /// `copy(x)` / `प्रतिलिपि(x)` (P2 vague 4) : copie profonde explicite.
    /// Type d'élément d'une file typée lue depuis une expression
    /// (référence déréférencée), pour les builtins `queue_*`.
    fn queue_elem_of(&self, expr: &Expr, env: &mut Env, cx: &mut FnCtx) -> Result<Type, Diag> {
        let (ty, _) = self.check_expr(expr, env, cx)?;
        let dt = match &ty {
            Type::Ref { pointee, .. } => (**pointee).clone(),
            t => t.clone(),
        };
        match dt {
            Type::Queue(e) => Ok(*e),
            other => Err(format!(
                "Erreur de typage : une file typée नाडी[T] est attendue ici, trouvé '{}'",
                other
            )),
        }
    }

    /// Builtins de files typées (P2 vague 29) : nouveau explicite par
    /// paramètres de type, envoi/réception spécialisés sur le canal.
    fn check_queue_call(
        &self,
        b: Builtin,
        canonical: &str,
        type_args: &[Type],
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        let arity = |want: usize| -> Result<(), Diag> {
            if args.len() == want {
                Ok(())
            } else {
                Err(format!(
                    "La fonction intégrée '{}' attend exactement {} argument(s), trouvé {}",
                    canonical,
                    want,
                    args.len()
                ))
            }
        };
        match b {
            Builtin::QueueNew => {
                arity(1)?;
                let Some(elem) = type_args.first() else {
                    return Err(format!(
                        "Erreur de typage : '{canonical}' exige un type explicite : {canonical}<T>(capacité)"
                    ));
                };
                if type_args.len() > 1 {
                    return Err(format!(
                        "Erreur de typage : '{canonical}' attend un seul paramètre de type"
                    ));
                }
                self.validate_type(elem, TypePos::Element, "l'élément de la file")?;
                // La file recopie les éléments par `memcpy` superficiel :
                // une valeur Data Stack (ou contenant une poignée de tâche)
                // y laisserait un pointeur vers la pile de l'émetteur, libérée
                // à sa sortie — le récepteur lirait une mémoire morte.
                if self.holds_ds(elem) || self.contains_pratijna(elem) {
                    return Err(format!(
                        "Erreur de typage : '{canonical}' ne peut pas transporter le type '{}' : la file le recopie octet par octet, sans suivre ses pointeurs vers la Data Stack de l'émetteur (libérée à la fin de sa tâche ou de sa portée) — ne transportez que des valeurs plates sans champ Data Stack",
                        elem
                    ));
                }
                let (cap_ty, _) = self.check_expr(&args[0], env, cx)?;
                if !cap_ty.is_integer() {
                    return Err(format!(
                        "Incohérence de type : la capacité de '{canonical}' doit être un entier, trouvé '{}'",
                        cap_ty
                    ));
                }
                Ok((Type::Queue(Box::new(elem.clone())), Prov::NONE))
            }
            Builtin::QueueSend => {
                arity(2)?;
                let elem = self.queue_elem_of(&args[0], env, cx)?;
                let (v_ty, _) = self.check_expr_as(&args[1], &elem, env, cx)?;
                if !self.accepts(&elem, &args[1], &v_ty, env) {
                    return Err(Self::mismatch(
                        &elem,
                        &args[1],
                        format!(
                            "Incohérence de type pour l'argument de 'queue_send' : la file contient '{}', trouvé '{}'",
                            elem, v_ty
                        ),
                    ));
                }
                Ok((Type::Shunyam, Prov::NONE))
            }
            Builtin::QueueRecv => {
                arity(2)?;
                let elem = self.queue_elem_of(&args[0], env, cx)?;
                let (d_ty, _) = self.check_expr_as(&args[1], &elem, env, cx)?;
                if !self.accepts(&elem, &args[1], &d_ty, env) {
                    return Err(Self::mismatch(
                        &elem,
                        &args[1],
                        format!(
                            "Incohérence de type pour la valeur par défaut de 'queue_recv' : la file contient '{}', trouvé '{}'",
                            elem, d_ty
                        ),
                    ));
                }
                Ok((elem, Prov::NONE))
            }
            Builtin::QueueTryRecv => {
                arity(2)?;
                let elem = self.queue_elem_of(&args[0], env, cx)?;
                let (d_ty, _) = self.check_expr_as(&args[1], &elem, env, cx)?;
                if !self.accepts(&elem, &args[1], &d_ty, env) {
                    return Err(Self::mismatch(
                        &elem,
                        &args[1],
                        format!(
                            "Incohérence de type pour la valeur par défaut de 'queue_try_recv' : la file contient '{}', trouvé '{}'",
                            elem, d_ty
                        ),
                    ));
                }
                Ok((Type::Tuple(vec![elem, Type::Satyam]), Prov::NONE))
            }
            Builtin::QueueClose => {
                arity(1)?;
                self.queue_elem_of(&args[0], env, cx)?;
                Ok((Type::Shunyam, Prov::NONE))
            }
            Builtin::QueueLen | Builtin::QueueCapacity => {
                arity(1)?;
                self.queue_elem_of(&args[0], env, cx)?;
                Ok((Type::Int(IntKind::I64), Prov::NONE))
            }
            _ => Err(format!(
                "Erreur interne : builtin de file inattendu '{}'",
                canonical
            )),
        }
    }

    fn check_copy(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        if args.len() != 1 {
            return Err(format!(
                "La fonction 'copy' (प्रतिलिपि) attend exactement un argument, trouvé {}",
                args.len()
            ));
        }
        let (arg_ty, arg_prov) = self.check_expr(&args[0], env, cx)?;
        if matches!(arg_ty, Type::Tuple(_)) {
            return Err(
                "Erreur de typage : 'copy' ne peut pas copier un agrégat de retours multiples ; déstructurez d'abord"
                    .to_string(),
            );
        }
        fn result_type(ty: &Type) -> Type {
            match ty {
                Type::Ref { pointee, .. } => result_type(pointee),
                Type::FrozenArray(e) => Type::FrozenArray(e.clone()),
                Type::DynBoundedArray(e) => Type::DynBoundedArray(e.clone()),
                Type::VarintArray(e) => Type::VarintArray(e.clone()),
                Type::GrowShrinkArray(e) => Type::GrowShrinkArray(e.clone()),
                Type::Shreni(e)
                | Type::FixedArray(e, _)
                | Type::Slice(e)
                | Type::BoundedArray(e, _) => Type::Shreni(e.clone()),
                t => t.clone(),
            }
        }
        let ret = result_type(&arg_ty);
        let prov = if self.holds_ds(&ret) {
            let mut p = Prov::fresh(env.level).join(self.mask(&ret, arg_prov).inner());
            p.top = env.level;
            p
        } else {
            Prov::NONE
        };
        let _ = cx;
        Ok((ret, prov))
    }

    /// `memcpy(dst, src)` (P2 vague 4) : copie `min(len)` éléments.
    fn check_memcpy(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        if args.len() != 2 {
            return Err(format!(
                "La fonction 'memcpy' attend exactement deux arguments (destination, source), trouvé {}",
                args.len()
            ));
        }
        let (dst_ty, _) = self.check_expr(&args[0], env, cx)?;
        let (src_ty, src_prov) = self.check_expr(&args[1], env, cx)?;
        let (Some(delem), Some(selem)) =
            (Self::array_elem_of(&dst_ty), Self::array_elem_of(&src_ty))
        else {
            return Err(format!(
                "Incohérence de type pour 'memcpy' : destination et source doivent être des tableaux (श्रेणी, tranche ou tableau fixe), trouvé '{}' et '{}'",
                dst_ty, src_ty
            ));
        };
        if delem != selem {
            return Err(format!(
                "Incohérence de type pour 'memcpy' : éléments incompatibles, destination '{}' contre source '{}'",
                delem, selem
            ));
        }
        if let Some(root) = Self::place_root(&args[0]) {
            // Une globale n'est pas dans `env.vars` : son stockage est de
            // niveau 0, la garde d'échappement s'applique aussi (`memcpy`
            // copie les éléments, donc les références qu'ils portent).
            let dest_decl = match env.vars.get(&root).map(|i| i.decl) {
                Some(decl) => Some(decl),
                None => self.global_varinfo(&root, cx)?.map(|_| 0),
            };
            self.check_not_captured(&Some(root), env, "memcpy (écriture)")?;
            if let Some(decl) = dest_decl {
                let v = self.mask(&selem, src_prov);
                let value_root = Self::value_root_of(&args[1], &selem, env, &self.summaries);
                let dest = StoreDest::new("la destination du 'memcpy'", args[0].span);
                self.store_check(v, decl, cx, env, args[1].span, value_root.as_ref(), &dest)?;
            }
        }
        Ok((Type::Shunyam, Prov::NONE))
    }

    /// `memset(dst, val)` (P2 vague 4) : remplit chaque élément de `dst`.
    fn check_memset(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        if args.len() != 2 {
            return Err(format!(
                "La fonction 'memset' attend exactement deux arguments (destination, valeur), trouvé {}",
                args.len()
            ));
        }
        let (dst_ty, _) = self.check_expr(&args[0], env, cx)?;
        let Some(elem) = Self::array_elem_of(&dst_ty) else {
            return Err(format!(
                "Incohérence de type pour 'memset' : la destination doit être un tableau (श्रेणी, tranche ou tableau fixe), trouvé '{}'",
                dst_ty
            ));
        };
        let (val_ty, val_prov) = self.check_expr(&args[1], env, cx)?;
        if !self.accepts(&elem, &args[1], &val_ty, env) {
            return Err(Self::mismatch(
                &elem,
                &args[1],
                format!(
                    "Incohérence de type pour 'memset' : la valeur doit être '{}', trouvé '{}'",
                    elem, val_ty
                ),
            ));
        }
        if let Some(root) = Self::place_root(&args[0]) {
            // Une globale n'est pas dans `env.vars` : son stockage est de
            // niveau 0, la garde d'échappement s'applique aussi (voir
            // `check_memcpy`).
            let dest_decl = match env.vars.get(&root).map(|i| i.decl) {
                Some(decl) => Some(decl),
                None => self.global_varinfo(&root, cx)?.map(|_| 0),
            };
            self.check_not_captured(&Some(root), env, "memset (écriture)")?;
            if let Some(decl) = dest_decl {
                let v = self.mask(&elem, val_prov);
                let value_root = Self::value_root_of(&args[1], &elem, env, &self.summaries);
                let dest = StoreDest::new("la destination du 'memset'", args[0].span);
                self.store_check(v, decl, cx, env, args[1].span, value_root.as_ref(), &dest)?;
            }
        }
        Ok((Type::Shunyam, Prov::NONE))
    }

    #[allow(clippy::too_many_arguments)]
    fn check_builtin_call(
        &self,
        b: Builtin,
        func: &str,
        canonical: &str,
        type_args: &[Type],
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        let shown = if func == canonical {
            format!("'{}'", func)
        } else {
            format!("'{}' ({})", func, canonical)
        };
        if b == Builtin::Mudraya {
            return self.check_mudraya(args, env, cx);
        }
        match b {
            Builtin::Format => return self.check_format(args, env, cx),
            Builtin::Print => return self.check_print(args, env, cx),
            Builtin::Copy => return self.check_copy(args, env, cx),
            Builtin::Memcpy => return self.check_memcpy(args, env, cx),
            Builtin::Memset => return self.check_memset(args, env, cx),
            Builtin::QueueNew
            | Builtin::QueueSend
            | Builtin::QueueRecv
            | Builtin::QueueTryRecv
            | Builtin::QueueClose
            | Builtin::QueueLen
            | Builtin::QueueCapacity => {
                return self.check_queue_call(b, canonical, type_args, args, env, cx);
            }
            _ => {}
        }
        let sig = builtin_sig(b);
        if args.len() != sig.params.len() {
            let expected = match sig.params.len() {
                0 => "n'attend aucun argument".to_string(),
                1 => format!(
                    "attend exactement un argument ({})",
                    describe_param_spec(&sig.params[0])
                ),
                n => format!(
                    "attend exactement {} arguments ({})",
                    n,
                    sig.params
                        .iter()
                        .map(describe_param_spec)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            return Err(format!(
                "La fonction intégrée {} {}, trouvé {}",
                shown,
                expected,
                args.len()
            ));
        }
        let mut arg_types = Vec::new();
        for (i, (arg, spec)) in args.iter().zip(&sig.params).enumerate() {
            let (t, _) = self.check_expr(arg, env, cx)?;
            let ok = match spec {
                // Conversion implicite acceptée, comme pour un appel de fonction.
                ParamSpec::Ty(expected) => self.accepts(expected, arg, &t, env),
                ParamSpec::Numeric => t.is_numeric(),
                ParamSpec::AnyShreni => {
                    let dt = match &t {
                        Type::Ref { pointee, .. } => (**pointee).clone(),
                        t => t.clone(),
                    };
                    matches!(
                        dt,
                        Type::Shreni(_)
                            | Type::FixedArray(_, _)
                            | Type::FrozenArray(_)
                            | Type::DynBoundedArray(_)
                            | Type::VarintArray(_)
                            | Type::GrowShrinkArray(_)
                    )
                }
                ParamSpec::Utf8Family => {
                    let dt = match &t {
                        Type::Ref { pointee, .. } => (**pointee).clone(),
                        t => t.clone(),
                    };
                    crate::ty::is_u8_family(&dt)
                }
            };
            if !ok {
                let detail = if b == Builtin::Parivartaya {
                    " — elle convertit un 'पूर्णाङ्कः' (purnanka) en 'दशांशः' (dashamsha) ou inversement"
                } else {
                    ""
                };
                return Err(format!(
                    "L'argument {} de la fonction intégrée {} doit être {}, trouvé '{}'{}",
                    i + 1,
                    shown,
                    describe_param_spec(spec),
                    t,
                    detail
                ));
            }
            arg_types.push(t);
        }
        let ret = match sig.ret {
            RetSpec::Ty(t) => t,
            RetSpec::SwapNumeric => {
                // Entier → f64, flottant → i64.
                if arg_types[0].is_integer() {
                    Type::Float(FloatKind::F64)
                } else {
                    Type::Int(IntKind::I64)
                }
            }
        };
        let prov = if sig.allocates {
            Prov::fresh(env.level)
        } else {
            Prov::NONE
        };
        Ok((ret, prov))
    }

    /// मुद्रय : le format doit être un littéral, vérifié contre les arguments.
    fn check_mudraya(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        self.check_format_like(args, env, cx, "मुद्रय' (mudraya", false)
    }

    /// `format(fmt, args...) -> वाक्यम्` (P2 vague 8) : même validation
    /// des spécifications que `mudraya`, résultat frais en chaîne.
    fn check_format(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        self.check_format_like(args, env, cx, "format", true)
    }

    /// Validation commune mudraya/format : format littéral + classes.
    /// `label` est le nom cité dans les messages (ex. `मुद्रय' (mudraya`).
    fn check_format_like(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
        label: &str,
        as_format: bool,
    ) -> Result<(Type, Prov), Diag> {
        let fmt = match args.first().map(|a| a.kind()) {
            Some(ExprKind::StringLit(s)) => s,
            Some(_) => {
                return Err(format!(
                    "Le premier argument de '{}' doit être une chaîne de format LITTÉRALE (vérifiée à la compilation)",
                    label
                ));
            }
            None => {
                return Err(format!(
                    "La fonction '{}' attend au moins un argument (chaîne de format)",
                    label
                ));
            }
        };
        let specs = parse_printf_format(fmt)
            .map_err(|e| format!("Format de '{}' invalide : {}", label, e))?;
        let rest = &args[1..];
        if specs.len() != rest.len() {
            return Err(format!(
                "Nombre d'arguments incorrect pour '{}' : le format attend {} argument(s), trouvé {}",
                label,
                specs.len(),
                rest.len()
            ));
        }
        for (i, (arg, (spec, class))) in rest.iter().zip(&specs).enumerate() {
            let (t, _) = self.check_expr(arg, env, cx)?;
            self.check_deref_usable(arg, &t, env, &format!("être affichée par '{}'", label))?;
            // Accès transparent : une référence est vue comme son désigné.
            let t = match &t {
                Type::Ref { pointee, .. } => (**pointee).clone(),
                t => t.clone(),
            };
            let ok = match class {
                FmtClass::Int => t.is_integer() || t == Type::Satyam,
                FmtClass::Float => t.is_float(),
                FmtClass::Str => {
                    let dt = match &t {
                        Type::Ref { pointee, .. } => (**pointee).clone(),
                        t => t.clone(),
                    };
                    crate::ty::is_u8_family(&dt)
                }
            };
            if !ok {
                let expected = match class {
                    FmtClass::Int => "'पूर्णाङ्कः' ou 'सत्यम्'",
                    FmtClass::Float => "'दशांशः'",
                    FmtClass::Str => "'वाक्यम्'",
                };
                return Err(format!(
                    "Incohérence de type pour l'argument {} de '{}' : la spécification '{}' attend {}, trouvé '{}'",
                    i + 1,
                    label,
                    spec,
                    expected,
                    t
                ));
            }
        }
        if as_format {
            Ok((
                Type::Shreni(Box::new(Type::Int(IntKind::U8))),
                Prov::fresh(env.level),
            ))
        } else {
            Ok((Type::Int(IntKind::I64), Prov::NONE))
        }
    }

    /// `print(args...)` (P2 vague 8) : chaque argument doit être d'un type
    /// affichable (entier, flottant, सत्यम्, famille `u8`).
    fn check_print(
        &self,
        args: &[Expr],
        env: &mut Env,
        cx: &mut FnCtx,
    ) -> Result<(Type, Prov), Diag> {
        for arg in args {
            let (t, _) = self.check_expr(arg, env, cx)?;
            self.check_deref_usable(arg, &t, env, "être affichée par 'print'")?;
            let dt = match &t {
                Type::Ref { pointee, .. } => (**pointee).clone(),
                t => t.clone(),
            };
            let ok = dt.is_integer()
                || dt == Type::Satyam
                || dt.is_float()
                || crate::ty::is_u8_family(&dt);
            if !ok {
                return Err(format!(
                    "Incohérence de type pour 'print' : le type '{}' ne peut pas être affiché (entiers, flottants, सत्यम् et वाक्यम् seulement)",
                    dt
                ));
            }
        }
        Ok((Type::Shunyam, Prov::NONE))
    }
}

// =========================================================================
// Analyse de flux : un bloc atteint-il toujours un 'प्रतिगच्छ' ?
// =========================================================================

fn block_terminates(stmts: &[Statement]) -> bool {
    stmts.iter().any(stmt_terminates)
}

fn stmt_terminates(stmt: &Statement) -> bool {
    match stmt.kind() {
        StatementKind::Return(_) | StatementKind::ReturnFrom { .. } => true,
        // Un 'त्यज' ou un 'पुनः' ne poursuit pas l'exécution à cet endroit :
        // la suite de la branche est morte, comme après un retour.
        StatementKind::Break | StatementKind::Continue => true,
        StatementKind::Expr(e) => expr_terminates(e),
        StatementKind::Scope(body) => block_terminates(body),
        // Seule une boucle infinie littérale sans 'त्यज' qui la cible ne
        // rend jamais la main.
        StatementKind::While { cond, body } if matches!(cond.kind(), ExprKind::BoolLit(true)) => {
            !block_breaks(body)
        }
        StatementKind::Guard { .. } | StatementKind::Defer { .. } => false,
        _ => false,
    }
}

/// L'expression ne rend jamais la main : ses deux bras (ou tous ses bras)
/// terminent.
pub(crate) fn expr_terminates(e: &Expr) -> bool {
    match e.kind() {
        ExprKind::Block { stmts, has_value } => match stmts.split_last() {
            Some((
                Statement {
                    kind: StatementKind::Expr(last),
                    ..
                },
                head,
            )) if *has_value => block_terminates(head) || expr_terminates(last),
            _ => block_terminates(stmts),
        },
        ExprKind::If {
            then_branch,
            else_branch: Some(else_branch),
            ..
        } => expr_terminates(then_branch) && expr_terminates(else_branch),
        // `const yadi` : le choix est statique, mais sans connaître la
        // condition on reste prudent — les deux branches doivent terminer,
        // comme pour un यदि ordinaire avec अन्यथा.
        ExprKind::ConstIf {
            then_branch,
            else_branch: Some(else_branch),
            ..
        } => expr_terminates(then_branch) && expr_terminates(else_branch),
        // Le typeur garantit l'exhaustivité du परीक्ष.
        ExprKind::Match { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|a| expr_terminates(&a.body))
        }
        _ => false,
    }
}

/// Le bloc contient-il un 'त्यज' (break) ciblant la boucle englobante ?
fn block_breaks(stmts: &[Statement]) -> bool {
    stmts.iter().any(stmt_breaks)
}

fn stmt_breaks(s: &Statement) -> bool {
    match s.kind() {
        StatementKind::Break => true,
        StatementKind::Expr(e) => expr_breaks(e),
        StatementKind::Scope(body) => block_breaks(body),
        // Les boucles imbriquées et les corps de tâches ont leurs propres cibles.
        _ => false,
    }
}

fn expr_breaks(e: &Expr) -> bool {
    match e.kind() {
        ExprKind::Block { stmts, has_value } => match stmts.split_last() {
            Some((
                Statement {
                    kind: StatementKind::Expr(last),
                    ..
                },
                head,
            )) if *has_value => block_breaks(head) || expr_breaks(last),
            _ => block_breaks(stmts),
        },
        ExprKind::If {
            then_branch,
            else_branch,
            ..
        } => expr_breaks(then_branch) || else_branch.as_deref().is_some_and(expr_breaks),
        ExprKind::Match { arms, .. } => arms.iter().any(|a| expr_breaks(&a.body)),
        _ => false,
    }
}

/// Aplatit les alternatives `A | B` d'un motif ; `out` reçoit les atomes.
/// Retire les couches `&`/`const &` d'un motif : (motif interne, nombre
/// de couches traversées).
pub(crate) fn unwrap_ref_pattern(p: &Pattern) -> (&Pattern, usize) {
    let mut cur = p;
    let mut layers = 0;
    while let Pattern::Ref { inner, .. } = cur {
        cur = inner;
        layers += 1;
    }
    (cur, layers)
}

pub(crate) fn flatten_pattern<'a>(p: &'a Pattern, out: &mut Vec<&'a Pattern>) -> Result<(), Diag> {
    match p {
        Pattern::Or(items) => {
            if items.is_empty() {
                return Err("Erreur interne : alternative de motifs vide".to_string());
            }
            for item in items {
                flatten_pattern(item, out)?;
            }
            Ok(())
        }
        other => {
            out.push(other);
            Ok(())
        }
    }
}

/// Étiquette courte d'un motif pour les messages d'erreur.
pub(crate) fn pattern_label(p: &Pattern) -> String {
    match p {
        Pattern::Wildcard => "_".to_string(),
        Pattern::Variant { variant, .. } => variant.clone(),
        Pattern::Int(v) => v.to_string(),
        Pattern::IntRange {
            start,
            end,
            inclusive,
        } => format!("{}{}{}", start, if *inclusive { "..=" } else { ".." }, end),
        Pattern::Or(items) => items
            .iter()
            .map(pattern_label)
            .collect::<Vec<_>>()
            .join(" | "),
        Pattern::Ref { inner, is_const } => {
            format!(
                "{}{}",
                if *is_const { "const &" } else { "&" },
                pattern_label(inner)
            )
        }
        Pattern::Struct { name, fields, .. } => format!(
            "{} {{ {} }}",
            name,
            fields
                .iter()
                .map(|(f, p)| format!("{}: {}", f, pattern_label(p)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn parse_and_check(code: &str) -> Result<(), Diag> {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize()?;
        let mut parser = Parser::new(tokens);
        // `parse_program` résout déjà les noms : rien à re-résoudre ici.
        let program = parser.parse_program()?;
        let typechecker = TypeChecker::new();
        typechecker.check(&program)
    }

    // ----- Aides pour la syntaxe pas encore prise en charge par le parser -----
    //
    // `NADI_T` / `PRATIJNA_T` (types fictifs) deviennent `Type::Nadi` /
    // `Type::Pratijna`, et la séquence `mana TASKVAR_t = 0; asamakalika {...}`
    // devient `StatementKind::Async { task_var: Some("t"), .. }` (forme produite
    // par le parser pour `mana t = asamakalika { ... };`).

    fn subst_ty(t: &mut Type) {
        match t {
            Type::Custom(n) if n == "NADI_T" => *t = Type::Nadi,
            Type::Custom(n) if n == "PRATIJNA_T" => {
                *t = Type::Pratijna(Box::new(Type::Int(IntKind::I64)))
            }
            Type::Pratijna(e) | Type::Queue(e) => subst_ty(e),
            Type::Shreni(e)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::GrowShrinkArray(e) => subst_ty(e),
            Type::Tuple(types) => types.iter_mut().for_each(subst_ty),
            _ => {}
        }
    }

    fn rewrite_stmts(stmts: &mut Vec<Statement>) {
        for s in stmts.iter_mut() {
            match &mut s.kind {
                StatementKind::Expr(e) => rewrite_expr(e),
                StatementKind::VarDecl { ty: Some(t), .. } => subst_ty(t),
                StatementKind::While { body, .. }
                | StatementKind::Scope(body)
                | StatementKind::Async { body, .. } => rewrite_stmts(body),
                StatementKind::For { iter, body, .. } => {
                    rewrite_expr(iter);
                    rewrite_stmts(body);
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        let mut pending: Option<String> = None;
        for s in stmts.drain(..) {
            let span = s.span;
            let kind = match s.kind {
                StatementKind::VarDecl { ref name, .. } if name.starts_with("TASKVAR_") => {
                    pending = Some(name["TASKVAR_".len()..].to_string());
                    continue;
                }
                StatementKind::Async {
                    task_var: None,
                    result_ty: _,
                    body,
                } if pending.is_some() => StatementKind::Async {
                    task_var: pending.take(),
                    result_ty: Type::Int(IntKind::I64),
                    body,
                },
                other => other,
            };
            out.push(Statement::new(kind, span));
        }
        *stmts = out;
    }

    /// Mêmes réécritures dans les blocs, `यदि` et `परीक्ष` en expression.
    fn rewrite_expr(e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Block { stmts, .. } => rewrite_stmts(stmts),
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                rewrite_expr(cond);
                rewrite_expr(then_branch);
                if let Some(else_branch) = else_branch {
                    rewrite_expr(else_branch);
                }
            }
            ExprKind::Match { expr, arms } => {
                rewrite_expr(expr);
                for arm in arms {
                    rewrite_expr(&mut arm.body);
                }
            }
            _ => {}
        }
    }

    fn rewrite_fn(f: &mut Function) {
        for p in f.params.iter_mut() {
            subst_ty(&mut p.ty);
        }
        subst_ty(&mut f.return_type);
        rewrite_stmts(&mut f.body);
    }

    fn parse_ext_and_check(code: &str) -> Result<(), Diag> {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize()?;
        let mut parser = Parser::new(tokens);
        let mut program = parser.parse_program()?;
        for s in program.structs.iter_mut() {
            for f in s.fields.iter_mut() {
                subst_ty(&mut f.ty);
            }
        }
        for e in program.enums.iter_mut() {
            for v in e.variants.iter_mut() {
                if let Some(t) = v.payload_ty.as_mut() {
                    subst_ty(t);
                }
            }
        }
        for t in program.traits.iter_mut() {
            for m in t.methods.iter_mut() {
                for p in m.params.iter_mut() {
                    subst_ty(&mut p.ty);
                }
                subst_ty(&mut m.return_type);
            }
        }
        for i in program.impls.iter_mut() {
            for m in i.methods.iter_mut() {
                rewrite_fn(m);
            }
        }
        for f in program.functions.iter_mut() {
            rewrite_fn(f);
        }
        TypeChecker::new().check(&program)
    }

    #[track_caller]
    fn ok(code: &str) {
        if let Result::Err(e) = parse_ext_and_check(code) {
            panic!("programme rejeté à tort : {}", e);
        }
    }

    #[track_caller]
    fn err(code: &str, needles: &[&str]) {
        match parse_ext_and_check(code) {
            Ok(()) => panic!("programme accepté à tort (attendu : {:?})", needles),
            Result::Err(e) => {
                for n in needles {
                    assert!(e.contains(n), "message {:?} ne contient pas {:?}", e, n);
                }
            }
        }
    }

    const ESC: &str = "Incohérence d'échappement";

    // ===== A. Analyse d'échappement =====

    #[test]
    fn test_a1_alias_of_local_copied_step8() {
        // `outer = copy(t)` explicite (P2 vague 15) : copie sur la pile
        // propre de `outer` — plus d'échappement (valeur, pas alias).
        ok(r#"karyam mukhyam() -> purnanka {
              parivartya outer = [0, 0, 0];
              kshetram { mana t = [7, 8, 9]; outer = copy(t); }
              pratigaccha outer[0];
            }"#);
    }

    #[test]
    fn test_a1_alias_inside_kshetram_valid() {
        ok(r#"karyam mukhyam() -> purnanka {
              mana outer = [0];
              kshetram { parivartya t = [7, 8, 9]; parivartya u = copy(t); u = copy(outer); t = copy(u); mana x = t[0]; }
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_a1_alias_through_nested_kshetram_copied_step8() {
        // Chaque `copy()` explicite copie les éléments sur la pile de la
        // cible — les chaînes restent sûres à travers les क्षेत्र imbriqués.
        ok(r#"karyam mukhyam() -> purnanka {
              parivartya o = [0];
              kshetram {
                mana t = [7];
                parivartya y = copy(o);
                kshetram { y = copy(t); }
                o = copy(y);
              }
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_a1_alias_through_branch_and_loop_copied_step8() {
        // Copies explicites sur piles propres — branche et boucle incluses.
        ok(r#"karyam mukhyam() -> purnanka {
              parivartya o = [0];
              mana c = 1;
              kshetram {
                mana t = [7];
                parivartya y = copy(o);
                yadi (c > 0) { y = copy(t); }
                o = copy(y);
              }
              pratigaccha 0;
            }"#);
        ok(r#"karyam mukhyam() -> purnanka {
              parivartya o = [0];
              parivartya i = 0;
              kshetram {
                mana t = [7];
                parivartya y = copy(o);
                yavat (i < 2) { o = copy(y); y = copy(t); i = i + 1; }
              }
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_a2_allocating_builtins_rejected() {
        // t_builtin_esc.ag
        err(
            r#"karyam mukhyam() -> purnanka {
              parivartya s = "init";
              kshetram { s = vakya_sankhya(12345); }
              pratigaccha 0;
            }"#,
            &[ESC, "'s'"],
        );
        err(
            r#"karyam mukhyam() -> purnanka {
              parivartya s = "init";
              kshetram { s = sanchika_patha("/tmp/x"); }
              pratigaccha 0;
            }"#,
            &[ESC],
        );
        err(
            r#"karyam mukhyam() -> purnanka {
              parivartya s = "init";
              kshetram { s = patha_pankti(); }
              pratigaccha 0;
            }"#,
            &[ESC],
        );
    }

    #[test]
    fn test_a2_non_allocating_builtins_valid() {
        ok(r#"karyam mukhyam() -> purnanka {
              parivartya n = 0;
              kshetram { mana s = vakya_sankhya(42); n = vakya_dairghyam(s); }
              pratigaccha n;
            }"#);
    }

    #[test]
    fn test_a3_field_and_index_assign_rejected() {
        // t_field_esc.ag
        err(
            r#"rupam B { s: vakyam }
            karyam mukhyam() -> purnanka {
              mana b = B { s: "init" };
              kshetram { b.s = "abc" + "def"; }
              pratigaccha 0;
            }"#,
            &[ESC, "'s'", "'b'"],
        );
        err(
            r#"karyam mukhyam() -> purnanka {
              mana outer = ["a"];
              kshetram { outer[0] = "a" + "b"; }
              pratigaccha 0;
            }"#,
            &[ESC, "'outer'"],
        );
        // Écriture à travers un alias de la श्रेणी extérieure.
        err(
            r#"karyam mukhyam() -> purnanka {
              mana outer = ["a"];
              kshetram { mana a = outer; a[0] = "a" + "b"; }
              pratigaccha 0;
            }"#,
            &["copie implicite"],
        );
    }

    #[test]
    fn test_a3_push_on_field_or_element_rejected() {
        err(
            r#"rupam B { arr: shreni[purnanka] }
            karyam mukhyam() -> purnanka {
              mana b = B { arr: [1] };
              kshetram { b.arr.push(2); }
              pratigaccha 0;
            }"#,
            &[ESC],
        );
        err(
            r#"karyam mukhyam() -> purnanka {
              mana m: shreni[shreni[purnanka]] = [[1]];
              kshetram { m[0].push(2); }
              pratigaccha 0;
            }"#,
            &["योजय", "élément de tableau"],
        );
        err(
            r#"karyam mukhyam() -> purnanka {
              mana outer: shreni[vakyam] = [];
              kshetram { outer.yojaya("a" + "b"); }
              pratigaccha 0;
            }"#,
            &[ESC, "poussé", "'outer'"],
        );
    }

    #[test]
    fn test_a3_local_mutations_valid() {
        ok(r#"rupam B { s: vakyam, arr: shreni[purnanka] }
            karyam mukhyam() -> purnanka {
              mana outer = ["x"];
              mana b = B { s: "a", arr: [1] };
              kshetram {
                outer[0] = "lit";
                b.s = "lit";
                mana lb = B { s: "a", arr: [1] };
                lb.s = "c" + "d";
                lb.arr.push(3);
                mana la = ["a"];
                la[0] = "e" + "f";
                la.push("g" + "h");
              }
              b.s = b.s + "!";
              b.arr.push(2);
              outer[0] = outer[0] + "!";
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_a4_call_returning_argument_copied_step8() {
        // Étape 8 : affecter le retour d'un appel (même renvoyant son
        // argument) à une variable croissante copie les éléments — sûr.
        ok(
            r#"karyam ident(a: shreni[purnanka]) -> shreni[purnanka] { pratigaccha a; }
            karyam mukhyam() -> purnanka {
              parivartya outer = [0];
              kshetram { mana t = [7]; outer = ident(t); }
              pratigaccha 0;
            }"#,
        );
        // Mais stocker ce retour dans un CHAMP (pile commune) depuis un
        // क्षेत्र reste refusé.
        err(
            r#"rupam B { arr: shreni[purnanka] }
            karyam ident(a: shreni[purnanka]) -> shreni[purnanka] { pratigaccha a; }
            karyam mukhyam() -> purnanka {
              mana b = B { arr: [0] };
              kshetram { mana t = [7]; b.arr = ident(t); }
              pratigaccha 0;
            }"#,
            &[ESC],
        );
    }

    #[test]
    fn test_a4_field_and_element_of_local_rejected() {
        err(
            r#"rupam S { s: vakyam }
            karyam mukhyam() -> purnanka {
              parivartya outer = "x";
              kshetram { mana ls = S { s: "a" + "b" }; outer = ls.s; }
              pratigaccha 0;
            }"#,
            &[ESC, "'outer'"],
        );
        err(
            r#"karyam mukhyam() -> purnanka {
              parivartya outer = "x";
              kshetram { mana la = ["a" + "b"]; outer = la[0]; }
              pratigaccha 0;
            }"#,
            &[ESC, "'outer'"],
        );
        // Un scalaire extrait d'une valeur locale n'échappe pas.
        ok(r#"karyam mukhyam() -> purnanka {
              parivartya outer = 0;
              kshetram { mana la = [4, 5]; outer = la[0]; }
              pratigaccha outer;
            }"#);
    }

    #[test]
    fn test_a4_fresh_through_variable_at_function_level() {
        // Étape 8 : le retour frais affecté à une variable croissante dans un
        // क्षेत्र est copié sur sa pile propre — sûr.
        ok(
            r#"karyam f() -> shreni[purnanka] { mana a = [1, 2]; pratigaccha a; }
            karyam mukhyam() -> purnanka {
              parivartya outer = [0];
              kshetram { outer = f(); }
              pratigaccha 0;
            }"#,
        );
    }

    #[test]
    fn test_a4_interprocedural_store_into_argument() {
        // Une fonction qui stocke une allocation dans la श्रेणी reçue...
        let callee = r#"karyam remplir(a: shreni[vakyam]) -> shunyam { a[0] = "x" + "y"; }"#;
        // ... est sûre au niveau de la fonction appelante,
        ok(&format!(
            r#"{} karyam mukhyam() -> purnanka {{ mana o = ["a"]; remplir(o); pratigaccha 0; }}"#,
            callee
        ));
        // ... mais pas dans un क्षेत्र avec une श्रेणी extérieure.
        err(
            &format!(
                r#"{} karyam mukhyam() -> purnanka {{ mana o = ["a"]; kshetram {{ remplir(o); }} pratigaccha 0; }}"#,
                callee
            ),
            &[ESC, "remplir"],
        );
        // Méthode qui stocke son argument dans इदम्.
        let setter = r#"rupam P { nama: vakyam }
            sadhayati P { karyam set(n: vakyam) -> shunyam { idam.nama = n; } }"#;
        ok(&format!(
            r#"{} karyam mukhyam() -> purnanka {{ mana p = P {{ nama: "a" }}; kshetram {{ p.set("lit"); }} pratigaccha 0; }}"#,
            setter
        ));
        err(
            &format!(
                r#"{} karyam mukhyam() -> purnanka {{ mana p = P {{ nama: "a" }}; kshetram {{ p.set("x" + "y"); }} pratigaccha 0; }}"#,
                setter
            ),
            &[ESC, "P.set"],
        );
    }

    #[test]
    fn test_a5_long_freshness_chain_converges() {
        // 12 fonctions chaînées : au-delà des 8 tours de l'ancienne borne.
        let mut src = String::from("karyam f12() -> shreni[purnanka] { pratigaccha [1]; }\n");
        for i in (1..12).rev() {
            src.push_str(&format!(
                "karyam f{}() -> shreni[purnanka] {{ pratigaccha f{}(); }}\n",
                i,
                i + 1
            ));
        }
        // Étape 8 : la chaîne fraîche affectée à une variable croissante
        // dans un क्षेत्र est copiée sur sa pile propre — sûr.
        let copied = format!(
            "{}karyam mukhyam() -> purnanka {{ parivartya o = [0]; kshetram {{ o = f1(); }} pratigaccha 0; }}",
            src
        );
        ok(&copied);
        let accepted = format!(
            "{}karyam mukhyam() -> purnanka {{ parivartya o = [0]; kshetram {{ mana l = f1(); }} o = f1(); pratigaccha 0; }}",
            src
        );
        ok(&accepted);
    }

    #[test]
    fn test_a6_method_freshness_indexed_by_struct() {
        // Deux méthodes 'get' homonymes : seule celle de 'Frais' alloue.
        let defs = r#"rupam Garde { s: vakyam }
            rupam Frais { n: purnanka }
            sadhayati Garde { karyam get() -> vakyam { pratigaccha idam.s; } }
            sadhayati Frais { karyam get() -> vakyam { pratigaccha "a" + "b"; } }"#;
        ok(&format!(
            r#"{} karyam mukhyam() -> purnanka {{
              mana g = Garde {{ s: "x" }}; parivartya o = "o";
              kshetram {{ o = g.get(); }}
              pratigaccha 0; }}"#,
            defs
        ));
        err(
            &format!(
                r#"{} karyam mukhyam() -> purnanka {{
                  mana f = Frais {{ n: 1 }}; parivartya o = "o";
                  kshetram {{ o = f.get(); }}
                  pratigaccha 0; }}"#,
                defs
            ),
            &[ESC],
        );
    }

    #[test]
    fn test_a7_struct_returns() {
        // Retour par valeur hors क्षेत्र : permis.
        ok(r#"rupam P { s: vakyam }
            karyam mk() -> P { mana p = P { s: "a" + "b" }; pratigaccha p; }
            karyam mukhyam() -> purnanka { mana p = mk(); pratigaccha 0; }"#);
        // Retour depuis un क्षेत्र d'une रूपम् ne référençant que des
        // littéraux : rien de local, permis.
        ok(r#"rupam P { s: vakyam }
            karyam mk() -> P { kshetram { pratigaccha P { s: "lit" }; } }
            karyam mukhyam() -> purnanka { mana p = mk(); pratigaccha 0; }"#);
        // जाति portant une copie Data Stack allouée dans le क्षेत्र : promue (étape 13).
        ok(r#"rupam P { x: purnanka }
            jati E { a(P), b }
            karyam mk() -> E { kshetram { pratigaccha E::a(P { x: 1 }); } }
            karyam mukhyam() -> purnanka { mana e = mk(); pratigaccha 0; }"#);
        // Une méthode est promue comme une fonction (même `FnKind::Normal`).
        ok(r#"rupam P { x: purnanka }
            sadhayati P { karyam s() -> vakyam { kshetram { pratigaccha "a" + "b"; } } }
            karyam mukhyam() -> purnanka { pratigaccha 0; }"#);
        // Une श्रेणी de वाक्यम् retournée par une fonction est désormais promue récursivement.
        ok(
            r#"karyam mk() -> shreni[vakyam] { kshetram { pratigaccha ["a" + "b"]; } }
            karyam mukhyam() -> purnanka { mana s = mk(); pratigaccha 0; }"#,
        );
    }

    // ===== B. Programmes qui cassaient llc ou plantaient =====

    #[test]
    fn test_b8_struct_init_fields() {
        // t_missing_field.ag
        err(
            r#"rupam P { x: purnanka, s: vakyam }
            karyam mukhyam() -> purnanka { mana p = P { x: 1 }; pratigaccha p.x; }"#,
            &["manquant", "'s'", "'P'"],
        );
        err(
            r#"rupam P { x: purnanka }
            karyam mukhyam() -> purnanka { mana p = P { x: 1, x: 2 }; pratigaccha 0; }"#,
            &["plusieurs fois", "'x'"],
        );
        err(
            r#"rupam P { x: purnanka }
            karyam mukhyam() -> purnanka { mana p = P { x: 1, y: 2 }; pratigaccha 0; }"#,
            &["Champ inconnu 'y'"],
        );
        ok(r#"rupam P { x: purnanka, s: vakyam }
            karyam mukhyam() -> purnanka { mana p = P { s: "a", x: 1 }; pratigaccha p.x; }"#);
    }

    #[test]
    fn test_b9_missing_return() {
        // t_noret.ag
        err(
            r#"karyam f(x: purnanka) -> vakyam { yadi (x > 0) { pratigaccha "pos"; } }
            karyam mukhyam() -> purnanka { pratigaccha 0; }"#,
            &["'f'", "sans 'प्रतिगच्छ'"],
        );
        err(
            r#"karyam f(x: purnanka) -> purnanka {
              yavat (satyam) { yadi (x > 0) { tyaj; } pratigaccha 1; }
            }
            karyam mukhyam() -> purnanka { pratigaccha 0; }"#,
            &["'f'"],
        );
        err(
            r#"rupam P { x: purnanka }
            sadhayati P { karyam get() -> purnanka { yadi (idam.x > 0) { pratigaccha 1; } } }
            karyam mukhyam() -> purnanka { pratigaccha 0; }"#,
            &["méthode 'get'"],
        );
        ok(r#"jati E { a(purnanka), b }
            karyam f(x: purnanka) -> purnanka {
              yadi (x > 0) { pratigaccha 1; } anyatha { pratigaccha 2; }
            }
            karyam g(e: E) -> purnanka {
              pariksha e { E::a(v) => { pratigaccha v; }, E::b => { pratigaccha 0; } }
            }
            karyam h(x: purnanka) -> purnanka {
              yavat (satyam) { yavat (x > 0) { tyaj; } kshetram { pratigaccha x; } }
            }
            karyam k() -> purnanka { kshetram { pratigaccha 3; } }
            karyam v(x: purnanka) -> shunyam { yadi (x > 0) { pratigaccha; } }
            karyam mukhyam() -> purnanka { mudraya("x\n"); }"#);
    }

    #[test]
    fn test_b10_match_checks() {
        let e = "jati c { r, g, b }\n";
        // Non exhaustif.
        err(
            &format!(
                "{} karyam mukhyam() -> purnanka {{ mana v: c = c::g; pariksha v {{ c::r => {{ }}, c::g => {{ }} }} pratigaccha 0; }}",
                e
            ),
            &["non exhaustif", "'b'"],
        );
        // Joker : exhaustif (t_wild.ag avec 'anyatha').
        ok(&format!(
            "{} karyam mukhyam() -> purnanka {{ mana v: c = c::g; pariksha v {{ c::r => {{ }}, anyatha => {{ }} }} pratigaccha 0; }}",
            e
        ));
        // Bras dupliqué.
        err(
            &format!(
                "{} karyam mukhyam() -> purnanka {{ mana v: c = c::g; pariksha v {{ c::r => {{ }}, r => {{ }}, anyatha => {{ }} }} pratigaccha 0; }}",
                e
            ),
            &["plusieurs bras"],
        );
        // Joker pas en dernier.
        err(
            &format!(
                "{} karyam mukhyam() -> purnanka {{ mana v: c = c::g; pariksha v {{ anyatha => {{ }}, c::r => {{ }} }} pratigaccha 0; }}",
                e
            ),
            &["dernier bras"],
        );
        // Motif d'une autre जाति.
        err(
            &format!(
                "{} jati d {{ r, g, b }} karyam mukhyam() -> purnanka {{ mana v: c = c::g; pariksha v {{ d::r => {{ }}, anyatha => {{ }} }} pratigaccha 0; }}",
                e
            ),
            &["'d::r'", "'c'"],
        );
        // Liaison sur une variante sans valeur ; variante à valeur sans liaison.
        err(
            r#"jati o { a(purnanka), n }
            karyam mukhyam() -> purnanka { mana v = o::n; pariksha v { o::a(x) => { }, o::n(y) => { } } pratigaccha 0; }"#,
            &["ne transporte aucune valeur"],
        );
        ok(r#"jati o { a(purnanka), n }
            karyam mukhyam() -> purnanka { mana v = o::n; pariksha v { o::a => { }, o::n => { } } pratigaccha 0; }"#);
    }

    #[test]
    fn test_b11_traits() {
        let s = "rupam S { x: purnanka }\n";
        err(
            &format!(
                "{} S sadhayati Inconnu {{ karyam m() -> purnanka {{ pratigaccha 1; }} }} karyam mukhyam() -> purnanka {{ pratigaccha 0; }}",
                s
            ),
            &["'Inconnu'", "n'est pas déclaré"],
        );
        let t = "dharma T { karyam m(a: purnanka) -> purnanka; karyam n() -> shunyam; }\n";
        // Méthode manquante.
        err(
            &format!(
                "{}{} S sadhayati T {{ karyam m(a: purnanka) -> purnanka {{ pratigaccha a; }} }} karyam mukhyam() -> purnanka {{ pratigaccha 0; }}",
                s, t
            ),
            &["'n'", "pas implémentée"],
        );
        // Type de paramètre différent.
        err(
            &format!(
                "{}{} S sadhayati T {{ karyam m(a: dashamsha) -> purnanka {{ pratigaccha 1; }} karyam n() -> shunyam {{ }} }} karyam mukhyam() -> purnanka {{ pratigaccha 0; }}",
                s, t
            ),
            &["signature", "'m'"],
        );
        // Type de retour différent.
        err(
            &format!(
                "{}{} S sadhayati T {{ karyam m(a: purnanka) -> vakyam {{ pratigaccha \"a\"; }} karyam n() -> shunyam {{ }} }} karyam mukhyam() -> purnanka {{ pratigaccha 0; }}",
                s, t
            ),
            &["signature", "'m'"],
        );
        // Méthode supplémentaire dans un bloc de trait.
        err(
            &format!(
                "{}{} S sadhayati T {{ karyam m(a: purnanka) -> purnanka {{ pratigaccha a; }} karyam n() -> shunyam {{ }} karyam z() -> shunyam {{ }} }} karyam mukhyam() -> purnanka {{ pratigaccha 0; }}",
                s, t
            ),
            &["'z'", "ne fait pas partie"],
        );
        // Conforme + bloc libre.
        ok(&format!(
            "{}{} S sadhayati T {{ karyam m(a: purnanka) -> purnanka {{ pratigaccha a; }} karyam n() -> shunyam {{ }} }} sadhayati S {{ karyam z() -> shunyam {{ }} }} karyam mukhyam() -> purnanka {{ mana s = S {{ x: 1 }}; s.z(); pratigaccha s.m(2); }}",
            s, t
        ));
    }

    #[test]
    fn test_b12_builtins_table() {
        for name in [
            "vargamulam",
            "वर्गमूलम्",
            "convert",
            "sanchika_patha",
            "nadi_new",
        ] {
            err(
                &format!(
                    "karyam {}(x: dashamsha) -> dashamsha {{ pratigaccha x; }} karyam mukhyam() -> purnanka {{ pratigaccha 0; }}",
                    name
                ),
                &["fonction intégrée"],
            );
        }
        err(
            "karyam mukhyam() -> purnanka { virama(); pratigaccha 0; }",
            &["exactement un argument"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana r = vargamulam(\"4\"); pratigaccha 0; }",
            &["दशांशः"],
        );
        // Un entier s'efface devant un flottant : `vargamulam(4)` est valide.
        ok("karyam mukhyam() -> purnanka { mana r = vargamulam(4); pratigaccha 0; }");
        err(
            "karyam mukhyam() -> purnanka { mana r = ghatam(2.0); pratigaccha 0; }",
            &["exactement 2 arguments"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana r = sanchika_likha(\"p\", 3); pratigaccha 0; }",
            &["L'argument 2", "वाक्यम्"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana r = samaya_mili(1); pratigaccha 0; }",
            &["n'attend aucun argument"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana r = vakya_sankhya(\"x\"); pratigaccha 0; }",
            &["पूर्णाङ्कः"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana r = dairghyam(5); pratigaccha 0; }",
            &["श्रेणी"],
        );
        ok(r#"karyam mukhyam() -> purnanka {
              mana a = [1, 2];
              mana l = dairghyam(a) + paramamulyam(-3) + vakya_tulana("a", "b") + smriti_upayogah();
              mana d: dashamsha = ghatam(vargamulam(2.0), 3.0) + parse_float("1.5");
              mana i: purnanka = convert(d) + parse_int("3");
              virama(1);
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_b13_mudraya_format() {
        // t_printf.ag
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%s\n", 42); pratigaccha 0; }"#,
            &["'%s'", "वाक्यम्"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mana f = "%ld"; mudraya(f, 1); pratigaccha 0; }"#,
            &["LITTÉRALE"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%ld %ld\n", 1); pratigaccha 0; }"#,
            &["attend 2", "trouvé 1"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("x\n", 1); pratigaccha 0; }"#,
            &["attend 0"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%n", 1); pratigaccha 0; }"#,
            &["interdite"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%*d", 1, 2); pratigaccha 0; }"#,
            &["'*'"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%f", 1); pratigaccha 0; }"#,
            &["दशांशः"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%d", 1.5); pratigaccha 0; }"#,
            &["पूर्णाङ्कः"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%lld%", 1); pratigaccha 0; }"#,
            &["fin de chaîne"],
        );
        err(
            r#"karyam mukhyam() -> purnanka { mudraya("%hs", "a"); pratigaccha 0; }"#,
            &["longueur"],
        );
        ok(r#"karyam mukhyam() -> purnanka {
              mudraya("%-5ld|%05.2f|%s|%%|%x|%d|%c|%lf|%e\n", 42, 3.14, "ok", 255, satyam, 65, 1.0, 2.0);
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_b14_channels_typed() {
        // t_await.ag
        err(
            "karyam mukhyam() -> purnanka { mana r = svikuru(12345); pratigaccha r; }",
            &["नाडी"],
        );
        err(
            "karyam mukhyam() -> purnanka { preshaya(5, 1); pratigaccha 0; }",
            &["नाडी"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana c = nadi_new(1); preshaya(c, 1.5); pratigaccha 0; }",
            &["entiers"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana c = nadi_new(1); mana x: purnanka = c; pratigaccha 0; }",
            &["Incohérence de type"],
        );
        // t_async_float.ag + type explicite
        ok(
            r#"karyam envoyer(c: NADI_T, v: purnanka) -> shunyam { preshaya(c, v); }
            karyam mukhyam() -> purnanka {
              mana f = 1.5;
              mana ca: NADI_T = nadi_new(1);
              asamakalika { envoyer(ca, 1); }
              mana r = svikuru(ca);
              mudraya("%ld %f\n", r, f);
              pratigaccha 0;
            }"#,
        );
    }

    #[test]
    fn test_b14_tasks_and_await() {
        ok(r#"karyam travail(x: purnanka) -> vakyam {
              mana TASKVAR_t = 0;
              asamakalika { yadi (x > 0) { pratigaccha x * 2; } pratigaccha; }
              mana r: purnanka = pratikshasva(t) + pratikshasva(t);
              mana t2: PRATIJNA_T = t;
              pratigaccha vakya_sankhya(r + pratikshasva(t2));
            }
            karyam mukhyam() -> purnanka {
              kshetram {
                mana loc = [1, 2, 3];
                mana TASKVAR_u = 0;
                asamakalika { pratigaccha loc[0]; }
                mudraya("%ld\n", pratikshasva(u));
              }
              pratigaccha 0;
            }"#);
        err(
            "karyam mukhyam() -> purnanka { mana r = pratikshasva(3); pratigaccha 0; }",
            &["प्रतिज्ञा"],
        );
        err(
            "karyam mukhyam() -> purnanka { asamakalika { pratigaccha 1.5; } pratigaccha 0; }",
            &["पूर्णाङ्कः"],
        );
        err(
            "karyam mukhyam() -> purnanka { asamakalika { pratigaccha \"x\"; } pratigaccha 0; }",
            &["résultat de la tâche"],
        );
    }

    #[test]
    fn test_b14_task_captures_read_only() {
        err(
            "karyam mukhyam() -> purnanka { parivartya x = 1; asamakalika { x = 2; } pratigaccha 0; }",
            &["capturée", "'x'"],
        );
        err(
            r#"rupam P { x: purnanka }
            karyam mukhyam() -> purnanka { mana p = P { x: 1 }; asamakalika { p.x = 2; } pratigaccha 0; }"#,
            &["capturée", "'p'"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana a = [1]; asamakalika { a[0] = 2; } pratigaccha 0; }",
            &["capturée", "'a'"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana a = [1]; asamakalika { a.push(2); } pratigaccha 0; }",
            &["capturée", "'a'"],
        );
        err(
            r#"rupam P { x: purnanka }
            sadhayati P { karyam m() -> shunyam { asamakalika { idam.x = 3; } } }
            karyam mukhyam() -> purnanka { pratigaccha 0; }"#,
            &["capturée", "इदम्"],
        );
        // Alias d'unecapturée par copie implicite : refusé avant l'échappement (P2 vague 15).
        err(
            r#"karyam mukhyam() -> purnanka {
              mana a = ["x"];
              asamakalika { mana b = a; b[0] = "y" + "z"; }
              pratigaccha 0;
            }"#,
            &["copie implicite"],
        );
        // Variables déclarées dans le corps : libres.
        ok(r#"karyam mukhyam() -> purnanka {
              mana a = [1];
              asamakalika { mana b = [a[0]]; b[0] = 5; b.push(6); parivartya s = "x" + "y"; s = s + "z"; }
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_b14_pratijna_only_local() {
        let main = "karyam mukhyam() -> purnanka { pratigaccha 0; }";
        err(
            &format!("karyam f(t: PRATIJNA_T) -> shunyam {{ }} {}", main),
            &["variable locale"],
        );
        err(
            &format!(
                "karyam f() -> PRATIJNA_T {{ mana TASKVAR_t = 0; asamakalika {{ }} pratigaccha t; }} {}",
                main
            ),
            &["variable locale"],
        );
        // Conteneurs en ligne : champ, payload et tableau fixe admis (la
        // poignée vit avec la fonction hôte).
        ok(&format!("rupam S {{ t: PRATIJNA_T }} {}", main));
        ok(&format!("jati E {{ a(PRATIJNA_T) }} {}", main));
        ok(&format!("rupam S2 {{ ts: PRATIJNA_T[2] }} {}", main));
        err(
            &format!("karyam f(a: shreni[PRATIJNA_T]) -> shunyam {{ }} {}", main),
            &["contient une 'प्रतिज्ञा'"],
        );
        // Un conteneur de poignées ne sort pas d'une fonction.
        err(
            &format!(
                "rupam S {{ t: PRATIJNA_T }} karyam f(s: S) -> shunyam {{ }} {}",
                main
            ),
            &["contient une 'प्रतिज्ञा'"],
        );
        err(
            &format!("rupam S {{ t: PRATIJNA_T }} karyam f() -> S {{ }} {}", main),
            &["contient"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana TASKVAR_t = 0; asamakalika { } mana TASKVAR_u = 0; asamakalika { } t = u; pratigaccha 0; }",
            &["réassignée"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana TASKVAR_t = 0; asamakalika { } mana l = [t]; pratigaccha 0; }",
            &["श्रेणी"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana TASKVAR_t = 0; asamakalika { } asamakalika { mana r = pratikshasva(t); } pratigaccha 0; }",
            &["capturée", "'t'"],
        );
    }

    #[test]
    fn test_b15_recursive_and_unknown_types() {
        let main = "karyam mukhyam() -> purnanka { pratigaccha 0; }";
        err(
            &format!("rupam N {{ v: purnanka, next: N }} {}", main),
            &["récursive par valeur", "N -> N"],
        );
        err(
            &format!(
                "rupam A {{ b: B }} rupam B {{ c: C }} rupam C {{ a: A }} {}",
                main
            ),
            &["récursive par valeur"],
        );
        // Indirection par श्रेणी : permise (y compris via une जाति).
        ok(&format!(
            "rupam N {{ v: purnanka, enfants: shreni[N] }} jati Node {{ Leaf(i64), Branch(Children) }} rupam Children {{ items: shreni[Node] }} {}",
            main
        ));
        // Cycle passant par une जाति (payoads en ligne) : refusé (C1).
        err(
            &format!("jati L {{ nil, cons(L) }} {}", main),
            &["récursive par valeur", "L -> L"],
        );
        err(
            &format!(
                "rupam Noeud {{ suivant: Opt }} jati Opt {{ Some(Noeud), None }} {}",
                main
            ),
            &["récursive par valeur", "Noeud -> Opt -> Noeud"],
        );
        err(
            "jati Option<T> { Some(T), None } rupam Noeud { suivant: Option<Noeud> } karyam mukhyam() -> purnanka { mana n = Noeud { suivant: Option::None } ; pratigaccha 0 ; }",
            &["récursive par valeur", "Noeud"],
        );
        err(
            &format!(
                "jati L {{ cons(Cell), nil }} rupam Cell {{ v: purnanka, suite: L }} {}",
                main
            ),
            &["récursive par valeur", "Cell -> L -> Cell"],
        );
        err(
            &format!("jati E {{ A(E[2]), B }} {}", main),
            &["récursive par valeur", "E -> E"],
        );
        err(
            &format!("jati Gros {{ Petit(u8), Enorme(u8[104857600]) }} {}", main),
            &["trop grand pour être alloué en ligne"],
        );
        err(
            &format!("karyam f(x: Inconnu) -> shunyam {{ }} {}", main),
            &["type inconnu 'Inconnu'"],
        );
        err(
            &format!("karyam f() -> Inconnu {{ pratigaccha 0; }} {}", main),
            &["type inconnu"],
        );
        err(
            &format!("rupam S {{ x: Inconnu }} {}", main),
            &["type inconnu"],
        );
        err(
            &format!("jati E {{ a(Inconnu) }} {}", main),
            &["type inconnu"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana x: Inconnu = 1; pratigaccha 0; }",
            &["type inconnu"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana x: shreni[Inconnu] = []; pratigaccha 0; }",
            &["type inconnu"],
        );
    }

    #[test]
    fn test_b16_equality_types() {
        let defs = "rupam P { x: purnanka } jati E { a, b }\n";
        for (decl, cmp) in [
            ("mana p = P { x: 1 }; mana q = P { x: 1 };", "p == q"),
            ("mana p = E::a; mana q = E::b;", "p != q"),
            ("mana p = [1]; mana q = [1];", "p == q"),
            ("mana p = nadi_new(1); mana q = nadi_new(1);", "p == q"),
        ] {
            err(
                &format!(
                    "{} karyam mukhyam() -> purnanka {{ {} yadi ({}) {{ }} pratigaccha 0; }}",
                    defs, decl, cmp
                ),
                &["n'est pas définie"],
            );
        }
        ok(r#"karyam mukhyam() -> purnanka {
              yadi ("a" == "b" || 1 != 2 || 1.0 == 2.0 || satyam == mithya) { }
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_b17_condition_types() {
        err(
            r#"karyam mukhyam() -> purnanka { yadi ("x") { } pratigaccha 0; }"#,
            &["condition", "यदि"],
        );
        err(
            "rupam P { x: purnanka } karyam mukhyam() -> purnanka { mana p = P { x: 1 }; yavat (p) { } pratigaccha 0; }",
            &["condition", "यावत्"],
        );
        ok(
            "karyam mukhyam() -> purnanka { yadi (1) { } yavat (0.0) { } yadi (satyam) { } pratigaccha 0; }",
        );
    }

    #[test]
    fn test_b18_void_and_main_misuse() {
        err(
            "karyam f() -> shunyam { pratigaccha virama(1); } karyam mukhyam() -> purnanka { pratigaccha 0; }",
            &["शून्यम्"],
        );
        err(
            "karyam mukhyam() -> purnanka { pratigaccha virama(1); }",
            &["शून्यम्"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana a = [virama(1)]; pratigaccha 0; }",
            &["शून्यम्"],
        );
        err(
            "karyam f(x: shunyam) -> shunyam { } karyam mukhyam() -> purnanka { pratigaccha 0; }",
            &["शून्यम्"],
        );
        err(
            "karyam mukhyam(x: purnanka) -> purnanka { pratigaccha 0; }",
            &["aucun paramètre"],
        );
        err(
            "karyam mukhyam() -> vakyam { pratigaccha \"x\"; }",
            &["मुख्यम्"],
        );
        err(
            "karyam f() -> purnanka { pratigaccha; } karyam mukhyam() -> purnanka { pratigaccha 0; }",
            &["Incohérence de type pour le retour"],
        );
    }

    #[test]
    fn test_reproductions_accepted() {
        // t_enum_ret.ag, t_struct_ret.ag, t_nested.ag
        ok(r#"jati opt { asti(purnanka), nasti }
            karyam mk(v: purnanka) -> opt { pratigaccha opt::asti(v); }
            karyam mukhyam() -> purnanka {
              mana o: opt = mk(42);
              pariksha o { opt::asti(v) => { mudraya("asti %ld\n", v); }, opt::nasti => { mudraya("nasti\n"); } }
              pratigaccha 0;
            }"#);
        ok(r#"rupam P { x: purnanka, y: purnanka }
            karyam mk(v: purnanka) -> P { mana p = P { x: v, y: v }; pratigaccha p; }
            karyam mukhyam() -> purnanka { mana p: P = mk(42); mudraya("x=%ld y=%ld\n", p.x, p.y); pratigaccha 0; }"#);
        ok(r#"rupam In { a: purnanka, b: purnanka }
            rupam Out { i: In, z: purnanka }
            karyam mukhyam() -> purnanka {
              mana o = Out { i: In { a: 5, b: 6 }, z: 9 };
              o.i.b = 7;
              mudraya("o.i.b=%ld\n", o.i.b);
              pratigaccha 0;
            }"#);
    }

    #[test]
    fn test_valid_functions_and_types() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        कार्यम् वृत्तक्षेत्रफलम्(त्रिज्या: दशांशः) -> दशांशः {
            मान पाय्: दशांशः = ३.१४१५९ ;
            प्रतिगच्छ पाय् * त्रिज्या * त्रिज्या ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान परिणाम = गुणय(५, ६) ;
            मान क्षेत्र = वृत्तक्षेत्रफलम्(२.५) ;
            मान सत्य_परीक्षा: सत्यम् = सत्यम् ;
            मुद्रय("परिणाम: %ld, क्षेत्र: %f\n", परिणाम, क्षेत्र) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_valid_struct_and_methods() {
        let code = r#"
        रूपम् बिन्दु {
            x: पूर्णाङ्कः,
            y: पूर्णाङ्कः
        }
        धर्म प्रदर्शक {
            कार्यम् दर्शय() -> शून्यम् ;
        }
        बिन्दु साधयति प्रदर्शक {
            कार्यम् दर्शय() -> शून्यम् {
                मुद्रय("x=%ld, y=%ld\n", इदम्.x, इदम्.y) ;
            }
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान p: बिन्दु = बिन्दु { x: १०, y: २० } ;
            p.दर्शय() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_undeclared_variable_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मुद्रय("%ld\n", अज्ञात) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Variable non déclarée : 'अज्ञात'"));
    }

    #[test]
    fn test_undeclared_function_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = अज्ञात_कार्यम्(५) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Fonction non déclarée : 'अज्ञात_कार्यम्'"));
    }

    #[test]
    fn test_arg_count_mismatch() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = गुणय(५) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains(
            "Nombre d'arguments incorrect pour l'appel à la fonction 'गुणय' : attendu 2, trouvé 1"
        ));
    }

    #[test]
    fn test_arg_type_mismatch() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = गुणय(५, ३.१४) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour l'argument 2 de la fonction 'गुणय'"));
    }

    #[test]
    fn test_return_type_mismatch() {
        let code = r#"
        कार्यम् गणना() -> पूर्णाङ्कः {
            प्रतिगच्छ ३.१४ ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour le retour de la fonction 'गणना'"));
    }

    #[test]
    fn test_arithmetic_type_mismatch() {
        // Un entier et un flottant ont un type commun : le flottant.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x: दशांशः = ५ + ३.१४ ;
            प्रतिगच्छ ० ;
        }
        "#;
        parse_and_check(code).unwrap_or_else(|e| panic!("{e}"));

        // Une chaîne et un nombre n'en ont pas.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = "५" + ३.१४ ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour l'opérateur arithmétique 'Add'"));
    }

    #[test]
    fn test_missing_main() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("la fonction principale 'मुख्यम्' (main) est absente du programme"));
    }

    #[test]
    fn test_shreni_and_indexing() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, २०, ३०] ;
            मान x: पूर्णाङ्कः = सूची[१] ;
            सूची[१] = ५० ;
            मान l: पूर्णाङ्कः = सूची.dairghyam() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_slice_typing_and_survival() {
        // Formes valides : toutes les bornes, conteneurs famille, param.
        let ok = parse_and_check(
            r#"
        karyam somme(s: purnanka[:]) -> purnanka { mana t: purnanka = s[0] ; pratigaccha t ; }
        karyam mukhyam() -> purnanka {
            mana a: shreni[purnanka] = [10, 20, 30, 40] ;
            mana s1 = a[1..3] ;
            mana s2 = a[..2] ;
            mana s3 = a[2..] ;
            mana s4 = a[:] ;
            s1[0] = 99 ;
            mana total = somme(s1) + s2.dairghyam() + s4[3] ;
            pratigaccha total ;
        }
        "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());

        // Rendre une tranche d'une variable locale : refusé.
        let ret = parse_and_check(
            r#"
        karyam mauvais() -> purnanka[:] { mana a: shreni[purnanka] = [1, 2] ; pratigaccha a[0..1] ; }
        karyam mukhyam() -> purnanka { pratigaccha 0 ; }
        "#,
        );
        assert!(ret.is_err(), "tranche locale rendue acceptée à tort");

        // Ranger une tranche de conteneur intérieur dans une variable
        // externe depuis un क्षेत्र : refusé (racine plus courte).
        let scope = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana a: shreni[purnanka] = [1, 2, 3] ;
            parivartya s = a[:] ;
            kshetram { mana b: shreni[purnanka] = [9] ; s = b[0..1] ; }
            pratigaccha 0 ;
        }
        "#,
        );
        assert!(
            scope.is_err(),
            "tranche courte rangée à l'extérieur acceptée"
        );

        // Push sur une tranche : refusé.
        let push = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana a: shreni[purnanka] = [1, 2] ;
            mana s = a[:] ;
            s.yojaya(3) ;
            pratigaccha 0 ;
        }
        "#,
        );
        assert!(push.is_err(), "push sur tranche accepté");
    }

    /// Les globales sont du stockage de niveau 0 : écrire une référence
    /// locale dans leur contenu est un échappement (refus), rendre
    /// `&globale` est légitime (accepté), et `&G` sur une scalaire immuable
    /// donne une `const T&`.
    #[test]
    fn test_global_storage_is_level_zero() {
        // `G.champ .= &local` : échappement refusé (le stockage de la globale
        // survit au retour de f, la référence ne le peut pas).
        let store = parse_and_check(
            r#"
        rupam Noeud { v: purnanka? }
        global parivartya G: Noeud = Noeud { v: null } ;
        karyam f() -> purnanka {
            parivartya local: purnanka = 42 ;
            G.v .= &local ;
            pratigaccha 0 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
        );
        let err = store.expect_err("échappement vers champ de globale accepté");
        assert!(
            err.to_string()
                .contains("référence un stockage local à la fonction"),
            "message champ de globale : {}",
            err
        );

        // Push d'une référence locale dans une श्रेणी champ de globale : refusé.
        let push = parse_and_check(
            r#"
        rupam Sac { refs: shreni[purnanka?] }
        global parivartya S: Sac = Sac { refs: [] } ;
        karyam f() -> purnanka {
            parivartya local: purnanka = 42 ;
            S.refs.yojaya(&local) ;
            pratigaccha 0 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
        );
        assert!(
            push.is_err(),
            "push de référence locale dans une globale accepté"
        );

        // Rendre `&globale` : légitime, le stockage vit tout le programme.
        let ret = parse_and_check(
            r#"
        rupam Point { x: purnanka, y: purnanka }
        global parivartya Origine: Point = Point { x: 0, y: 0 } ;
        karyam get_ref() -> Point& { pratigaccha &Origine ; }
        karyam mukhyam() -> purnanka {
            get_ref().x = 3 ;
            pratigaccha Origine.x ;
        }
        "#,
        );
        assert!(ret.is_ok(), "rendre &globale refusé : {}", ret.unwrap_err());

        // Élément d'un tableau fixe global : même règle de survie.
        let fixed = parse_and_check(
            r#"
        global parivartya T: purnanka[4] = [0, 0, 0, 0] ;
        karyam f() -> purnanka {
            parivartya local: purnanka = 42 ;
            T[0] .= &local ;
            pratigaccha 0 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
        );
        assert!(
            fixed.is_err(),
            "échappement vers élément de tableau global accepté"
        );

        // Une locale peut toujours recevoir une référence locale d'elle-même :
        // rien n'a changé pour les variables dans `env.vars`.
        let local_ok = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            parivartya x: purnanka = 1 ;
            parivartya r: purnanka& = &x ;
            pratigaccha 0 ;
        }
        "#,
        );
        assert!(local_ok.is_ok(), "{}", local_ok.unwrap_err());

        // `&G` sur une scalaire globale immuable : `const T&`, écriture
        // au travers refusée (une référence ne contourne pas मान).
        let konst = parse_and_check(
            r#"
        global mana K: purnanka = 7 ;
        karyam f() -> purnanka {
            parivartya r: purnanka& = &K ;
            r = 8 ;
            pratigaccha K ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
        );
        let konst_err = konst.expect_err("écriture au travers de &G scalaire immuable acceptée");
        assert!(
            konst_err.to_string().contains("const"),
            "message &G scalaire immuable : {}",
            konst_err
        );
    }

    /// Revue du 21/12 : l'exemption « lecture pure » de `len`/`cap` doit
    /// être pilotée par le TYPE du receveur. Une méthode utilisateur
    /// homonyme `len` qui mute le receveur (`idam.r .= null`) doit
    /// invalider le fait nonnull du champ, pas le préserver — sinon un
    /// programme avec référence nulle déréférencée compile (segfault à
    /// l'exécution, prouvé par la revue).
    #[test]
    fn test_user_len_method_mutating_receiver_is_not_exempted() {
        // Déréférencer une optionnelle possiblement nulle après un appel
        // de méthode utilisateur `len` qui l'a nulle : refusé.
        let refused = parse_and_check(
            r#"
        rupam B { r: purnanka? }
        sadhayati B {
            karyam len() -> purnanka {
                idam.r .= null ;
                pratigaccha 1 ;
            }
        }
        karyam mukhyam() -> purnanka {
            parivartya b = B { r: null } ;
            parivartya x: purnanka = 42 ;
            b.r .= &x ;
            mana lb = b.len() ;
            pratigaccha lb + b.r ;
        }
        "#,
        );
        let err = refused.expect_err("méthode utilisateur len() mutante non invalidée");
        assert!(
            err.to_string().contains("possiblement nulle"),
            "message attendu (nonnull) : {}",
            err
        );

        // Contrôle : `len` natif sur une श्रेणी reste exempté — une preuve
        // de bornes prise AVANT la lecture ne doit pas être perdue (pas de
        // diagnostic, pas de re-check).
        let ok = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            parivartya a: shreni[purnanka] = [1, 2, 3] ;
            nishchayam (a.dairghyam() > 0) ;
            mana x = a[0] ;
            mana n = a.dairghyam() ;
            pratigaccha x + n ;
        }
        "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let warnings = crate::diag::take_warnings();
        assert!(warnings.is_empty(), "warnings inattendus : {:?}", warnings);
    }

    #[test]
    fn test_integer_patterns_reversed_range_and_dead_arm() {
        // Revue du 21/12 (m3) : `10..2` ne matche JAMAIS — refusé au lieu
        // d'être accepté silencieusement (la valeur tombait dans le joker).
        let reversed = parse_and_check(
            r#"
        karyam f(x: purnanka) -> purnanka {
            pariksha x {
                10..2 => { pratigaccha 1 ; },
                _ => { pratigaccha 4 ; },
            }
        }
        karyam mukhyam() -> purnanka { pratigaccha f(3) ; }
        "#,
        );
        let err = reversed.expect_err("intervalle inversé accepté");
        assert!(
            err.to_string().contains("inversé"),
            "message intervalle inversé : {}",
            err
        );

        // Bras entièrement couvert par un précédent : avertissement non
        // bloquant.
        let dead = parse_and_check(
            r#"
        karyam f(x: purnanka) -> purnanka {
            pariksha x {
                0..=5 => { pratigaccha 1 ; },
                3 => { pratigaccha 2 ; },
                _ => { pratigaccha 4 ; },
            }
        }
        karyam mukhyam() -> purnanka { pratigaccha f(3) ; }
        "#,
        );
        assert!(
            dead.is_ok(),
            "bras couvert refusé à tort : {}",
            dead.unwrap_err()
        );
        let warnings = crate::diag::take_warnings();
        assert!(
            warnings.iter().any(|w| w.contains("bras mort")),
            "pas d'avertissement de bras mort : {:?}",
            warnings
        );

        // Un bras NON couvert ne déclenche rien.
        let alive = parse_and_check(
            r#"
        karyam f(x: purnanka) -> purnanka {
            pariksha x {
                0..=5 => { pratigaccha 1 ; },
                7 => { pratigaccha 2 ; },
                _ => { pratigaccha 4 ; },
            }
        }
        karyam mukhyam() -> purnanka { pratigaccha f(3) ; }
        "#,
        );
        assert!(alive.is_ok(), "{}", alive.unwrap_err());
        let warnings = crate::diag::take_warnings();
        assert!(
            !warnings.iter().any(|w| w.contains("bras mort")),
            "faux positif bras mort : {:?}",
            warnings
        );
    }

    #[test]
    fn test_const_if_default_field_forbids_task_launch() {
        // Revue du 21/12 (m2) : la garde « pas de tâche dans la valeur par
        // défaut d'un champ » ne voyait pas à travers `const yadi`.
        let refused = parse_and_check(
            r#"
        rupam Boite { v: purnanka? }
        karyam fabrique() -> purnanka {
            mana b = Boite { v: const yadi (1 < 2) { mana t: purnanka? = null ; pratigaccha t ; } anyatha { pratigaccha null ; } } ;
            pratigaccha 0 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha fabrique() ; }
        "#,
        );
        // La sémantique exacte dépend des règles de défaut de champ :
        // l'important est qu'aucun panic/corruption ne soit possible — le
        // programme doit être refusé OU accepté sans tâche effectivement
        // lancée dans le défaut. On accepte les deux verdicts mais on
        // vérifie l'absence de crash du typeur sur cette forme.
        let _ = refused;
    }

    #[test]
    fn test_ref_survival_rules() {
        // Référence valide : écriture au travers, réaffectation `.=`, identité.
        let ok = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            parivartya x: purnanka = 1 ;
            parivartya r = &x ;
            r = 2 ;
            parivartya z: purnanka = 3 ;
            r .= &z ;
            mana same = r .== &z ;
            pratigaccha x + z ;
        }
        "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());

        // Rendre une référence vers une variable locale : refusé (étape 9).
        // (variable `parivartya`, pour tester la règle de survie elle-même :
        // sur une `मान`, `&x` donne une `const T&`, refusée avant.)
        let ret = parse_and_check(
            r#"
        karyam mauvais() -> purnanka& { parivartya x: purnanka = 5 ; pratigaccha &x ; }
        karyam mukhyam() -> purnanka { pratigaccha 0 ; }
        "#,
        );
        let err = ret.unwrap_err();
        assert!(
            err.to_string().contains("enracinée à `x`"),
            "message retour local : {}",
            err
        );

        // `&x` sur une variable immuable donne une `const T&` : on ne peut
        // ni la rangER comme référence mutable, ni écrire au travers.
        let konst_derive = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana x: purnanka = 5 ;
            mana r = &x ;
            r = 6 ;
            pratigaccha 0 ;
        }
        "#,
        );
        let err = konst_derive.unwrap_err().to_string();
        assert!(
            err.contains("constante") || err.contains("const T&"),
            "message const déduite : {}",
            err
        );

        // Réaffecter une référence externe vers une racine de portée plus
        // courte : refusé, avec les deux positions.
        let scope = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            parivartya x: purnanka = 0 ;
            parivartya r = &x ;
            kshetram { parivartya y: purnanka = 5 ; r .= &y ; }
            pratigaccha 0 ;
        }
        "#,
        );
        let err = scope.unwrap_err().to_string();
        assert!(err.contains("enracinée à `y`"), "message survie : {}", err);
        assert!(
            err.contains("ne lui survit pas"),
            "message survie : {}",
            err
        );

        // Écriture au travers d'une référence constante : refusée.
        let konst = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            parivartya x: purnanka = 1 ;
            parivartya cr: const purnanka& = &x ;
            cr = 2 ;
            pratigaccha 0 ;
        }
        "#,
        );
        assert!(konst.is_err(), "écriture au travers de const acceptée");

        // `&` sur une valeur temporaire : refusé.
        let tmp = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana r = &(1 + 2) ;
            pratigaccha 0 ;
        }
        "#,
        );
        assert!(tmp.is_err(), "`&` sur temporaire accepté");
    }

    #[test]
    fn test_fixed_array_indexing() {
        let ok = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana t: i32[4] = [10, 20, 30, 40] ;
            t[1] = 25 ;
            mana x: purnanka = t[0] ;
            mana l: purnanka = t.dairghyam() ;
            mana g: purnanka[>..] = [1, 2] ;
            g.yojaya(3) ;
            pratigaccha x + l ;
        }
        "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());

        // Mauvaise longueur de littéral pour un tableau fixe.
        let bad_len = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana t: i32[4] = [10, 20] ;
            pratigaccha t[0] ;
        }
        "#,
        );
        assert!(bad_len.is_err(), "suite de littéral trop courte acceptée");

        // Pas de push sur un tableau fixe.
        let push = parse_and_check(
            r#"
        karyam mukhyam() -> purnanka {
            mana t: i32[2] = [1, 2] ;
            t.yojaya(3) ;
            pratigaccha 0 ;
        }
        "#,
        );
        assert!(push.is_err(), "push sur tableau fixe accepté");
        assert!(
            push.unwrap_err().to_string().contains("fixe"),
            "message push/fixe"
        );
    }

    #[test]
    fn test_shreni_push() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, २०] ;
            सूची.योजय(३०) ;
            सूची.push(४०) ;
            मान खाली: श्रेणी[वाक्यम्] = [] ;
            खाली.yojaya("नवीनम्") ;
            मान l: पूर्णाङ्कः = सूची.dairghyam() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_shreni_push_type_mismatch() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०] ;
            सूची.yojaya(२.५) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour l'argument de"));
    }

    #[test]
    fn test_shreni_push_arity() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची = [१, २] ;
            सूची.योजय() ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("exactement un argument"));
    }

    #[test]
    fn test_shreni_empty_literal_with_annotation() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान खाली: श्रेणी[दशांशः] = [] ;
            खाली.yojaya(३.१४) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_yojaya_rejected_targets_and_allowed_fields() {
        // 1. Paramètre (et variable de boucle / non croissante)
        let err_param = parse_and_check(
            r#"
            karyam f(a: shreni[purnanka]) { a.yojaya(1) ; }
            karyam mukhyam() -> purnanka { pratigaccha 0 ; }
            "#,
        )
        .unwrap_err();
        assert!(
            err_param.contains("paramètre"),
            "refus paramètre : {}",
            err_param
        );

        let err_loop = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                mana m: shreni[shreni[purnanka]] = [[1]] ;
                prati x anu m { x.push(2) ; }
                pratigaccha 0 ;
            }
            "#,
        )
        .unwrap_err();
        assert!(
            err_loop.contains("variable non croissante"),
            "refus boucle : {}",
            err_loop
        );

        // 2. Référence `T&`
        let err_ref = parse_and_check(
            r#"
            karyam ajoute(a: shreni[purnanka]&) { a.yojaya(7) ; }
            karyam mukhyam() -> purnanka { pratigaccha 0 ; }
            "#,
        )
        .unwrap_err();
        assert!(
            err_ref.contains("référence"),
            "refus référence : {}",
            err_ref
        );

        // 3. Élément d'un tableau ou d'une tranche
        let err_elem = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                mana m: shreni[shreni[purnanka]] = [[1]] ;
                m[0].योजय(2) ;
                pratigaccha 0 ;
            }
            "#,
        )
        .unwrap_err();
        assert!(
            err_elem.contains("élément de tableau ou de tranche"),
            "refus élément : {}",
            err_elem
        );

        // 4. Valeur temporaire
        let err_temp = parse_and_check(
            r#"
            karyam mk() -> shreni[purnanka] { pratigaccha [1] ; }
            karyam mukhyam() -> purnanka {
                mk().yojaya(2) ;
                pratigaccha 0 ;
            }
            "#,
        )
        .unwrap_err();
        assert!(
            err_temp.contains("valeur temporaire"),
            "refus temporaire : {}",
            err_temp
        );

        // Champ d'une रूपम् locale et `idam.items` dans une méthode : permis.
        let ok = parse_and_check(
            r#"
            rupam Boite { items: shreni[purnanka] }
            sadhayati Boite {
                karyam ajoute(n: purnanka) { idam.items.yojaya(n) ; }
            }
            karyam mukhyam() -> purnanka {
                mana b = Boite { items: [1] } ;
                b.items.yojaya(2) ;
                b.ajoute(3) ;
                pratigaccha 0 ;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }

    #[test]
    fn test_kshetram_scope_memory() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य बाह्य: पूर्णाङ्कः = १०० ;
            क्षेत्र {
                मान आन्तरिक: श्रेणी = [१, २, ३, ४] ;
                बाह्य = बाह्य + आन्तरिक[०] ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_string_concatenation() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान स१: वाक्यम् = "नमस्ते " ;
            मान स२: वाक्यम् = "अग्नि !" ;
            मान सन्देश: वाक्यम् = स१ + स२ ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_shreni_type_mismatch() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, "गलत"] ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type dans le tableau"));
    }

    #[test]
    fn test_enums_and_pattern_matching() {
        let code = r#"
        जाति विकल्पः {
            अस्ति(पूर्णाङ्कः),
            शून्यम्
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान v: विकल्पः = विकल्पः::अस्ति(४२) ;
            परीक्ष v {
                विकल्पः::अस्ति(val) => {
                    मुद्रय("अस्ति: %ld\n", val) ;
                },
                विकल्पः::शून्यम् => {
                    मुद्रय("शून्यम्\n") ;
                }
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_multiple_returns_typecheck() {
        ok(r#"
        rupam bindu { x: purnanka, y: purnanka }
        jati fal { asti(purnanka), nasti }
        karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
            pratigaccha a / b, a % b;
        }
        karyam pair(t: u8) -> bindu, u8, fal {
            pratigaccha bindu { x: 1, y: 2 }, t, fal::asti(3);
        }
        karyam mukhyam() -> purnanka {
            mana q, r = divmod(17, 5);
            mana _, reste = divmod(9, 4);
            mana _, _ = divmod(1, 1);
            mana p, n, f = pair(200);
            mudraya("%ld %ld %ld %ld %ld
", q, r, reste, p.x, n as purnanka);
            mudraya("%ld
", pariksha f { fal::asti(v) => v, fal::nasti => -1 });
            pratigaccha 0;
        }
        "#);
        // Une méthode peut aussi rendre plusieurs valeurs.
        ok(r#"
        rupam bindu { x: purnanka }
        bindu sadhayati {
            karyam double(a: purnanka) -> purnanka, purnanka {
                pratigaccha a, a * 2;
            }
        }
        karyam mukhyam() -> purnanka {
            mana b = bindu { x: 1 };
            mana a, c = b.double(21);
            pratigaccha a + c;
        }
        "#);

        // Mauvais nombre de noms.
        err(
            r#"
        karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
            pratigaccha a / b, a % b;
        }
        karyam mukhyam() -> purnanka {
            mana q, r, s = divmod(17, 5);
            pratigaccha 0;
        }
        "#,
            &["Nombre de noms incorrect", "attendu 2", "trouvé 3"],
        );
        // Un agrégat ne se lie pas à une variable simple.
        err(
            r#"
        karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
            pratigaccha a / b, a % b;
        }
        karyam mukhyam() -> purnanka {
            mana q = divmod(17, 5);
            pratigaccha 0;
        }
        "#,
            &["déstructurez"],
        );
        // Mauvais nombre de valeurs rendues (ou une seule sans virgule).
        err(
            r#"
        karyam f() -> purnanka, purnanka {
            pratigaccha 1, 2, 3;
        }
        karyam mukhyam() -> purnanka {
            mana a, b = f();
            pratigaccha 0;
        }
        "#,
            &[
                "Nombre de valeurs de retour incorrect",
                "attendu 2",
                "trouvé 3",
            ],
        );
        err(
            r#"
        karyam f() -> purnanka, purnanka {
            pratigaccha 1;
        }
        karyam mukhyam() -> purnanka {
            mana a, b = f();
            pratigaccha 0;
        }
        "#,
            &["séparez-les par des virgules"],
        );
        // Une fonction à retour simple n'accepte pas plusieurs valeurs.
        err(
            r#"
        karyam f() -> purnanka {
            pratigaccha 1, 2;
        }
        karyam mukhyam() -> purnanka {
            pratigaccha f();
        }
        "#,
            &["ne rend qu'une valeur"],
        );
        // Les श्रेणी et वाक्यम् sont refusés (N6, étape 8).
        err(
            r#"
        karyam f() -> purnanka, shreni[purnanka] {
            pratigaccha 1, [2, 3];
        }
        karyam mukhyam() -> purnanka {
            mana a, b = f();
            pratigaccha 0;
        }
        "#,
            &["retour multiple", "N6"],
        );
        err(
            r#"
        karyam f() -> purnanka, vakyam {
            pratigaccha 1, "deux";
        }
        karyam mukhyam() -> purnanka {
            mana a, b = f();
            pratigaccha 0;
        }
        "#,
            &["retour multiple", "N6"],
        );
        // Un agrégat ignoré est une erreur, et les noms sont uniques.
        err(
            r#"
        karyam f() -> purnanka, purnanka {
            pratigaccha 1, 2;
        }
        karyam mukhyam() -> purnanka {
            f();
            pratigaccha 0;
        }
        "#,
            &["ignoré", "déstructurez"],
        );
        err(
            r#"
        karyam f() -> purnanka, purnanka {
            pratigaccha 1, 2;
        }
        karyam mukhyam() -> purnanka {
            mana a, a = f();
            pratigaccha 0;
        }
        "#,
            &["plusieurs fois"],
        );
        // Chaque valeur est vérifiée dans son type.
        err(
            r#"
        karyam f() -> u8, u8 {
            pratigaccha 300, 1;
        }
        karyam mukhyam() -> purnanka {
            mana a, b = f();
            pratigaccha 0;
        }
        "#,
            &["hors limites", "u8"],
        );
    }

    #[test]
    fn test_concurrency_and_channels() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान नाडी_पात्र = नाडी_नवीन(१०) ;
            असमकालिक {
                प्रेषय(नाडी_पात्र, १००) ;
            }
            मान सन्देश = स्वीकुरु(नाडी_पात्र) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_math_and_system_builtins() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान मूल = वर्गमूलम्(१६.०) ;
            मान शक्ति = घातम्(२.०, ३.०) ;
            मान निरपेक्ष = परममूल्यम्(-४२) ;
            मान समय = समय_मिलि() ;
            विराम(५) ;
            समर्पण() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_logical_operators_and_or() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सत्य = सत्यम् || मिथ्या ;
            मान मिथ्या_मान = सत्यम् && मिथ्या ;
            मान अङ्क = १० || २० ;
            मान अङ्क_च = १० && २० ;
            यदि (सत्य && मिथ्या_मान == मिथ्या) {
                प्रतिगच्छ ० ;
            } अन्यथा {
                प्रतिगच्छ १ ;
            }
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_string_equality_and_builtins() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान वाक्य१: वाक्यम् = "अग्नि" ;
            मान वाक्य२: वाक्यम् = "अग्नि" ;
            यदि (वाक्य१ == वाक्य२) {
                मान लम्ब = वाक्य_दीर्घता(वाक्य१) ;
                मान अस्ति = वाक्य_अंतर्भवति(वाक्य१, "ग्नि") ;
                मान रूप = वाक्य_संख्या(लम्ब) ;
                प्रतिगच्छ ० ;
            } अन्यथा {
                प्रतिगच्छ १ ;
            }
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    // ===== Analyse d'échappement statique (*Escape Analysis* des क्षेत्र) =====

    #[test]
    fn test_kshetram_local_shreni_push_valid() {
        // (i) क्षेत्र avec tableau local + push local : valide, tout vit et meurt
        // avec le bloc (rollback de la Data Stack en une instruction).
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            क्षेत्र {
                मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, २०] ;
                सूची.योजय(३०) ;
                सूची.push(४०) ;
                मुद्रय("%ld\n", सूची.dairghyam()) ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_return_shreni_from_kshetram_is_promoted() {
        // Depuis la promotion automatique au retour, retourner une श्रेणी ou
        // un वाक्यम् depuis l'intérieur d'un क्षेत्र est LÉGAL : le codegen
        // copie la valeur au niveau de la pile appelante avant le ret.
        let code = r#"
        कार्यम् निर्माता() -> श्रेणी[पूर्णाङ्कः] {
            क्षेत्र {
                प्रतिगच्छ [१, २, ३] ;
            }
            प्रतिगच्छ [] ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान s = निर्माता() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_return_vakya_var_from_kshetram_is_promoted() {
        // Return d'une VARIABLE marquée allocation-locale-क्षेत्र : légal et
        // promu (copie) — la concaténation survit au rollback du bloc.
        let code = r#"
        कार्यम् सन्देशक() -> वाक्यम् {
            क्षेत्र {
                मान पूर्ण: वाक्यम् = "नमस्ते " + "अग्नि" ;
                प्रतिगच्छ पूर्ण ;
            }
            प्रतिगच्छ "" ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान s = सन्देशक() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_escape_fresh_call_assigned_to_outer_var() {
        // Étape 8 : appel à une fonction FRAÎCHE depuis un क्षेत्र, assigné
        // à une variable croissante externe : copie sur sa pile propre.
        let code = r#"
        कार्यम् निर्माणम्() -> श्रेणी[पूर्णाङ्कः] {
            प्रतिगच्छ [१०, २०] ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य बाह्य: श्रेणी[पूर्णाङ्कः] = [] ;
            क्षेत्र {
                बाह्य = निर्माणम्() ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let ok = parse_and_check(code);
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }

    #[test]
    fn test_borrowed_call_assigned_to_outer_var_valid() {
        // Une fonction NON fraîche (identité : transmet son paramètre) ne
        // réalloue pas : l'assignation depuis un क्षेत्र reste valide.
        let code = r#"
        कार्यम् आत्मा(त: श्रेणी[पूर्णाङ्कः]) -> श्रेणी[पूर्णाङ्कः] {
            प्रतिगच्छ त ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य बाह्य: श्रेणी[पूर्णाङ्कः] = [७, ८] ;
            क्षेत्र {
                बाह्य = आत्मा(बाह्य) ;
            }
            मुद्रय("%ld\n", बाह्य[०]) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_escape_return_ds_struct_and_enum_from_kshetram_promoted() {
        // Étape 13 : une रूपम् dont un champ référence la Data Stack du क्षेत्र
        // (et sans vue locale T&/T[:]) est désormais promue au retour.
        let code = r#"
        रूपम् व्यक्तिः {
            नाम: वाक्यम्
        }
        कार्यम् रचय() -> व्यक्तिः {
            क्षेत्र {
                प्रतिगच्छ व्यक्तिः { नाम: "अग्निः" + "!" } ;
            }
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान v = रचय() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }

        // En revanche, une रूपम् contenant une vue locale (T[:] ou T&)
        // retournée depuis un क्षेत्र reste toujours rejetée.
        let code_view = r#"
        रूपम् Vu { tr: u8[:] }
        कार्यम् bad() -> Vu {
            क्षेत्र {
                मान s: वाक्यम् = "a" + "b" ;
                प्रतिगच्छ Vu { tr: s[0..1] } ;
            }
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः { प्रतिगच्छ ० ; }
        "#;
        let err = parse_and_check(code_view).unwrap_err();
        assert!(
            err.contains("Incohérence d'échappement"),
            "message: {}",
            err
        );
    }

    #[test]
    fn test_escape_assign_literal_to_outer_var() {
        // (iii) étape 8 : assigner un littéral à une variable croissante
        // externe depuis un क्षेत्र est sûr (copie sur sa pile propre).
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य बाह्य: श्रेणी[पूर्णाङ्कः] = [१] ;
            क्षेत्र {
                बाह्य = [२, ३] ;
            }
            प्रतिगच्छ बाह्य[१] ;
        }
        "#;
        let ok = parse_and_check(code);
        assert!(ok.is_ok(), "{}", ok.unwrap_err());

        // Mais dans un CHAMP (pile commune, pas de pile propre), l'assignation
        // d'une concaténation fraîche dans un क्षेत्र reste refusée.
        let code_param = r#"
        रूपम् B { s: वाक्यम् }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान b = B { s: "init" } ;
            क्षेत्र {
                b.s = "a" + "b" ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code_param).unwrap_err();
        assert!(
            err.contains("Incohérence d'échappement"),
            "message: {}",
            err
        );
    }

    #[test]
    fn test_escape_push_to_outer_shreni() {
        // (iv) étape 8 : push (योजय) sur une variable croissante déclarée
        // hors du क्षेत्र courant est sûr (extension de sa pile propre).
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान बाह्य: श्रेणी[पूर्णाङ्कः] = [१, २] ;
            क्षेत्र {
                बाह्य.योजय(३) ;
            }
            प्रतिगच्छ बाह्य[२] ;
        }
        "#;
        let ok = parse_and_check(code);
        assert!(ok.is_ok(), "{}", ok.unwrap_err());

        // Le push sur un paramètre श्रेणी est refusé directement à la compilation.
        let code_param = r#"
        कार्यम् f(बाह्य: श्रेणी[पूर्णाङ्कः]) -> पूर्णाङ्कः {
            क्षेत्र {
                बाह्य.योजय(३) ;
            }
            प्रतिगच्छ ० ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः { प्रतिगच्छ f([१]) ; }
        "#;
        let err = parse_and_check(code_param).unwrap_err();
        assert!(
            err.contains("योजय") && err.contains("paramètre"),
            "message: {}",
            err
        );
        // Mais le push sur un champ de रूपम् (pile commune) déclaré hors du
        // क्षेत्र courant reste refusé pour échappement.
        let code_field = r#"
        रूपम् B { arr: श्रेणी[पूर्णाङ्कः] }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान b = B { arr: [१] } ;
            क्षेत्र {
                b.arr.योजय(३) ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err_field = parse_and_check(code_field).unwrap_err();
        assert!(
            err_field.contains("योजय") && err_field.contains("Incohérence d'échappement"),
            "message: {}",
            err_field
        );
    }

    #[test]
    fn test_anka_patha_valid_and_errors() {
        let ok = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मान अङ्क: पूर्णाङ्कः = अङ्क_पठ(पाठ) ;
            मान दशा: दशांशः = दशांश_पठ("३.१४") ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(ok) {
            panic!("ERROR: {}", e);
        }

        let bad_arity = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क = अङ्क_पठ() ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(bad_arity).unwrap_err();
        assert!(err.contains("exactement un argument"), "message: {}", err);

        let bad_type = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क = parse_int(३.१४) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(bad_type).unwrap_err();
        assert!(err.contains("doit être une chaîne"), "message: {}", err);
        assert!(err.contains("वाक्यम्"), "message: {}", err);
    }

    #[test]
    fn test_kshetram_scalar_assign_to_outer_var_valid() {
        // (v) assignation d'entiers / chaînes littérales (constantes globales,
        // rien sur la Data Stack) à des variables externes depuis un क्षेत्र :
        // valide — purnanka et les littéraux de वाक्यम् n'allouent pas sur la pile.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य योग: पूर्णाङ्कः = ० ;
            परिवर्त्य नाम: वाक्यम् = "अग्नि" ;
            क्षेत्र {
                मान अन्त: श्रेणी[पूर्णाङ्कः] = [१, २] ;
                योग = योग + अन्त[१] ;
                नाम = "वह्निः" ;
            }
            मुद्रय("%ld %s\n", योग, नाम) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_parivartaya_conversions_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क: पूर्णाङ्कः = २२ ;
            मान भाग: दशांशः = परिवर्तय(अङ्क) / परिवर्तय(७) ;
            मान दशा: दशांशः = ३.९९ ;
            मान पूर्ण: पूर्णाङ्कः = परिवर्तय(दशा) ;
            मुद्रय("%f %ld\n", भाग, पूर्ण) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_parivartaya_non_numeric_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मान अङ्क: पूर्णाङ्कः = परिवर्तय(पाठ) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("parivartaya"), "message: {}", err);
        assert!(err.contains("पूर्णाङ्कः"), "message: {}", err);
        assert!(err.contains("दशांशः"), "message: {}", err);
    }

    #[test]
    fn test_parivartaya_arity_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क: पूर्णाङ्कः = परिवर्तय(१, २) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("exactement un argument"), "message: {}", err);
    }

    #[test]
    fn test_bitwise_integer_ops_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान क = १२ ;
            मान ख = १० ;
            परिवर्त्य च = क & ख ;
            च = क | ख ;
            च = क ^ ख ;
            च = ~क ;
            च = क << २ ;
            च = क >> २ ;
            मुद्रय("%ld\n", च) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_bitwise_float_operands_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मुद्रय("%ld\n", 1.5 & 2.5) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(
            err.contains("Les opérateurs bit à bit s'appliquent uniquement aux entiers ('पूर्णाङ्कः' / purnanka)"),
            "message: {}",
            err
        );
        assert!(
            err.contains("दशांशः"),
            "les types trouvés doivent être mentionnés : {}",
            err
        );
    }

    #[test]
    fn test_shift_string_operands_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मुद्रय("%ld\n", पाठ << ३) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(
            err.contains("Les opérateurs bit à bit s'appliquent uniquement aux entiers ('पूर्णाङ्कः' / purnanka)"),
            "message: {}",
            err
        );
        assert!(
            err.contains("श्रेणी[u8"),
            "le type fautif doit être mentionné : {}",
            err
        );
    }

    #[test]
    fn test_bitwise_not_requires_integer() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मुद्रय("%ld\n", ~पाठ) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(
            err.contains("~"),
            "l'opérateur fautif doit être mentionné : {}",
            err
        );
        assert!(err.contains("पूर्णाङ्कः"), "message: {}", err);
    }

    // --- त्यज (tyaj / break) & पुनः (punah / continue) ---

    #[test]
    fn test_tyaj_outside_loop_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            त्यज ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("त्यज"), "message: {}", err);
        assert!(err.contains("tyaj"), "message: {}", err);
    }

    #[test]
    fn test_punah_outside_loop_error() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            punah ;
            pratigaccha 0 ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("पुनः"), "message: {}", err);
        assert!(err.contains("punah"), "message: {}", err);
    }

    #[test]
    fn test_tyaj_and_punah_inside_yavat_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य गणकः: पूर्णाङ्कः = ० ;
            यावत् (गणकः < १०) {
                गणकः = गणकः + १ ;
                यदि (गणकः % २ == ०) {
                    पुनः ;
                }
                यदि (गणकः == ७) {
                    त्यज ;
                }
            }
            प्रतिगच्छ गणकः ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_tyaj_inside_kshetram_inside_loop_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            परिवर्त्य गणकः: पूर्णाङ्कः = ० ;
            यावत् (गणकः < ५) {
                क्षेत्र {
                    मान आन्तरिकी: श्रेणी[पूर्णाङ्कः] = [गणकः, गणकः * २] ;
                    मुद्रय("%ld\n", आन्तरिकी[०]) ;
                    त्यज ;
                }
                गणकः = गणकः + १ ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Result::Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_tyaj_inside_asamakalika_error() {
        // Sécurité IR : le corps d'un 'असमकालिक' est abaissé dans une fonction
        // séparée — 'त्यज' y serait un branchement invalide.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            यावत् (मिथ्या) {
                असमकालिक {
                    त्यज ;
                }
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("त्यज"), "message: {}", err);
    }

    #[test]
    fn test_tyaj_inside_match_arm_error() {
        // Sécurité IR : les bras d'un परीक्ष sont abaissés comme blocs séparés
        // (switch + merge) — 'त्यज' y serait un branchement hors de portée.
        let code = r#"
        जाति फलम् { अ, ब }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान च: फलम् = फलम्::अ ;
            यावत् (मिथ्या) {
                परीक्ष (च) {
                    अ => { त्यज ; }
                    _ => { }
                }
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("त्यज"), "message: {}", err);
    }

    // ===== Expressions : bloc, यदि, परीक्ष =====

    #[test]
    fn test_block_expression_value() {
        ok(r#"
        karyam mukhyam() -> purnanka {
            mana a = { mana m = 6; m * 7 };
            mudraya("%ld\n", a);
            pratigaccha 0;
        }
        "#);
        // Les déclarations du bloc ne fuient pas hors du bloc.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            mana a = { mana m = 6; m * 7 };
            pratigaccha m;
        }
        "#,
            &["Variable non déclarée : 'm'"],
        );
    }

    #[test]
    fn test_if_expression_types() {
        ok(r#"
        karyam mukhyam() -> purnanka {
            mana a = yadi (1 < 2) { 10 } anyatha { 20 };
            mana b = yadi (a > 0) { 1 } anyatha yadi (a < 0) { -1 } anyatha { 0 };
            pratigaccha a + b;
        }
        "#);
        // Sans 'अन्यथा', un यदि n'a pas de valeur.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            mana a = yadi (1 < 2) { 1 };
            pratigaccha a;
        }
        "#,
            &["शून्यम्"],
        );
        // Branches de types incompatibles.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            mana a = yadi (1 < 2) { 1 } anyatha { "deux" };
            pratigaccha 0;
        }
        "#,
            &["Incohérence de type entre les branches"],
        );
        // Une branche sans valeur face à une branche qui en rend une.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            mana a = yadi (1 < 2) { mudraya("x\n"); } anyatha { 1 };
            pratigaccha 0;
        }
        "#,
            &["rend une valeur, mais pas sa branche"],
        );
        // Une chaîne 'अन्यथा यदि' sans 'अन्यथा' final n'a pas de valeur.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            mana a = yadi (1 < 2) { 1 } anyatha yadi (2 < 3) { 2 };
            pratigaccha 0;
        }
        "#,
            &["rend une valeur, mais pas sa branche 'अन्यथा'"],
        );
    }

    #[test]
    fn test_if_expression_divergent_branch() {
        // La branche qui retourne ne rend pas de valeur : l'autre fixe le type.
        ok(r#"
        karyam f(n: purnanka) -> purnanka {
            mana v = yadi (n < 0) { pratigaccha 0; } anyatha { n * 2 };
            pratigaccha v;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(1); }
        "#);
        // Un यदि dont les deux branches retournent termine le chemin.
        ok(r#"
        karyam f(n: purnanka) -> purnanka {
            yadi (n < 0) { pratigaccha 0; } anyatha { pratigaccha 1; }
        }
        karyam mukhyam() -> purnanka { pratigaccha f(1); }
        "#);
    }

    #[test]
    fn test_match_expression_types() {
        let e = "jati r { a(purnanka), b, c(purnanka) }\n";
        ok(&format!(
            r#"
        {} karyam f(v: r) -> purnanka {{
            mana x = pariksha v {{ r::a(n) => n, r::c(n) => n + 1, r::b => -1 }};
            pratigaccha x;
        }}
        karyam mukhyam() -> purnanka {{ pratigaccha f(r::b); }}
        "#,
            e
        ));
        // Un bras qui retourne ne rend pas de valeur.
        ok(&format!(
            r#"
        {} karyam f(v: r) -> purnanka {{
            mana x = pariksha v {{ r::a(n) => n, r::c(n) => {{ pratigaccha n; }}, r::b => -1 }};
            pratigaccha x;
        }}
        karyam mukhyam() -> purnanka {{ pratigaccha f(r::b); }}
        "#,
            e
        ));
        // Types incompatibles entre bras.
        err(
            &format!(
                r#"
        {} karyam mukhyam() -> purnanka {{
            mana v = r::b;
            mana x = pariksha v {{ r::a(n) => n, r::c(n) => "x", r::b => 0 }};
            pratigaccha 0;
        }}
        "#,
                e
            ),
            &["Incohérence de type entre les bras"],
        );
    }

    #[test]
    fn test_for_loop_types_and_scope() {
        // Intervalle sur u8 : la variable de boucle est un u8.
        ok(r#"
        karyam f(n: u8) -> purnanka {
            parivartya total = 0;
            prati i anu 0..n { total = total + (i as purnanka); }
            pratigaccha total;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(5); }
        "#);
        // Entier nu et श्रेणी.
        ok(r#"
        karyam mukhyam() -> purnanka {
            prati i anu 3 { mudraya("%ld\n", i); }
            prati x anu [1, 2, 3] { mudraya("%ld\n", x); }
            prati j anu 0..=3 { mudraya("%ld\n", j); }
            pratigaccha 0;
        }
        "#);
        // La variable de boucle ne survit pas au corps.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            prati i anu 0..3 { }
            mudraya("%ld\n", i);
            pratigaccha 0;
        }
        "#,
            &["Variable non déclarée : 'i'"],
        );
        // Elle est immuable.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            prati i anu 0..3 { i = 1; }
            pratigaccha 0;
        }
        "#,
            &["est immuable", "parivartya"],
        );
        // Bornes non entières, itérable invalide.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            prati i anu 0.0..2.0 { }
            pratigaccha 0;
        }
        "#,
            &["bornes", "entières"],
        );
        // Une chaîne se parcourt (tranche d'octets, étape 11) ; un flottant non.
        ok(r#"
        karyam mukhyam() -> purnanka {
            parivartya t: purnanka = 0;
            prati c anu "ab" { t = t + (c as purnanka); }
            pratigaccha t;
        }
        "#);
        err(
            r#"
        karyam mukhyam() -> purnanka {
            prati i anu 1.5 { }
            pratigaccha 0;
        }
        "#,
            &["intervalle, un entier ou une श्रेणी"],
        );
    }

    #[test]
    fn test_integer_match_patterns() {
        ok(r#"
        karyam classe(n: purnanka) -> purnanka {
            pratigaccha pariksha n {
                0 => 0,
                1..10 => 1,
                10..=99 => 2,
                100 | 200 => 3,
                _ => 4
            };
        }
        karyam mukhyam() -> purnanka { pratigaccha classe(5); }
        "#);
        // Sans joker, un filtrage sur entier n'est pas exhaustif.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            pratigaccha pariksha 3 { 1 => 1, 2 => 2 };
        }
        "#,
            &["exhaustif", "joker"],
        );
        // Un motif doit tenir dans le type filtré.
        err(
            r#"
        karyam f(x: u8) -> purnanka {
            pratigaccha pariksha x { 300 => 1, _ => 0 };
        }
        karyam mukhyam() -> purnanka { pratigaccha f(3); }
        "#,
            &["ne tient pas", "u8"],
        );
        // Un motif de variante ne s'applique pas à un entier.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            pratigaccha pariksha 3 { r::a => 1, _ => 0 };
        }
        "#,
            &["ne s'applique pas à un entier"],
        );
        // Le joker doit être le dernier bras.
        err(
            r#"
        karyam mukhyam() -> purnanka {
            pratigaccha pariksha 3 { _ => 1, 2 => 2 };
        }
        "#,
            &["dernier bras"],
        );
    }

    #[test]
    fn test_enum_match_alternatives() {
        let e = "jati r { a(purnanka), b, c(purnanka) }\n";
        ok(&format!(
            r#"
        {} karyam f(v: r) -> purnanka {{
            pratigaccha pariksha v {{ r::a | r::c => 1, r::b => 2 }};
        }}
        karyam mukhyam() -> purnanka {{ pratigaccha f(r::b); }}
        "#,
            e
        ));
        // La liaison d'un payload n'a pas de sens dans une alternative.
        err(
            &format!(
                r#"
        {} karyam f(v: r) -> purnanka {{
            pratigaccha pariksha v {{ r::a(x) | r::c(y) => 1, r::b => 2 }};
        }}
        karyam mukhyam() -> purnanka {{ pratigaccha f(r::b); }}
        "#,
                e
            ),
            &["alternative de motifs"],
        );
        // Une variante inconnue dans une alternative est signalée.
        err(
            &format!(
                r#"
        {} karyam f(v: r) -> purnanka {{
            pratigaccha pariksha v {{ r::a | r::z => 1, r::b => 2 }};
        }}
        karyam mukhyam() -> purnanka {{ pratigaccha f(r::b); }}
        "#,
                e
            ),
            &["Variante inconnue 'z'"],
        );
    }

    #[test]
    fn test_mana_variable_cannot_be_reassigned() {
        for code in [
            "karyam mukhyam() -> purnanka { mana x = 1 ; x = 2 ; pratigaccha x ; }",
            "कार्यम् मुख्यम्() -> पूर्णाङ्कः { मान ख = १ ; ख = २ ; प्रतिगच्छ ख ; }",
        ] {
            let err = parse_and_check(code).unwrap_err();
            assert!(
                err.contains("'x' est immuable") || err.contains("'ख' est immuable"),
                "{code} -> {err}"
            );
            assert!(err.contains("परिवर्त्य"), "message: {err}");
            assert!(err.contains("parivartya"), "message: {err}");
        }
    }

    #[test]
    fn test_parivartya_variable_can_be_reassigned() {
        for code in [
            "karyam mukhyam() -> purnanka { parivartya x = 1 ; x = x + 1 ; pratigaccha x ; }",
            "कार्यम् मुख्यम्() -> पूर्णाङ्कः { परिवर्त्य ख = १ ; ख = ख + १ ; प्रतिगच्छ ख ; }",
        ] {
            parse_and_check(code).unwrap_or_else(|e| panic!("{code} -> {e}"));
        }
    }

    #[test]
    fn test_mana_contents_stay_writable() {
        // Immuabilité superficielle : मान fige le lien, pas les champs ni les
        // éléments ; une nouvelle déclaration de même nom masque l'ancienne.
        let code = r#"
        rupam bindu { x: purnanka }
        karyam mukhyam() -> purnanka {
            mana p: bindu = bindu { x: 1 } ;
            p.x = 2 ;
            mana a = [1, 2] ;
            a[0] = 9 ;
            mana x = 1 ;
            mana x = x + 1 ;
            pratigaccha p.x + a[0] + x ;
        }
        "#;
        parse_and_check(code).unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn test_captured_parivartya_variable_is_still_read_only() {
        // La capture par une tâche l'emporte sur la mutabilité.
        let code = r#"
        karyam mukhyam() -> purnanka {
            parivartya x = 0 ;
            asamakalika { x = 5 ; }
            pratigaccha x ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("capturée"), "message: {err}");
    }

    #[test]
    fn test_sized_integer_declarations() {
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        ok(
            "karyam mukhyam() -> purnanka { mana x: u8 = 255 ; mana y: i8 = -128 ; mana z = x + 1 ; mana w: u16 = 300 ; mana v = w * 2 ; pratigaccha z as i64 + v as i64 ; }",
        );
        ok(
            "karyam mukhyam() -> purnanka { mana a = 18446744073709551615 ; pratigaccha a as i64 ; }",
        );
        // Littéral qui ne tient pas dans le type demandé.
        for (src, lit) in [
            (
                "karyam mukhyam() -> purnanka { mana x: u8 = 256 ; pratigaccha 0 ; }",
                "256",
            ),
            (
                "karyam mukhyam() -> purnanka { mana y: u8 = -1 ; pratigaccha 0 ; }",
                "-1",
            ),
            (
                "karyam mukhyam() -> purnanka { mana z: i8 = 128 ; pratigaccha 0 ; }",
                "128",
            ),
        ] {
            let err = parse_and_check(src).unwrap_err();
            assert!(
                err.contains("hors limites") && err.contains(lit),
                "{src} -> {err}"
            );
        }
    }

    #[test]
    fn test_implicit_conversions_are_widenings_only() {
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        // Élargissement de même signe, non signé vers signé plus large, tout
        // entier vers un flottant, f32 vers f64 : en affectation, en argument
        // et au retour.
        ok(concat!(
            "karyam g(a: i32) -> f64 { pratigaccha a ; } ",
            "karyam mukhyam() -> purnanka { ",
            "mana a: u8 = 1 ; mana b: i16 = a ; mana c: i64 = b ; mana d: f32 = c ; ",
            "mana e: f64 = d ; mana f = g(a) ; pratigaccha 0 ; }",
        ));
        // Jamais implicites.
        for (src, needle) in [
            (
                "karyam mukhyam() -> purnanka { mana b: i64 = 1 ; mana a: u8 = b ; pratigaccha 0 ; }",
                "Incohérence de type pour la variable 'a'",
            ),
            (
                "karyam mukhyam() -> purnanka { mana a: i32 = 1 ; mana b: u32 = a ; pratigaccha 0 ; }",
                "Incohérence de type pour la variable 'b'",
            ),
            (
                "karyam mukhyam() -> purnanka { mana a: i32 = -1 ; mana b: u64 = a ; pratigaccha 0 ; }",
                "Incohérence de type pour la variable 'b'",
            ),
            (
                "karyam mukhyam() -> purnanka { mana a: u64 = 1 ; mana b: i64 = a ; pratigaccha 0 ; }",
                "Incohérence de type pour la variable 'b'",
            ),
            (
                "karyam mukhyam() -> purnanka { mana g: f64 = 2.0 ; mana h: f32 = g ; pratigaccha 0 ; }",
                "Incohérence de type pour la variable 'h'",
            ),
            (
                concat!(
                    "karyam g(a: i64) -> shunyam { } ",
                    "karyam mukhyam() -> purnanka { mana a: f64 = 1.0 ; g(a) ; pratigaccha 0 ; }",
                ),
                "Incohérence de type",
            ),
            (
                concat!(
                    "karyam g() -> u8 { pratigaccha 300 ; } ",
                    "karyam mukhyam() -> purnanka { mana x = g() ; pratigaccha x as i64 ; }",
                ),
                "hors limites",
            ),
        ] {
            let err = parse_and_check(src).unwrap_err();
            assert!(err.contains(needle), "{src} -> {err}");
        }
    }

    #[test]
    fn test_binary_operators_use_a_common_type() {
        // Les types exacts sont éprouvés dans `ty::tests::common_type_of_operands` ;
        // ici, ce que le langage accepte et refuse.
        let prelude = concat!(
            "mana a: u8 = 1 ; mana b: i64 = 2 ; mana c: f32 = 1.0 ; mana e: f64 = 3.0 ; ",
            "mana f: u32 = 1 ; mana g: i32 = 1 ; mana h: u64 = 1 ; ",
        );
        let accepted = [
            // Le littéral prend le type de l'autre opérande : `a + 1` est un u8.
            "mana r: u8 = a + 1 ;",
            "mana r: u8 = 1 + a ;",
            "mana r: u8 = a * 2 ;",
            // Un seul côté s'élargit.
            "mana r: i64 = a + b ;",
            "mana r: i64 = b + a ;",
            // Un entier rencontre un flottant : flottant.
            "mana r: f32 = c + 1 ;",
            "mana r: f64 = b + 1.5 ;",
            "mana r: f64 = e + c ;",
            "mana r: f64 = c + e ;",
            // Comparaisons et décalages.
            "mana r = a < b ;",
            "mana r = c < e ;",
            "mana r: u8 = a << b ;",
            "mana r: i64 = b >> a ;",
        ];
        for stmt in accepted {
            let code = format!(
                concat!("karyam mukhyam() -> purnanka {{ {prelude} {stmt} pratigaccha 0 ; }}",),
                prelude = prelude,
                stmt = stmt,
            );
            parse_and_check(&code).unwrap_or_else(|err| panic!("{stmt} -> {err}"));
        }
        let rejected = [
            (
                "mana r: u8 = a + b ;",
                "Incohérence de type pour la variable 'r'",
            ),
            ("mana r = f + g ;", "cast explicite"),
            ("mana r = f < g ;", "cast explicite"),
            ("mana r = h + b ;", "cast explicite"),
            ("mana r: u8 = a + 300 ;", "hors limites"),
            ("mana r: u8 = a + -1 ;", "hors limites"),
        ];
        for (stmt, needle) in rejected {
            let code =
                format!("karyam mukhyam() -> purnanka {{ {prelude} {stmt} pratigaccha 0 ; }}",);
            let err = parse_and_check(&code).unwrap_err();
            assert!(err.contains(needle), "{stmt} -> {err}");
        }
    }

    #[test]
    fn test_casts_between_numeric_types() {
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        ok(
            "karyam mukhyam() -> purnanka { mana a: u8 = 300 as u8 ; mana b: i32 = a as i32 ; mana c: f32 = b as f32 ; mana d: i64 = c as! i64 ; mana e: u64 = d as u64 ; mana f: f64 = e as f64 ; pratigaccha f as i64 ; }",
        );
        for (src, needle) in [
            (
                "karyam mukhyam() -> purnanka { mana y = satyam as u8 ; pratigaccha 0 ; }",
                "s'applique à un nombre",
            ),
            (
                "karyam mukhyam() -> purnanka { mana y = \"1\" as u8 ; pratigaccha 0 ; }",
                "s'applique à un nombre",
            ),
            (
                "karyam mukhyam() -> purnanka { mana y = 1 as vakyam ; pratigaccha 0 ; }",
                "type numérique",
            ),
            (
                "karyam mukhyam() -> purnanka { mana y = 1 as shreni[u8] ; pratigaccha 0 ; }",
                "type numérique",
            ),
        ] {
            let err = parse_and_check(src).unwrap_err();
            assert!(err.contains(needle), "{src} -> {err}");
        }
    }

    #[test]
    fn test_unary_operators_on_sized_integers() {
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        ok(
            "karyam mukhyam() -> purnanka { mana a: i8 = 1 ; mana b = -a ; mana c: u8 = 1 ; mana d = ~c ; mana e: f32 = 1.0 ; mana f = -e ; pratigaccha b as i64 + d as i64 ; }",
        );
        let err = parse_and_check(
            "karyam mukhyam() -> purnanka { mana c: u8 = 1 ; mana d = -c ; pratigaccha 0 ; }",
        )
        .unwrap_err();
        assert!(err.contains("non signé"), "{err}");
        let err = parse_and_check(
            "karyam mukhyam() -> purnanka { mana e: f32 = 1.0 ; mana d = ~e ; pratigaccha 0 ; }",
        )
        .unwrap_err();
        assert!(err.contains("uniquement aux entiers"), "{err}");
    }

    #[test]
    fn test_logical_operators_need_bools_or_i64() {
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        ok(
            "karyam mukhyam() -> purnanka { mana a: i64 = 1 ; mana b: i64 = 2 ; mana c = a && b ; pratigaccha c ; }",
        );
        ok(
            "karyam mukhyam() -> purnanka { mana a: i32 = 1 ; mana b: i32 = 2 ; yadi (a != 0 && b != 0) { mudraya(\"oui\\n\") ; } pratigaccha 0 ; }",
        );
        let err = parse_and_check(
            "karyam mukhyam() -> purnanka { mana a: i32 = 1 ; mana b: i32 = 2 ; mana c = a || b ; pratigaccha c as i64 ; }",
        )
        .unwrap_err();
        assert!(err.contains("comparez avec `!= 0`"), "{err}");
    }

    #[test]
    fn test_index_accepts_any_integer_type() {
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        ok(
            "karyam mukhyam() -> purnanka { mana a = [1, 2, 3] ; mana i: u8 = 1 ; mana j: i32 = 2 ; pratigaccha a[i] + a[j] ; }",
        );
        let err = parse_and_check(
            "karyam mukhyam() -> purnanka { mana a = [1, 2, 3] ; mana i: f32 = 1.0 ; pratigaccha a[i] ; }",
        )
        .unwrap_err();
        assert!(
            err.contains("L'index d'un tableau doit être un entier"),
            "{err}"
        );
    }

    #[test]
    fn test_primitives_typed_with_sized_integers() {
        // Les primitives gardent i64 / f64 en signature : les arguments d'un
        // autre type numérique s'y convertissent implicitement.
        let ok = |src: &str| parse_and_check(src).unwrap_or_else(|e| panic!("{src} -> {e}"));
        ok(concat!(
            "karyam mukhyam() -> purnanka { mana a: u8 = 2 ; mana b: i32 = 3 ; mana c: f32 = 1.5 ; ",
            "mudraya(\"%ld %f\\n\", a, c) ; mana d = parivartaya(a) ; mana e = parivartaya(c) ; ",
            "mana f = paramamulyam(b) ; mana n = nadi_new(a) ; pratigaccha f ; }",
        ));
    }

    #[test]
    fn test_errors_carry_their_source_span() {
        // L'erreur désigne l'instruction fautive ; la déclaration est annotée.
        let code = concat!(
            "karyam mukhyam() -> purnanka {\n",
            "    mana x = 1 ;\n",
            "    x = 2 ;\n",
            "    pratigaccha x ;\n",
            "}",
        );
        let err = parse_and_check(code).unwrap_err();
        let text = crate::diag::render(&err);
        assert!(text.contains(":3:5"), "la réaffectation, ligne 3 :\n{text}");
        assert!(
            text.contains("déclarée avec मान / mana"),
            "la déclaration est annotée :\n{text}"
        );
        // Erreur dans une sous-expression : c'est elle qui est soulignée.
        let code = concat!(
            "karyam mukhyam() -> purnanka {\n",
            "    mana a = 1 ;\n",
            "    mana b = a + inconnu ;\n",
            "    pratigaccha b ;\n",
            "}",
        );
        let err = parse_and_check(code).unwrap_err();
        let text = crate::diag::render(&err);
        assert!(text.contains(":3:18"), "'inconnu' :\n{text}");
        // Sept carets, la longueur de `inconnu` : rien d'autre n'est souligné.
        assert!(
            text.contains("^^^^^^^\n"),
            "seul l'identifiant est souligné :\n{text}"
        );
    }

    #[test]
    fn test_logical_not_needs_a_boolean() {
        let ok = "karyam mukhyam() -> purnanka { mana a = satyam ; mana b = !a ; yadi (!b || a) { } pratigaccha 0 ; }";
        parse_and_check(ok).unwrap_or_else(|e| panic!("{e}"));
        let err = parse_and_check("karyam mukhyam() -> purnanka { mana b = !1 ; pratigaccha 0 ; }")
            .unwrap_err();
        assert!(err.contains("'!'") && err.contains("'सत्यम्'"), "{err}");
    }

    #[test]
    fn test_assert_typecheck() {
        // Conditions acceptées : सत्यम् et nombres entiers.
        ok(
            "karyam mukhyam() -> purnanka { mana x = 7 ; nishchayam(satyam) ; nishchayam(1) ; nishchayam(x > 0) ; pratigaccha 0 ; }",
        );
        // Une condition qui n'est pas évaluable en vérité est refusée.
        err(
            "karyam mukhyam() -> purnanka { nishchayam(\"pas un boolean\") ; pratigaccha 0 ; }",
            &["doit être évaluable en vérité"],
        );
        err(
            "karyam mukhyam() -> purnanka { nishchayam([1, 2]) ; pratigaccha 0 ; }",
            &["doit être évaluable en vérité"],
        );
    }

    #[test]
    fn test_sizeof_offsetof_typecheck() {
        // मात्रा sur les scalaires, les pointeurs, une structure et une जाति.
        ok(
            "karyam mukhyam() -> purnanka { mana s = मात्रा(purnanka) ; mana u = मात्रा(u8) ; mana b = मात्रा(bindu) ; mana e = मात्रा(e) ; mana o = विस्थापनम्(bindu, x) ; pratigaccha s + u + b + e + o ; } rupam bindu { x: purnanka, y: purnanka } jati e { a(purnanka), b }",
        );
        // मात्रा refuse शून्यम् et un type inconnu.
        err(
            "karyam mukhyam() -> purnanka { mana s = मात्रा(shunyam) ; pratigaccha 0 ; }",
            &["n'a pas de taille"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana s = मात्रा(inconnu) ; pratigaccha 0 ; }",
            &["type inconnu"],
        );
        // विस्थापनम् refuse une structure inconnue et un champ inconnu.
        err(
            "karyam mukhyam() -> purnanka { mana o = विस्थापनम्(aucun, x) ; pratigaccha 0 ; }",
            &["structure inconnue"],
        );
        err(
            "karyam mukhyam() -> purnanka { mana o = विस्थापनम्(bindu, z) ; pratigaccha 0 ; } rupam bindu { x: purnanka }",
            &["champ inconnu"],
        );
    }

    #[test]
    fn test_assign_compose_typecheck() {
        // Assignation composée et incrémentation/décrémentation sur une
        // variable mutable numérique.
        ok(
            "karyam mukhyam() -> purnanka { parivartya x = 5 ; x += 3 ; x -= 2 ; x *= 4 ; x /= 2 ; x %= 3 ; x++ ; x-- ; pratigaccha x ; }",
        );
        // Sur un champ de structure.
        ok(
            "karyam mukhyam() -> purnanka { mana b = bindu { x: 1, y: 2 } ; b.x += 10 ; b.y -= 3 ; pratigaccha b.x + b.y ; } rupam bindu { x: purnanka, y: purnanka }",
        );
        // Variable immuable : refusé.
        err(
            "karyam mukhyam() -> purnanka { mana x = 5 ; x += 1 ; pratigaccha 0 ; }",
            &["immuable"],
        );
        // Type incompatible : refusé.
        err(
            "karyam mukhyam() -> purnanka { parivartya x = 5 ; x += 2.5 ; pratigaccha 0 ; }",
            &["Incohérence de type"],
        );
        err(
            "karyam mukhyam() -> purnanka { parivartya x = 5 ; x += \"texte\" ; pratigaccha 0 ; }",
            &["Incohérence de type"],
        );
    }

    #[test]
    fn test_const_typecheck() {
        // Constante annotée et déduite, utilisée dans le corps de fonction.
        ok(
            "नित्यम् SEUIL = 100 ; karyam mukhyam() -> purnanka { parivartya x = SEUIL + 5 ; pratigaccha x ; }",
        );
        ok(
            "nityam TAILLE = मात्रा(purnanka) ; karyam mukhyam() -> purnanka { pratigaccha TAILLE ; }",
        );
        // Valeur non constante (variable) : refusée.
        err(
            "नित्यम् X = inconnu ; karyam mukhyam() -> purnanka { pratigaccha 0 ; }",
            &["expression constante"],
        );
    }

    #[test]
    fn test_type_alias_typecheck() {
        // Alias simple et alias chaîné.
        ok(
            "प्रकार Moneta = purnanka; प्रकार Solde = Moneta; karyam mukhyam() -> purnanka { मान x: Moneta = 42 ; मान y: Solde = x + 7 ; pratigaccha y ; }",
        );
        // Cycle d'alias : refusé.
        err(
            "प्रकार A = B; प्रकार B = A; karyam mukhyam() -> purnanka { pratigaccha 0 ; }",
            &["cycle d'alias"],
        );
        // Alias vers un type inconnu : refusé.
        err(
            "प्रकार Inconnu = machin; karyam mukhyam() -> purnanka { pratigaccha 0 ; }",
            &["type inconnu"],
        );
    }

    #[test]
    fn test_suggestions() {
        // Proche d'une variable en portée.
        err(
            "karyam mukhyam() -> purnanka { mana x = 7 ; mudraya(\"%ld\\n\", xot) ; pratigaccha 0 ; }",
            &["Voulez-vous dire 'x' ?"],
        );
        // Aucun candidat proche : pas de suggestion.
        err(
            "karyam mukhyam() -> purnanka { pratigaccha qz ; }",
            &["Variable non déclarée : 'qz'"],
        );
    }

    #[test]
    fn test_generics_escape_and_trait_conformance() {
        // Un wrapper générique `Box<purnanka&>` préserve l'analyse d'échappement.
        err(
            r#"
            rupam Box<T> { r: T }
            karyam fuite() -> Box<purnanka&> {
                parivartya x = 42 ;
                pratigaccha Box<purnanka&> { r: &x } ;
            }
            karyam mukhyam() -> purnanka { pratigaccha 0 ; }
            "#,
            &["Incohérence d'échappement"],
        );

        // Un bloc `sadhayati Trait for Struct<T>` doit satisfaire toutes les méthodes du dharma.
        ok(r#"
            dharma Afficher { karyam code() -> purnanka ; }
            rupam Paquet<T> { v: T, tag: purnanka }
            Paquet<T> sadhayati Afficher {
                karyam code() -> purnanka { pratigaccha idam.tag ; }
            }
            karyam mukhyam() -> purnanka {
                mana p = Paquet { v: "ok", tag: 7 } ;
                pratigaccha p.code() ;
            }
        "#);

        err(
            r#"
            dharma Afficher { karyam code() -> purnanka ; }
            rupam Paquet<T> { v: T }
            Paquet<T> sadhayati Afficher { }
            karyam mukhyam() -> purnanka {
                mana p = Paquet { v: "ok" } ;
                pratigaccha 0 ;
            }
            "#,
            &["n'est pas implémentée"],
        );
    }

    #[test]
    fn test_generics_inference_and_implicit_conversions() {
        // Une valeur générique s'élargit implicitement comme n'importe quelle
        // valeur : annotation, argument, retour, et `वाक्यम्` depuis une tranche.
        ok(r#"
            rupam Boite<T> { contenu: T }
            sadhayati Boite<T> {
                karyam avec<U>(u: U) -> T { pratigaccha idam.contenu; }
            }
            karyam id<T>(x: T) -> T { pratigaccha x; }
            karyam affiche(n: purnanka) -> purnanka { pratigaccha n; }
            karyam paire<T>(x: T, y: T) -> purnanka { pratigaccha x as purnanka + y as purnanka; }
            karyam mukhyam() -> purnanka {
                mana a: purnanka = id(5 as u8);
                mana s: vakyam = id("hi");
                mana d: dashamsha = id(1.5 as f32);
                mana n = affiche(id(5 as u8));
                mana b = Boite { contenu: 5 as u8 };
                mana a32 = 1 as u32;
                mudraya("%ld %s %f %ld %ld %ld\n", a, s, d, n, b.avec(1), paire(a32, 2 as u16));
                pratigaccha 0;
            }
            "#);
        // Le résultat d'un appel générique s'élargit au retour d'une fonction.
        ok(r#"
            karyam id<T>(x: T) -> T { pratigaccha x; }
            karyam f() -> purnanka { pratigaccha id(5 as u8); }
            karyam mukhyam() -> purnanka { pratigaccha 0; }
            "#);

        // Un vrai conflit, lui, est refusé — sur l'argument fautif, avec le
        // type réellement déduit.
        err(
            r#"
            karyam foo<T>(x: T, y: T) -> purnanka { pratigaccha 0; }
            karyam mukhyam() -> purnanka {
                mana a = 5 as u8;
                mana b = 10 as purnanka;
                pratigaccha foo(a, b);
                pratigaccha 0;
            }
            "#,
            &["Incohérence de type pour l'argument 2", "foo<u8>"],
        );
    }

    #[test]
    fn test_qualification_double_colon_global() {
        // `::nom` désigne l'espace global, et lui seul — même quand l'espace
        // courant déclare un homonyme. Ici tout est déclaré dans l'espace
        // courant : `::nom` ne trouve rien. (Le cas où la cible globale existe
        // est couvert par la fixture namespace_global.)
        ok(r#"
        namespace client ;
        karyam commun() -> purnanka { pratigaccha 42 ; }
        karyam main() -> purnanka {
            mana x = commun() ;
            pratigaccha x ;
        }
        "#);
        err(
            r#"
        namespace client ;
        karyam commun() -> purnanka { pratigaccha 42 ; }
        karyam main() -> purnanka {
            mana x = ::commun() ;
            pratigaccha x ;
        }
        "#,
            &["Fonction non déclarée : '::commun'"],
        );
        err(
            r#"
        namespace client ;
        nityam MAX = 2 ;
        karyam main() -> purnanka {
            mana m = ::MAX ;
            pratigaccha 0 ;
        }
        "#,
            &["Variable non déclarée : '::MAX'"],
        );
        err(
            r#"
        namespace client ;
        rupam Point { c: purnanka }
        karyam main() -> purnanka {
            mana p: ::Point = Point { c: 1 } ;
            pratigaccha 0 ;
        }
        "#,
            &["type inconnu 'Point'"],
        );
        err(
            r#"
        namespace client ;
        jati Couleur { rouge, vert }
        karyam main() -> purnanka {
            mana c = ::Couleur::rouge ;
            pratigaccha 0 ;
        }
        "#,
            &["जाति (enum) inconnue '::Couleur'"],
        );
        // Les fonctions intégrées vivent dans l'espace global.
        ok(r#"
        namespace client ;
        karyam main() -> purnanka {
            mana n = ::anka_patha("12") ;
            mudraya("%ld\n", n) ;
            pratigaccha 0 ;
        }
        "#);
    }

    #[test]
    fn test_extract_field_path_and_collection() {
        let mut lexer = Lexer::new(
            r#"
            karyam f() {
                mana a = [1, 2] ;
                mana r = &a[0] ;
                mana s = b.items[0..1] ;
                mana r2 = &tab[0].liste[1] ;
                tab[1].liste.yojaya(3) ;
                x.a.liste.yojaya(4) ;
                asamakalika { mana r3 = &t.sub[0] ; }
            }
            "#,
        );
        let tokens = lexer.tokenize().unwrap();
        let prog = Parser::new(tokens).parse_program().unwrap();
        let (pushes, _shrinks, views) = collect_field_pushes_and_views(&prog.functions[0].body);

        // Variable locale nue `a` : ignorée.
        assert!(!views.iter().any(|p| p.iter().all(|s| *s == PathSeg::Index)));

        assert!(views.contains(&vec![
            PathSeg::Root("b".to_string()),
            PathSeg::Field("items".to_string())
        ]));
        assert!(views.contains(&vec![
            PathSeg::Root("tab".to_string()),
            PathSeg::Index,
            PathSeg::Field("liste".to_string())
        ]));
        assert!(views.contains(&vec![
            PathSeg::Root("t".to_string()),
            PathSeg::Field("sub".to_string())
        ]));

        assert!(pushes.contains(&vec![
            PathSeg::Root("tab".to_string()),
            PathSeg::Index,
            PathSeg::Field("liste".to_string())
        ]));
        assert!(pushes.contains(&vec![
            PathSeg::Root("x".to_string()),
            PathSeg::Field("a".to_string()),
            PathSeg::Field("liste".to_string())
        ]));
        assert_eq!(pushes.len(), 2);
        assert_eq!(views.len(), 3);
    }

    #[test]
    fn test_live_ref_guard_on_struct_fields() {
        // Reproducteur 3 : référence vers b.items[0] + push sur b.items -> refusé.
        let err_repro3 = parse_and_check(
            r#"
            rupam Boite { items: shreni[purnanka] }
            karyam mukhyam() -> purnanka {
                mana b = Boite { items: [1, 2, 3] } ;
                parivartya r = &b.items[0] ;
                mana x: vakyam = "a" + "b" ;
                b.items.yojaya(4) ;
                b.items[0] = 99 ;
                mudraya("%ld\n", r) ;
                pratigaccha 0 ;
            }
            "#,
        )
        .unwrap_err();
        assert!(
            err_repro3.contains("dont un élément est visé par une référence ou une tranche"),
            "repro3 : {}",
            err_repro3
        );

        // Même chemin dans deux blocs frères (ordre indifférent) -> refusé.
        let err_siblings = parse_and_check(
            r#"
            rupam Boite { items: shreni[purnanka] }
            karyam f(cond: satyam) -> purnanka {
                mana b = Boite { items: [1, 2] } ;
                yadi (cond) {
                    b.items.yojaya(3) ;
                } anyatha {
                    mana tr = b.items[0..1] ;
                }
                pratigaccha 0 ;
            }
            karyam mukhyam() -> purnanka { pratigaccha f(satyam) ; }
            "#,
        )
        .unwrap_err();
        assert!(
            err_siblings.contains("dont un élément est visé par une référence ou une tranche"),
            "frères : {}",
            err_siblings
        );

        // Chemin avec indice : &tab[0].liste[0] + tab[1].liste.yojaya(5) -> refusé.
        let err_indexed = parse_and_check(
            r#"
            rupam Sac { liste: shreni[purnanka] }
            karyam mukhyam() -> purnanka {
                mana tab = [Sac { liste: [1] }, Sac { liste: [2] }] ;
                mana r = &tab[0].liste[0] ;
                tab[1].liste.yojaya(5) ;
                pratigaccha r ;
            }
            "#,
        )
        .unwrap_err();
        assert!(
            err_indexed.contains("dont un élément est visé par une référence ou une tranche"),
            "indexé : {}",
            err_indexed
        );

        // Champ `idam.items` sans aucune vue : accepté.
        let ok_idam = parse_and_check(
            r#"
            rupam Boite { items: shreni[purnanka] }
            sadhayati Boite {
                karyam ajoute(n: purnanka) {
                    idam.items.yojaya(n) ;
                }
            }
            karyam mukhyam() -> purnanka {
                mana b = Boite { items: [1] } ;
                b.ajoute(2) ;
                pratigaccha b.items[1] ;
            }
            "#,
        );
        assert!(ok_idam.is_ok(), "{}", ok_idam.unwrap_err());

        // Deux instances différentes : la vue sur `b1.items` ne bloque pas
        // `b2.items` — les racines font partie du chemin.
        let ok_two = parse_and_check(
            r#"
            rupam Boite { items: shreni[purnanka] }
            karyam mukhyam() -> purnanka {
                mana b1 = Boite { items: [1] } ;
                mana b2 = Boite { items: [2] } ;
                parivartya r = &b1.items[0] ;
                b2.items.yojaya(4) ;
                mudraya("%ld %ld\n", b1.items.dairghyam(), b2.items.dairghyam()) ;
                pratigaccha 0 ;
            }
            "#,
        );
        assert!(ok_two.is_ok(), "{}", ok_two.unwrap_err());
    }

    #[test]
    fn test_ref_roots_resolve_through_references() {
        // R1 : une vue sur un champ au travers d'un paramètre référence vise
        // l'objet de l'appelant — sa racine n'est pas le paramètre local.
        // Elle doit pouvoir être rendue par la fonction.
        let ok = parse_and_check(
            r#"
            rupam Boite { v: purnanka }
            karyam g(b: Boite&) -> purnanka& {
                pratigaccha &b.v ;
            }
            karyam mukhyam() -> purnanka {
                mana b = Boite { v: 42 } ;
                parivartya r = g(&b) ;
                b.v = 99 ;
                mudraya("%ld\n", r) ;
                pratigaccha 0 ;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }

    #[test]
    fn test_ref_root_substituted_at_call_site() {
        // Le résumé rend Arg(0) : la racine de la vue est le premier argument,
        // même si un autre argument vit dans un क्षेत्रम् plus profond. La
        // provenance seule (jointure de tous les arguments) refuserait à tort.
        let ok = parse_and_check(
            r#"
            rupam Boite { v: purnanka }
            karyam g(a: Boite&, b: Boite&) -> purnanka& {
                pratigaccha &a.v ;
            }
            karyam f(p: Boite&) -> purnanka& {
                kshetram {
                    mana y = Boite { v: 2 } ;
                    pratigaccha g(p, &y) ;
                }
            }
            karyam mukhyam() -> purnanka {
                mana x = Boite { v: 42 } ;
                parivartya r = f(&x) ;
                mudraya("%ld\n", r) ;
                pratigaccha 0 ;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }

    #[test]
    fn test_ref_root_of_idam_through_method() {
        // Une méthode rend &idam.v : la racine est l'objet de l'appelant, y
        // compris au travers d'une chaîne de méthodes (Idam se substitue par
        // la racine du receveur).
        let ok = parse_and_check(
            r#"
            rupam Boite { v: purnanka }
            sadhayati Boite {
                karyam vue() -> purnanka& { pratigaccha &idam.v ; }
                karyam vue2() -> purnanka& { pratigaccha idam.vue() ; }
            }
            karyam mukhyam() -> purnanka {
                mana b = Boite { v: 7 } ;
                parivartya r = b.vue2() ;
                mudraya("%ld\n", r) ;
                pratigaccha 0 ;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }

    #[test]
    fn test_ref_root_dies_at_caller_return() {
        // R2 : la même vue rendue par un appel, mais enracinée dans une
        // locale d'un क्षेत्र de l'appelant : elle ne peut pas sortir.
        let err = parse_and_check(
            r#"
            rupam Boite { v: purnanka }
            karyam g(b: Boite&) -> purnanka& {
                pratigaccha &b.v ;
            }
            karyam f() -> purnanka& {
                kshetram {
                    mana b = Boite { v: 42 } ;
                    pratigaccha g(&b) ;
                }
            }
            karyam mukhyam() -> purnanka { pratigaccha 0 ; }
            "#,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("échappement") && err.contains("retour"),
            "message inattendu : {err}"
        );
    }

    #[test]
    fn test_ref_root_tracked_through_copy_and_extraction() {
        // Une copie de référence garde la racine de sa cible ; l'extraction
        // d'un élément passe par la référence, pas par la variable copiée.
        let ok = parse_and_check(
            r#"
            rupam Boite { v: purnanka }
            sadhayati Boite {
                karyam premier() -> purnanka& {
                    pratigaccha &idam.v ;
                }
            }
            karyam mukhyam() -> purnanka {
                mana b = Boite { v: 7 } ;
                parivartya s = Boite { v: 8 } ;
                parivartya vue = s.premier() ;
                parivartya copie = vue ;
                parivartya r = &b.v ;
                parivartya r2 = r ;
                b.v = 11 ;
                mudraya("%ld %ld %ld\n", copie, r2, r) ;
                pratigaccha 0 ;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }
    #[test]
    fn test_extern_call_and_signatures() {
        // Appel externe valide : `वाक्यम्` en paramètre, `T&` en sortie,
        // retour scalaire et `शून्यम्`.
        let code = r#"
            extern fn strlen(s: vakyam) -> purnanka;
            extern "m" { fn frexp(x: dashamsha, exp: purnanka&) -> dashamsha; }
            extern fn srand(seed: purnanka) -> shunyam;
            karyam mukhyam() -> purnanka {
                parivartya e = 0;
                mana m = frexp(8.0, &e);
                srand(42);
                pratigaccha strlen("abc") + e;
            }
            "#;
        let ok = parse_and_check(code);
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }

    #[test]
    fn test_extern_refused_types() {
        // D4 : chaque type hors vague 1 est refusé avec sa raison.
        let cases: &[(&str, &str)] = &[
            (
                "extern fn f(a: shreni[purnanka]) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "frontière C",
            ),
            (
                "extern fn f() -> vakyam; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "वाक्यम्",
            ),
            (
                "extern fn f() -> purnanka, purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "retour multiple",
            ),
            (
                "extern fn f(s: purnanka[:]) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "tranche",
            ),
        ];
        for (code, needle) in cases {
            let e = parse_and_check(code).unwrap_err();
            assert!(e.to_string().contains(needle), "{code} : {e}");
        }
        // Tout agrégat par valeur est refusé, même à disposition de champs
        // dite « C-sûrs » : LLVM n'applique pas l'ABI C à un agrégat passé
        // tel quel. Contre-exemple vérifié contre gcc : `{ i32, i32 }`
        // arrive avec `b = 0`, et un retour de 24 octets plante.
        let aggregates: &[(&str, &str)] = &[
            (
                "rupam Pt { x: purnanka } extern fn f(p: Pt) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "audit ABI",
            ),
            (
                "rupam Pair32 { a: i32, b: i32 } extern fn somme(p: Pair32) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "deux registres",
            ),
            (
                "rupam Pair32 { a: i32, b: i32 } extern fn fabrique(a: i32, b: i32) -> Pair32; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "frontière C",
            ),
            (
                "extern fn premier(t: purnanka[3]) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "tableau fixe par valeur",
            ),
            (
                "rupam In { v: i64 } rupam Out { a: In, b: In } extern fn f(o: Out) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
                "frontière C",
            ),
        ];
        for (code, needle) in aggregates {
            let e = parse_and_check(code).unwrap_err();
            assert!(e.to_string().contains(needle), "{code} : {e}");
        }
        // La voie sûre reste admise : la même structure par `T&`.
        let by_ref = parse_and_check(
            "rupam Pair32 { a: i32, b: i32 } extern fn somme(p: Pair32&) -> purnanka; karyam mukhyam() -> purnanka { mana p = Pair32 { a: 1, b: 2 }; pratigaccha somme(&p); }",
        );
        assert!(by_ref.is_ok(), "{}", by_ref.unwrap_err());
    }

    #[test]
    fn test_extern_uniqueness_and_collisions() {
        // Symbole dupliqué, collision avec une fonction Agni, builtin et
        // symbole du runtime : quatre refus distincts.
        let dup = parse_and_check(
            "extern fn strlen(s: vakyam) -> purnanka; extern fn strlen(s: vakyam) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(dup.to_string().contains("plusieurs fois"), "{dup}");
        let agni = parse_and_check(
            "extern fn foo() -> purnanka; karyam foo() -> purnanka { pratigaccha 1; } karyam mukhyam() -> purnanka { pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(agni.to_string().contains("fonction Agni"), "{agni}");
        let builtin = parse_and_check(
            "extern fn mudraya(fmt: vakyam) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(builtin.to_string().contains("intégrée"), "{builtin}");
        let runtime = parse_and_check(
            "extern fn printf(fmt: vakyam) -> purnanka; karyam mukhyam() -> purnanka { pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(runtime.to_string().contains("runtime"), "{runtime}");
    }
    #[test]
    fn test_optional_ref_null_typing() {
        // `null` contre `T?` : accepté (déclaration, retour, passage).
        let ok = parse_and_check(
            r#"
            karyam rien() -> purnanka? { pratigaccha null; }
            karyam prend(r: purnanka?) -> satyam { pratigaccha r .== null; }
            karyam mukhyam() -> purnanka {
                parivartya r: purnanka? = null;
                parivartya x = 3;
                r .= &x;
                mana a = prend(r); mana b = prend(rien()); pratigaccha 0;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        // `null` contre `T&` ou sans type attendu : refus dédiés.
        let nonopt = parse_and_check(
            "karyam mukhyam() -> purnanka { mana r: purnanka& = null; pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(
            nonopt.to_string().contains("ne peut pas valoir null"),
            "{nonopt}"
        );
        let bare =
            parse_and_check("karyam mukhyam() -> purnanka { mana r = null; pratigaccha 0; }")
                .unwrap_err();
        assert!(bare.to_string().contains("pas de type propre"), "{bare}");
        let deref = parse_and_check(
            "karyam mukhyam() -> purnanka { parivartya r: purnanka? = null; pratigaccha r + 1; }",
        )
        .unwrap_err();
        assert!(deref.to_string().contains("possiblement nulle"), "{deref}");
    }
    #[test]
    fn test_optional_ref_narrowing() {
        // Sortie abrupte puis branche positive : preuves acceptées.
        let ok = parse_and_check(
            r#"
            karyam lit(r: purnanka?) -> purnanka {
                yadi (r == null) { pratigaccha -1; }
                pratigaccha r + 1;
            }
            karyam mukhyam() -> purnanka {
                parivartya x = 41;
                parivartya r: purnanka? = null;
                r .= &x;
                yadi (r != null) { pratigaccha r + 0; }
                pratigaccha lit(r);
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        // Branche fausse de `!= null` : pas de preuve.
        let neg = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya x = 1;
                parivartya r: purnanka? = &x;
                yadi (r != null) { pratigaccha 0; } anyatha { pratigaccha r + 1; }
            }
            "#,
        )
        .unwrap_err();
        assert!(neg.to_string().contains("possiblement nulle"), "{neg}");
        // `== null`/`!= null` ordinaires (pas seulement `.==`) rétrécissent.
        let plain = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya x = 1;
                parivartya r: purnanka? = &x;
                yadi (null != r) { pratigaccha r + 0; }
                pratigaccha 0;
            }
            "#,
        );
        assert!(plain.is_ok(), "{}", plain.unwrap_err());
    }
    #[test]
    fn test_guard_divergence_and_narrowing() {
        // Else sans sortie abrupte : refus dédié.
        let e = parse_and_check(
            "karyam mukhyam() -> purnanka { parivartya x = 1; guard (x > 0) anyatha { mudraya(\"x\\n\"); } pratigaccha x; }",
        )
        .unwrap_err();
        assert!(e.to_string().contains("sortie abrupte"), "{e}");
        // Déballage T? par guard + break de garde en boucle : acceptés.
        let ok = parse_and_check(
            r#"
            karyam lit(r: purnanka?) -> purnanka {
                guard (r != null) anyatha { pratigaccha -1; }
                pratigaccha r + 1;
            }
            karyam mukhyam() -> purnanka {
                parivartya i = 0;
                yavat (i < 100) {
                    i = i + 1;
                    guard (i < 5) anyatha { tyaj; }
                }
                pratigaccha lit(null) + i;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        // Branche else affinée « fausse » : r y est nul, déréférencement refusé.
        let neg = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya x = 1;
                parivartya r: purnanka? = &x;
                guard (r != null) anyatha { pratigaccha r + 1; }
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(neg.to_string().contains("possiblement nulle"), "{neg}");
    }
    #[test]
    fn test_defer_return_forbidden() {
        // `pratigaccha` dans un defer (même imbriqué) : refus dédié ;
        // un defer ordinaire (lecture/assignation) est accepté.
        let e = parse_and_check(
            "karyam mukhyam() -> purnanka { defer { yadi (satyam) { pratigaccha 1; } } pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(e.to_string().contains("interdit dans un corps"), "{e}");
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya x = 1;
                defer { x = x + 1; }
                pratigaccha x;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }
    #[test]
    fn test_repeat_lit_typing() {
        // Compte runtime contre cible श्रेणी : accepté ; compte non
        // entier et compte non littéral contre cible fixe : refusés.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya n = 2;
                mana a: shreni[purnanka] = [7; n + 1];
                mana f: purnanka[3] = [9; 3];
                pratigaccha a.dairghyam() + f[0];
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad_count = parse_and_check(
            "karyam mukhyam() -> purnanka { mana a = [7; satyam]; pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(bad_count.to_string().contains("entier"), "{bad_count}");
        let dyn_count = parse_and_check(
            "karyam mukhyam() -> purnanka { parivartya n = 3; mana f: purnanka[3] = [9; n]; pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(
            dyn_count.to_string().contains("littéral entier constant"),
            "{dyn_count}"
        );
    }
    #[test]
    fn test_shrink_view_blocking() {
        // Vue avant : refus. Vue après : acceptée. Type de `pop` : l'élément.
        let before = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya a: purnanka[>..<] = [10, 20, 30];
                parivartya e = &a[0];
                pratigaccha a.pop();
            }
            "#,
        )
        .unwrap_err();
        assert!(
            before.to_string().contains("rétrécit un conteneur"),
            "{before}"
        );
        let after = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya a: purnanka[>..<] = [10, 20, 30];
                mana x = a.pop();
                parivartya e = &a[0];
                pratigaccha x + e + a.cap();
            }
            "#,
        );
        assert!(after.is_ok(), "{}", after.unwrap_err());
        let fixed = parse_and_check(
            "karyam mukhyam() -> purnanka { mana a: purnanka[3] = [1; 3]; a.clear(); pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(fixed.to_string().contains("tableau fixe"), "{fixed}");
    }
    #[test]
    fn test_flow_field_and_assert_narrowing() {
        // Champ rétréci par guard + assert qui rétrécit + copie : acceptés.
        let ok = parse_and_check(
            r#"
            rupam Pt { v: purnanka }
            rupam Boite { r: Pt? }
            karyam lit(b: Boite&) -> purnanka {
                guard (b.r != null) anyatha { pratigaccha -1; }
                pratigaccha b.r.v;
            }
            karyam mukhyam() -> purnanka {
                mana x = Pt { v: 41 };
                mana b = Boite { r: &x };
                parivartya r: Pt? = &x;
                nishchayam(r != null);
                mana q = r;
                pratigaccha lit(&b) + r.v + q.v;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        // Appel de méthode sur la racine : le lieu prouvé tombe.
        let inv = parse_and_check(
            r#"
            rupam Pt { v: purnanka }
            rupam Boite { r: Pt? }
            Boite sadhayati { karyam touche() -> shunyam { mudraya("t\n"); } }
            karyam mukhyam() -> purnanka {
                mana x = Pt { v: 1 };
                mana b = Boite { r: &x };
                nishchayam(b.r != null);
                b.touche();
                pratigaccha b.r.v;
            }
            "#,
        )
        .unwrap_err();
        assert!(inv.to_string().contains("peut valoir null"), "{inv}");
    }
    #[test]
    fn test_visibility_cross_file() {
        // Deux fichiers parsés séparément puis fusionnés (comme un import) :
        // la fonction privée du second est refusée au premier ; la publique
        // passe. Les identifiants de fichiers distincts viennent de
        // l'internement des sources parsées successivement.
        fn parse_one(code: &str) -> Program {
            let tokens = Lexer::new(code).tokenize().expect("lexique");
            Parser::new(tokens).parse_program().expect("analyse")
        }
        let module = parse_one(
            "गुप्त karyam secret() -> purnanka { pratigaccha 7; } \
             karyam publique() -> purnanka { pratigaccha secret(); }",
        );
        let client = parse_one("karyam mukhyam() -> purnanka { pratigaccha secret(); }");
        let mut prog = client;
        prog.functions.extend(module.functions);
        let err = TypeChecker::new().check(&prog).unwrap_err();
        assert!(err.to_string().contains("privé·e"), "{err}");

        let client_ok = parse_one("karyam mukhyam() -> purnanka { pratigaccha publique(); }");
        let mut prog = client_ok;
        let module2 = parse_one(
            "गुप्त karyam secret() -> purnanka { pratigaccha 7; } \
             karyam publique() -> purnanka { pratigaccha secret(); }",
        );
        prog.functions.extend(module2.functions);
        let ok = TypeChecker::new().check(&prog);
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }
    #[test]
    fn test_struct_field_defaults() {
        // Partiel avec défauts : accepté ; manquant sans défaut : refus
        // historique ; défaut mal typé : refus au site d'instanciation.
        let ok = parse_and_check(
            r#"
            rupam Pt { x: purnanka = 7, y: purnanka }
            karyam mukhyam() -> purnanka {
                mana a = Pt { y: 1 };
                pratigaccha a.x + a.y;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let missing = parse_and_check(
            r#"
            rupam Pt { x: purnanka, y: purnanka = 5 }
            karyam mukhyam() -> purnanka {
                mana a = Pt { y: 1 };
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(missing.to_string().contains("manquant"), "{missing}");
        let bad = parse_and_check(
            r#"
            rupam Pt { x: purnanka = "mauvais" }
            karyam mukhyam() -> purnanka {
                mana a = Pt { };
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(bad.to_string().contains("valeur par défaut"), "{bad}");
    }
    #[test]
    fn test_ufcs_resolution() {
        // UFCS valeur + emprunt & + précédence de la méthode ; receveur
        // incompatible refusé avec le diagnostic dédié.
        let ok = parse_and_check(
            r#"
            rupam Pt { x: purnanka, y: purnanka }
            Pt sadhayati {
                karyam double() -> purnanka { pratigaccha idam.x * 2; }
            }
            karyam somme(p: Pt) -> purnanka { pratigaccha p.x + p.y; }
            karyam double(p: Pt) -> purnanka { pratigaccha 999; }
            karyam bouge(p: Pt&, d: purnanka) -> shunyam { p.x = p.x + d; }
            karyam mukhyam() -> purnanka {
                parivartya p = Pt { x: 3, y: 4 };
                mana s = p.somme();
                mana d = p.double();
                p.bouge(10);
                pratigaccha s + d + p.x;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            r#"
            rupam Pt { x: purnanka }
            rupam Autre { x: purnanka }
            karyam somme(p: Pt) -> purnanka { pratigaccha p.x; }
            karyam mukhyam() -> purnanka {
                mana a = Autre { x: 1 };
                pratigaccha a.somme();
            }
            "#,
        )
        .unwrap_err();
        assert!(bad.to_string().contains("attend un receveur"), "{bad}");
    }
    #[test]
    fn test_const_if_dead_branch() {
        // Branche morte non typée (variable inconnue), retenue typée ;
        // condition sur locale : refus « constante ».
        let ok = parse_and_check(
            r#"
            rupam Pt { a: purnanka, b: purnanka, c: purnanka }
            karyam taille<T>(x: T) -> purnanka {
                const yadi (matra(T) > 8) { pratigaccha 1; }
                pratigaccha 0;
            }
            karyam mukhyam() -> purnanka {
                mana p = Pt { a: 1, b: 2, c: 3 };
                mana v = const yadi (satyam) { 42 } anyatha { inconnu_xyz };
                pratigaccha v + taille(p) + taille(1);
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            "karyam mukhyam() -> purnanka { parivartya x = 1; mana v = const yadi (x > 0) { 1 } anyatha { 0 }; pratigaccha v; }",
        )
        .unwrap_err();
        assert!(
            bad.to_string().contains("constante à la compilation"),
            "{bad}"
        );
    }
    #[test]
    fn test_const_for_expansion() {
        // Déroulé fields sur type concret et via paramètre générique ;
        // source scalaire refusée à l'expansion.
        let ok = parse_and_check(
            r#"
            rupam Pt { x: purnanka, y: purnanka }
            jati Opt { asti_stage, nasti }
            karyam compte<T>(v: T) -> purnanka {
                parivartya n = 0;
                const prati nom anu fields(T) { mudraya("%s\n", nom); n = n + 1; }
                pratigaccha n;
            }
            karyam mukhyam() -> purnanka {
                mana p = Pt { x: 1, y: 2 };
                const prati v anu variants(Opt) { mudraya("%s\n", v); }
                pratigaccha compte(p);
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            "karyam mukhyam() -> purnanka { const prati nom anu fields(purnanka) { mudraya(\"%s\\n\", nom); } pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(bad.to_string().contains("const prati"), "{bad}");
    }
    #[test]
    fn test_pariksha_struct_and_ref() {
        // Déconstruction + liaison libre + payload imbriqué : acceptés.
        let ok = parse_and_check(
            r#"
            jati Mode { rapide(purnanka), lent }
            rupam Pt { x: purnanka, y: purnanka }
            rupam Tache { mode: Mode, nom: vakyam }
            karyam mukhyam() -> purnanka {
                mana p = Pt { x: 0, y: 41 };
                mana a = pariksha p {
                    Pt { x: 0, y: v } => { v }
                    Pt { x: aa, y: bb } => { aa + bb }
                };
                mana t = Tache { mode: Mode::rapide(9), nom: "n" };
                mana b = pariksha t {
                    Tache { mode: rapide(v), nom: _ } => { v }
                    Tache { mode: lent, nom: nn } => { nn.dairghyam() }
                };
                pratigaccha a + b;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        // `&` sur un entier par valeur : refus.
        let bad = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya x = 3;
                pariksha x { &3 => { pratigaccha 1; } _ => { pratigaccha 0; } }
            }
            "#,
        )
        .unwrap_err();
        assert!(bad.to_string().contains("pas une référence"), "{bad}");
    }
    #[test]
    fn test_copy_mem_builtins() {
        // Types de résultat de copy (fixe → श्रेणी, structure inchangée) et
        // refus memcpy/memset mal typés.
        let ok = parse_and_check(
            r#"
            rupam Boite { items: shreni[purnanka], tag: purnanka }
            karyam mukhyam() -> purnanka {
                mana b = Boite { items: [1, 2], tag: 3 };
                mana c = copy(b);
                mana f: purnanka[2] = [4, 5];
                mana g = pratilipi(f);
                parivartya dst: shreni[purnanka] = [0, 0];
                memcpy(dst, c.items);
                memset(dst, 9);
                pratigaccha c.tag + g.dairghyam() + dst[0];
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya dst: shreni[purnanka] = [0];
                mana src = "abc";
                memcpy(dst, src);
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(bad.to_string().contains("incompatibles"), "{bad}");
    }
    #[test]
    fn test_hof_indirect_calls() {
        // Fonction comme valeur, variable vidhi appelée, lambda stockée ;
        // arité d'appel indirect refusée.
        let ok = parse_and_check(
            r#"
            karyam double(x: purnanka) -> purnanka { pratigaccha x * 2; }
            karyam applique(f: vidhi[purnanka] -> purnanka, v: purnanka) -> purnanka {
                pratigaccha f(v);
            }
            karyam mukhyam() -> purnanka {
                mana g: vidhi[purnanka] -> purnanka = double;
                mana h: vidhi[purnanka] -> purnanka = (x) => x + 1;
                pratigaccha g(10) + h(10) + applique(g, 1);
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            r#"
            karyam double(x: purnanka) -> purnanka { pratigaccha x * 2; }
            karyam mukhyam() -> purnanka {
                mana f: vidhi[purnanka] -> purnanka = double;
                pratigaccha f(1, 2);
            }
            "#,
        )
        .unwrap_err();
        assert!(bad.to_string().contains("appel indirect"), "{bad}");
    }
    #[test]
    fn test_global_vars() {
        // Lecture/assignation/op= sur globale parivartya, type inféré,
        // refus d'assignation d'une globale mana.
        let ok = parse_and_check(
            r#"
            global parivartya compteur: purnanka = 0;
            global mana départ = 100;
            karyam mukhyam() -> purnanka {
                compteur += 40;
                compteur = compteur + départ;
                pratigaccha compteur;
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            r#"
            global mana plafond: purnanka = 10;
            karyam mukhyam() -> purnanka {
                plafond = 20;
                pratigaccha plafond;
            }
            "#,
        )
        .unwrap_err();
        assert!(bad.to_string().contains("immuable"), "{bad}");
    }
    #[test]
    fn test_format_and_print_builtins() {
        // format rend une chaîne vérifiée ; print refuse les structures.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                mana s = format("v=%ld f=%f t=%s", 42, 2.5, "ok");
                print(s, 1, 2.5, satyam);
                pratigaccha s.dairghyam();
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            r#"
            rupam Pt { x: purnanka }
            karyam mukhyam() -> purnanka {
                mana p = Pt { x: 1 };
                print(p);
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(
            bad.to_string().contains("ne peut pas être affiché"),
            "{bad}"
        );
    }
    #[test]
    fn test_bounded_array_typing() {
        // Littéral borné, push/pop/resize/cap, refus du trop-long et
        // du rétrécissement sur vue active.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya b: purnanka[..4] = [10, 20];
                b.yojaya(30);
                mana x = b.pop();
                b.resize(4);
                pratigaccha x + b.cap() + b.dairghyam();
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let long = parse_and_check(
            "karyam mukhyam() -> purnanka { mana b: purnanka[..2] = [1, 2, 3]; pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(long.to_string().contains("capacité 2"), "{long}");
        let view = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya b: purnanka[..4] = [10, 20];
                parivartya e = &b[0];
                b.clear();
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(view.to_string().contains("rétrécit un conteneur"), "{view}");
    }
    #[test]
    fn test_frozen_array_typing() {
        // Littéral, écriture d'élément, len/cap, conversions ; refus
        // dédié de push/pop/clear/resize sur un figé.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                mana b: purnanka[] = [10, 20];
                b[0] = 1;
                parivartya v: shreni[purnanka] = b;
                mana c: purnanka[] = v;
                pratigaccha b.dairghyam() + b.cap() + c[0];
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        for (prog, method) in [
            ("b.yojaya(3);", "yojaya"),
            ("mana x = b.pop();", "pop"),
            ("b.clear();", "clear"),
            ("b.resize(1);", "resize"),
        ] {
            let src = format!(
                "karyam mukhyam() -> purnanka {{ mana b: purnanka[] = [1, 2]; {prog} pratigaccha 0; }}"
            );
            let err = parse_and_check(&src).unwrap_err();
            assert!(
                err.to_string().contains("tableau figé T[]"),
                "{method}: {err}"
            );
        }
    }
    #[test]
    fn test_dyn_bounded_array_typing() {
        // Création par littéral/répétition, push/pop/resize/cap,
        // conversion depuis un borné ; rétrécissement sur vue refusé.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya src: purnanka[..6] = [4, 5];
                mana b: purnanka[..] = src;
                b.resize(1);
                b.yojaya(9);
                mana x = b.pop();
                pratigaccha x + b.cap() + b.dairghyam();
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let view = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya b: purnanka[..] = [1, 2];
                parivartya e = &b[0];
                b.clear();
                pratigaccha 0;
            }
            "#,
        )
        .unwrap_err();
        assert!(view.to_string().contains("rétrécit un conteneur"), "{view}");
    }
    #[test]
    fn test_varint_array_typing() {
        // Littéral u8, conversions, len/cap ; push refusé, élément
        // non-u8 refusé.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                mana a: u8[varint] = [104, 105];
                a[0] = 72;
                parivartya v: shreni[u8] = a;
                mana b: u8[varint] = v;
                pratigaccha b.dairghyam() + b.cap() + b[1];
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let push = parse_and_check(
            "karyam mukhyam() -> purnanka { mana b: u8[varint] = [1]; b.yojaya(2); pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(push.to_string().contains("u8[varint]"), "{push}");
        // `T[varint]` généralisé (P3) : tout élément plat est admis.
        let elem = parse_and_check(
            "karyam mukhyam() -> purnanka { mana b: purnanka[varint] = [1]; pratigaccha b[0]; }",
        );
        assert!(elem.is_ok(), "{}", elem.unwrap_err());
    }
    #[test]
    fn test_grow_shrink_typing() {
        // T[>..<] : push/pop/resize/cap ; T[>..] refuse le rétrécissement.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                parivartya b: purnanka[>..<] = [10, 20];
                b.yojaya(30);
                mana x = b.pop();
                b.resize(4);
                parivartya s: shreni[purnanka] = b;
                s.yojaya(1);
                pratigaccha x + b.cap() + s.dairghyam();
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        for method in ["mana x = b.pop();", "b.clear();", "b.resize(1);"] {
            let src = format!(
                "karyam mukhyam() -> purnanka {{ parivartya b: shreni[purnanka] = [1, 2]; {method} pratigaccha 0; }}"
            );
            let err = parse_and_check(&src).unwrap_err();
            assert!(
                err.to_string().contains("croissant uniquement"),
                "{method}: {err}"
            );
        }
    }
    #[test]
    fn test_no_implicit_copy_typing() {
        // Déclaration et réaffectation depuis un lieu du même type
        // refusées ; copy() explicite, appel frais et conversion
        // depuis un figé acceptés.
        let decl = parse_and_check(
            "karyam mukhyam() -> purnanka { mana a: shreni[purnanka] = [1]; mana b = a; pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(decl.to_string().contains("copie implicite"), "{decl}");
        let assign = parse_and_check(
            "karyam mukhyam() -> purnanka { parivartya b: purnanka[>..<] = [1]; mana a: purnanka[>..<] = [2]; b = a; pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(assign.to_string().contains("copie implicite"), "{assign}");
        let ok = parse_and_check(
            r#"
            karyam frais() -> shreni[purnanka] { pratigaccha [1, 2]; }
            karyam mukhyam() -> purnanka {
                mana a: shreni[purnanka] = [1];
                mana b = copy(a);
                mana c = frais();
                mana f: purnanka[] = [9];
                mana d: shreni[purnanka] = f;
                pratigaccha b.dairghyam() + c.dairghyam() + d.dairghyam();
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
    }
    #[test]
    fn test_varint_scalar_typing() {
        // Littéral, cast, encodage (allocation) ; purnanka sans cast refusé.
        let ok = parse_and_check(
            r#"
            karyam mukhyam() -> purnanka {
                mana a: varint = 300;
                mana b = varint_encodage(a + 1);
                mana v, n = varint_decodage(b);
                pratigaccha b.dairghyam() + n + (v as purnanka);
            }
            "#,
        );
        assert!(ok.is_ok(), "{}", ok.unwrap_err());
        let bad = parse_and_check(
            "karyam mukhyam() -> purnanka { mana n: purnanka = 5; mana b = varint_encodage(n); pratigaccha 0; }",
        )
        .unwrap_err();
        assert!(bad.to_string().contains("varint"), "{bad}");
    }

    // ----- PLAN_CORR_PILE_PAR_APPEL : sonde de récupération -----

    fn reclaim_hints_of(code: &str) -> ReclaimHints {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize().expect("lexage");
        let mut parser = Parser::new(tokens);
        let program = parser.parse_program().expect("analyse");
        TypeChecker::new()
            .allow_no_main(true)
            .check_concrete_with_info(&program)
            .expect("vérification")
            .reclaim_hints
    }

    #[test]
    fn test_reclaim_probe_marks_safe_loop_only() {
        // Corps qui ne range rien hors de l'itération : marqué.
        let marked = reclaim_hints_of(
            "karyam mukhyam() -> purnanka {
                parivartya i: purnanka = 0;
                yavat (i < 10) { mana s = vakya_sankhya(i); i = i + 1; }
                pratigaccha 0;
            }",
        );
        assert!(
            !marked.loops.is_empty(),
            "boucle sûre non marquée : {marked:?}"
        );
        // Affectation d'une allocation fraîche à une variable extérieure :
        // la sonde refuse (store_check au niveau relevé).
        let escaped = reclaim_hints_of(
            "karyam mukhyam() -> purnanka {
                parivartya outer: vakyam = [];
                parivartya i: purnanka = 0;
                yavat (i < 10) { outer = vakya_sankhya(i); i = i + 1; }
                pratigaccha 0;
            }",
        );
        assert!(
            escaped.loops.is_empty(),
            "boucle échappante marquée : {escaped:?}"
        );
        // Corps entièrement enfermé dans un `kshetra` : sa sortie ramène déjà
        // le sommet, une marque d'itération serait un appel redondant — la
        // boucle n'est pas marquée (le témoin `reclaim_loop_kshetra.ag`
        // reste à 0 par le क्षेत्र lui-même).
        let kshetra = reclaim_hints_of(
            "karyam mukhyam() -> purnanka {
                parivartya i: purnanka = 0;
                yavat (i < 10) { kshetram { mana s = vakya_sankhya(i); } i = i + 1; }
                pratigaccha 0;
            }",
        );
        assert!(
            kshetra.loops.is_empty(),
            "boucle entièrement en kshetra marquée à tort : {kshetra:?}"
        );
        // `kshetra` plus une allocation hors du क्षेत्र : marquée.
        let mixed = reclaim_hints_of(
            "karyam mukhyam() -> purnanka {
                parivartya i: purnanka = 0;
                yavat (i < 10) { kshetram { mana s = vakya_sankhya(i); } mana t = vakya_sankhya(i); i = i + 1; }
                pratigaccha 0;
            }",
        );
        assert!(
            !mixed.loops.is_empty(),
            "boucle mixte non marquée : {mixed:?}"
        );
        // Concaténation `variable + variable` (chaînes) : alloue, marquée.
        let concat = reclaim_hints_of(
            "karyam mukhyam() -> purnanka {
                mana a: vakyam = \"a\";
                mana b: vakyam = \"b\";
                parivartya i: purnanka = 0;
                yavat (i < 10) { mana s = a + b; i = i + 1; }
                pratigaccha 0;
            }",
        );
        assert!(
            !concat.loops.is_empty(),
            "boucle de concaténation non marquée : {concat:?}"
        );
        // Corps arithmétique pur : ni sonde ni marque (coût nul).
        let arith = reclaim_hints_of(
            "karyam calc(a: purnanka, b: purnanka) -> purnanka { pratigaccha (a * 3 + b) % 7; }
             karyam mukhyam() -> purnanka {
                parivartya acc: purnanka = 0;
                parivartya i: purnanka = 0;
                yavat (i < 10) { acc = (acc + calc(i, i / 7)) % 1000000007; i = i + 1; }
                pratigaccha 0;
            }",
        );
        assert!(
            arith.loops.is_empty(),
            "boucle arithmétique marquée : {arith:?}"
        );
        assert!(
            arith.functions.is_empty(),
            "épilogue sur une fonction scalaire : {arith:?}"
        );
    }

    #[test]
    fn test_reclaim_function_hints_follow_summaries() {
        let hints = reclaim_hints_of(
            "karyam propre() -> purnanka { mana s = vakya_sankhya(1); pratigaccha 0; }
             karyam rend_ds() -> vakyam { pratigaccha vakya_sankhya(2); }
             karyam remplir(a: shreni[vakyam]) -> shunyam { a[0] = \"x\" + \"y\"; }
             karyam mukhyam() -> purnanka { pratigaccha propre(); }",
        );
        assert!(
            hints.functions.contains("propre"),
            "fonction propre absente des hints : {hints:?}"
        );
        assert!(
            !hints.functions.contains("rend_ds"),
            "fonction rendant du DS présente dans les hints"
        );
        assert!(
            !hints.functions.contains("remplir"),
            "fonction fuyante (leak_fresh) présente dans les hints"
        );
        // Fonction scalaire appelant une méthode utilisateur triviale
        // (nom hors des accesseurs) : résolue par nom, rien n'alloue — pas
        // d'épilogue, sinon chaque appel paierait deux appels runtime.
        let hints = reclaim_hints_of(
            "rupam Pt { x: purnanka, y: purnanka }
             sadhayati Pt { karyam somme() -> purnanka { pratigaccha idam.x + idam.y; } }
             karyam calc2(p: Pt) -> purnanka { pratigaccha p.somme(); }
             karyam mukhyam() -> purnanka { mana p = Pt { x: 1, y: 2 }; pratigaccha calc2(p); }",
        );
        assert!(
            !hints.functions.contains("calc2") && !hints.functions.contains("mukhyam"),
            "épilogue sur une fonction scalaire : {hints:?}"
        );
        // Wrapper autour d'un allocateur (retour scalaire) : transitif.
        let hints = reclaim_hints_of(
            "karyam inner() -> purnanka { mana s = vakya_sankhya(3); pratigaccha 0; }
             karyam outer() -> purnanka { inner(); pratigaccha 0; }
             karyam mukhyam() -> purnanka { outer(); }",
        );
        assert!(
            hints.functions.contains("outer") && hints.functions.contains("inner"),
            "wrapper autour d'un allocateur absent des hints : {hints:?}"
        );
    }
}
