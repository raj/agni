use crate::token::{Token, TokenKind};

pub struct Lexer<'a> {
    chars: Vec<(usize, char)>,
    pos: usize,
    line: usize,
    col: usize,
    _source: &'a str,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        let chars: Vec<(usize, char)> = source.char_indices().collect();
        Self {
            chars,
            pos: 0,
            line: 1,
            col: 1,
            _source: source,
        }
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

    fn skip_whitespace_and_comments(&mut self) {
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
                // Commentaire multi-ligne
                self.advance(); // consume '/'
                self.advance(); // consume '*'
                while let Some(ch) = self.advance() {
                    if ch == '*' && self.peek_char() == Some('/') {
                        self.advance();
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace_and_comments();

            let token_line = self.line;
            let token_col = self.col;

            let c = match self.peek_char() {
                Some(ch) => ch,
                None => {
                    tokens.push(Token {
                        kind: TokenKind::Eof,
                        line: token_line,
                        col: token_col,
                    });
                    break;
                }
            };

            // Nombres (ASCII ou Devanāgarī : ० १ २ ३ ४ ५ ६ ७ ८ ९)
            if c.is_ascii_digit() || is_devanagari_digit(c) {
                let kind = self.read_number()?;
                tokens.push(Token {
                    kind,
                    line: token_line,
                    col: token_col,
                });
                continue;
            }

            // Chaînes de caractères
            if c == '"' {
                let s = self.read_string()?;
                tokens.push(Token {
                    kind: TokenKind::StringLit(s),
                    line: token_line,
                    col: token_col,
                });
                continue;
            }

            // Identifiants ou Mots-clés (Devanāgarī ou Latin)
            if is_ident_start(c) {
                let ident = self.read_ident();
                let kind = match_keyword_or_ident(&ident);
                tokens.push(Token {
                    kind,
                    line: token_line,
                    col: token_col,
                });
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
                        return Err(format!(
                            "Caractère inattendu '!' à {}:{}",
                            token_line, token_col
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
                '_' => TokenKind::Underscore,
                '.' => TokenKind::Dot,
                ';' | '।' | '॥' => TokenKind::Semicolon, // Supporte le danda sanskrit
                _ => {
                    return Err(format!(
                        "Caractère non reconnu '{}' à {}:{}",
                        c, token_line, token_col
                    ));
                }
            };

            tokens.push(Token {
                kind,
                line: token_line,
                col: token_col,
            });
        }

        Ok(tokens)
    }

    fn read_number(&mut self) -> Result<TokenKind, String> {
        let mut s = String::new();
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() || is_devanagari_digit(c) {
                s.push(c);
                self.advance();
            } else {
                break;
            }
        }

        // Vérifie s'il y a un point décimal suivi de chiffres
        let mut is_float = false;
        if self.peek_char() == Some('.') {
            if let Some(next_c) = self.peek_next_char() {
                if next_c.is_ascii_digit() || is_devanagari_digit(next_c) {
                    is_float = true;
                    s.push('.');
                    self.advance(); // consume '.'
                    while let Some(c) = self.peek_char() {
                        if c.is_ascii_digit() || is_devanagari_digit(c) {
                            s.push(c);
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
            }
        }

        // Notation exponentielle optionnelle (e.g. 1e5, 3.14e-2)
        if is_float && (self.peek_char() == Some('e') || self.peek_char() == Some('E')) {
            s.push(self.advance().unwrap());
            if self.peek_char() == Some('+') || self.peek_char() == Some('-') {
                s.push(self.advance().unwrap());
            }
            while let Some(c) = self.peek_char() {
                if c.is_ascii_digit() || is_devanagari_digit(c) {
                    s.push(c);
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if is_float {
            let val = parse_sanskrit_float(&s)?;
            Ok(TokenKind::FloatLit(val))
        } else {
            let val = parse_sanskrit_number(&s)?;
            Ok(TokenKind::IntLit(val))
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
                self.advance();
                match self.advance() {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('r') => s.push('\r'),
                    Some('\\') => s.push('\\'),
                    Some('"') => s.push('"'),
                    Some('0') => s.push('\0'),
                    Some(other) => s.push(other),
                    None => return Err(format!("Échappement non terminé à {}:{}", start_line, start_col)),
                }
            } else {
                s.push(c);
                self.advance();
            }
        }

        Err(format!("Chaîne de caractères non fermée débutant à {}:{}", start_line, start_col))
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

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || ('\u{0900}'..='\u{097F}').contains(&c)
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric()
        || c == '_'
        || ('\u{0900}'..='\u{097F}').contains(&c)
        || ('\u{A8E0}'..='\u{A8FF}').contains(&c) // Devanagari Extended
}

fn parse_sanskrit_number(s: &str) -> Result<i64, String> {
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
    normalized
        .parse::<i64>()
        .map_err(|e| format!("Erreur de conversion de nombre '{}': {}", s, e))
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
        "क्षेत्रम्" | "क्षेत्र" | "kshetram" | "kshetra" => TokenKind::Kshetram,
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

        // Mots-clés de contrôle & instructions
        "मान" | "mana" => TokenKind::Mana,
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
