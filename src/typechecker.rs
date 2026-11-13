use crate::ast::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FunctionSignature {
    pub _name: String,
    pub _param_names: Vec<String>,
    pub param_types: Vec<Type>,
    pub return_type: Type,
}

pub struct TypeChecker {
    functions: HashMap<String, FunctionSignature>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            functions: HashMap::new(),
        }
    }

    pub fn check(mut self, program: &Program) -> Result<(), String> {
        // Étape 1 : Collecter et enregistrer toutes les signatures de fonctions
        for func in &program.functions {
            if self.functions.contains_key(&func.name) {
                return Err(format!(
                    "Erreur de typage : la fonction '{}' est déclarée plusieurs fois",
                    func.name
                ));
            }

            let mut param_names = Vec::new();
            let mut param_types = Vec::new();
            let mut seen_params = std::collections::HashSet::new();

            for p in &func.params {
                if !seen_params.insert(&p.name) {
                    return Err(format!(
                        "Erreur de typage : paramètre en double '{}' dans la fonction '{}'",
                        p.name, func.name
                    ));
                }
                param_names.push(p.name.clone());
                param_types.push(p.ty.clone());
            }

            self.functions.insert(
                func.name.clone(),
                FunctionSignature {
                    _name: func.name.clone(),
                    _param_names: param_names,
                    param_types,
                    return_type: func.return_type.clone(),
                },
            );
        }

        // Vérifier la présence de la fonction principale (main / mukhyam)
        if !self.functions.contains_key("main") {
            return Err("Erreur de typage : la fonction principale 'मुख्यम्' (main) est absente du programme".to_string());
        }

        // Étape 2 : Vérifier le corps de chaque fonction
        for func in &program.functions {
            self.check_function(func)?;
        }

        Ok(())
    }

    fn check_function(&self, func: &Function) -> Result<(), String> {
        let mut scope: HashMap<String, Type> = HashMap::new();

        // Insérer les paramètres dans le scope local
        for p in &func.params {
            scope.insert(p.name.clone(), p.ty.clone());
        }

        for stmt in &func.body {
            self.check_statement(stmt, &mut scope, &func.return_type, &func.name)?;
        }

        Ok(())
    }

    fn check_statement(
        &self,
        stmt: &Statement,
        scope: &mut HashMap<String, Type>,
        ret_type: &Type,
        fn_name: &str,
    ) -> Result<(), String> {
        match stmt {
            Statement::VarDecl { name, ty, init } => {
                let init_ty = self.check_expr(init, scope)?;
                if init_ty == Type::Shunyam {
                    return Err(format!(
                        "Erreur de typage : impossible d'assigner une expression de type 'शून्यम्' (void) à la variable '{}'",
                        name
                    ));
                }
                if let Some(declared_ty) = ty {
                    if &init_ty != declared_ty {
                        return Err(format!(
                            "Incohérence de type pour la variable '{}' : type déclaré '{}', mais la valeur fournie est de type '{}'",
                            name, declared_ty, init_ty
                        ));
                    }
                }
                let actual_ty = ty.clone().unwrap_or(init_ty);
                scope.insert(name.clone(), actual_ty);
                Ok(())
            }
            Statement::Assign { name, expr } => {
                let var_ty = scope.get(name).cloned().ok_or_else(|| {
                    format!("Variable non déclarée : '{}'", name)
                })?;
                let expr_ty = self.check_expr(expr, scope)?;
                if expr_ty != var_ty {
                    return Err(format!(
                        "Incohérence de type lors de l'assignation à '{}' : la variable est de type '{}', mais l'expression assignée est de type '{}'",
                        name, var_ty, expr_ty
                    ));
                }
                Ok(())
            }
            Statement::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_ty = self.check_expr(cond, scope)?;
                if cond_ty != Type::Satyam && cond_ty != Type::Purnanka {
                    return Err(format!(
                        "Incohérence de type : la condition du 'यदि' (si) doit être un booléen ('सत्यम्') ou un entier, mais a pour type '{}'",
                        cond_ty
                    ));
                }
                let mut then_scope = scope.clone();
                for s in then_branch {
                    self.check_statement(s, &mut then_scope, ret_type, fn_name)?;
                }
                if let Some(else_stmts) = else_branch {
                    let mut else_scope = scope.clone();
                    for s in else_stmts {
                        self.check_statement(s, &mut else_scope, ret_type, fn_name)?;
                    }
                }
                Ok(())
            }
            Statement::While { cond, body } => {
                let cond_ty = self.check_expr(cond, scope)?;
                if cond_ty != Type::Satyam && cond_ty != Type::Purnanka {
                    return Err(format!(
                        "Incohérence de type : la condition du 'यावत्' (tant que) doit être un booléen ('सत्यम्') ou un entier, mais a pour type '{}'",
                        cond_ty
                    ));
                }
                let mut body_scope = scope.clone();
                for s in body {
                    self.check_statement(s, &mut body_scope, ret_type, fn_name)?;
                }
                Ok(())
            }
            Statement::Return(expr_opt) => {
                match expr_opt {
                    Some(expr) => {
                        let expr_ty = self.check_expr(expr, scope)?;
                        if *ret_type == Type::Shunyam {
                            return Err(format!(
                                "Incohérence de type : la fonction '{}' a un type de retour 'शून्यम्' (void) et ne peut pas retourner de valeur",
                                fn_name
                            ));
                        }
                        if expr_ty != *ret_type {
                            return Err(format!(
                                "Incohérence de type pour le retour de la fonction '{}' : type attendu '{}', mais type retourné '{}'",
                                fn_name, ret_type, expr_ty
                            ));
                        }
                    }
                    None => {
                        if *ret_type != Type::Shunyam {
                            return Err(format!(
                                "Incohérence de type : la fonction '{}' doit retourner une valeur de type '{}', mais aucun retour n'a été spécifié",
                                fn_name, ret_type
                            ));
                        }
                    }
                }
                Ok(())
            }
            Statement::Expr(expr) => {
                self.check_expr(expr, scope)?;
                Ok(())
            }
        }
    }

    pub fn check_expr(
        &self,
        expr: &Expr,
        scope: &HashMap<String, Type>,
    ) -> Result<Type, String> {
        match expr {
            Expr::Number(_) => Ok(Type::Purnanka),
            Expr::Float(_) => Ok(Type::Dashamsha),
            Expr::BoolLit(_) => Ok(Type::Satyam),
            Expr::StringLit(_) => Ok(Type::Vakya),
            Expr::Variable(name) => {
                scope.get(name).cloned().ok_or_else(|| {
                    format!("Variable non déclarée : '{}'", name)
                })
            }
            Expr::Unary { op, expr } => {
                let inner_ty = self.check_expr(expr, scope)?;
                match op {
                    UnOp::Neg => match inner_ty {
                        Type::Purnanka => Ok(Type::Purnanka),
                        Type::Dashamsha => Ok(Type::Dashamsha),
                        other => Err(format!(
                            "Incohérence de type : l'opérateur unaire '-' ne peut pas s'appliquer au type '{}'",
                            other
                        )),
                    },
                }
            }
            Expr::Binary { op, left, right } => {
                let left_ty = self.check_expr(left, scope)?;
                let right_ty = self.check_expr(right, scope)?;

                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        if left_ty == Type::Purnanka && right_ty == Type::Purnanka {
                            Ok(Type::Purnanka)
                        } else if left_ty == Type::Dashamsha && right_ty == Type::Dashamsha {
                            Ok(Type::Dashamsha)
                        } else {
                            Err(format!(
                                "Incohérence de type pour l'opérateur arithmétique '{:?}' : opérandes incompatibles de type '{}' et '{}'",
                                op, left_ty, right_ty
                            ))
                        }
                    }
                    BinOp::Mod => {
                        if left_ty == Type::Purnanka && right_ty == Type::Purnanka {
                            Ok(Type::Purnanka)
                        } else {
                            Err(format!(
                                "Incohérence de type pour l'opérateur modulo '%' : les deux opérandes doivent être des entiers ('पूर्णाङ्कः'), mais trouvé '{}' et '{}'",
                                left_ty, right_ty
                            ))
                        }
                    }
                    BinOp::Eq | BinOp::Ne => {
                        if left_ty == right_ty {
                            Ok(Type::Satyam)
                        } else {
                            Err(format!(
                                "Incohérence de type pour la comparaison '{:?}' : types incompatibles '{}' et '{}'",
                                op, left_ty, right_ty
                            ))
                        }
                    }
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        if (left_ty == Type::Purnanka && right_ty == Type::Purnanka)
                            || (left_ty == Type::Dashamsha && right_ty == Type::Dashamsha)
                        {
                            Ok(Type::Satyam)
                        } else {
                            Err(format!(
                                "Incohérence de type pour la comparaison '{:?}' : attendu deux nombres de même type ('पूर्णाङ्कः' ou 'दशांशः'), trouvé '{}' et '{}'",
                                op, left_ty, right_ty
                            ))
                        }
                    }
                }
            }
            Expr::Call { func, args } => {
                if func == "mudraya" {
                    if args.is_empty() {
                        return Err(
                            "La fonction 'मुद्रय' (mudraya) attend au moins un argument (chaîne de format)"
                                .to_string(),
                        );
                    }
                    let fmt_ty = self.check_expr(&args[0], scope)?;
                    if fmt_ty != Type::Vakya {
                        return Err(format!(
                            "Le premier argument de 'मुद्रय' (mudraya) doit être une chaîne de caractères ('वाक्यम्'), trouvé '{}'",
                            fmt_ty
                        ));
                    }
                    for arg in &args[1..] {
                        self.check_expr(arg, scope)?;
                    }
                    Ok(Type::Purnanka)
                } else {
                    let sig = self.functions.get(func).cloned().ok_or_else(|| {
                        format!("Fonction non déclarée : '{}'", func)
                    })?;

                    if args.len() != sig.param_types.len() {
                        return Err(format!(
                            "Nombre d'arguments incorrect pour l'appel à la fonction '{}' : attendu {}, trouvé {}",
                            func,
                            sig.param_types.len(),
                            args.len()
                        ));
                    }

                    for (i, (arg, expected_ty)) in args.iter().zip(&sig.param_types).enumerate() {
                        let actual_ty = self.check_expr(arg, scope)?;
                        if actual_ty != *expected_ty {
                            return Err(format!(
                                "Incohérence de type pour l'argument {} de la fonction '{}' : attendu '{}', trouvé '{}'",
                                i + 1,
                                func,
                                expected_ty,
                                actual_ty
                            ));
                        }
                    }

                    Ok(sig.return_type.clone())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn parse_and_check(code: &str) -> Result<(), String> {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize()?;
        let mut parser = Parser::new(tokens);
        let program = parser.parse_program()?;
        let typechecker = TypeChecker::new();
        typechecker.check(&program)
    }

    #[test]
    fn test_valid_functions_and_types() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        कार्यम् वृत्तक्षेत्रफलम्(त्रिज्या: दशांशः) -> दशांशः {
            मान पाय्: दशांशः = ३.१४१५९ ;
            प्रतिगच्छ पाय् * त्रिज्या * त्रिज्या ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान परिणाम = गुणय(५, ६) ;
            मान क्षेत्र = वृत्तक्षेत्रफलम्(२.५) ;
            मान सत्य_परीक्षा: सत्यम् = सत्यम् ;
            मुद्रय("परिणाम: %ld, क्षेत्र: %f\n", परिणाम, क्षेत्र) ;
            प्रतिगच्छ ० ;
        }
        "#;
        assert!(parse_and_check(code).is_ok());
    }

    #[test]
    fn test_undeclared_variable_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मुद्रय("%ld\n", अज्ञात) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Variable non déclarée : 'अज्ञात'"));
    }

    #[test]
    fn test_undeclared_function_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = अज्ञात_कार्यम्(५) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Fonction non déclarée : 'अज्ञात_कार्यम्'"));
    }

    #[test]
    fn test_arg_count_mismatch() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = गुणय(५) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Nombre d'arguments incorrect pour l'appel à la fonction 'गुणय' : attendu 2, trouvé 1"));
    }

    #[test]
    fn test_arg_type_mismatch() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = गुणय(५, ३.१४) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour l'argument 2 de la fonction 'गुणय'"));
    }

    #[test]
    fn test_return_type_mismatch() {
        let code = r#"
        कार्यम् गणना() -> पूर्णाङ्कः {
            प्रतिगच्छ ३.१४ ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour le retour de la fonction 'गणना'"));
    }

    #[test]
    fn test_arithmetic_type_mismatch() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान x = ५ + ३.१४ ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour l'opérateur arithmétique 'Add'"));
    }

    #[test]
    fn test_missing_main() {
        let code = r#"
        कार्यम् गुणय(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः {
            प्रतिगच्छ क * ख ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("la fonction principale 'मुख्यम्' (main) est absente du programme"));
    }
}
