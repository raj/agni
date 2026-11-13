use crate::ast::*;
use crate::token::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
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
        let mut functions = Vec::new();
        while !self.check(&TokenKind::Eof) {
            functions.push(self.parse_function()?);
        }
        Ok(Program { functions })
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
                    other => return Err(format!("Paramètre invalide {:?} à {}:{}", other, p_tok.line, p_tok.col)),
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
        if self.match_token(&TokenKind::Arrow) {
            return_type = self.parse_type()?;
        }

        self.expect(&TokenKind::LBrace, "attendu '{' pour le corps de la fonction")?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant le corps de la fonction")?;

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
            TokenKind::Ident(ref s) => match s.as_str() {
                "purnanka" | "i64" | "int" | "ankah" => Ok(Type::Purnanka),
                "dashamsha" | "dashamshah" | "f64" | "float" | "double" => Ok(Type::Dashamsha),
                "satyam" | "bool" | "boolean" => Ok(Type::Satyam),
                "vakyam" | "string" | "str" => Ok(Type::Vakya),
                "shunyam" | "void" => Ok(Type::Shunyam),
                other => Err(format!("Type inconnu '{}' à {}:{}", other, tok.line, tok.col)),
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
            TokenKind::Ident(_) => {
                // Vérifie si c'est une assignation `x = expr;`
                if self.pos + 1 < self.tokens.len() && self.tokens[self.pos + 1].kind == TokenKind::Equal {
                    let tok = self.advance().clone();
                    let name = match tok.kind {
                        TokenKind::Ident(n) => n,
                        _ => unreachable!(),
                    };
                    self.advance(); // consume '='
                    let expr = self.parse_expr(0)?;
                    self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après l'assignation")?;
                    Ok(Statement::Assign { name, expr })
                } else {
                    let expr = self.parse_expr(0)?;
                    self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après l'expression")?;
                    Ok(Statement::Expr(expr))
                }
            }
            _ => {
                let expr = self.parse_expr(0)?;
                self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après l'instruction")?;
                Ok(Statement::Expr(expr))
            }
        }
    }

    fn parse_var_decl(&mut self) -> Result<Statement, String> {
        self.advance(); // consume 'mana'
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            other => return Err(format!("Nom de variable attendu, trouvé {:?} à {}:{}", other, name_tok.line, name_tok.col)),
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
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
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
                TokenKind::EqualEqual => (BinOp::Eq, 1, 2),
                TokenKind::BangEqual => (BinOp::Ne, 1, 2),
                TokenKind::Less => (BinOp::Lt, 3, 4),
                TokenKind::LessEqual => (BinOp::Le, 3, 4),
                TokenKind::Greater => (BinOp::Gt, 3, 4),
                TokenKind::GreaterEqual => (BinOp::Ge, 3, 4),
                TokenKind::Plus => (BinOp::Add, 5, 6),
                TokenKind::Minus => (BinOp::Sub, 5, 6),
                TokenKind::Star => (BinOp::Mul, 7, 8),
                TokenKind::Slash => (BinOp::Div, 7, 8),
                TokenKind::Percent => (BinOp::Mod, 7, 8),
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
        let tok = self.advance().clone();
        match tok.kind {
            TokenKind::IntLit(val) => Ok(Expr::Number(val)),
            TokenKind::FloatLit(val) => Ok(Expr::Float(val)),
            TokenKind::StringLit(s) => Ok(Expr::StringLit(s)),
            TokenKind::Satyam => Ok(Expr::BoolLit(true)),
            TokenKind::Mithya => Ok(Expr::BoolLit(false)),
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
            TokenKind::Ident(name) => {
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
                    self.expect(&TokenKind::RParen, "attendu ')' après les arguments")?;
                    Ok(Expr::Call { func: name, args })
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
                let inner = self.parse_expr(9)?;
                match inner {
                    Expr::Number(n) => Ok(Expr::Number(-n)),
                    Expr::Float(f) => Ok(Expr::Float(-f)),
                    other => Ok(Expr::Unary {
                        op: UnOp::Neg,
                        expr: Box::new(other),
                    }),
                }
            }
            other => Err(format!(
                "Expression attendue, trouvé {:?} à {}:{}",
                other, tok.line, tok.col
            )),
        }
    }
}
