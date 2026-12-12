//! Formateur `agnic format` (vague 1, `docs/PLAN_P2AS.md`) : formatage
//! par lignes qui préserve le découpage de l'auteur — indentation de
//! 2 espaces par profondeur d'accolades (hors chaînes, caractères et
//! commentaires), espaces finaux supprimés, lignes vides consécutives
//! réduites à une, CRLF converti en LF, newline final garanti.
//!
//! Aucun reflow intra-ligne : le contenu d'une ligne est recopié tel quel.
//! Un reflow heuristique a été essayé et retiré : sans vraie tokenisation,
//! il cassait du code valide (`as!` → `as !`, `1.5e-2` → `1.5e - 2`,
//! marques combinantes scindées, `x: ::T` → `x:::T`). Un reflow réel doit
//! passer par le lexer du langage.
//!
//! Les littéraux multi-lignes sont recopiés intacts, y compris les espaces
//! finaux de leur ligne d'ouverture : ils font partie de la chaîne.

#[derive(Clone, Copy, PartialEq)]
enum Scan {
    Normal,
    Str,
    Chr,
    LineComment,
    BlockComment,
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
        // La ligne s'achève à l'intérieur d'un littéral ouvert sur cette
        // même ligne : ses espaces finaux sont dans la chaîne.
        let opens_multiline_literal = matches!(state, Scan::Str | Scan::Chr);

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
        } else if opens_multiline_literal {
            // Ouverture d'un littéral multi-lignes : ré-indenter, sans toucher
            // à la fin de ligne.
            let start = line.len() - line.trim_start().len();
            out_lines.push(format!(
                "{}{}",
                "  ".repeat((depth - i64::from(starts_close)).max(0) as usize),
                &line[start..]
            ));
        } else {
            let effective = (depth - i64::from(starts_close)).max(0);
            out_lines.push(format!("{}{}", "  ".repeat(effective as usize), trimmed));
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
    fn block_comment_preserved() {
        let src =
            "karyam f() -> purnanka {\n/* debut\n     milieu } {\nfin */\npratigaccha 0;\n}\n";
        let out = format_source(src);
        assert!(out.contains("     milieu } {\n"), "{out}");
        assert!(out.contains("\n  pratigaccha 0;\n"), "{out}");
    }

    #[test]
    fn intra_line_content_is_preserved() {
        // Régressions d'un reflow heuristique retiré : chacune de ces lignes
        // valides doit ressortir identique (seule l'indentation change).
        let lines = [
            "mana x = 300 as! u8;",
            "mana y = 1.5e-2 + 1e+5;",
            "mana cafe\u{301} = 1;",
            "karyam g(x: ::a::T) -> purnanka { pratigaccha 0; }",
            "mana p = Pt{a:1,b:2};",
            "pratigaccha -1;",
            "\u{092e}\u{0941}\u{0926}\u{094d}\u{0930}\u{092f}(\"%ld\\n\", \u{0915}) \u{0965}",
        ];
        let src = format!(
            "karyam mukhyam() -> purnanka {{\n{}\n}}\n",
            lines.join("\n")
        );
        let out = format_source(&src);
        for line in lines {
            assert!(
                out.contains(&format!("\n  {line}\n")),
                "{line:?} altéré :\n{out}"
            );
        }
        assert_eq!(format_source(&out), out, "idempotent");
    }

    #[test]
    fn multiline_string_literal_is_intact() {
        // Les espaces finaux de la ligne d'ouverture sont dans la chaîne.
        let src = "karyam f() -> purnanka {\nmudraya(\"abc   \ndef\");\npratigaccha 0;   \n}\n";
        let expected =
            "karyam f() -> purnanka {\n  mudraya(\"abc   \ndef\");\n  pratigaccha 0;\n}\n";
        let out = format_source(src);
        assert_eq!(out, expected);
        assert_eq!(format_source(&out), out);
        // Ré-indentation de la ligne d'ouverture seulement.
        let src = "karyam f() -> purnanka {\n    yadi (satyam) {\nmudraya(\"x  \ny\");\n}\n}\n";
        let out = format_source(src);
        assert!(out.contains("\n    mudraya(\"x  \ny\");\n"), "{out}");
    }
}
