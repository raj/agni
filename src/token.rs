use crate::diag::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Mots-clés en sanskrit (Devanāgarī et Latin)
    Karyam,      // कार्यम् / karyam (fonction)
    Mukhyam,     // मुख्यम् / mukhyam (main)
    Purnanka,    // पूर्णाङ्कः / purnanka (entier i64)
    Dashamsha,   // दशांशः / dashamsha (flottant double f64)
    Vakya,       // वाक्यम् / vakyam (chaîne de caractères)
    Shunyam,     // शून्यम् / shunyam (void)
    Mana,        // मान / mana (déclaration de variable immuable)
    Parivartya,  // परिवर्त्य / parivartya (déclaration de variable réassignable)
    Yadi,        // यदि / yadi (if)
    Tarhi,       // तर्हि / tarhi (then)
    Anyatha,     // अन्यथा / anyatha (else)
    Yavat,       // यावत् / yavat (while)
    Prati,       // प्रति / prati (for)
    Anu,         // अनु / anu (in)
    Pratigaccha, // प्रतिगच्छ / pratigaccha (return)
    Mudraya,     // मुद्रय / mudraya (print / printf)
    Tyaj,        // त्यज / tyaj / break (quitter la boucle यावत्)
    Punah,       // पुनः / punah / continue (itération suivante)
    Satyam,      // सत्यम् / satyam (true)
    Mithya,      // मिथ्या / mithya (false)

    // OOP & Modèle Hybride (Point 2)
    Rupam,     // रूपम् / rupam (struct)
    Dharma,    // धर्म / धर्मः / dharma / dharmah (trait)
    Sadhayati, // साधयति / sadhayati (impl)
    Idam,      // इदम् / idam (self / this)

    // Types algébriques & Filtrage par motif (Phase 2)
    Jati,     // जाति / jati (enum / variant)
    Pariksha, // परीक्ष / परीक्षाम् / pariksha (match)

    // Gestion mémoire & Scopes (Phase 3 - Goose Data Stacks)
    Kshetram, // क्षेत्रम् / क्षेत्र / kshetram / kshetra (scope mémoire & concurrence)
    Shreni,   // श्रेणी / shreni (tableau)

    // Concurrence Structurée & Canaux (Phase 4)
    Asamakalika,  // असमकालिक / asamakalika (async / coroutine)
    Pratikshasva, // प्रतीक्षस्व / pratikshasva (await)
    Nadi,         // नाडी / nadi (channel)
    Preshaya,     // प्रेषय / preshaya (send)
    Svikuru,      // स्वीकुरु / svikuru (receive)
    Samarpana,    // समर्पण / samarpana (yield)

    // Modules & Imports (Phase 1 & 6)
    Ayaata, // आयात / आयातम् / aayaata (import)

    // FFI (P2 vague 1) : déclarations de fonctions C externes
    Bahyam, // बाह्यम् / bahyam / extern (déclaration externe)

    // Garde (P2 vague 3) : guard cond else { ... }
    Guard, // रक्षा / raksha / guard

    // Nettoyage différé (P2 vague 4) : defer { ... }
    Defer, // स्थगितम् / sthagitam / defer

    // Fonctions d'ordre supérieur (P2 vague 6)
    Vidhi, // विधिः / vidhi (type fonction)

    // Globales par thread (P2 vague 7)
    Global, // वैश्विकम् / vaishvikam / global

    // Visibilité (P2 vague 5)
    Gupta,   // गुप्त / gupta (privé)
    Prakata, // प्रकट / prakata / pub (public)

    // Références optionnelles (P2 vague 2)
    Question, // ? (suffixe de type optionnel T?)
    Null,     // null / रिक्तम् (littéral de référence optionnelle nulle)

    // Espaces de noms (Étape 6)
    Namespace, // नामस्थानम् / namespace (en-tête de fichier)

    // Constantes, alias de types, assertions, tailles (Étape 5 - gains rapides lot 2)
    Nityam,      // नित्यम् / nityam (constante globale)
    Prakara,     // प्रकार / prakara (alias de type)
    Nishchayam,  // निश्चयम् / nishchayam (assert)
    Matra,       // मात्रा / matra (sizeof)
    Visthapanam, // विस्थापनम् / visthapanam (offsetof)

    // Identifiants & Littéraux
    Ident(String),
    IntLit(i64),
    /// Le littéral 9223372036854775808 (= |i64::MIN|) : valide uniquement
    /// comme opérande d'un moins unaire (-9223372036854775808) ; seul, il
    /// est rejeté par le parser (hors limites).
    IntLitMinMagnitude,
    /// Littéral entier au-dessus de 2^63 et jusqu'à `u64::MAX` : constante `u64`.
    IntLitU64(u64),
    /// Littéral flottant : valeur, et texte du source en chiffres ASCII, sans
    /// signe (sert à émettre la constante directement en `f32`).
    FloatLit {
        value: f64,
        text: String,
    },
    StringLit(String),

    // Opérateurs
    Plus,         // +
    Minus,        // -
    Star,         // *
    Slash,        // /
    Percent,      // %
    Equal,        // =
    EqualEqual,   // ==
    BangEqual,    // !=
    Less,         // <
    LessEqual,    // <=
    Greater,      // >
    GreaterEqual, // >=
    FatArrow,     // =>
    DoubleColon,  // ::
    Underscore,   // _ (isolé : joker des bras de परीक्ष)
    LogicalOr,    // ||
    LogicalAnd,   // &&
    BitAnd,       // & (ET bit à bit)
    BitOr,        // | (OU bit à bit)
    BitXor,       // ^ (OU exclusif bit à bit)
    BitNot,       // ~ (NON bit à bit, unaire)
    Bang,         // ! (NON logique, unaire)
    Shl,          // << (décalage à gauche)
    Shr,          // >> (décalage à droite)
    As,           // as (conversion explicite, vérifiée en mode debug)
    AsBang,       // as! (conversion explicite, jamais vérifiée)

    // Opérateurs composés et incrémentation (Étape 5)
    PlusEqual,    // +=
    MinusEqual,   // -=
    StarEqual,    // *=
    SlashEqual,   // /=
    PercentEqual, // %=
    BitAndEqual,  // &=
    BitOrEqual,   // |=
    BitXorEqual,  // ^=
    ShlEqual,     // <<=
    ShrEqual,     // >>=
    PlusPlus,     // ++
    MinusMinus,   // --

    // Ponctuation
    LParen,      // (
    RParen,      // )
    LBrace,      // {
    RBrace,      // }
    LBracket,    // [
    RBracket,    // ]
    Comma,       // ,
    Colon,       // : (pour le typage explicite)
    Dot,         // . (accès champs et méthodes)
    DotDot,      // .. (intervalle exclusif)
    DotDotEqual, // ..= (intervalle inclusif)
    DotEqual,    // .= (réaffectation de référence, étape 9)
    DotEqEq,     // .== (égalité d'identité de références)
    DotBangEq,   // .!= (inégalité d'identité)
    Semicolon,   // ; ou ॥ (danda sanskrit)
    Arrow,       // ->

    Eof,
}

/// Un jeton : sa nature, sa position ligne/colonne (1-based) et la portion
/// de source qui le produit, en octets.
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
    pub span: Span,
}

/// Description d'un jeton pour les messages d'erreur : son texte dans le
/// source, ou son nom quand il n'en a pas un unique.
impl std::fmt::Display for TokenKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenKind::Ident(s) => write!(f, "identifiant '{}'", s),
            TokenKind::IntLit(v) => write!(f, "nombre {}", v),
            TokenKind::IntLitU64(v) => write!(f, "nombre {}", v),
            TokenKind::IntLitMinMagnitude => write!(f, "nombre 9223372036854775808"),
            TokenKind::FloatLit { text, .. } => write!(f, "nombre {}", text),
            TokenKind::StringLit(s) => {
                let mut esc = String::new();
                for c in s.chars() {
                    match c {
                        '\n' => esc.push_str("\\n"),
                        '\r' => esc.push_str("\\r"),
                        '\t' => esc.push_str("\\t"),
                        '\\' => esc.push_str("\\\\"),
                        '"' => esc.push_str("\\\""),
                        c if c.is_control() => esc.push_str(&format!("\\u{{{:x}}}", c as u32)),
                        c => esc.push(c),
                    }
                }
                write!(f, "chaîne \"{}\"", esc)
            }
            TokenKind::Eof => write!(f, "fin de fichier"),
            TokenKind::Karyam => write!(f, "'कार्यम् / karyam'"),
            TokenKind::Mukhyam => write!(f, "'मुख्यम् / mukhyam'"),
            TokenKind::Bahyam => write!(f, "'बाह्यम् / bahyam / extern'"),
            TokenKind::Purnanka => write!(f, "'पूर्णाङ्कः / purnanka'"),
            TokenKind::Dashamsha => write!(f, "'दशांशः / dashamsha'"),
            TokenKind::Vakya => write!(f, "'वाक्यम् / vakyam'"),
            TokenKind::Shunyam => write!(f, "'शून्यम् / shunyam'"),
            TokenKind::Mana => write!(f, "'मान / mana'"),
            TokenKind::Parivartya => write!(f, "'परिवर्त्य / parivartya'"),
            TokenKind::Yadi => write!(f, "'यदि / yadi'"),
            TokenKind::Tarhi => write!(f, "'तर्हि / tarhi'"),
            TokenKind::Anyatha => write!(f, "'अन्यथा / anyatha'"),
            TokenKind::Yavat => write!(f, "'यावत् / yavat'"),
            TokenKind::Prati => write!(f, "'प्रति / prati'"),
            TokenKind::Anu => write!(f, "'अनु / anu'"),
            TokenKind::Pratigaccha => write!(f, "'प्रतिगच्छ / pratigaccha'"),
            TokenKind::Mudraya => write!(f, "'मुद्रय / mudraya'"),
            TokenKind::Tyaj => write!(f, "'त्यज / tyaj'"),
            TokenKind::Punah => write!(f, "'पुनः / punah'"),
            TokenKind::Satyam => write!(f, "'सत्यम् / satyam'"),
            TokenKind::Mithya => write!(f, "'मिथ्या / mithya'"),
            TokenKind::Rupam => write!(f, "'रूपम् / rupam'"),
            TokenKind::Dharma => write!(f, "'धर्म / dharma'"),
            TokenKind::Sadhayati => write!(f, "'साधयति / sadhayati'"),
            TokenKind::Idam => write!(f, "'इदम् / idam'"),
            TokenKind::Jati => write!(f, "'जाति / jati'"),
            TokenKind::Pariksha => write!(f, "'परीक्ष / pariksha'"),
            TokenKind::Kshetram => write!(f, "'क्षेत्रम् / kshetram'"),
            TokenKind::Shreni => write!(f, "'श्रेणी / shreni'"),
            TokenKind::Asamakalika => write!(f, "'असमकालिक / asamakalika'"),
            TokenKind::Pratikshasva => write!(f, "'प्रतीक्षस्व / pratikshasva'"),
            TokenKind::Nadi => write!(f, "'नाडी / nadi'"),
            TokenKind::Preshaya => write!(f, "'प्रेषय / preshaya'"),
            TokenKind::Svikuru => write!(f, "'स्वीकुरु / svikuru'"),
            TokenKind::Samarpana => write!(f, "'समर्पण / samarpana'"),
            TokenKind::Ayaata => write!(f, "'आयात / aayaata'"),
            TokenKind::Namespace => write!(f, "'नामस्थानम् / namespace'"),
            TokenKind::Nityam => write!(f, "'नित्यम् / nityam'"),
            TokenKind::Prakara => write!(f, "'प्रकार / prakara'"),
            TokenKind::Nishchayam => write!(f, "'निश्चयम् / nishchayam'"),
            TokenKind::Matra => write!(f, "'मात्रा / matra'"),
            TokenKind::Visthapanam => write!(f, "'विस्थापनम् / visthapanam'"),
            TokenKind::Plus => write!(f, "'+'"),
            TokenKind::Minus => write!(f, "'-'"),
            TokenKind::Star => write!(f, "'*'"),
            TokenKind::Slash => write!(f, "'/'"),
            TokenKind::Percent => write!(f, "'%'"),
            TokenKind::Equal => write!(f, "'='"),
            TokenKind::EqualEqual => write!(f, "'=='"),
            TokenKind::BangEqual => write!(f, "'!='"),
            TokenKind::Bang => write!(f, "'!'"),
            TokenKind::Less => write!(f, "'<'"),
            TokenKind::LessEqual => write!(f, "'<='"),
            TokenKind::Greater => write!(f, "'>'"),
            TokenKind::GreaterEqual => write!(f, "'>='"),
            TokenKind::FatArrow => write!(f, "'=>'"),
            TokenKind::DoubleColon => write!(f, "'::'"),
            TokenKind::Underscore => write!(f, "'_'"),
            TokenKind::LogicalOr => write!(f, "'||'"),
            TokenKind::LogicalAnd => write!(f, "'&&'"),
            TokenKind::BitAnd => write!(f, "'&'"),
            TokenKind::BitOr => write!(f, "'|'"),
            TokenKind::BitXor => write!(f, "'^'"),
            TokenKind::BitNot => write!(f, "'~'"),
            TokenKind::Shl => write!(f, "'<<'"),
            TokenKind::Shr => write!(f, "'>>'"),
            TokenKind::As => write!(f, "'as'"),
            TokenKind::AsBang => write!(f, "'as!'"),
            TokenKind::PlusEqual => write!(f, "'+='"),
            TokenKind::MinusEqual => write!(f, "'-='"),
            TokenKind::StarEqual => write!(f, "'*='"),
            TokenKind::SlashEqual => write!(f, "'/='"),
            TokenKind::PercentEqual => write!(f, "'%='"),
            TokenKind::BitAndEqual => write!(f, "'&='"),
            TokenKind::BitOrEqual => write!(f, "'|='"),
            TokenKind::BitXorEqual => write!(f, "'^='"),
            TokenKind::ShlEqual => write!(f, "'<<='"),
            TokenKind::ShrEqual => write!(f, "'>>='"),
            TokenKind::PlusPlus => write!(f, "'++'"),
            TokenKind::MinusMinus => write!(f, "'--'"),
            TokenKind::LParen => write!(f, "'('"),
            TokenKind::RParen => write!(f, "')'"),
            TokenKind::LBrace => write!(f, "'{{'"),
            TokenKind::RBrace => write!(f, "'}}'"),
            TokenKind::LBracket => write!(f, "'['"),
            TokenKind::RBracket => write!(f, "']'"),
            TokenKind::Comma => write!(f, "','"),
            TokenKind::Colon => write!(f, "':'"),
            TokenKind::Dot => write!(f, "'.'"),
            TokenKind::DotDot => write!(f, "'..'"),
            TokenKind::DotDotEqual => write!(f, "'..='"),
            TokenKind::DotEqual => write!(f, "'.='"),
            TokenKind::DotEqEq => write!(f, "'.=='"),
            TokenKind::DotBangEq => write!(f, "'.!='"),
            TokenKind::Semicolon => write!(f, "; / । / ॥"),
            TokenKind::Arrow => write!(f, "'->'"),
            TokenKind::Question => write!(f, "'?'"),
            TokenKind::Guard => write!(f, "'रक्षा / raksha / guard'"),
            TokenKind::Defer => write!(f, "'स्थगितम् / sthagitam / defer'"),
            TokenKind::Gupta => write!(f, "'गुप्त / gupta'"),
            TokenKind::Vidhi => write!(f, "'विधिः / vidhi'"),
            TokenKind::Global => write!(f, "'वैश्विकम् / vaishvikam / global'"),
            TokenKind::Prakata => write!(f, "'प्रकट / prakata / pub'"),
            TokenKind::Null => write!(f, "'null / रिक्तम्'"),
        }
    }
}
