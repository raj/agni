use crate::diag::{Diag, FileId, Span, intern_source};
use crate::token::{Token, TokenKind};

pub struct Lexer<'a> {
    chars: Vec<(usize, char)>,
    pos: usize,
    line: usize,
    col: usize,
    /// Dernier caractère consommé : distingue '\r\n' (une ligne) d'un
    /// '\r' isolé (une ligne quand même, mais pas deux).
    last_char: Option<char>,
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
            last_char: None,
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
            // Fins de ligne reconnues : '\n' (toujours — si elle suit
            // '\r', c'est elle qui compte, le '\r' n'ayant pas compté),
            // '\r' isolé (fichiers à fins CR, sauf suivi de '\n') et
            // séparateurs Unicode U+2028/U+2029 — sinon un fichier
            // entier serait rapporté en « ligne 1 » avec des colonnes
            // géantes.
            let new_line = match c {
                '\n' => true,
                '\r' => self.peek_char() != Some('\n'),
                '\u{2028}' | '\u{2029}' => true,
                _ => false,
            };
            if new_line {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
            self.last_char = Some(c);
            Some(c)
        } else {
            None
        }
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), (usize, String)> {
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
                let comment_start = self.byte_pos();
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
                    return Err((
                        comment_start,
                        format!(
                            "Commentaire multi-ligne '/*' non fermé débutant à {}:{}",
                            start_line, start_col
                        ),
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

        // BOM UTF-8 (U+FEFF) en tête de fichier : courant sous Windows,
        // silencieusement ignoré (comme rustc/clang) — ailleurs qu'en tête,
        // il reste un « caractère non reconnu » légitime.
        if self.peek_char() == Some('\u{FEFF}') {
            self.advance();
        }

        loop {
            self.skip_whitespace_and_comments()
                .map_err(|(pos, e)| self.at(pos, e))?;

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

            // Hexadécimal : 0xFF, 0XAA_BC
            if c == '0' && matches!(self.peek_next_char(), Some('x') | Some('X')) {
                // Span porté comme pour les nombres (sans lui, l'erreur
                // n'était pas soulignée côté LSP).
                let value = self
                    .read_hex_number(token_line, token_col)
                    .map_err(|e| self.at(token_start, e))?;
                let kind = integer_token(value);
                self.push(&mut tokens, kind, token_line, token_col, token_start);
                continue;
            }

            // Littéral caractère : 'a', '\n', '\x1B' (constante entière)
            if c == '\'' {
                let value = self
                    .read_char_literal(token_line, token_col)
                    .map_err(|e| self.at(token_start, e))?;
                self.push(
                    &mut tokens,
                    TokenKind::IntLit(i64::from(value)),
                    token_line,
                    token_col,
                    token_start,
                );
                continue;
            }

            // Nombres (ASCII ou Devanāgarī : ० १ २ ३ ४ ५ ६ ७ ८ ९), séparateurs `_`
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
                '+' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::PlusEqual
                    } else if self.peek_char() == Some('+') {
                        self.advance();
                        TokenKind::PlusPlus
                    } else {
                        TokenKind::Plus
                    }
                }
                '-' => {
                    if self.peek_char() == Some('>') {
                        self.advance();
                        TokenKind::Arrow
                    } else if self.peek_char() == Some('-') {
                        self.advance();
                        TokenKind::MinusMinus
                    } else if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::MinusEqual
                    } else {
                        TokenKind::Minus
                    }
                }
                '*' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::StarEqual
                    } else {
                        TokenKind::Star
                    }
                }
                '/' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::SlashEqual
                    } else {
                        TokenKind::Slash
                    }
                }
                '%' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::PercentEqual
                    } else {
                        TokenKind::Percent
                    }
                }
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
                        TokenKind::Bang
                    }
                }
                '<' => {
                    if self.peek_char() == Some('<') {
                        self.advance();
                        if self.peek_char() == Some('=') {
                            self.advance();
                            TokenKind::ShlEqual
                        } else {
                            TokenKind::Shl
                        }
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
                        if self.peek_char() == Some('=') {
                            self.advance();
                            TokenKind::ShrEqual
                        } else {
                            TokenKind::Shr
                        }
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
                    } else if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::BitOrEqual
                    } else {
                        TokenKind::BitOr
                    }
                }
                '&' => {
                    if self.peek_char() == Some('&') {
                        self.advance();
                        TokenKind::LogicalAnd
                    } else if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::BitAndEqual
                    } else {
                        TokenKind::BitAnd
                    }
                }
                '^' => {
                    if self.peek_char() == Some('=') {
                        self.advance();
                        TokenKind::BitXorEqual
                    } else {
                        TokenKind::BitXor
                    }
                }
                '~' => TokenKind::BitNot,
                '.' => {
                    if self.peek_char() == Some('.') {
                        self.advance();
                        if self.peek_char() == Some('=') {
                            self.advance();
                            TokenKind::DotDotEqual
                        } else {
                            TokenKind::DotDot
                        }
                    } else if self.peek_char() == Some('=') {
                        self.advance();
                        if self.peek_char() == Some('=') {
                            self.advance();
                            TokenKind::DotEqEq
                        } else {
                            TokenKind::DotEqual
                        }
                    } else if self.peek_char() == Some('!') {
                        self.advance();
                        if self.peek_char() == Some('=') {
                            self.advance();
                            TokenKind::DotBangEq
                        } else {
                            return Err(self.at(
                                token_start,
                                format!(
                                    "'.!' invalide à {}:{} (pensiez-vous à '.!=' ?)",
                                    token_line, token_col
                                ),
                            ));
                        }
                    } else {
                        TokenKind::Dot
                    }
                }
                // Le danda '।' (U+0964) et le double danda '॥' (U+0965)
                // terminent une instruction comme ';' (exclus des identifiants).
                ';' | '।' | '॥' => TokenKind::Semicolon,
                '?' => TokenKind::Question,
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
    /// Lit une suite de chiffres acceptés par `is_digit`, en les recopiant dans
    /// `s`. Un `_` est accepté seulement entre deux chiffres (`1_000`) : il n'est
    /// pas recopié. Un `_` mal placé (`1__0`, `1_`, `1_.5`) est une erreur.
    /// Rend le nombre de chiffres lus.
    fn read_digits_with(
        &mut self,
        s: &mut String,
        is_digit: fn(char) -> bool,
    ) -> Result<usize, String> {
        let mut n = 0;
        while let Some(c) = self.peek_char() {
            if is_digit(c) {
                s.push(c);
                self.advance();
                n += 1;
            } else if c == '_' && self.peek_next_char().is_some_and(is_digit) {
                // Valide seulement entre deux chiffres.
                if n == 0 {
                    return Err(self.stray_underscore());
                }
                self.advance();
            } else {
                break;
            }
        }
        if self.peek_char() == Some('_') {
            return Err(self.stray_underscore());
        }
        Ok(n)
    }

    fn stray_underscore(&self) -> String {
        format!(
            "Séparateur '_' mal placé à {}:{} : il va entre deux chiffres d'un même nombre (1_000)",
            self.line, self.col
        )
    }

    /// Chiffres décimaux, ASCII ou devanāgarī.
    fn read_digits(&mut self, s: &mut String) -> Result<usize, String> {
        self.read_digits_with(s, |c| c.is_ascii_digit() || is_devanagari_digit(c))
    }

    /// Lit `0x` et ses chiffres hexadécimaux (ASCII). Rend la valeur.
    fn read_hex_number(&mut self, line: usize, col: usize) -> Result<u64, String> {
        self.advance(); // 0
        self.advance(); // x ou X
        let mut s = String::new();
        if self.read_digits_with(&mut s, |c| c.is_ascii_hexdigit())? == 0 {
            return Err(format!(
                "Littéral hexadécimal sans chiffre à {}:{} (ex. 0xFF)",
                line, col
            ));
        }
        u64::from_str_radix(&s, 16).map_err(|_| {
            format!(
                "Littéral hexadécimal '0x{}' hors limites à {}:{} (maximum 0xFFFFFFFFFFFFFFFF)",
                s, line, col
            )
        })
    }

    /// Littéral caractère : `'a'`, `'\n'`, `'\x1B'`, `'\''`. Rend la valeur de
    /// l'octet. Un seul caractère ASCII, ou une séquence d'échappement.
    fn read_char_literal(&mut self, line: usize, col: usize) -> Result<u8, String> {
        self.advance(); // '
        let value = match self.peek_char() {
            Some('\\') => {
                self.advance();
                let bad = |what: &str| {
                    format!(
                        "Séquence d'échappement inconnue '{}' dans un littéral caractère à {}:{}",
                        what, line, col
                    )
                };
                match self.advance() {
                    Some('n') => b'\n',
                    Some('t') => b'\t',
                    Some('r') => b'\r',
                    Some('\\') => b'\\',
                    Some('\'') => b'\'',
                    Some('"') => b'"',
                    Some('0') => b'\0',
                    Some('x') => self.read_hex_byte().ok_or_else(|| bad("\\x"))?,
                    Some(other) => return Err(bad(&format!("\\{}", other))),
                    None => return Err(bad("\\")),
                }
            }
            Some('\'') => {
                return Err(format!(
                    "Littéral caractère vide à {}:{} : un caractère ASCII ou une séquence d'échappement est attendu entre les apostrophes (ex. 'a', '\\n')",
                    line, col
                ));
            }
            // Un saut de ligne brut n'est pas un caractère littéral : la
            // fin de ligne termine l'instruction (écrire `'\\n'`).
            Some('\n' | '\r') => {
                return Err(format!(
                    "Littéral caractère à {}:{} : un saut de ligne brut n'est pas admis — un seul caractère ASCII, ou une séquence d'échappement (écrire '\\n')",
                    line, col
                ));
            }
            Some(c) if c.is_ascii() && c != '\'' => {
                self.advance();
                c as u8
            }
            Some(c) => {
                return Err(format!(
                    "Littéral caractère à {}:{} : un seul caractère ASCII, ou une séquence d'échappement (trouvé '{}')",
                    line, col, c
                ));
            }
            None => {
                return Err(format!(
                    "Littéral caractère non terminé débutant à {}:{}",
                    line, col
                ));
            }
        };
        match self.peek_char() {
            Some('\'') => {
                self.advance();
            }
            // Fin du fichier : le littéral n'est jamais refermé.
            None => {
                return Err(format!(
                    "Littéral caractère non terminé débutant à {}:{}",
                    line, col
                ));
            }
            Some(_) => {
                return Err(format!(
                    "Littéral caractère à {}:{} : attendu '\'' fermant",
                    line, col
                ));
            }
        }
        Ok(value)
    }

    /// Deux chiffres hexadécimaux après un `\x`.
    fn read_hex_byte(&mut self) -> Option<u8> {
        let hi = self.peek_char()?;
        let lo = self.peek_next_char()?;
        if !hi.is_ascii_hexdigit() || !lo.is_ascii_hexdigit() {
            return None;
        }
        self.advance();
        self.advance();
        u8::from_str_radix(&format!("{}{}", hi, lo), 16).ok()
    }

    fn read_number(&mut self, line: usize, col: usize) -> Result<TokenKind, String> {
        let mut s = String::new();
        self.read_digits(&mut s)?;

        // Vérifie s'il y a un point décimal suivi de chiffres
        let mut is_float = false;
        if self.peek_char() == Some('.')
            && let Some(next_c) = self.peek_next_char()
            && (next_c.is_ascii_digit() || is_devanagari_digit(next_c))
        {
            is_float = true;
            s.push('.');
            self.advance(); // consume '.'
            self.read_digits(&mut s)?;
        }

        // Notation exponentielle optionnelle (ex. 1e5, 3.14e-2, 2E+3) : un
        // exposant fait du littéral un दशांशः (flottant), avec ou sans point.
        if self.peek_char() == Some('e') || self.peek_char() == Some('E') {
            is_float = true;
            s.push(self.advance().unwrap());
            if self.peek_char() == Some('+') || self.peek_char() == Some('-') {
                s.push(self.advance().unwrap());
            }
            if self.read_digits(&mut s)? == 0 {
                return Err(format!(
                    "Littéral numérique invalide '{}' à {}:{} : exposant sans chiffres",
                    s, line, col
                ));
            }
        }

        if is_float {
            let val = parse_sanskrit_float(&s).map_err(|e| format!("{} à {}:{}", e, line, col))?;
            // Comme un entier au-delà de `u64`, un flottant qui ne tient pas
            // dans un `double` est refusé : `1e9999` donnait `inf` en silence
            // (et la valeur divergeait du texte conservé pour l'`f32`).
            if !val.is_finite() {
                return Err(format!(
                    "Littéral flottant '{}' hors limites à {}:{} (au-delà du plus grand दशांशः ; pour l'infini, multipliez à l'exécution)",
                    s, line, col
                ));
            }
            // Texte en chiffres ASCII : le codegen émet la constante `f32`
            // directement depuis lui, sans double arrondi.
            let text: String = s.chars().map(to_ascii_digit).collect();
            Ok(TokenKind::FloatLit { value: val, text })
        } else {
            let magnitude =
                parse_sanskrit_number(&s).map_err(|e| format!("{} à {}:{}", e, line, col))?;
            Ok(integer_token(magnitude))
        }
    }

    fn read_string(&mut self) -> Result<String, String> {
        self.advance(); // consume opening '"'
        let mut s = String::new();
        // Position du guillemet d'ouverture (consommé juste au-dessus) :
        // le message « chaîne non fermée » doit pointer le guillemet,
        // pas le caractère suivant.
        let start_line = self.line;
        let start_col = self.col - 1;

        while let Some(c) = self.peek_char() {
            if c == '"' {
                self.advance();
                return Ok(normalize_nfc(&s));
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
                    Some('\'') => s.push('\''),
                    Some('0') => s.push('\0'),
                    Some('x') => match self.read_hex_byte() {
                        // Point de code U+00NN (encodé en UTF-8 dans la
                        // chaîne), pas l'octet brut : `\x80` donne C2 80.
                        Some(byte) => s.push(byte as char),
                        None => {
                            return Err(format!(
                                "Séquence d'échappement '\\x' à {}:{} : attendu deux chiffres hexadécimaux (ex. \\x1B)",
                                esc_line, esc_col
                            ));
                        }
                    },
                    Some(other) => {
                        return Err(format!(
                            "Séquence d'échappement inconnue '\\{}' à {}:{} (acceptées : \\n \\t \\r \\\\ \\\" \\' \\xNN \\0)",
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

/// Jeton d'un littéral entier de magnitude `value` : `i64`, la magnitude de
/// `i64::MIN`, ou une constante `u64` au-delà.
fn integer_token(value: u64) -> TokenKind {
    if value <= i64::MAX as u64 {
        TokenKind::IntLit(value as i64)
    } else if value == i64::MIN.unsigned_abs() {
        // 9223372036854775808 (= 2^63) vaut i64.MIN précédé d'un moins unaire :
        // le parser tranche entre les deux lectures.
        TokenKind::IntLitMinMagnitude
    } else {
        TokenKind::IntLitU64(value)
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
    !is_danda(c)
        && !c.is_numeric()
        && (c.is_alphabetic()
            || c == '_'
            || ('\u{0900}'..='\u{0DFF}').contains(&c)
            // Extensions devanāgarī hors bloc de base : signes védiques,
            // Extended-A (tons védiques, danda védiques, om, marques Gūjaraī).
            || ('\u{1CD0}'..='\u{1C4F}').contains(&c)
            || ('\u{11B00}'..='\u{11B5F}').contains(&c))
}

fn is_ident_continue(c: char) -> bool {
    !is_danda(c)
        && (c.is_alphanumeric()
            || c == '_'
            || ('\u{0900}'..='\u{0DFF}').contains(&c)
            || ('\u{A8E0}'..='\u{A8FF}').contains(&c) // Devanagari Extended
            // Extensions devanāgarī (miroir d'`is_ident_start`) :
            || ('\u{1CD0}'..='\u{1C4F}').contains(&c)
            || ('\u{11B00}'..='\u{11B5F}').contains(&c)
            // Marques combinantes (normalisées ensuite en NFC) :
            || crate::unicode_nfc::combining_class(c) != 0
            || ('\u{0300}'..='\u{036F}').contains(&c)
            || ('\u{1AB0}'..='\u{1AFF}').contains(&c)
            || ('\u{1DC0}'..='\u{1DFF}').contains(&c)
            || ('\u{20D0}'..='\u{20FF}').contains(&c)
            || ('\u{FE00}'..='\u{FE2F}').contains(&c))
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

/// Normalisation NFC (sous-ensemble documenté, `docs/PLAN_P2AN.md`) :
/// décomposition canonique complète, réordonnancement des marques
/// combinantes par classe, puis composition primaire (table des blocs
/// latin/grec/cyrillique/devanāgarī + hangul algorithmique L/V/T).
/// Appliquée aux identifiants et aux littéraux de chaînes au lexing.
///
/// La décomposition précède la composition : deux écritures canoniquement
/// équivalentes d'un même identifiant donnent toujours le même jeton. En ne
/// décomposant que les singletons, `क़` précomposé (U+0958, dont la
/// composition est exclue) restait tel quel alors que `क` + nukta (U+0915
/// U+093C) le restait aussi sous forme décomposée : un même identifiant
/// désignait deux variables selon l'éditeur. Même algorithme que le
/// runtime (`agni_unicode_nfc`), dont le lexer auto-hébergé dépend.
pub fn normalize_nfc(input: &str) -> String {
    if input.is_ascii() {
        return input.to_string();
    }
    let mut chars: Vec<char> = input.chars().collect();
    // Ligatures latines repliées (ﬁ -> fi) : même jeton que la séquence.
    if chars.iter().any(|c| ('\u{FB00}'..='\u{FB06}').contains(c)) {
        let mut folded: Vec<char> = Vec::with_capacity(chars.len());
        for ch in chars {
            match ch {
                '\u{FB00}' => folded.extend("ff".chars()),
                '\u{FB01}' => folded.extend("fi".chars()),
                '\u{FB02}' => folded.extend("fl".chars()),
                '\u{FB03}' => folded.extend("ffi".chars()),
                '\u{FB04}' => folded.extend("ffl".chars()),
                '\u{FB05}' | '\u{FB06}' => folded.extend("st".chars()),
                _ => folded.push(ch),
            }
        }
        chars = folded;
    }
    let mut chars = canonical_decompose(chars);
    canonical_order(&mut chars);
    // Composition primaire (UAX #15) : une marque peut composer avec le
    // dernier starter si la classe de la marque précédente (last_ccc) est
    // inférieure à la sienne — même avec des marques intercalées.
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut last_starter: Option<usize> = None;
    let mut last_ccc: u8 = 0;
    for ch in chars {
        let ccc = crate::unicode_nfc::combining_class(ch);
        let mut composed = false;
        if let Some(si) = last_starter
            && (last_ccc == 0 || last_ccc < ccc)
        {
            let comp = hangul_compose(out[si], ch)
                .or_else(|| crate::unicode_nfc::compose_pair(out[si], ch));
            if let Some(comp) = comp {
                out[si] = comp;
                composed = true;
            }
        }
        if !composed {
            out.push(ch);
            if ccc == 0 {
                last_starter = Some(out.len() - 1);
            }
            last_ccc = ccc;
        }
    }
    out.into_iter().collect()
}

/// Décomposition canonique complète (singletons canoniques, décompositions
/// de la table, hangul algorithmique), jusqu'au point fixe.
fn canonical_decompose(chars: Vec<char>) -> Vec<char> {
    let mut chars = chars;
    loop {
        let mut changed = false;
        for ch in chars.iter_mut() {
            while let Some(to) = crate::unicode_nfc::canonical_singleton(*ch) {
                *ch = to;
                changed = true;
            }
        }
        let mut expanded: Vec<char> = Vec::with_capacity(chars.len());
        for ch in chars {
            if let Some(seq) = hangul_decompose(ch) {
                // `'\0'` marque l'absence de jongseong final (jamais un jamo).
                expanded.extend(seq.into_iter().filter(|c| *c != '\0'));
                changed = true;
            } else if let Some(seq) = crate::unicode_nfc::canonical_decomposition(ch) {
                for cp in seq.iter().copied() {
                    if let Some(c) = char::from_u32(cp) {
                        expanded.push(c);
                    }
                }
                changed = true;
            } else {
                expanded.push(ch);
            }
        }
        chars = expanded;
        if !changed {
            return chars;
        }
    }
}

/// Réordonnancement canonique : dans chaque suite de marques combinantes
/// (classe non nulle) qui suit un starter, les marques sont triées par
/// classe, de façon stable. Tri par suite — en O(n log n) — et non à bulles
/// sur tout le texte, quadratique sur une longue suite de marques
/// (50 000 marques : plusieurs secondes).
fn canonical_order(chars: &mut [char]) {
    let mut i = 0;
    while i < chars.len() {
        if crate::unicode_nfc::combining_class(chars[i]) == 0 {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && crate::unicode_nfc::combining_class(chars[i]) != 0 {
            i += 1;
        }
        chars[start..i].sort_by_key(|c| crate::unicode_nfc::combining_class(*c));
    }
}

/// Normalisation NFD (sous-ensemble documenté, miroir de
/// [`normalize_nfc`]) : décompositions canoniques complètes (table) et
/// hangul algorithmique, puis réordonnancement canonique. Aucune
/// composition et aucun repli de ligature (compatibilité, hors NFD).
/// Le lexing continue de normaliser en NFC ; NFD sert à l'API runtime
/// (`unicode_nfd`) et aux tests d'équivalence des formes.
pub fn normalize_nfd(input: &str) -> String {
    if input.is_ascii() {
        return input.to_string();
    }
    let mut chars = canonical_decompose(input.chars().collect());
    canonical_order(&mut chars);
    chars.into_iter().collect()
}

/// Décomposition algorithmique d'un hangul syllabique en jamos (inverse
/// de `hangul_compose`) : `[L, V]` ou `[L, V, T]`.
fn hangul_decompose(c: char) -> Option<[char; 3]> {
    let cp = c as u32;
    if !(0xAC00..=0xD7A3).contains(&cp) {
        return None;
    }
    let s = cp - 0xAC00;
    let l = char::from_u32(0x1100 + s / 588).unwrap();
    let v = char::from_u32(0x1161 + (s % 588) / 28).unwrap();
    let t = s % 28;
    if t == 0 {
        Some([l, v, '\0'])
    } else {
        Some([l, v, char::from_u32(0x11A7 + t).unwrap()])
    }
}

fn hangul_compose(a: char, b: char) -> Option<char> {
    let (a, b) = (a as u32, b as u32);
    if (0x1100..=0x1112).contains(&a) && (0x1161..=0x1175).contains(&b) {
        let l = a - 0x1100;
        let v = b - 0x1161;
        return char::from_u32(0xAC00 + (l * 21 + v) * 28);
    }
    if (0xAC00..=0xD7A3).contains(&a) && (a - 0xAC00) % 28 == 0 && (0x11A8..=0x11C2).contains(&b) {
        return char::from_u32(a + (b - 0x11A7));
    }
    None
}

/// Mots-clés translittérés en écritures tamoule et bengalie (P3) :
/// mêmes tokens que le devanāgarī et le latin.
const EXTRA_SCRIPT_KEYWORDS: &[(&str, TokenKind)] = &[
    // Tamoul (தமிழ்)
    ("காரியம்", TokenKind::Karyam),
    ("முக்யம்", TokenKind::Mukhyam),
    ("பூர்ணாங்கம்", TokenKind::Purnanka),
    ("தசாம்சம்", TokenKind::Dashamsha),
    ("வாக்கியம்", TokenKind::Vakya),
    ("சூன்யம்", TokenKind::Shunyam),
    ("மன", TokenKind::Mana),
    ("பரிவர்த்ய", TokenKind::Parivartya),
    ("யதி", TokenKind::Yadi),
    ("அன்யதா", TokenKind::Anyatha),
    ("யாவத்", TokenKind::Yavat),
    ("பிரதி", TokenKind::Prati),
    ("அனு", TokenKind::Anu),
    ("பிரதிகச்ச", TokenKind::Pratigaccha),
    ("முத்ரய", TokenKind::Mudraya),
    ("ரூபம்", TokenKind::Rupam),
    ("ஜாதி", TokenKind::Jati),
    ("பரீக்ஷா", TokenKind::Pariksha),
    ("க்ஷேத்ரம்", TokenKind::Kshetram),
    ("ஸ்ரேணி", TokenKind::Shreni),
    ("சத்யம்", TokenKind::Satyam),
    ("மித்யா", TokenKind::Mithya),
    ("த்யஜ", TokenKind::Tyaj),
    ("புனஃ", TokenKind::Punah),
    // Bengali (বাংলা)
    ("কার্যম্", TokenKind::Karyam),
    ("মুখ্যম্", TokenKind::Mukhyam),
    ("পূর্ণাঙ্কঃ", TokenKind::Purnanka),
    ("দশাংশঃ", TokenKind::Dashamsha),
    ("বাক্যম্", TokenKind::Vakya),
    ("শূন্যম্", TokenKind::Shunyam),
    ("মান", TokenKind::Mana),
    ("পরিবর্ত্য", TokenKind::Parivartya),
    ("যদি", TokenKind::Yadi),
    ("অন্যথা", TokenKind::Anyatha),
    ("যবত্", TokenKind::Yavat),
    ("প্রতি", TokenKind::Prati),
    ("অনু", TokenKind::Anu),
    ("প্রতিগচ্ছ", TokenKind::Pratigaccha),
    ("মুদ্রয়", TokenKind::Mudraya),
    ("রূপম্", TokenKind::Rupam),
    ("সাধয়তি", TokenKind::Sadhayati),
    ("ইদম্", TokenKind::Idam),
    ("জাতি", TokenKind::Jati),
    ("পরীক্ষা", TokenKind::Pariksha),
    ("ক্ষেত্রম্", TokenKind::Kshetram),
    ("শ্রেণী", TokenKind::Shreni),
    ("সত্যম্", TokenKind::Satyam),
    ("মিথ্যা", TokenKind::Mithya),
    ("ত্যজ", TokenKind::Tyaj),
    ("পুনঃ", TokenKind::Punah),
];

/// Même table, indexée par mot : la recherche linéaire (~50 entrées)
/// coûtait un parcours par identifiant ordinaire.
fn extra_script_keyword(ident: &str) -> Option<&'static TokenKind> {
    static TABLE: std::sync::OnceLock<std::collections::HashMap<&'static str, TokenKind>> =
        std::sync::OnceLock::new();
    TABLE
        .get_or_init(|| {
            EXTRA_SCRIPT_KEYWORDS
                .iter()
                .map(|(w, tok)| (*w, tok.clone()))
                .collect()
        })
        .get(ident)
}

/// Mots-clés supplémentaires depuis un fichier externe (P3, extensibilité) :
/// `$AGNI_KEYWORDS_FILE`, lignes `mot<TAB>NomDuToken` (ex. `Karyam`).
/// Chargé une seule fois par processus ; les introspections sont ignorées en cas d'erreur.
fn extra_keyword_file(ident: &str) -> Option<TokenKind> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static TABLE: OnceLock<HashMap<String, TokenKind>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut map = HashMap::new();
        if let Some(path) = std::env::var_os("AGNI_KEYWORDS_FILE").filter(|v| !v.is_empty())
            && let Ok(text) = std::fs::read_to_string(path)
        {
            for line in text.lines() {
                let mut parts = line.splitn(2, ['\t', ' ']);
                let (Some(word), Some(name)) = (parts.next(), parts.next()) else {
                    continue;
                };
                let tok = match name.trim() {
                    "Karyam" => TokenKind::Karyam,
                    "Mukhyam" => TokenKind::Mukhyam,
                    "Purnanka" => TokenKind::Purnanka,
                    "Dashamsha" => TokenKind::Dashamsha,
                    "Vakya" => TokenKind::Vakya,
                    "Shunyam" => TokenKind::Shunyam,
                    "Mana" => TokenKind::Mana,
                    "Parivartya" => TokenKind::Parivartya,
                    "Yadi" => TokenKind::Yadi,
                    "Tarhi" => TokenKind::Tarhi,
                    "Anyatha" => TokenKind::Anyatha,
                    "Yavat" => TokenKind::Yavat,
                    "Prati" => TokenKind::Prati,
                    "Anu" => TokenKind::Anu,
                    "Pratigaccha" => TokenKind::Pratigaccha,
                    "Mudraya" => TokenKind::Mudraya,
                    "Tyaj" => TokenKind::Tyaj,
                    "Punah" => TokenKind::Punah,
                    "Satyam" => TokenKind::Satyam,
                    "Mithya" => TokenKind::Mithya,
                    "Rupam" => TokenKind::Rupam,
                    "Dharma" => TokenKind::Dharma,
                    "Sadhayati" => TokenKind::Sadhayati,
                    "Idam" => TokenKind::Idam,
                    "Jati" => TokenKind::Jati,
                    "Pariksha" => TokenKind::Pariksha,
                    "Kshetram" => TokenKind::Kshetram,
                    "Shreni" => TokenKind::Shreni,
                    "Asamakalika" => TokenKind::Asamakalika,
                    "Pratikshasva" => TokenKind::Pratikshasva,
                    "Nadi" => TokenKind::Nadi,
                    "Ayaata" => TokenKind::Ayaata,
                    "Bahyam" => TokenKind::Bahyam,
                    "Guard" => TokenKind::Guard,
                    "Defer" => TokenKind::Defer,
                    "Vidhi" => TokenKind::Vidhi,
                    "Global" => TokenKind::Global,
                    "Gupta" => TokenKind::Gupta,
                    "Prakata" => TokenKind::Prakata,
                    "Null" => TokenKind::Null,
                    "Namespace" => TokenKind::Namespace,
                    "Nityam" => TokenKind::Nityam,
                    "Prakara" => TokenKind::Prakara,
                    "Nishchayam" => TokenKind::Nishchayam,
                    "Matra" => TokenKind::Matra,
                    "Visthapanam" => TokenKind::Visthapanam,
                    "Preshaya" => TokenKind::Preshaya,
                    "Svikuru" => TokenKind::Svikuru,
                    "Samarpana" => TokenKind::Samarpana,
                    "Question" => TokenKind::Question,
                    _ => continue,
                };
                map.insert(normalize_nfc(word.trim()), tok);
            }
        }
        map
    });
    table.get(ident).cloned()
}

/// Mot-clé ou identifiant. Un identifiant ASCII (le cas ordinaire) est
/// déjà en NFC : aucune allocation de normalisation avant la recherche.
fn match_keyword_or_ident(ident: &str) -> TokenKind {
    if ident.is_ascii() {
        return keyword_or_ident_nfc(ident);
    }
    let normalized = normalize_nfc(ident);
    keyword_or_ident_nfc(&normalized)
}

fn keyword_or_ident_nfc(ident: &str) -> TokenKind {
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

        // Globales par thread (P2 vague 7)
        "वैश्विकम्" | "vaishvikam" | "global" => TokenKind::Global,

        // Fonctions d'ordre supérieur (P2 vague 6)
        "विधिः" | "vidhi" => TokenKind::Vidhi,

        // Visibilité (P2 vague 5)
        "गुप्त" | "gupta" => TokenKind::Gupta,
        "प्रकट" | "prakata" | "pub" => TokenKind::Prakata,

        // Nettoyage différé à la sortie de portée (P2 vague 4)
        "स्थगितम्" | "sthagitam" | "defer" => TokenKind::Defer,

        // Garde à sortie abrupte (P2 vague 3)
        "रक्षा" | "raksha" | "guard" => TokenKind::Guard,

        // Références optionnelles (P2 vague 2) : littéral nul
        "null" | "रिक्तम्" => TokenKind::Null,

        // FFI (P2 vague 1) : fonctions C externes. Les formes latines
        // `extern` / `bahyam` restent des identifiants contextuels (un
        // programme peut avoir une variable `extern`) ; seul le devanāgarī
        // est un mot-clé réservé, comme les autres mots-clés du langage.
        // Seul `बाह्यम्` (avec visarga) est réservé : `बाह्य` reste un
        // identifiant ordinaire (nom de variable « extérieur »).
        "बाह्यम्" => TokenKind::Bahyam,

        // Espaces de noms (Étape 6)
        "नामस्थानम्" | "namespace" => TokenKind::Namespace,

        // Mots-clés de contrôle & instructions
        "मान" | "mana" => TokenKind::Mana,
        "परिवर्त्य" | "parivartya" => TokenKind::Parivartya,
        "यदि" | "yadi" => TokenKind::Yadi,
        "तर्हि" | "tarhi" => TokenKind::Tarhi,
        "अन्यथा" | "anyatha" => TokenKind::Anyatha,
        "यावत्" | "yavat" => TokenKind::Yavat,
        "प्रति" | "prati" => TokenKind::Prati,
        "अनु" | "anu" => TokenKind::Anu,
        "प्रतिगच्छ" | "pratigaccha" => TokenKind::Pratigaccha,
        "मुद्रय" | "mudraya" => TokenKind::Mudraya,
        "त्यज" | "tyaj" | "break" => TokenKind::Tyaj,
        "पुनः" | "punah" | "continue" => TokenKind::Punah,

        // Booléens
        "सत्यम्" | "satyam" => TokenKind::Satyam,
        "मिथ्या" | "mithya" => TokenKind::Mithya,

        // Constantes, alias de types, assertions, tailles (Étape 5)
        "नित्यम्" | "nityam" => TokenKind::Nityam,
        "प्रकार" | "prakara" => TokenKind::Prakara,
        "निश्चयम्" | "nishchayam" => TokenKind::Nishchayam,
        "मात्रा" | "matra" => TokenKind::Matra,
        "विस्थापनम्" | "visthapanam" => TokenKind::Visthapanam,

        _ => {
            if let Some(tok) = extra_script_keyword(ident) {
                tok.clone()
            } else if let Some(tok) = extra_keyword_file(ident) {
                tok
            } else {
                TokenKind::Ident(ident.to_string())
            }
        }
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

    // --- Revue du 21/12 : finition du lexer ---

    #[test]
    fn test_hex_and_char_errors_carry_a_span() {
        // Avant le fix, les erreurs hex/littéral-caractère étaient
        // construites sans Span : pas de soulignement côté LSP.
        for src in ["0x", "0x_1", "'\\x'", "'ab'", "'"] {
            let e = match Lexer::new(src).tokenize() {
                Err(e) => e,
                Ok(_) => panic!("erreur attendue pour {:?}", src),
            };
            let span = e
                .labels
                .iter()
                .map(|(s, _)| *s)
                .find(|s| s.start != s.end)
                .unwrap_or_else(|| panic!("span primaire non vide attendu pour {:?}", src));
            assert_ne!(span.start, span.end, "span vide pour {:?}", src);
        }
    }

    #[test]
    fn test_unterminated_string_message_points_at_quote() {
        // Le message doit pointer le guillemet d'ouverture (1:1), pas le
        // caractère suivant (1:2).
        let e = lex_err("\"abc");
        assert!(e.contains("débutant à 1:1"), "{}", e);
    }

    #[test]
    fn test_cr_lone_and_unicode_line_separators_count_lines() {
        // '\r' isolé (fins CR), U+2028/U+2029 : chaque fin de ligne
        // incrémente la ligne. "\r\n" compte pour UNE seule ligne.
        for (src, expected_line) in [
            ("a\rb", 2usize),
            ("a\u{2028}b", 2),
            ("a\u{2029}b", 2),
            ("a\r\nb", 2),
            ("a\nb", 2),
        ] {
            let toks = Lexer::new(src).tokenize().unwrap();
            let line_b = toks
                .iter()
                .find(|t| matches!(t.kind, TokenKind::Ident(ref s) if s == "b"))
                .map(|t| t.line)
                .unwrap_or_else(|| panic!("ident 'b' attendu dans {:?}", src));
            assert_eq!(line_b, expected_line, "source {:?}", src);
        }
    }

    #[test]
    fn test_bom_is_skipped_at_file_start() {
        let toks = Lexer::new("\u{FEFF}karyam").tokenize().unwrap();
        assert_eq!(kinds("\u{FEFF}karyam"), kinds("karyam"));
        let _ = toks;
        // Hors tête de fichier, le BOM reste une erreur légitime :
        assert!(Lexer::new("a \u{FEFF} b").tokenize().is_err());
    }

    #[test]
    fn test_extended_devanagari_identifiers() {
        // Signes védiques (U+1CD0..) et Devanagari Extended-A (U+11B00..) :
        // partie d'un identifiant, pas « caractère non reconnu ».
        assert_eq!(
            kinds("क\u{1CD0}"),
            vec![ident("क\u{1CD0}"), TokenKind::Eof],
            "svarita védique dans un identifiant"
        );
        assert_eq!(
            kinds("mana क\u{11B00} = 1 ;"),
            vec![
                TokenKind::Mana,
                ident("क\u{11B00}"),
                TokenKind::Equal,
                TokenKind::IntLit(1),
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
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
        // `\x` exige deux chiffres hexadécimaux.
        let e = lex_err("\"a\\x\"");
        assert!(
            e.contains("deux chiffres hexadécimaux") && e.contains("1:3"),
            "{}",
            e
        );
        let e = lex_err("\"a\\x1G\"");
        assert!(e.contains("deux chiffres hexadécimaux"), "{}", e);
        let e = lex_err("\"a\\q\"");
        assert!(
            e.contains("échappement inconnue") && e.contains("'\\q'") && e.contains("1:3"),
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

    #[test]
    fn test_hexadecimal_and_separators() {
        for (src, value) in [
            ("0xFF", 0xFF),
            ("0Xff", 0xFF),
            ("0xff_aa", 0xFF_AA),
            ("0x000F_FFFF", 0xFFFFF),
        ] {
            assert_eq!(
                kinds(src),
                vec![TokenKind::IntLit(value), TokenKind::Eof],
                "{src}"
            );
        }
        assert_eq!(
            kinds("0xFFFFFFFFFFFFFFFF"),
            vec![TokenKind::IntLitU64(u64::MAX), TokenKind::Eof]
        );
        let e = lex_err("0x1FFFFFFFFFFFFFFFF");
        assert!(e.contains("hors limites"), "{e}");
        let e = lex_err("0x");
        assert!(e.contains("sans chiffre"), "{e}");
        // Séparateurs : seulement entre deux chiffres d'un même bloc.
        assert_eq!(
            kinds("1_000_000"),
            vec![TokenKind::IntLit(1_000_000), TokenKind::Eof]
        );
        assert_eq!(kinds("१_००"), vec![TokenKind::IntLit(100), TokenKind::Eof]);
        assert_eq!(
            kinds("1_000.000_5e1_0"),
            vec![fl(10_000_005_000_000.0, "1000.0005e10"), TokenKind::Eof]
        );
        // (`_1` reste un identifiant, comme `_x`.)
        for bad in ["1__0", "1_", "0x_1", "1_.0", "1_,", "0xFF_"] {
            let e = lex_err(&format!("{bad} "));
            assert!(!e.is_empty(), "{bad} doit être refusé");
        }
        // `1_000` suivi d'un identifiant : l'identifiant reste séparé.
        assert_eq!(
            kinds("1_000x"),
            vec![TokenKind::IntLit(1000), ident("x"), TokenKind::Eof]
        );
    }

    #[test]
    fn test_float_literal_overflow_is_an_error() {
        // Revue du 13/12 (B8) : `1e9999` donnait `inf` en silence ; un
        // flottant hors des `double` est refusé, comme un entier hors de
        // `u64`. Les valeurs représentables, même extrêmes, passent.
        let e = lex_err("1e9999");
        assert!(e.contains("hors limites") && e.contains("1:1"), "{e}");
        let e = lex_err("-2.5E400");
        assert!(e.contains("hors limites") && e.contains("1:2"), "{e}");
        let ok = kinds("1e308 2.5e-300 1.7976931348623157e308");
        assert!(
            ok.len() == 4
                && ok[..3]
                    .iter()
                    .all(|k| matches!(k, TokenKind::FloatLit { value, .. } if value.is_finite()))
                && ok[3] == TokenKind::Eof,
            "{ok:?}"
        );
    }

    #[test]
    fn test_character_literals() {
        for (src, value) in [
            ("'a'", b'a'),
            ("'\\n'", b'\n'),
            ("'\\t'", b'\t'),
            ("'\\r'", b'\r'),
            ("'\\0'", 0),
            ("'\\\\'", b'\\'),
            ("'\\''", b'\''),
            ("'\\\"'", b'"'),
            ("'\\x1B'", 0x1B),
            ("'\\x7f'", 0x7F),
            ("'0'", b'0'),
        ] {
            assert_eq!(
                kinds(src),
                vec![TokenKind::IntLit(i64::from(value)), TokenKind::Eof],
                "{src}"
            );
        }
        let e = lex_err("'ab'");
        assert!(e.contains("fermant") && e.contains("1:1"), "{e}");
        let e = lex_err("'अ'");
        assert!(e.contains("un seul caractère ASCII"), "{e}");
        let e = lex_err("'a");
        assert!(e.contains("non terminé"), "{e}");
        let e = lex_err("'\\q'");
        assert!(e.contains("échappement inconnue"), "{e}");
        // Dans une chaîne : `\'`, et `\xNN` donne le point de code U+00NN
        // (octet brut pour NN < 0x80, encodé en UTF-8 au-delà).
        assert_eq!(
            kinds(r#""it\'s \x41\x62""#),
            vec![TokenKind::StringLit("it's Ab".to_string()), TokenKind::Eof]
        );
        assert_eq!(
            kinds(r#""\x7f\x80\xff""#),
            vec![
                TokenKind::StringLit("\u{7f}\u{80}\u{ff}".to_string()),
                TokenKind::Eof
            ]
        );
        // Littéral vide et saut de ligne brut : refusés avec leur cause.
        let e = lex_err("''");
        assert!(e.contains("caractère vide"), "{e}");
        let e = lex_err("'\n'");
        assert!(e.contains("saut de ligne brut"), "{e}");
    }

    #[test]
    fn test_bang_is_logical_not() {
        assert_eq!(
            kinds("!x"),
            vec![TokenKind::Bang, ident("x"), TokenKind::Eof]
        );
        assert_eq!(
            kinds("a != b"),
            vec![ident("a"), TokenKind::BangEqual, ident("b"), TokenKind::Eof]
        );
        assert_eq!(
            kinds("!!b"),
            vec![TokenKind::Bang, TokenKind::Bang, ident("b"), TokenKind::Eof]
        );
    }

    // --- 7. Opérateurs composés et incrémentation (Étape 5) ---

    #[test]
    fn test_compound_assignment_tokens() {
        assert_eq!(
            kinds("a += b;"),
            vec![
                ident("a"),
                TokenKind::PlusEqual,
                ident("b"),
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
        assert_eq!(
            kinds("x -= 1; y *= 2; z /= 3; w %= 4;"),
            vec![
                ident("x"),
                TokenKind::MinusEqual,
                TokenKind::IntLit(1),
                TokenKind::Semicolon,
                ident("y"),
                TokenKind::StarEqual,
                TokenKind::IntLit(2),
                TokenKind::Semicolon,
                ident("z"),
                TokenKind::SlashEqual,
                TokenKind::IntLit(3),
                TokenKind::Semicolon,
                ident("w"),
                TokenKind::PercentEqual,
                TokenKind::IntLit(4),
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
        assert_eq!(
            kinds("p &= q; r |= s; t ^= u; v <<= 1; w >>= 2;"),
            vec![
                ident("p"),
                TokenKind::BitAndEqual,
                ident("q"),
                TokenKind::Semicolon,
                ident("r"),
                TokenKind::BitOrEqual,
                ident("s"),
                TokenKind::Semicolon,
                ident("t"),
                TokenKind::BitXorEqual,
                ident("u"),
                TokenKind::Semicolon,
                ident("v"),
                TokenKind::ShlEqual,
                TokenKind::IntLit(1),
                TokenKind::Semicolon,
                ident("w"),
                TokenKind::ShrEqual,
                TokenKind::IntLit(2),
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn test_increment_decrement_tokens() {
        assert_eq!(
            kinds("i++; j--;"),
            vec![
                ident("i"),
                TokenKind::PlusPlus,
                TokenKind::Semicolon,
                ident("j"),
                TokenKind::MinusMinus,
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
        // '++' ne doit pas être confondu avec deux '+' isolés quand un '='
        // suit : 'i += 1' reste PlusEqual, pas Plus + Equal.
        assert_eq!(
            kinds("i += 1;"),
            vec![
                ident("i"),
                TokenKind::PlusEqual,
                TokenKind::IntLit(1),
                TokenKind::Semicolon,
                TokenKind::Eof
            ]
        );
    }

    // --- 8. Mots-clés de l'étape 5 ---

    #[test]
    fn test_step5_keywords() {
        assert_eq!(
            kinds("नित्यम् prakara निश्चयम् मात्रा विस्थापनम्"),
            vec![
                TokenKind::Nityam,
                TokenKind::Prakara,
                TokenKind::Nishchayam,
                TokenKind::Matra,
                TokenKind::Visthapanam,
                TokenKind::Eof
            ]
        );
        assert_eq!(
            kinds("nityam prakara nishchayam matra visthapanam"),
            vec![
                TokenKind::Nityam,
                TokenKind::Prakara,
                TokenKind::Nishchayam,
                TokenKind::Matra,
                TokenKind::Visthapanam,
                TokenKind::Eof
            ]
        );
    }
    #[test]
    fn test_nfc_normalization() {
        // Composition primaire latin, hangul algorithmique, devanāgarī.
        assert_eq!(normalize_nfc("e\u{301}"), "\u{e9}");
        // Marque de classe inférieure intercalée : l'accent aigu (230)
        // compose avec le starter 'a' par-dessus le diaeresis dessous (220).
        assert_eq!(normalize_nfc("a\u{324}\u{301}"), "\u{e1}\u{324}");
        // Composition chaînée de même classe : e + ^ + ´ -> ế (U+1EBF).
        assert_eq!(normalize_nfc("e\u{302}\u{301}"), "\u{1ebf}");
        // Décomposition canonique singletons : ANGSTROM SIGN -> Å précomposé.
        assert_eq!(normalize_nfc("\u{212b}"), "\u{c5}");
        // Ligature ﬁ repliée : même jeton que la séquence « fi ».
        assert_eq!(kinds("a\u{fb01}b"), kinds("afib"));
        // Conjointe devanāgarī (क + virama + ष) : un seul identifiant, inchangé.
        assert_eq!(
            normalize_nfc("\u{915}\u{94d}\u{937}"),
            "\u{915}\u{94d}\u{937}"
        );
        assert!(matches!(
            kinds("\u{915}\u{94d}\u{937}")[0],
            TokenKind::Ident(_)
        ));
        // Mots-clés tamouls/bengalis (P3) : mêmes tokens qu'en devanāgarī.
        assert_eq!(
            kinds("\u{0b95}\u{0bbe}\u{0bb0}\u{0bbf}\u{0baf}\u{0bae}\u{0bcd} x")[0],
            TokenKind::Karyam
        );
        assert_eq!(kinds("\u{9ae}\u{9be}\u{9a8} x")[0], TokenKind::Mana);
        assert_eq!(normalize_nfc("\u{1100}\u{1161}"), "\u{ac00}");
        // क + nukta : composition exclue en Unicode, NFC le laisse décomposé.
        assert_eq!(normalize_nfc("\u{915}\u{93c}"), "\u{915}\u{93c}");
        // Identifiant décomposé et composé : même jeton.
        assert_eq!(kinds("e\u{301}cole"), kinds("\u{e9}cole"));
        // Littéral de chaîne décomposé normalisé.
        assert_eq!(
            kinds("\"e\u{301}\""),
            vec![TokenKind::StringLit("\u{e9}".to_string()), TokenKind::Eof]
        );
        // ASCII inchangé.
        assert_eq!(normalize_nfc("abc"), "abc");
    }

    fn cps(s: &str) -> Vec<u32> {
        s.chars().map(|c| c as u32).collect()
    }

    #[test]
    fn test_nfc_decomposes_before_composing() {
        // Revue du 13/12 (H4) : deux écritures canoniquement équivalentes
        // d'un même identifiant donnent le même jeton, compositions exclues
        // comprises. `क़` précomposé (U+0958, exclusion de composition) se
        // décompose comme `क` + nukta : le lexer ne gardait que la forme
        // reçue, et un même identifiant désignait deux variables selon
        // l'éditeur.
        for precomposed in [
            '\u{0958}', // devanāgarī KA + nukta
            '\u{0959}', // KHA + nukta
            '\u{1F71}', // grec alpha avec tonos (recomposé en U+03AC)
            '\u{00C5}', // Å (reste précomposé)
            '\u{212B}', // Å (singleton)
        ] {
            let decomposed = normalize_nfd(&precomposed.to_string());
            assert_ne!(
                cps(&decomposed),
                cps(&precomposed.to_string()),
                "la décomposition complète attendue pour U+{:04X}",
                precomposed as u32
            );
            let nfc = normalize_nfc(&precomposed.to_string());
            assert_eq!(
                cps(&normalize_nfc(&decomposed)),
                cps(&nfc),
                "formes non équivalentes pour U+{:04X}",
                precomposed as u32
            );
            assert_eq!(
                cps(&nfc),
                cps(&normalize_nfc(&nfc)), // point fixe : NFC(NFC(x)) = NFC(x)
                "NFC non idempotente pour U+{:04X}",
                precomposed as u32
            );
        }
    }

    #[test]
    fn test_nfc_matches_reference_normalization() {
        // Valeurs de référence : NFC d'Unicode (UAX #15), pour les tables
        // couvertes. U+0958 → U+0915 U+093C (décomposé, exclusion de
        // composition) ; U+1F71 → U+03AC ; U+212B → U+00C5.
        let cases: [(&str, &[u32]); 7] = [
            ("\u{0958}", &[0x915, 0x93C]),
            ("\u{915}\u{93C}", &[0x915, 0x93C]),
            ("\u{1F71}", &[0x3AC]),
            ("\u{3B1}\u{301}", &[0x3AC]),
            ("\u{212B}", &[0xC5]),
            ("\u{41}\u{30A}", &[0xC5]),
            // Réordonnancement puis composition bloquée non bloquée :
            // U+0316 (ccc 220) ne bloque pas U+0301 (ccc 230).
            ("A\u{316}\u{301}", &[0xC1, 0x316]),
        ];
        for (input, expected) in cases {
            assert_eq!(
                cps(&normalize_nfc(input)),
                expected,
                "NFC de {:?}",
                cps(input)
            );
        }
    }

    #[test]
    fn test_canonical_order_is_linear_on_long_mark_runs() {
        // Revue du 13/12 (M1) : le tri à bulles sur tout le texte était
        // quadratique — 20 000 marques : plusieurs secondes en release.
        let mut input = String::from("a");
        for _ in 0..20_000 {
            input.push('\u{301}'); // ccc 230
            input.push('\u{316}'); // ccc 220
        }
        let started = std::time::Instant::now();
        let out = normalize_nfc(&input);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "réordonnancement trop lent : {:?}",
            started.elapsed()
        );
        // Toutes les marques U+0316 (ccc 220) précèdent les U+0301 (ccc 230),
        // et U+0301 compose avec le starter (non bloqué par U+0316).
        let chars: Vec<char> = out.chars().collect();
        assert_eq!(chars.len(), 40_000);
        assert_eq!(chars[0], '\u{E1}');
        assert!(chars[1..20_001].iter().all(|&c| c == '\u{316}'));
        assert!(chars[20_001..].iter().all(|&c| c == '\u{301}'));
        // Stabilité : deux marques de même classe gardent leur ordre.
        // (après composition de `a` avec le premier U+0301).
        assert_eq!(
            cps(&normalize_nfc("a\u{301}\u{301}\u{316}")),
            vec![0xE1, 0x316, 0x301]
        );
    }

    #[test]
    fn test_nfd_normalization() {
        // Latin : é composé -> e + accent aigu combinant.
        assert_eq!(normalize_nfd("\u{e9}"), "e\u{301}");
        // Décomposition récursive complète : U+1EA4 (A capitale) -> A + circumflex + aigu.
        assert_eq!(normalize_nfd("\u{1ea4}"), "A\u{302}\u{301}");
        // Singleton puis décomposition : U+212B -> U+00C5 -> A + ring.
        assert_eq!(normalize_nfd("\u{212b}"), "A\u{30a}");
        // Hangul syllabique -> jamos (L, V, T).
        assert_eq!(normalize_nfd("\u{ac01}"), "\u{1100}\u{1161}\u{11a8}");
        assert_eq!(normalize_nfd("\u{ac00}"), "\u{1100}\u{1161}");
        // Devanagari : lettre précomposée avec nukta -> base + nukta.
        assert_eq!(normalize_nfd("\u{958}"), "\u{915}\u{93c}");
        // Réordonnancement canonique par classe combinante (220 < 230).
        assert_eq!(normalize_nfd("a\u{301}\u{323}"), "a\u{323}\u{301}");
        // Aller-retour : NFD puis NFC redonne la forme composée.
        assert_eq!(
            normalize_nfc(&normalize_nfd("\u{e9}t\u{e9}")),
            "\u{e9}t\u{e9}"
        );
        assert_eq!(normalize_nfd("abc"), "abc");
    }
}
