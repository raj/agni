//! Formateur `agnic format` (vague 1, `docs/PLAN_P2AS.md`) : formatage
//! par lignes qui préserve le découpage de l'auteur — indentation de
//! 2 espaces par profondeur d'accolades (hors chaînes, caractères et
//! commentaires), trim terminal, blancs multiples réduits à un,
//! CRLF converti en LF, newline final garanti. Aucun reflow
//! intra-ligne.

#[derive(Clone, Copy, PartialEq)]
enum Scan {
    Normal,
    Str,
    Chr,
    LineComment,
    BlockComment,
}

/// Reflow intra-ligne (P3) : espaces canoniques entre jetons, hors
/// littéraux et commentaires (conservés tels quels). Retourne la ligne
/// inchangée si un commentaire bloc n'est pas fermé sur la ligne.
fn reflow_line(line: &str) -> String {
    #[derive(PartialEq, Clone, Copy)]
    enum Tok {
        Word,
        Str,
        Open,
        Close,
        Punct,
    }
    let chars: Vec<char> = line.chars().collect();
    let mut toks: Vec<(String, Tok)> = Vec::new();
    let multi = [
        "<<=", ">>=", "..=", ".==", ".!=", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "=>",
        "::", "..", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", ".=", "->",
    ];
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            toks.push((chars[i..].iter().collect(), Tok::Punct));
            break;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let mut j = i + 2;
            let mut closed = false;
            while j + 1 < chars.len() {
                if chars[j] == '*' && chars[j + 1] == '/' {
                    closed = true;
                    j += 2;
                    break;
                }
                j += 1;
            }
            if !closed {
                return line.to_string();
            }
            toks.push((chars[i..j].iter().collect(), Tok::Punct));
            i = j;
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            let mut j = i + 1;
            while j < chars.len() {
                if chars[j] == '\\' {
                    j += 2;
                    continue;
                }
                if chars[j] == quote {
                    j += 1;
                    break;
                }
                j += 1;
            }
            toks.push((chars[i..j.min(chars.len())].iter().collect(), Tok::Str));
            i = j;
            continue;
        }
        let rest: String = chars[i..].iter().take(4).collect();
        if c == '।' || c == '॥' {
            toks.push((c.to_string(), Tok::Punct));
            i += 1;
            continue;
        }
        if let Some(op) = multi.iter().find(|op| rest.starts_with(**op)) {
            toks.push((op.to_string(), Tok::Punct));
            i += op.chars().count();
            continue;
        }
        if c.is_ascii_digit() || ('०'..='९').contains(&c) {
            let mut j = i;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric()
                    || chars[j] == '_'
                    || ('०'..='९').contains(&chars[j]))
            {
                j += 1;
            }
            toks.push((chars[i..j].iter().collect(), Tok::Word));
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' || (c as u32) >= 0x800 {
            let mut j = i;
            while j < chars.len()
                && (chars[j].is_alphanumeric() || chars[j] == '_' || (chars[j] as u32) >= 0x800)
            {
                j += 1;
            }
            toks.push((chars[i..j].iter().collect(), Tok::Word));
            i = j;
            continue;
        }
        let kind = match c {
            '(' | '[' => Tok::Open,
            ')' | ']' => Tok::Close,
            _ => Tok::Punct,
        };
        toks.push((c.to_string(), kind));
        i += 1;
    }
    const KEYWORDS_SPACE_PAREN: &[&str] = &[
        "yadi",
        "yavat",
        "tarhi",
        "anyatha",
        "prati",
        "anu",
        "guard",
        "raksha",
        "यदि",
        "यावत्",
        "प्रति",
        "अनु",
        "रक्षा",
    ];
    let mut out = String::new();
    for (idx, (tok, kind)) in toks.iter().enumerate() {
        if idx > 0 {
            let (prev, prev_kind) = &toks[idx - 1];
            let prev2 = (idx >= 2).then(|| toks[idx - 2].0.as_str());
            let unary_prev = (prev == "-" || prev == "+")
                && matches!(
                    prev2,
                    None | Some("(") | Some("[") | Some(",") | Some("=") | Some(";")
                );
            let no_space = unary_prev
                || matches!(
                    tok.as_str(),
                    ";" | "," | ")" | "]" | "." | "::" | "?" | "++" | "--" | ":"
                )
                || matches!(prev.as_str(), "(" | "[" | "." | "::" | "!" | "~")
                || (*tok == "("
                    && matches!(prev_kind, Tok::Word)
                    && !KEYWORDS_SPACE_PAREN.contains(&prev.as_str()))
                || (*tok == "[" && matches!(prev_kind, Tok::Word | Tok::Close));
            if !no_space {
                out.push(' ');
            }
        }
        out.push_str(tok);
        let _ = kind;
    }
    out
}

/// Formate un source Agni selon le style canonique v1.
pub fn format_source(src: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut depth: i64 = 0;
    let mut state = Scan::Normal;
    let mut prev_blank = false;
    let mut seen_any = false;

    for raw_line in src.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed_end = line.trim_end();
        let trimmed = trimmed_end.trim_start();
        let state_at_start = state;

        // Scan de la ligne : profondeur nette d'accolades et état final.
        let mut net: i64 = 0;
        let mut starts_close = false;
        let mut first_token_seen = state != Scan::Normal;
        let mut escape = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match state {
                Scan::Normal => {
                    if escape {
                        escape = false;
                        continue;
                    }
                    match c {
                        '"' => state = Scan::Str,
                        '\'' => state = Scan::Chr,
                        '/' => match chars.peek() {
                            Some('/') => {
                                state = Scan::LineComment;
                                break;
                            }
                            Some('*') => {
                                chars.next();
                                state = Scan::BlockComment;
                            }
                            _ => {}
                        },
                        '{' => {
                            net += 1;
                            first_token_seen = true;
                        }
                        '}' => {
                            net -= 1;
                            if !first_token_seen {
                                starts_close = true;
                            }
                            first_token_seen = true;
                        }
                        _ => {
                            if !c.is_whitespace() {
                                first_token_seen = true;
                            }
                        }
                    }
                }
                Scan::Str => {
                    if escape {
                        escape = false;
                    } else if c == '\\' {
                        escape = true;
                    } else if c == '"' {
                        state = Scan::Normal;
                    }
                }
                Scan::Chr => {
                    if escape {
                        escape = false;
                    } else if c == '\\' {
                        escape = true;
                    } else if c == '\'' {
                        state = Scan::Normal;
                    }
                }
                Scan::LineComment => {}
                Scan::BlockComment => {
                    if c == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        state = Scan::Normal;
                    }
                }
            }
        }
        if state == Scan::LineComment {
            state = Scan::Normal;
        }

        if matches!(state_at_start, Scan::Str | Scan::Chr) {
            // Intérieur d'un littéral multi-lignes : conserver la ligne intacte
            // (y compris les lignes vides et les espaces finaux).
            out_lines.push(line.to_string());
            prev_blank = false;
            seen_any = true;
            depth = (depth + net).max(0);
            continue;
        }

        if trimmed.is_empty() {
            if seen_any && !prev_blank {
                out_lines.push(String::new());
            }
            prev_blank = true;
            continue;
        }
        prev_blank = false;
        seen_any = true;

        if matches!(state_at_start, Scan::BlockComment) {
            // Intérieur d'un commentaire bloc multi-lignes : intact.
            out_lines.push(trimmed_end.to_string());
        } else {
            let effective = (depth - i64::from(starts_close)).max(0);
            out_lines.push(format!(
                "{}{}",
                "  ".repeat(effective as usize),
                reflow_line(trimmed)
            ));
        }
        depth = (depth + net).max(0);
    }

    while out_lines.last().is_some_and(|l| l.is_empty()) {
        out_lines.pop();
    }
    if out_lines.is_empty() {
        return String::new();
    }
    out_lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_by_brace_depth() {
        let src = "karyam f() -> purnanka {\nif satyam {\npratigaccha 1;\n}\npratigaccha 0;\n}\n";
        let expected = "karyam f() -> purnanka {\n  if satyam {\n    pratigaccha 1;\n  }\n  pratigaccha 0;\n}\n";
        assert_eq!(format_source(src), expected);
    }

    #[test]
    fn braces_in_strings_and_comments_ignored() {
        let src =
            "karyam f() -> purnanka {\n// } commentaire {\nmana s = \"}\";\npratigaccha 0;\n}\n";
        let out = format_source(src);
        assert!(out.contains("\n  mana s"), "{out}");
        assert!(out.ends_with("\n}\n"), "{out}");
    }

    #[test]
    fn collapses_blanks_and_normalizes_crlf() {
        let src = "karyam f() -> purnanka {\r\n\r\n\r\npratigaccha 0;   \r\n}";
        let out = format_source(src);
        assert_eq!(out, "karyam f() -> purnanka {\n\n  pratigaccha 0;\n}\n");
        assert!(!out.contains('\r'));
    }

    #[test]
    fn idempotent() {
        let src =
            "karyam f() -> purnanka {\nif satyam {\npratigaccha \"{\";\n}\npratigaccha 0;\n}\n";
        let once = format_source(src);
        assert_eq!(format_source(&once), once);
    }

    #[test]
    fn reflows_intra_line_spacing() {
        let src = "karyam f(a:purnanka,b:purnanka)->purnanka {\npratigaccha a+b*2;\n}\n";
        let out = format_source(src);
        assert_eq!(
            out,
            "karyam f(a: purnanka, b: purnanka) -> purnanka {\n  pratigaccha a + b * 2;\n}\n"
        );
        assert_eq!(format_source(&out), out, "reflow idempotent");
    }

    #[test]
    fn block_comment_preserved() {
        let src =
            "karyam f() -> purnanka {\n/* debut\n     milieu } {\nfin */\npratigaccha 0;\n}\n";
        let out = format_source(src);
        assert!(out.contains("     milieu } {\n"), "{out}");
        assert!(out.contains("\n  pratigaccha 0;\n"), "{out}");
    }
}
