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
    Shl,          // << (décalage à gauche)
    Shr,          // >> (décalage à droite)
    As,           // as (conversion explicite, vérifiée en mode debug)
    AsBang,       // as! (conversion explicite, jamais vérifiée)

    // Ponctuation
    LParen,    // (
    RParen,    // )
    LBrace,    // {
    RBrace,    // }
    LBracket,  // [
    RBracket,  // ]
    Comma,     // ,
    Colon,     // : (pour le typage explicite)
    Dot,       // . (accès champs et méthodes)
    Semicolon, // ; ou ॥ (danda sanskrit)
    Arrow,     // ->

    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
}
