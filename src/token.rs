#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Mots-clés en sanskrit (Devanāgarī et Latin)
    Karyam,     // कार्यम् / karyam (fonction)
    Mukhyam,    // मुख्यम् / mukhyam (main)
    Purnanka,   // पूर्णाङ्कः / purnanka (entier i64)
    Dashamsha,  // दशांशः / dashamsha (flottant double f64)
    Vakya,      // वाक्यम् / vakyam (chaîne de caractères)
    Shunyam,    // शून्यम् / shunyam (void)
    Mana,       // मान / mana (déclaration de variable)
    Yadi,       // यदि / yadi (if)
    Tarhi,      // तर्हि / tarhi (then)
    Anyatha,    // अन्यथा / anyatha (else)
    Yavat,      // यावत् / yavat (while)
    Pratigaccha,// प्रतिगच्छ / pratigaccha (return)
    Mudraya,    // मुद्रय / mudraya (print / printf)
    Satyam,     // सत्यम् / satyam (true)
    Mithya,     // मिथ्या / mithya (false)

    // OOP & Modèle Hybride (Point 2)
    Rupam,      // रूपम् / rupam (struct)
    Dharma,     // धर्म / धर्मः / dharma / dharmah (trait)
    Sadhayati,  // साधयति / sadhayati (impl)
    Idam,       // इदम् / idam (self / this)

    // Identifiants & Littéraux
    Ident(String),
    IntLit(i64),
    FloatLit(f64),
    StringLit(String),

    // Opérateurs
    Plus,       // +
    Minus,      // -
    Star,       // *
    Slash,      // /
    Percent,    // %
    Equal,      // =
    EqualEqual, // ==
    BangEqual,  // !=
    Less,       // <
    LessEqual,  // <=
    Greater,    // >
    GreaterEqual,// >=

    // Ponctuation
    LParen,     // (
    RParen,     // )
    LBrace,     // {
    RBrace,     // }
    Comma,      // ,
    Colon,      // : (pour le typage explicite)
    Dot,        // . (accès champs et méthodes)
    Semicolon,  // ; ou ॥ (danda sanskrit)
    Arrow,      // ->

    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
}
