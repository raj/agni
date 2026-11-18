use crate::ast::*;
use crate::token::{Token, TokenKind};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn token_to_name(tok: &Token) -> Option<String> {
    match &tok.kind {
        TokenKind::Ident(s) => Some(s.clone()),
        TokenKind::Shunyam => Some("शून्यम्".to_string()),
        TokenKind::Satyam => Some("सत्यम्".to_string()),
        TokenKind::Mithya => Some("मिथ्या".to_string()),
        TokenKind::Kshetram => Some("क्षेत्र".to_string()),
        _ => None,
    }
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    base_dir: Option<PathBuf>,
    imported_files: Rc<RefCell<HashSet<PathBuf>>>,
    import_stack: Vec<PathBuf>,
    /// Profondeur de boucles 'यावत्' (while) imbriquées en cours de parsing :
    /// 'त्यज' (tyaj / break) et 'पुनः' (punah / continue) ne sont valides
    /// qu'à l'intérieur d'une boucle. Remis à zéro dans les corps abaissés
    /// séparément (bras de परीक्ष, blocs असमकालिक).
    loop_depth: usize,
}

impl Parser {
    #[allow(dead_code)]
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            base_dir: None,
            imported_files: Rc::new(RefCell::new(HashSet::new())),
            import_stack: Vec::new(),
            loop_depth: 0,
        }
    }

    pub fn with_base_dir(tokens: Vec<Token>, base_dir: PathBuf) -> Self {
        Self {
            tokens,
            pos: 0,
            base_dir: Some(base_dir),
            imported_files: Rc::new(RefCell::new(HashSet::new())),
            import_stack: Vec::new(),
            loop_depth: 0,
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        self.peek_kind() == kind
    }

    fn match_token(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, msg: &str) -> Result<Token, String> {
        let tok = self.peek().clone();
        if &tok.kind == kind {
            self.advance();
            Ok(tok)
        } else {
            Err(format!(
                "Erreur de syntaxe à {}:{} : attendu {:?}, trouvé {:?} ({})",
                tok.line, tok.col, kind, tok.kind, msg
            ))
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, String> {
        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut traits = Vec::new();
        let mut impls = Vec::new();
        let mut functions = Vec::new();

        while !self.check(&TokenKind::Eof) {
            match self.peek_kind() {
                TokenKind::Rupam => {
                    structs.push(self.parse_struct()?);
                }
                TokenKind::Jati => {
                    enums.push(self.parse_enum()?);
                }
                TokenKind::Ayaata => {
                    self.parse_import(&mut structs, &mut enums, &mut traits, &mut impls, &mut functions)?;
                }
                TokenKind::Dharma => {
                    traits.push(self.parse_trait()?);
                }
                TokenKind::Karyam => {
                    functions.push(self.parse_function()?);
                }
                TokenKind::Sadhayati => {
                    impls.push(self.parse_impl()?);
                }
                TokenKind::Ident(_) => {
                    if self.pos + 1 < self.tokens.len()
                        && self.tokens[self.pos + 1].kind == TokenKind::Sadhayati
                    {
                        impls.push(self.parse_impl()?);
                    } else {
                        return Err(format!(
                            "Élément inattendu au niveau supérieur : {:?} à {}:{}",
                            self.peek_kind(),
                            self.peek().line,
                            self.peek().col
                        ));
                    }
                }
                TokenKind::Semicolon => {
                    self.advance();
                }
                other => {
                    return Err(format!(
                        "Élément inattendu au niveau supérieur : {:?} à {}:{}",
                        other,
                        self.peek().line,
                        self.peek().col
                    ));
                }
            }
        }

        Ok(Program {
            structs,
            enums,
            traits,
            impls,
            functions,
        })
    }

    fn parse_enum(&mut self) -> Result<EnumDef, String> {
        self.advance(); // consume 'jati'
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            other => return Err(format!("Nom de जाति (enum) attendu, trouvé {:?}", other)),
        };
        self.expect(&TokenKind::LBrace, "attendu '{' après le nom de जाति")?;
        let mut variants = Vec::new();
        if !self.check(&TokenKind::RBrace) {
            loop {
                let v_tok = self.advance().clone();
                let v_name = match token_to_name(&v_tok) {
                    Some(n) => n,
                    None => return Err(format!("Nom de variante d'enum attendu, trouvé {:?}", v_tok.kind)),
                };
                let mut payload_ty = None;
                if self.match_token(&TokenKind::LParen) {
                    payload_ty = Some(self.parse_type()?);
                    self.expect(&TokenKind::RParen, "attendu ')' après le type de la variante")?;
                }
                variants.push(EnumVariant { name: v_name, payload_ty });
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant la जाति")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(EnumDef { name, variants })
    }

    fn parse_import(
        &mut self,
        structs: &mut Vec<StructDef>,
        enums: &mut Vec<EnumDef>,
        traits: &mut Vec<TraitDef>,
        impls: &mut Vec<ImplBlock>,
        functions: &mut Vec<Function>,
    ) -> Result<(), String> {
        self.advance(); // consume 'aayaata'
        let path_tok = self.advance().clone();
        let path_str = match path_tok.kind {
            TokenKind::StringLit(s) => s,
            other => return Err(format!("Chemin de fichier attendu sous forme de chaîne après 'आयात', trouvé {:?}", other)),
        };
        self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après आयात")?;

        let raw_path = Path::new(&path_str);
        let resolved_path = if raw_path.is_relative() {
            let candidate = if let Some(ref base) = self.base_dir {
                base.join(raw_path)
            } else {
                raw_path.to_path_buf()
            };
            if candidate.exists() {
                candidate
            } else if raw_path.exists() {
                // Repli sur le répertoire racine du projet / CWD (notamment pour "std/...")
                raw_path.to_path_buf()
            } else {
                candidate
            }
        } else {
            raw_path.to_path_buf()
        };

        let canonical = match std::fs::canonicalize(&resolved_path) {
            Ok(p) => p,
            Err(_) => resolved_path.clone(),
        };

        // Détection d'import circulaire
        if self.import_stack.contains(&canonical) {
            return Err(format!(
                "Import circulaire détecté : le fichier '{}' ({:?}) est déjà en cours d'analyse",
                path_str, canonical
            ));
        }

        // Déduplication : si le fichier a déjà été importé, ignorer sans erreur
        if self.imported_files.borrow().contains(&canonical) {
            return Ok(());
        }
        self.imported_files.borrow_mut().insert(canonical.clone());

        let code = std::fs::read_to_string(&resolved_path)
            .map_err(|e| format!("Impossible d'importer le module '{}' ({:?}): {}", path_str, resolved_path, e))?;
        let mut lexer = crate::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize()?;

        let sub_base = resolved_path.parent().map(|p| p.to_path_buf());
        let mut sub_stack = self.import_stack.clone();
        sub_stack.push(canonical);

        let mut sub_parser = Parser {
            tokens,
            pos: 0,
            base_dir: sub_base,
            imported_files: Rc::clone(&self.imported_files),
            import_stack: sub_stack,
            loop_depth: 0,
        };
        let imported_prog = sub_parser.parse_program()?;

        structs.extend(imported_prog.structs);
        enums.extend(imported_prog.enums);
        traits.extend(imported_prog.traits);
        impls.extend(imported_prog.impls);
        functions.extend(imported_prog.functions);

        Ok(())
    }

    fn parse_struct(&mut self) -> Result<StructDef, String> {
        self.expect(&TokenKind::Rupam, "attendu mot-clé 'रूपम्' ou 'rupam'")?;
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            TokenKind::Kshetram => "क्षेत्र".to_string(),
            other => {
                return Err(format!(
                    "Nom de structure attendu, trouvé {:?} à {}:{}",
                    other, name_tok.line, name_tok.col
                ))
            }
        };

        self.expect(&TokenKind::LBrace, "attendu '{' après le nom de structure")?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let f_tok = self.advance().clone();
            let f_name = match f_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de champ attendu, trouvé {:?} à {}:{}",
                        other, f_tok.line, f_tok.col
                    ))
                }
            };

            self.expect(&TokenKind::Colon, "attendu ':' après le nom de champ")?;
            let ty = self.parse_type()?;
            fields.push(StructField { name: f_name, ty });

            if !self.match_token(&TokenKind::Comma) {
                self.match_token(&TokenKind::Semicolon);
            }
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant la structure")?;
        self.match_token(&TokenKind::Semicolon);

        Ok(StructDef { name, fields })
    }

    fn parse_trait(&mut self) -> Result<TraitDef, String> {
        self.expect(&TokenKind::Dharma, "attendu mot-clé 'धर्म' ou 'dharma'")?;
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            TokenKind::Kshetram => "क्षेत्र".to_string(),
            other => {
                return Err(format!(
                    "Nom de trait attendu, trouvé {:?} à {}:{}",
                    other, name_tok.line, name_tok.col
                ))
            }
        };

        self.expect(&TokenKind::LBrace, "attendu '{' après le nom du trait")?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            self.expect(
                &TokenKind::Karyam,
                "attendu 'कार्यम्' pour déclarer une méthode de trait",
            )?;
            let m_name_tok = self.advance().clone();
            let m_name = match m_name_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de méthode attendu, trouvé {:?} à {}:{}",
                        other, m_name_tok.line, m_name_tok.col
                    ))
                }
            };

            self.expect(&TokenKind::LParen, "attendu '(' après le nom de méthode")?;
            let mut params = Vec::new();
            if !self.check(&TokenKind::RParen) {
                loop {
                    let p_tok = self.advance().clone();
                    let p_name = match p_tok.kind {
                        TokenKind::Ident(n) => n,
                        other => {
                            return Err(format!(
                                "Paramètre invalide {:?} à {}:{}",
                                other, p_tok.line, p_tok.col
                            ))
                        }
                    };

                    let mut p_type = Type::Purnanka;
                    if self.match_token(&TokenKind::Colon) || self.match_token(&TokenKind::Arrow) {
                        p_type = self.parse_type()?;
                    }

                    params.push(Param {
                        name: p_name,
                        ty: p_type,
                    });

                    if !self.match_token(&TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.expect(&TokenKind::RParen, "attendu ')' après les paramètres")?;

            let mut return_type = Type::Shunyam;
            if self.match_token(&TokenKind::Arrow) || self.match_token(&TokenKind::Colon) {
                return_type = self.parse_type()?;
            }

            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après la signature de la méthode",
            )?;

            methods.push(MethodSignature {
                name: m_name,
                params,
                return_type,
            });
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant le trait")?;
        self.match_token(&TokenKind::Semicolon);

        Ok(TraitDef { name, methods })
    }

    fn parse_impl(&mut self) -> Result<ImplBlock, String> {
        let (struct_name, trait_name) = if self.check(&TokenKind::Sadhayati) {
            self.advance(); // consume 'sadhayati'
            let s_tok = self.advance().clone();
            let s_name = match s_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de structure attendu après sadhayati, trouvé {:?} à {}:{}",
                        other, s_tok.line, s_tok.col
                    ))
                }
            };
            let mut t_name = None;
            if let TokenKind::Ident(_) = self.peek_kind() {
                if let TokenKind::Ident(n) = self.advance().kind {
                    t_name = Some(n);
                }
            }
            (s_name, t_name)
        } else {
            // StructName sadhayati TraitName
            let s_tok = self.advance().clone();
            let s_name = match s_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de structure attendu, trouvé {:?} à {}:{}",
                        other, s_tok.line, s_tok.col
                    ))
                }
            };
            self.expect(&TokenKind::Sadhayati, "attendu 'साधयति' ou 'sadhayati'")?;
            let mut t_name = None;
            if let TokenKind::Ident(_) = self.peek_kind() {
                if let TokenKind::Ident(n) = self.advance().kind {
                    t_name = Some(n);
                }
            }
            (s_name, t_name)
        };

        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour le bloc d'implémentation",
        )?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            methods.push(self.parse_function()?);
            self.match_token(&TokenKind::Semicolon);
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le bloc d'implémentation",
        )?;
        self.match_token(&TokenKind::Semicolon);

        Ok(ImplBlock {
            struct_name,
            trait_name,
            methods,
        })
    }

    fn parse_function(&mut self) -> Result<Function, String> {
        self.expect(&TokenKind::Karyam, "attendu mot-clé 'कार्यम्' ou 'karyam'")?;

        // Nom de la fonction (soit un identifiant, soit 'mukhyam' / 'मुख्यम्' qui correspond à main)
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Mukhyam => "main".to_string(),
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de fonction invalide {:?} à {}:{}",
                    other, name_tok.line, name_tok.col
                ))
            }
        };

        self.expect(&TokenKind::LParen, "attendu '(' après le nom de fonction")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                let p_tok = self.advance().clone();
                let p_name = match p_tok.kind {
                    TokenKind::Ident(n) => n,
                    other => {
                        return Err(format!(
                            "Paramètre invalide {:?} à {}:{}",
                            other, p_tok.line, p_tok.col
                        ))
                    }
                };

                let mut p_type = Type::Purnanka;
                if self.match_token(&TokenKind::Colon) || self.match_token(&TokenKind::Arrow) {
                    p_type = self.parse_type()?;
                }

                params.push(Param {
                    name: p_name,
                    ty: p_type,
                });

                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "attendu ')' après les paramètres")?;

        let mut return_type = Type::Shunyam;
        if self.match_token(&TokenKind::Arrow) || self.match_token(&TokenKind::Colon) {
            return_type = self.parse_type()?;
        }

        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour le corps de la fonction",
        )?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le corps de la fonction",
        )?;

        Ok(Function {
            name,
            params,
            return_type,
            body,
        })
    }

    fn parse_type(&mut self) -> Result<Type, String> {
        let tok = self.advance().clone();
        match tok.kind {
            TokenKind::Purnanka => Ok(Type::Purnanka),
            TokenKind::Dashamsha => Ok(Type::Dashamsha),
            TokenKind::Satyam => Ok(Type::Satyam),
            TokenKind::Vakya => Ok(Type::Vakya),
            TokenKind::Shunyam => Ok(Type::Shunyam),
            TokenKind::Shreni => {
                if self.match_token(&TokenKind::LBracket) {
                    let inner = self.parse_type()?;
                    self.expect(&TokenKind::RBracket, "attendu ']' après le type d'élément de श्रेणी")?;
                    Ok(Type::Shreni(Box::new(inner)))
                } else {
                    Ok(Type::Shreni(Box::new(Type::Purnanka)))
                }
            }
            TokenKind::LBracket => {
                let inner = self.parse_type()?;
                self.expect(&TokenKind::RBracket, "attendu ']' après le type d'élément")?;
                Ok(Type::Shreni(Box::new(inner)))
            }
            TokenKind::Ident(ref s) => match s.as_str() {
                "purnanka" | "i64" | "int" | "ankah" | "पूर्णाङ्कः" => Ok(Type::Purnanka),
                "dashamsha" | "dashamshah" | "f64" | "float" | "double" | "दशांशः" => Ok(Type::Dashamsha),
                "satyam" | "bool" | "boolean" | "सत्यम्" => Ok(Type::Satyam),
                "vakyam" | "string" | "str" | "वाक्यम्" => Ok(Type::Vakya),
                "shunyam" | "void" | "शून्यम्" => Ok(Type::Shunyam),
                "shreni" | "श्रेणी" => {
                    if self.match_token(&TokenKind::LBracket) {
                        let inner = self.parse_type()?;
                        self.expect(&TokenKind::RBracket, "attendu ']' après le type d'élément de श्रेणी")?;
                        Ok(Type::Shreni(Box::new(inner)))
                    } else {
                        Ok(Type::Shreni(Box::new(Type::Purnanka)))
                    }
                }
                _ => Ok(Type::Custom(s.clone())),
            },
            other => Err(format!("Type inconnu {:?} à {}:{}", other, tok.line, tok.col)),
        }
    }

    fn parse_statement(&mut self) -> Result<Statement, String> {
        match self.peek_kind() {
            TokenKind::Mana => self.parse_var_decl(),
            TokenKind::Yadi => self.parse_if(),
            TokenKind::Yavat => self.parse_while(),
            TokenKind::Pratigaccha => self.parse_return(),
            TokenKind::Pariksha => self.parse_match(),
            TokenKind::Asamakalika => self.parse_async(),
            TokenKind::Preshaya => self.parse_chan_send(),
            TokenKind::Tyaj => {
                let tok = self.advance().clone();
                self.expect(
                    &TokenKind::Semicolon,
                    "attendu ';' ou '॥' après 'त्यज' (tyaj / break)",
                )?;
                if self.loop_depth == 0 {
                    return Err(format!(
                        "Erreur à {}:{} : 'त्यज' (tyaj / break) utilisé en dehors d'une boucle 'यावत्' (while)",
                        tok.line, tok.col
                    ));
                }
                Ok(Statement::Break)
            }
            TokenKind::Punah => {
                let tok = self.advance().clone();
                self.expect(
                    &TokenKind::Semicolon,
                    "attendu ';' ou '॥' après 'पुनः' (punah / continue)",
                )?;
                if self.loop_depth == 0 {
                    return Err(format!(
                        "Erreur à {}:{} : 'पुनः' (punah / continue) utilisé en dehors d'une boucle 'यावत्' (while)",
                        tok.line, tok.col
                    ));
                }
                Ok(Statement::Continue)
            }
            TokenKind::Kshetram => {
                if self.pos + 1 < self.tokens.len() && self.tokens[self.pos + 1].kind == TokenKind::LBrace {
                    self.parse_scope()
                } else {
                    self.parse_expr_or_assign()
                }
            }
            _ => self.parse_expr_or_assign(),
        }
    }

    fn parse_match(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'pariksha'
        let has_paren = self.match_token(&TokenKind::LParen);
        let expr = self.parse_expr(0)?;
        if has_paren {
            self.expect(&TokenKind::RParen, "attendu ')' après l'expression de परीक्ष")?;
        }
        self.expect(&TokenKind::LBrace, "attendu '{' pour ouvrir le bloc परीक्ष")?;
        let mut arms = Vec::new();
        // Sécurité IR : les bras d'un परीक्ष sont abaissés comme blocs séparés
        // (switch + merge) — 'त्यज' / 'पुनः' y référenceraient des labels hors
        // de portée ; on les rejette à la parse avec un message clair.
        let saved_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let arm = self.parse_match_arm()?;
            arms.push(arm);
            self.match_token(&TokenKind::Comma);
        }
        self.loop_depth = saved_loop_depth;
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer le bloc परीक्ष")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(Statement::Match { expr, arms })
    }

    fn parse_match_arm(&mut self) -> Result<MatchArm, String> {
        if self.match_token(&TokenKind::Underscore) || self.match_token(&TokenKind::Anyatha) {
            self.expect(&TokenKind::FatArrow, "attendu '=>' après '_'")?;
            let body = self.parse_block_or_statement()?;
            return Ok(MatchArm {
                enum_name: None,
                variant: "_".to_string(),
                bind_var: None,
                is_wildcard: true,
                body,
            });
        }

        let first_tok = self.advance().clone();
        let first_name = match token_to_name(&first_tok) {
            Some(n) => n,
            None => return Err(format!("Nom de motif attendu dans परीक्ष, trouvé {:?}", first_tok.kind)),
        };

        let (enum_name, variant) = if self.match_token(&TokenKind::DoubleColon) {
            let v_tok = self.advance().clone();
            let v_name = match token_to_name(&v_tok) {
                Some(n) => n,
                None => return Err(format!("Nom de variante attendu après '::', trouvé {:?}", v_tok.kind)),
            };
            (Some(first_name), v_name)
        } else {
            (None, first_name)
        };

        let mut bind_var = None;
        if self.match_token(&TokenKind::LParen) {
            let b_tok = self.advance().clone();
            let b_name = match b_tok.kind {
                TokenKind::Ident(n) => n,
                other => return Err(format!("Nom de variable attendu pour lier la valeur, trouvé {:?}", other)),
            };
            bind_var = Some(b_name);
            self.expect(&TokenKind::RParen, "attendu ')' après le nom de variable")?;
        }

        self.expect(&TokenKind::FatArrow, "attendu '=>' dans la branche परीक्ष")?;
        let body = self.parse_block_or_statement()?;

        Ok(MatchArm {
            enum_name,
            variant,
            bind_var,
            is_wildcard: false,
            body,
        })
    }

    fn parse_block_or_statement(&mut self) -> Result<Vec<Statement>, String> {
        if self.match_token(&TokenKind::LBrace) {
            let mut stmts = Vec::new();
            while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                stmts.push(self.parse_statement()?);
            }
            self.expect(&TokenKind::RBrace, "attendu '}' fermant le bloc")?;
            Ok(stmts)
        } else {
            let s = self.parse_statement()?;
            Ok(vec![s])
        }
    }

    fn parse_async(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'asamakalika'
        self.expect(&TokenKind::LBrace, "attendu '{' après 'असमकालिक'")?;
        let mut body = Vec::new();
        // Sécurité IR : le corps d'un 'असमकालिक' est abaissé dans une fonction
        // séparée — un 'त्यज' / 'पुनः' y serait un branchement vers un label
        // d'une autre fonction ; on le rejette à la parse avec un message clair.
        let saved_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.loop_depth = saved_loop_depth;
        self.expect(&TokenKind::RBrace, "attendu '}' fermant le bloc 'असमकालिक'")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(Statement::Async { task_var: None, body })
    }

    fn parse_chan_send(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'preshaya'
        self.expect(&TokenKind::LParen, "attendu '(' après 'प्रेषय'")?;
        let channel = self.parse_expr(0)?;
        self.expect(&TokenKind::Comma, "attendu ',' entre le canal et la valeur")?;
        let expr = self.parse_expr(0)?;
        self.expect(&TokenKind::RParen, "attendu ')' après la valeur")?;
        self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après प्रेषय")?;
        Ok(Statement::ChanSend { channel, expr })
    }

    fn parse_expr_or_assign(&mut self) -> Result<Statement, String> {
        let expr = self.parse_expr(0)?;
        if self.match_token(&TokenKind::Equal) {
            let rhs = self.parse_expr(0)?;
            self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après l'assignation")?;
            match expr {
                Expr::Variable(name) => Ok(Statement::Assign { name, expr: rhs }),
                Expr::FieldAccess { object, field } => {
                    Ok(Statement::FieldAssign {
                        object: *object,
                        field,
                        expr: rhs,
                    })
                }
                Expr::IndexAccess { array, index } => {
                    Ok(Statement::IndexAssign {
                        array: *array,
                        index: *index,
                        expr: rhs,
                    })
                }
                other => Err(format!("Cible d'assignation invalide : {:?}", other)),
            }
        } else {
            self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après l'instruction")?;
            Ok(Statement::Expr(expr))
        }
    }

    fn parse_scope(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'kshetram' / 'क्षेत्र'
        self.expect(&TokenKind::LBrace, "attendu '{' pour ouvrir le bloc 'क्षेत्र'")?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer le bloc 'क्षेत्र'")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(Statement::Scope(body))
    }

    fn parse_var_decl(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'mana'
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            TokenKind::Kshetram => "क्षेत्र".to_string(),
            other => {
                return Err(format!(
                    "Nom de variable attendu, trouvé {:?} à {}:{}",
                    other, name_tok.line, name_tok.col
                ))
            }
        };

        let mut ty = None;
        if self.match_token(&TokenKind::Colon) || self.match_token(&TokenKind::Arrow) {
            ty = Some(self.parse_type()?);
        }

        self.expect(&TokenKind::Equal, "attendu '=' pour initialiser la variable")?;
        let init = self.parse_expr(0)?;
        self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après la déclaration")?;

        Ok(Statement::VarDecl { name, ty, init })
    }

    fn parse_if(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'yadi'

        let has_paren = self.match_token(&TokenKind::LParen);
        let cond = self.parse_expr(0)?;
        if has_paren {
            self.expect(&TokenKind::RParen, "attendu ')' après la condition du si")?;
        }

        // Le mot-clé 'tarhi' (तर्हि / then) est optionnel avant l'accolade
        self.match_token(&TokenKind::Tarhi);

        self.expect(&TokenKind::LBrace, "attendu '{' pour le bloc alors")?;
        let mut then_branch = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            then_branch.push(self.parse_statement()?);
        }
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer le bloc alors")?;

        let mut else_branch = None;
        if self.match_token(&TokenKind::Anyatha) {
            self.expect(&TokenKind::LBrace, "attendu '{' pour le bloc sinon")?;
            let mut else_stmts = Vec::new();
            while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                else_stmts.push(self.parse_statement()?);
            }
            self.expect(&TokenKind::RBrace, "attendu '}' pour fermer le bloc sinon")?;
            else_branch = Some(else_stmts);
        }

        Ok(Statement::If {
            cond,
            then_branch,
            else_branch,
        })
    }

    fn parse_while(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'yavat'

        let has_paren = self.match_token(&TokenKind::LParen);
        let cond = self.parse_expr(0)?;
        if has_paren {
            self.expect(&TokenKind::RParen, "attendu ')' après la condition du tant que")?;
        }

        self.expect(&TokenKind::LBrace, "attendu '{' pour le corps de la boucle")?;
        let mut body = Vec::new();
        // 'त्यज' / 'पुनः' sont licites dans le corps de cette boucle.
        self.loop_depth += 1;
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.loop_depth -= 1;
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer la boucle")?;

        Ok(Statement::While { cond, body })
    }

    fn parse_return(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'pratigaccha'
        let expr = if self.check(&TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expr(0)?)
        };
        self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après return")?;
        Ok(Statement::Return(expr))
    }

    // Parsing d'expressions avec table de précédence
    fn parse_expr(&mut self, min_bp: u8) -> Result<Expr, String> {
        let mut lhs = self.parse_primary()?;

        loop {
            let (op, l_bp, r_bp) = match self.peek_kind() {
                TokenKind::LogicalOr => (BinOp::Or, 1, 2),
                TokenKind::LogicalAnd => (BinOp::And, 3, 4),
                TokenKind::BitOr => (BinOp::BitOr, 5, 6),
                TokenKind::BitXor => (BinOp::BitXor, 7, 8),
                TokenKind::BitAnd => (BinOp::BitAnd, 9, 10),
                TokenKind::EqualEqual => (BinOp::Eq, 11, 12),
                TokenKind::BangEqual => (BinOp::Ne, 11, 12),
                TokenKind::Less => (BinOp::Lt, 13, 14),
                TokenKind::LessEqual => (BinOp::Le, 13, 14),
                TokenKind::Greater => (BinOp::Gt, 13, 14),
                TokenKind::GreaterEqual => (BinOp::Ge, 13, 14),
                TokenKind::Shl => (BinOp::Shl, 15, 16),
                TokenKind::Shr => (BinOp::Shr, 15, 16),
                TokenKind::Plus => (BinOp::Add, 17, 18),
                TokenKind::Minus => (BinOp::Sub, 17, 18),
                TokenKind::Star => (BinOp::Mul, 19, 20),
                TokenKind::Slash => (BinOp::Div, 19, 20),
                TokenKind::Percent => (BinOp::Mod, 19, 20),
                _ => break,
            };

            if l_bp < min_bp {
                break;
            }

            self.advance(); // consume operator
            let rhs = self.parse_expr(r_bp)?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }

        Ok(lhs)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_base_primary()?;

        // Postfix loop : .field, .method(...) ou [index]
        loop {
            if self.match_token(&TokenKind::Dot) {
                let member_tok = self.advance().clone();
                let member_name = match member_tok.kind {
                    TokenKind::Ident(n) => n,
                    other => {
                        return Err(format!(
                            "Nom de champ ou de méthode attendu après '.', trouvé {:?} à {}:{}",
                            other, member_tok.line, member_tok.col
                        ))
                    }
                };

                if self.match_token(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expr(0)?);
                            if !self.match_token(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RParen, "attendu ')' après les arguments de méthode")?;
                    expr = Expr::MethodCall {
                        object: Box::new(expr),
                        method: member_name,
                        args,
                    };
                } else {
                    expr = Expr::FieldAccess {
                        object: Box::new(expr),
                        field: member_name,
                    };
                }
            } else if self.match_token(&TokenKind::LBracket) {
                let index = self.parse_expr(0)?;
                self.expect(&TokenKind::RBracket, "attendu ']' après l'index du tableau")?;
                expr = Expr::IndexAccess {
                    array: Box::new(expr),
                    index: Box::new(index),
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn parse_base_primary(&mut self) -> Result<Expr, String> {
        let tok = self.advance().clone();
        match tok.kind {
            TokenKind::IntLit(val) => Ok(Expr::Number(val)),
            TokenKind::FloatLit(val) => Ok(Expr::Float(val)),
            TokenKind::StringLit(s) => Ok(Expr::StringLit(s)),
            TokenKind::Satyam => Ok(Expr::BoolLit(true)),
            TokenKind::Mithya => Ok(Expr::BoolLit(false)),
            TokenKind::Idam => Ok(Expr::Idam),
            TokenKind::Kshetram => Ok(Expr::Variable("क्षेत्र".to_string())),
            TokenKind::LBracket => {
                let mut elements = Vec::new();
                if !self.check(&TokenKind::RBracket) {
                    loop {
                        elements.push(self.parse_expr(0)?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RBracket, "attendu ']' pour fermer le tableau")?;
                Ok(Expr::ArrayLit(elements))
            }
            TokenKind::Mudraya => {
                // मुद्रय(...) correspond à mudraya(args...)
                self.expect(&TokenKind::LParen, "attendu '(' après 'मुद्रय'")?;
                let mut args = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        args.push(self.parse_expr(0)?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RParen, "attendu ')' après les arguments de मुद्रय")?;
                Ok(Expr::Call {
                    func: "mudraya".to_string(),
                    args,
                })
            }
            TokenKind::Pratikshasva => {
                self.expect(&TokenKind::LParen, "attendu '(' après 'प्रतीक्षस्व'")?;
                let e = self.parse_expr(0)?;
                self.expect(&TokenKind::RParen, "attendu ')' après l'expression de प्रतीक्षस्व")?;
                Ok(Expr::Await(Box::new(e)))
            }
            TokenKind::Svikuru => {
                self.expect(&TokenKind::LParen, "attendu '(' après 'स्वीकुरु'")?;
                let ch = self.parse_expr(0)?;
                self.expect(&TokenKind::RParen, "attendu ')' après le canal de स्वीकुरु")?;
                Ok(Expr::ChanRecv(Box::new(ch)))
            }
            TokenKind::Samarpana => {
                if self.match_token(&TokenKind::LParen) {
                    self.expect(&TokenKind::RParen, "attendu ')' après 'समर्पण'")?;
                }
                Ok(Expr::Call {
                    func: "samarpana".to_string(),
                    args: Vec::new(),
                })
            }
            TokenKind::Ident(name) => {
                if self.match_token(&TokenKind::DoubleColon) {
                    let v_tok = self.advance().clone();
                    let v_name = match token_to_name(&v_tok) {
                        Some(n) => n,
                        None => return Err(format!("Nom de variante attendu après '::', trouvé {:?}", v_tok.kind)),
                    };
                    let payload = if self.match_token(&TokenKind::LParen) {
                        let p = self.parse_expr(0)?;
                        self.expect(&TokenKind::RParen, "attendu ')' après la valeur de variante")?;
                        Some(Box::new(p))
                    } else {
                        None
                    };
                    Ok(Expr::EnumVariant {
                        enum_name: name,
                        variant: v_name,
                        payload,
                    })
                } else if self.match_token(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expr(0)?);
                            if !self.match_token(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RParen, "attendu ')' après les arguments")?;
                    Ok(Expr::Call { func: name, args })
                } else if self.check(&TokenKind::LBrace) && self.looks_like_struct_init() {
                    self.advance(); // consume '{'
                    let mut fields = Vec::new();
                    if !self.check(&TokenKind::RBrace) {
                        loop {
                            let f_tok = self.advance().clone();
                            let f_name = match f_tok.kind {
                                TokenKind::Ident(n) => n,
                                other => {
                                    return Err(format!(
                                        "Nom de champ attendu, trouvé {:?} à {}:{}",
                                        other, f_tok.line, f_tok.col
                                    ))
                                }
                            };
                            self.expect(&TokenKind::Colon, "attendu ':' après le nom de champ")?;
                            let f_expr = self.parse_expr(0)?;
                            fields.push((f_name, f_expr));
                            if !self.match_token(&TokenKind::Comma) {
                                self.match_token(&TokenKind::Semicolon);
                                if self.check(&TokenKind::RBrace) {
                                    break;
                                }
                            }
                        }
                    }
                    self.expect(
                        &TokenKind::RBrace,
                        "attendu '}' fermant l'instanciation de structure",
                    )?;
                    Ok(Expr::StructInit { name, fields })
                } else {
                    Ok(Expr::Variable(name))
                }
            }
            TokenKind::LParen => {
                let inner = self.parse_expr(0)?;
                self.expect(&TokenKind::RParen, "attendu ')' fermante")?;
                Ok(inner)
            }
            TokenKind::Minus => {
                // Moins unaire
                let inner = self.parse_expr(17)?;
                match inner {
                    Expr::Number(n) => Ok(Expr::Number(-n)),
                    Expr::Float(f) => Ok(Expr::Float(-f)),
                    other => Ok(Expr::Unary {
                        op: UnOp::Neg,
                        expr: Box::new(other),
                    }),
                }
            }
            TokenKind::BitNot => {
                // NON bit à bit unaire (~) : même niveau de liaison que le moins unaire
                let inner = self.parse_expr(17)?;
                Ok(Expr::Unary {
                    op: UnOp::BitNot,
                    expr: Box::new(inner),
                })
            }
            other => Err(format!(
                "Expression attendue, trouvé {:?} à {}:{}",
                other, tok.line, tok.col
            )),
        }
    }

    fn looks_like_struct_init(&self) -> bool {
        let next_pos = self.pos + 1;
        if next_pos >= self.tokens.len() {
            return false;
        }
        match &self.tokens[next_pos].kind {
            TokenKind::RBrace => true,
            TokenKind::Ident(_) => {
                let next2 = next_pos + 1;
                next2 < self.tokens.len() && self.tokens[next2].kind == TokenKind::Colon
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_circular_import_detection() {
        let temp_dir = std::env::temp_dir().join("agni_test_circ");
        let _ = std::fs::create_dir_all(&temp_dir);
        let a_path = temp_dir.join("a.ag");
        let b_path = temp_dir.join("b.ag");

        let _ = std::fs::write(&a_path, format!("आयात {:?} ;\nकार्यम् मुख्यम्() -> पूर्णाङ्कः {{ प्रतिगच्छ ० ; }}\n", b_path.to_str().unwrap()));
        let _ = std::fs::write(&b_path, format!("आयात {:?} ;\n", a_path.to_str().unwrap()));

        let code = std::fs::read_to_string(&a_path).unwrap();
        let mut lexer = crate::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::with_base_dir(tokens, temp_dir.clone());
        let res = parser.parse_program();

        assert!(res.is_err(), "L'import circulaire aurait dû lever une erreur");
        let err = res.err().unwrap();
        assert!(err.contains("Import circulaire détecté"), "Message d'erreur inattendu : {}", err);

        let _ = std::fs::remove_file(a_path);
        let _ = std::fs::remove_file(b_path);
        let _ = std::fs::remove_dir(temp_dir);
    }

    #[test]
    fn test_duplicate_import_deduplication() {
        let temp_dir = std::env::temp_dir().join("agni_test_dup");
        let _ = std::fs::create_dir_all(&temp_dir);
        let helper_path = temp_dir.join("helper.ag");
        let main_path = temp_dir.join("main.ag");

        let _ = std::fs::write(&helper_path, "कार्यम् सहाय्य() -> पूर्णाङ्कः { प्रतिगच्छ ४२ ; }\n");
        let helper_str = helper_path.to_str().unwrap();
        let _ = std::fs::write(
            &main_path,
            format!("आयात {:?} ;\nआयात {:?} ;\nकार्यम् मुख्यम्() -> पूर्णाङ्कः {{ प्रतिगच्छ सहाय्य() ; }}\n", helper_str, helper_str),
        );

        let code = std::fs::read_to_string(&main_path).unwrap();
        let mut lexer = crate::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::with_base_dir(tokens, temp_dir.clone());
        let prog = parser.parse_program().expect("Le double import identique aurait dû être dédupliqué");

        // Vérifier qu'il n'y a qu'une seule fonction सहाय्य
        let helper_count = prog.functions.iter().filter(|f| f.name == "सहाय्य").count();
        assert_eq!(helper_count, 1, "La fonction 'सहाय्य' doit exister exactement une fois");

        let _ = std::fs::remove_file(helper_path);
        let _ = std::fs::remove_file(main_path);
        let _ = std::fs::remove_dir(temp_dir);
    }
}
