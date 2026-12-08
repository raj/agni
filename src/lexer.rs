use crate::diag::{Diag, FileId, Span, intern_source};
use crate::token::{Token, TokenKind};

pub struct Lexer<'a> {
    chars: Vec<(usize, char)>,
    pos: usize,
    line: usize,
    col: usize,
    _source: &'a str,
    /// Fichier enregistré pour les diagnostics ([`crate::diag`]).
    file: FileId,
}

impl<'a> Lexer<'a> {
    /// Lexe un source sans nom (entrées en mémoire, tests).
    pub fn new(source: &'a str) -> Self {
        Self::named("<source>", source)
    }

    /// Lexe le `source` d'un fichier, enregistré sous `name` pour les
    /// diagnostics.
    pub fn named(name: &str, source: &'a str) -> Self {
        let chars: Vec<(usize, char)> = source.char_indices().collect();
        Self {
            chars,
            pos: 0,
            line: 1,
            col: 1,
            _source: source,
            file: intern_source(name, source),
        }
    }

    /// Erreur portant sur la portion allant de `start` (en octets) à la
    /// position courante.
    fn at(&self, start: usize, message: String) -> Diag {
        Diag::error(message).with_span(
            Span {
                file: self.file,
                start,
                end: self.byte_pos(),
            },
            "",
        )
    }

    /// Décalage en octets du prochain caractère.
    fn byte_pos(&self) -> usize {
        self.chars
            .get(self.pos)
            .map_or_else(|| self._source.len(), |&(b, _)| b)
    }

    /// Ajoute un jeton lu depuis `start` (en octets) jusqu'à la position courante.
    fn push(
        &self,
        tokens: &mut Vec<Token>,
        kind: TokenKind,
        line: usize,
        col: usize,
        start: usize,
    ) {
        tokens.push(Token {
            kind,
            line,
            col,
            span: Span {
                file: self.file,
                start,
                end: self.byte_pos(),
            },
        });
    }

    fn peek_char(&self) -> Option<char> {
        self.chars.get(self.pos).map(|&(_, c)| c)
    }

    fn peek_next_char(&self) -> Option<char> {
        self.chars.get(self.pos + 1).map(|&(_, c)| c)
    }

    fn advance(&mut self) -> Option<char> {
        if let Some(&(_, c)) = self.chars.get(self.pos) {
            self.pos += 1;
            if c == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
            Some(c)
        } else {
            None
        }
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), String> {
        while let Some(c) = self.peek_char() {
            if c.is_whitespace() {
                self.advance();
            } else if c == '/' && self.peek_next_char() == Some('/') {
                // Commentaire sur une ligne
                while let Some(ch) = self.peek_char() {
                    self.advance();
                    if ch == '\n' {
                        break;
                    }
                }
            } else if c == '/' && self.peek_next_char() == Some('*') {
                // Commentaire multi-ligne : un '/*' non fermé est une erreur
                // (sinon tout le reste du fichier disparaîtrait silencieusement).
                let start_line = self.line;
                let start_col = self.col;
                self.advance(); // consume '/'
                self.advance(); // consume '*'
                let mut closed = false;
                while let Some(ch) = self.advance() {
                    if ch == '*' && self.peek_char() == Some('/') {
                        self.advance();
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return Err(format!(
                        "Commentaire multi-ligne '/*' non fermé débutant à {}:{}",
                        start_line, start_col
                    ));
                }
            } else {
                break;
            }
        }
        Ok(())
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, Diag> {
        let mut tokens = Vec::new();

        loop {
            let comment_start = self.byte_pos();
            self.skip_whitespace_and_comments()
                .map_err(|e| self.at(comment_start, e))?;

            let token_line = self.line;
            let token_col = self.col;
            let token_start = self.byte_pos();

            let c = match self.peek_char() {
                Some(ch) => ch,
                None => {
                    self.push(
                        &mut tokens,
                        TokenKind::Eof,
                        token_line,
                        token_col,
                        token_start,
                    );
                    break;
                }
            };

            // Nombres (ASCII ou Devanāgarī : ० १ २ ३ ४ ५ ६ ७ ८ ९)
            if c.is_ascii_digit() || is_devanagari_digit(c) {
                let kind = self
                    .read_number(token_line, token_col)
                    .map_err(|e| self.at(token_start, e))?;
                self.push(&mut tokens, kind, token_line, token_col, token_start);
                continue;
            }

            // Chaînes de caractères
            if c == '"' {
                let s = self.read_string().map_err(|e| self.at(token_start, e))?;
                self.push(
                    &mut tokens,
                    TokenKind::StringLit(s),
                    token_line,
                    token_col,
                    token_start,
                );
                continue;
            }

            // Identifiants ou Mots-clés (Devanāgarī ou Latin)
            if is_ident_start(c) {
                let ident = self.read_ident();
                // '_' isolé est le joker des bras de परीक्ष (pariksha) ;
                // '_x', 'a_b' restent des identifiants ordinaires.
                let mut kind = if ident == "_" {
                    TokenKind::Underscore
                } else {
                    match_keyword_or_ident(&ident)
                };
                // `as!` : conversion jamais vérifiée (le `!` fait partie du jeton).
                if kind == TokenKind::As && self.peek_char() == Some('!') {
                    self.advance();
                    kind = TokenKind::AsBang;
                }
                self.push(&mut tokens, kind, token_line, token_col, token_start);
                continue;
            }

            // Symboles & Ponctuation
            self.advance();
            let kind = match c {
                '+' => TokenKind::Plus,
                '-' => {
                    if self.peek_char() == Some('>') {
                        self.advance();
                        TokenKind::Arrow
                    } else {
                        TokenKind::Minus
                    }
                }
                '*' => TokenKind::Star,
                '/' => TokenKind::Slash,
                '%' => TokenKind::Percent,
                '=' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::EqualEqual
                    } else if self.peek_char() == Some('>') {
                        self.advance();
                        TokenKind::FatArrow
                    } else {
                        TokenKind::Equal
                    }
                }
                '!' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::BangEqual
                    } else {
                        return Err(self.at(
                            token_start,
                            format!("Caractère inattendu '!' à {}:{}", token_line, token_col),
                        ));
                    }
                }
                '<' => {
                    if self.peek_char() == Some('<') {
                        self.advance();
                        TokenKind::Shl
                    } else if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::LessEqual
                    } else {
                        TokenKind::Less
                    }
                }
                '>' => {
                    if self.peek_char() == Some('>') {
                        self.advance();
                        TokenKind::Shr
                    } else if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::GreaterEqual
                    } else {
                        TokenKind::Greater
                    }
                }
                '(' => TokenKind::LParen,
                ')' => TokenKind::RParen,
                '{' => TokenKind::LBrace,
                '}' => TokenKind::RBrace,
                '[' => TokenKind::LBracket,
                ']' => TokenKind::RBracket,
                ',' => TokenKind::Comma,
                ':' => {
                    if self.peek_char() == Some(':') {
                        self.advance();
                        TokenKind::DoubleColon
                    } else {
                        TokenKind::Colon
                    }
                }
                '|' => {
                    if self.peek_char() == Some('|') {
                        self.advance();
                        TokenKind::LogicalOr
                    } else {
                        TokenKind::BitOr
                    }
                }
                '&' => {
                    if self.peek_char() == Some('&') {
                        self.advance();
                        TokenKind::LogicalAnd
                    } else {
                        TokenKind::BitAnd
                    }
                }
                '^' => TokenKind::BitXor,
                '~' => TokenKind::BitNot,
                '.' => TokenKind::Dot,
                // Le danda '।' (U+0964) et le double danda '॥' (U+0965)
                // terminent une instruction comme ';' (exclus des identifiants).
                ';' | '।' | '॥' => TokenKind::Semicolon,
                _ => {
                    return Err(self.at(
                        token_start,
                        format!(
                            "Caractère non reconnu '{}' à {}:{}",
                            c, token_line, token_col
                        ),
                    ));
                }
            };

            self.push(&mut tokens, kind, token_line, token_col, token_start);
        }

        Ok(tokens)
    }

    /// Consomme une suite de chiffres (ASCII ou Devanāgarī) ; renvoie leur nombre.
    fn read_digits(&mut self, s: &mut String) -> usize {
        let mut n = 0;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() || is_devanagari_digit(c) {
                s.push(c);
                self.advance();
                n += 1;
            } else {
                break;
            }
        }
        n
    }

    fn read_number(&mut self, line: usize, col: usize) -> Result<TokenKind, String> {
        let mut s = String::new();
        self.read_digits(&mut s);

        // Vérifie s'il y a un point décimal suivi de chiffres
        let mut is_float = false;
        if self.peek_char() == Some('.')
            && let Some(next_c) = self.peek_next_char()
            && (next_c.is_ascii_digit() || is_devanagari_digit(next_c))
        {
            is_float = true;
            s.push('.');
            self.advance(); // consume '.'
            self.read_digits(&mut s);
        }

        // Notation exponentielle optionnelle (ex. 1e5, 3.14e-2, 2E+3) : un
        // exposant fait du littéral un दशांशः (flottant), avec ou sans point.
        if self.peek_char() == Some('e') || self.peek_char() == Some('E') {
            is_float = true;
            s.push(self.advance().unwrap());
            if self.peek_char() == Some('+') || self.peek_char() == Some('-') {
                s.push(self.advance().unwrap());
            }
            if self.read_digits(&mut s) == 0 {
                return Err(format!(
                    "Littéral numérique invalide '{}' à {}:{} : exposant sans chiffres",
                    s, line, col
                ));
            }
        }

        if is_float {
            let val = parse_sanskrit_float(&s)?;
            // Texte en chiffres ASCII : le codegen émet la constante `f32`
            // directement depuis lui, sans double arrondi.
            let text: String = s.chars().map(to_ascii_digit).collect();
            Ok(TokenKind::FloatLit { value: val, text })
        } else {
            let magnitude =
                parse_sanskrit_number(&s).map_err(|e| format!("{} à {}:{}", e, line, col))?;
            if magnitude <= i64::MAX as u64 {
                Ok(TokenKind::IntLit(magnitude as i64))
            } else if magnitude == i64::MIN.unsigned_abs() {
                // 9223372036854775808 (= 2^63) vaut i64.MIN précédé d'un moins
                // unaire : le parser tranche entre les deux lectures.
                Ok(TokenKind::IntLitMinMagnitude)
            } else {
                // Jusqu'à u64::MAX : constante u64.
                Ok(TokenKind::IntLitU64(magnitude))
            }
        }
    }

    fn read_string(&mut self) -> Result<String, String> {
        self.advance(); // consume opening '"'
        let mut s = String::new();
        let start_line = self.line;
        let start_col = self.col;

        while let Some(c) = self.peek_char() {
            if c == '"' {
                self.advance();
                return Ok(s);
            } else if c == '\\' {
                let esc_line = self.line;
                let esc_col = self.col;
                self.advance();
                match self.advance() {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('r') => s.push('\r'),
                    Some('\\') => s.push('\\'),
                    Some('"') => s.push('"'),
                    Some('0') => s.push('\0'),
                    Some(other) => {
                        return Err(format!(
                            "Séquence d'échappement inconnue '\\{}' à {}:{} (acceptées : \\n \\t \\r \\\\ \\\" \\0)",
                            other, esc_line, esc_col
                        ));
                    }
                    None => {
                        return Err(format!(
                            "Échappement non terminé à {}:{}",
                            start_line, start_col
                        ));
                    }
                }
            } else {
                s.push(c);
                self.advance();
            }
        }

        Err(format!(
            "Chaîne de caractères non fermée débutant à {}:{}",
            start_line, start_col
        ))
    }

    fn read_ident(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek_char() {
            if is_ident_continue(c) {
                s.push(c);
                self.advance();
            } else {
                break;
            }
        }
        s
    }
}

fn is_devanagari_digit(c: char) -> bool {
    ('\u{0966}'..='\u{096F}').contains(&c)
}

/// Chiffre devanāgarī (`०`…`९`) remplacé par son équivalent ASCII.
fn to_ascii_digit(c: char) -> char {
    if is_devanagari_digit(c) {
        (b'0' + (c as u32 - 0x0966) as u8) as char
    } else {
        c
    }
}

/// Danda '।' (U+0964) et double danda '॥' (U+0965) : ponctuation (fin
/// d'instruction), jamais partie d'un identifiant bien qu'ils soient dans
/// le bloc Devanāgarī.
fn is_danda(c: char) -> bool {
    c == '\u{0964}' || c == '\u{0965}'
}

fn is_ident_start(c: char) -> bool {
    !is_danda(c) && (c.is_alphabetic() || c == '_' || ('\u{0900}'..='\u{097F}').contains(&c))
}

fn is_ident_continue(c: char) -> bool {
    !is_danda(c)
        && (c.is_alphanumeric()
            || c == '_'
            || ('\u{0900}'..='\u{097F}').contains(&c)
            || ('\u{A8E0}'..='\u{A8FF}').contains(&c)) // Devanagari Extended
}

/// Magnitude (non signée) d'un littéral entier ; le contrôle des bornes i64
/// (dont le cas spécial de i64::MIN) est fait par l'appelant.
fn parse_sanskrit_number(s: &str) -> Result<u64, String> {
    let mut normalized = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            normalized.push(c);
        } else if is_devanagari_digit(c) {
            let offset = (c as u32) - 0x0966;
            let ascii_digit = (b'0' + offset as u8) as char;
            normalized.push(ascii_digit);
        } else {
            return Err(format!("Chiffre invalide : {}", c));
        }
    }
    normalized.parse::<u64>().map_err(|_| {
        format!(
            "Littéral entier '{}' hors limites (maximum 18446744073709551615)",
            s
        )
    })
}

fn parse_sanskrit_float(s: &str) -> Result<f64, String> {
    let mut normalized = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-' {
            normalized.push(c);
        } else if is_devanagari_digit(c) {
            let offset = (c as u32) - 0x0966;
            let ascii_digit = (b'0' + offset as u8) as char;
            normalized.push(ascii_digit);
        } else {
            return Err(format!("Chiffre flottant invalide : {}", c));
        }
    }
    normalized
        .parse::<f64>()
        .map_err(|e| format!("Erreur de conversion de nombre flottant '{}': {}", s, e))
}

fn match_keyword_or_ident(ident: &str) -> TokenKind {
    match ident {
        // Fonctions
        "कार्यम्" | "karyam" => TokenKind::Karyam,
        "मुख्यम्" | "mukhyam" => TokenKind::Mukhyam,

        // Types
        "पूर्णाङ्कः" | "purnanka" => TokenKind::Purnanka,
        "दशांशः" | "dashamsha" | "dashamshah" => TokenKind::Dashamsha,
        "वाक्यम्" | "vakyam" => TokenKind::Vakya,
        "शून्यम्" | "shunyam" | "void" => TokenKind::Shunyam,

        // Mots-clés OOP & Hybride (Point 2)
        "रूपम्" | "rupam" => TokenKind::Rupam,
        "धर्म" | "धर्मः" | "dharma" | "dharmah" => TokenKind::Dharma,
        "साधयति" | "sadhayati" => TokenKind::Sadhayati,
        "इदम्" | "idam" => TokenKind::Idam,

        // Types algébriques & Filtrage par motif (Phase 2)
        "जाति" | "jati" => TokenKind::Jati,
        "परीक्ष" | "परीक्षाम्" | "pariksha" => TokenKind::Pariksha,

        // Gestion mémoire & Scopes (Phase 3 - Goose Data Stacks)
        "क्षेत्रम्" | "क्षेत्र" | "kshetram" | "kshetra" => {
            TokenKind::Kshetram
        }
        "श्रेणी" | "shreni" => TokenKind::Shreni,

        // Concurrence Structurée & Canaux (Phase 4)
        "असमकालिक" | "asamakalika" | "async" => TokenKind::Asamakalika,
        "प्रतीक्षस्व" | "pratikshasva" | "await" => TokenKind::Pratikshasva,
        "नाडी" | "nadi" => TokenKind::Nadi,
        "प्रेषय" | "preshaya" => TokenKind::Preshaya,
        "स्वीकुरु" | "svikuru" => TokenKind::Svikuru,
        "समर्पण" | "samarpana" => TokenKind::Samarpana,

        // Modules & Imports (Phase 1 & 6)
        "आयात" | "आयातम्" | "aayaata" | "import" => TokenKind::Ayaata,
        "as" => TokenKind::As,

        // Mots-clés de contrôle & instructions
        "मान" | "mana" => TokenKind::Mana,
        "परिवर्त्य" | "parivartya" => TokenKind::Parivartya,
        "यदि" | "yadi" => TokenKind::Yadi,
        "तर्हि" | "tarhi" => TokenKind::Tarhi,
        "अन्यथा" | "anyatha" => TokenKind::Anyatha,
        "यावत्" | "yavat" => TokenKind::Yavat,
        "प्रतिगच्छ" | "pratigaccha" => TokenKind::Pratigaccha,
        "मुद्रय" | "mudraya" => TokenKind::Mudraya,
        "त्यज" | "tyaj" | "break" => TokenKind::Tyaj,
        "पुनः" | "punah" | "continue" => TokenKind::Punah,

        // Booléens
        "सत्यम्" | "satyam" => TokenKind::Satyam,
        "मिथ्या" | "mithya" => TokenKind::Mithya,

        _ => TokenKind::Ident(ident.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        Lexer::new(src)
            .tokenize()
            .unwrap_or_else(|e| panic!("échec du lexer sur {:?} : {}", src, e))
            .into_iter()
            .map(|t| t.kind)
            .collect()
    }

    fn lex_err(src: &str) -> String {
        match Lexer::new(src).tokenize() {
            Ok(toks) => panic!("erreur attendue pour {:?}, obtenu {:?}", src, toks),
            Err(e) => e.to_string(),
        }
    }

    /// Littéral flottant lexé : valeur et texte du source (chiffres ASCII).
    fn fl(value: f64, text: &str) -> TokenKind {
        TokenKind::FloatLit {
            value,
            text: text.to_string(),
        }
    }

    fn ident(s: &str) -> TokenKind {
        TokenKind::Ident(s.to_string())
    }

    // --- 1. Danda ---

    #[test]
    fn test_danda_terminates_statement() {
        assert_eq!(
            kinds("मान क = १० ॥"),
            vec![
                TokenKind::Mana,
                ident("क"),
                TokenKind::Equal,
                TokenKind::IntLit(10),
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
        // Collé à un identifiant ou à une parenthèse, le danda reste un séparateur.
        assert_eq!(
            kinds("मुद्रय(\"%ld\\n\", क)॥"),
            vec![
                TokenKind::Mudraya,
                TokenKind::LParen,
                TokenKind::StringLit("%ld\n".to_string()),
                TokenKind::Comma,
                ident("क"),
                TokenKind::RParen,
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
        assert_eq!(
            kinds("क॥"),
            vec![ident("क"), TokenKind::Semicolon, TokenKind::Eof]
        );
        assert_eq!(
            kinds("क।ख"),
            vec![ident("क"), TokenKind::Semicolon, ident("ख"), TokenKind::Eof]
        );
    }

    // --- 2. Joker '_' ---

    #[test]
    fn test_lone_underscore_is_wildcard_token() {
        assert_eq!(kinds("_"), vec![TokenKind::Underscore, TokenKind::Eof]);
        assert_eq!(
            kinds("_ => x"),
            vec![
                TokenKind::Underscore,
                TokenKind::FatArrow,
                ident("x"),
                TokenKind::Eof
            ]
        );
        assert_eq!(kinds("_x"), vec![ident("_x"), TokenKind::Eof]);
        assert_eq!(kinds("a_b"), vec![ident("a_b"), TokenKind::Eof]);
        assert_eq!(kinds("__"), vec![ident("__"), TokenKind::Eof]);
        assert_eq!(kinds("मूल_कालः"), vec![ident("मूल_कालः"), TokenKind::Eof]);
    }

    // --- 3. Exposants ---

    #[test]
    fn test_exponent_without_dot_is_float() {
        assert_eq!(kinds("1e5"), vec![fl(1e5, "1e5"), TokenKind::Eof]);
        assert_eq!(kinds("2E-3"), vec![fl(2e-3, "2E-3"), TokenKind::Eof]);
        assert_eq!(kinds("1.5e+2"), vec![fl(150.0, "1.5e+2"), TokenKind::Eof]);
        // Le texte du littéral est en chiffres ASCII, quelle que soit
        // l'écriture du source.
        assert_eq!(kinds("१e३"), vec![fl(1000.0, "1e3"), TokenKind::Eof]);
        assert_eq!(kinds("3.25"), vec![fl(3.25, "3.25"), TokenKind::Eof]);
        // Un point non suivi d'un chiffre n'est pas une partie décimale.
        assert_eq!(
            kinds("3.x"),
            vec![
                TokenKind::IntLit(3),
                TokenKind::Dot,
                ident("x"),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn test_exponent_without_digits_is_error() {
        for src in ["1.0e", "1e+", "1e", "2E-", "1ex"] {
            let e = lex_err(src);
            assert!(
                e.contains("exposant sans chiffres") && e.contains("1:1"),
                "{} -> {}",
                src,
                e
            );
        }
        // Colonnes comptées en caractères Unicode : 'मान' = म + ा + न (3).
        let e = lex_err("मान x = 1e+ ;");
        assert!(e.contains("1:9"), "position attendue 1:9 : {}", e);
    }

    // --- 4. Commentaires et échappements ---

    #[test]
    fn test_unclosed_block_comment_is_error() {
        let e = lex_err("मान क = १ ;\n  /* jamais fermé\n मान ख = २ ;");
        assert!(e.contains("non fermé") && e.contains("2:3"), "{}", e);
        // Un commentaire fermé reste ignoré.
        assert_eq!(kinds("/* ok */ x /**/"), vec![ident("x"), TokenKind::Eof]);
        assert_eq!(kinds("x /* a * / b */"), vec![ident("x"), TokenKind::Eof]);
    }

    #[test]
    fn test_unknown_escape_is_error() {
        let e = lex_err("\"a\\x\"");
        assert!(
            e.contains("échappement inconnue") && e.contains("'\\x'") && e.contains("1:3"),
            "{}",
            e
        );
        assert_eq!(
            kinds(r#""\n\t\r\\\"\0""#),
            vec![
                TokenKind::StringLit("\n\t\r\\\"\0".to_string()),
                TokenKind::Eof
            ]
        );
    }

    // --- 5. Bornes des entiers ---

    #[test]
    fn test_integer_literal_bounds() {
        assert_eq!(
            kinds("9223372036854775807"),
            vec![TokenKind::IntLit(i64::MAX), TokenKind::Eof]
        );
        assert_eq!(
            kinds("9223372036854775808"),
            vec![TokenKind::IntLitMinMagnitude, TokenKind::Eof]
        );
        // Au-delà de 2^63 et jusqu'à u64::MAX : constante u64.
        assert_eq!(
            kinds("9223372036854775809"),
            vec![TokenKind::IntLitU64(9223372036854775809), TokenKind::Eof]
        );
        assert_eq!(
            kinds("18446744073709551615"),
            vec![TokenKind::IntLitU64(u64::MAX), TokenKind::Eof]
        );
        let e = lex_err("18446744073709551616");
        assert!(e.contains("hors limites") && e.contains("1:1"), "{}", e);
        let e = lex_err("99999999999999999999999");
        assert!(e.contains("hors limites"), "{}", e);
    }

    // --- Mots-clés de types (nadi) ---

    #[test]
    fn test_nadi_keyword() {
        assert_eq!(
            kinds("नाडी nadi"),
            vec![TokenKind::Nadi, TokenKind::Nadi, TokenKind::Eof]
        );
    }

    #[test]
    fn test_parivartya_keyword_in_both_scripts() {
        for src in ["parivartya x = 1 ;", "परिवर्त्य x = 1 ;"] {
            assert_eq!(kinds(src)[0], TokenKind::Parivartya, "{src}");
        }
        // Pas de préfixe : un identifiant plus long reste un identifiant.
        assert_eq!(
            kinds("parivartyam")[0],
            TokenKind::Ident("parivartyam".to_string())
        );
    }
}
