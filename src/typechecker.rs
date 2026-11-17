use crate::ast::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FunctionSignature {
    pub _name: String,
    pub _param_names: Vec<String>,
    pub param_types: Vec<Type>,
    pub return_type: Type,
}

#[derive(Debug, Clone)]
pub struct StructTypeInfo {
    pub _name: String,
    pub fields: HashMap<String, Type>,
}

#[derive(Debug, Clone)]
pub struct MethodTypeInfo {
    pub return_type: Type,
    pub param_types: Vec<Type>,
}

pub struct TypeChecker {
    functions: HashMap<String, FunctionSignature>,
    structs: HashMap<String, StructTypeInfo>,
    enums: HashMap<String, EnumDef>,
    methods: HashMap<(String, String), MethodTypeInfo>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            functions: HashMap::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            methods: HashMap::new(),
        }
    }

    pub fn check(mut self, program: &Program) -> Result<(), String> {
        // Étape 1 : Enregistrer toutes les structures
        for s in &program.structs {
            if self.structs.contains_key(&s.name) {
                return Err(format!(
                    "Erreur de typage : la structure '{}' est déclarée plusieurs fois",
                    s.name
                ));
            }
            let mut fields = HashMap::new();
            for f in &s.fields {
                if fields.contains_key(&f.name) {
                    return Err(format!(
                        "Erreur de typage : champ en double '{}' dans la structure '{}'",
                        f.name, s.name
                    ));
                }
                fields.insert(f.name.clone(), f.ty.clone());
            }
            self.structs.insert(
                s.name.clone(),
                StructTypeInfo {
                    _name: s.name.clone(),
                    fields,
                },
            );
        }

        // Étape 1b : Enregistrer toutes les जाति (enums)
        for e in &program.enums {
            if self.enums.contains_key(&e.name) || self.structs.contains_key(&e.name) {
                return Err(format!(
                    "Erreur de typage : le type '{}' est déclaré plusieurs fois",
                    e.name
                ));
            }
            self.enums.insert(e.name.clone(), e.clone());
        }

        // Étape 2 : Enregistrer toutes les méthodes des blocs d'implémentation
        for impl_block in &program.impls {
            if !self.structs.contains_key(&impl_block.struct_name) {
                return Err(format!(
                    "Erreur de typage : implémentation pour une structure inexistante '{}'",
                    impl_block.struct_name
                ));
            }
            for method in &impl_block.methods {
                let key = (impl_block.struct_name.clone(), method.name.clone());
                if self.methods.contains_key(&key) {
                    return Err(format!(
                        "Erreur de typage : la méthode '{}' est déjà définie pour la structure '{}'",
                        method.name, impl_block.struct_name
                    ));
                }
                self.methods.insert(
                    key,
                    MethodTypeInfo {
                        return_type: method.return_type.clone(),
                        param_types: method.params.iter().map(|p| p.ty.clone()).collect(),
                    },
                );
            }
        }

        // Étape 3 : Collecter et enregistrer toutes les signatures de fonctions globales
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

        // Étape 4 : Vérifier le corps de chaque méthode
        for impl_block in &program.impls {
            for method in &impl_block.methods {
                let mut scope: HashMap<String, Type> = HashMap::new();
                scope.insert(
                    "इदम्".to_string(),
                    Type::Custom(impl_block.struct_name.clone()),
                );
                scope.insert(
                    "idam".to_string(),
                    Type::Custom(impl_block.struct_name.clone()),
                );
                for p in &method.params {
                    scope.insert(p.name.clone(), p.ty.clone());
                }
                for stmt in &method.body {
                    self.check_statement(stmt, &mut scope, &method.return_type, &method.name)?;
                }
            }
        }

        // Étape 5 : Vérifier le corps de chaque fonction globale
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
                    // Littéral vide `[]` accepté pour toute श्रेणी annotée :
                    // le type d'élément provient alors de l'annotation (pratique
                    // pour construire dynamiquement via योजय / push).
                    let empty_shreni_init = matches!(declared_ty, Type::Shreni(_))
                        && matches!(init, Expr::ArrayLit(elements) if elements.is_empty());
                    if *declared_ty != init_ty && !empty_shreni_init {
                        return Err(format!(
                            "Incohérence de type pour la variable '{}' : déclarée comme '{}', mais initialisée avec '{}'",
                            name, declared_ty, init_ty
                        ));
                    }
                    scope.insert(name.clone(), declared_ty.clone());
                } else {
                    scope.insert(name.clone(), init_ty);
                }
                Ok(())
            }
            Statement::Assign { name, expr } => {
                let var_ty = scope.get(name).cloned().ok_or_else(|| {
                    format!("Variable non déclarée : '{}'", name)
                })?;
                let expr_ty = self.check_expr(expr, scope)?;

                if var_ty != expr_ty {
                    return Err(format!(
                        "Incohérence de type lors de l'assignation à '{}' : attendu '{}', trouvé '{}'",
                        name, var_ty, expr_ty
                    ));
                }
                Ok(())
            }
            Statement::FieldAssign { object, field, expr } => {
                let obj_ty = self.check_expr(object, scope)?;
                match obj_ty {
                    Type::Custom(ref s_name) => {
                        let s_info = self.structs.get(s_name).ok_or_else(|| {
                            format!("Structure inconnue '{}'", s_name)
                        })?;
                        let f_ty = s_info.fields.get(field).ok_or_else(|| {
                            format!("Champ inconnu '{}' sur la structure '{}'", field, s_name)
                        })?;
                        let expr_ty = self.check_expr(expr, scope)?;
                        if *f_ty != expr_ty {
                            return Err(format!(
                                "Incohérence de type pour le champ '{}' de '{}' : attendu '{}', trouvé '{}'",
                                field, s_name, f_ty, expr_ty
                            ));
                        }
                        Ok(())
                    }
                    other => Err(format!(
                        "Impossible d'assigner le champ '{}' sur un type non-structure '{}'",
                        field, other
                    )),
                }
            }
            Statement::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_ty = self.check_expr(cond, scope)?;
                if cond_ty != Type::Satyam && cond_ty != Type::Purnanka && cond_ty != Type::Dashamsha {
                    return Err(format!(
                        "La condition d'un 'यदि' (si) doit être évaluable en vérité ('सत्यम्' ou nombre), trouvé '{}'",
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
                if cond_ty != Type::Satyam && cond_ty != Type::Purnanka && cond_ty != Type::Dashamsha {
                    return Err(format!(
                        "La condition d'un 'यावत्' (tant que) doit être évaluable en vérité, trouvé '{}'",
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
                let actual_ty = match expr_opt {
                    Some(e) => self.check_expr(e, scope)?,
                    None => Type::Shunyam,
                };

                if fn_name == "main" {
                    if actual_ty != Type::Purnanka && actual_ty != Type::Shunyam {
                        return Err(format!(
                            "La fonction principale 'मुख्यम्' (main) doit retourner un entier ('पूर्णाङ्कः') ou rien ('शून्यम्'), trouvé '{}'",
                            actual_ty
                        ));
                    }
                } else if actual_ty != *ret_type {
                    return Err(format!(
                        "Incohérence de type pour le retour de la fonction '{}' : attendu '{}', trouvé '{}'",
                        fn_name, ret_type, actual_ty
                    ));
                }

                Ok(())
            }
            Statement::IndexAssign { array, index, expr } => {
                let arr_ty = self.check_expr(array, scope)?;
                let idx_ty = self.check_expr(index, scope)?;
                if idx_ty != Type::Purnanka {
                    return Err(format!(
                        "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                        idx_ty
                    ));
                }
                match arr_ty {
                    Type::Shreni(elem_ty) => {
                        let expr_ty = self.check_expr(expr, scope)?;
                        if expr_ty != *elem_ty {
                            return Err(format!(
                                "Incohérence de type lors de l'assignation dans la श्रेणी : attendu '{}', trouvé '{}'",
                                elem_ty, expr_ty
                            ));
                        }
                        Ok(())
                    }
                    other => Err(format!(
                        "Impossible d'indexer un type qui n'est pas une श्रेणी (tableau) : '{}'",
                        other
                    )),
                }
            }
            Statement::Scope(stmts) => {
                let mut scope_copy = scope.clone();
                for s in stmts {
                    self.check_statement(s, &mut scope_copy, ret_type, fn_name)?;
                }
                Ok(())
            }
            Statement::Match { expr, arms } => {
                let expr_ty = self.check_expr(expr, scope)?;
                let enum_def = match expr_ty {
                    Type::Custom(ref name) => {
                        self.enums.get(name).ok_or_else(|| {
                            format!("Filtrage par motif (परीक्ष) impossible sur le type non-enum '{}'", name)
                        })?.clone()
                    }
                    other => {
                        return Err(format!(
                            "Filtrage par motif (परीक्ष) impossible sur le type '{}' (attendu une 'जाति')",
                            other
                        ));
                    }
                };

                for arm in arms {
                    let mut arm_scope = scope.clone();
                    if !arm.is_wildcard {
                        let variant = enum_def.variants.iter().find(|v| v.name == arm.variant).ok_or_else(|| {
                            format!("Variante inconnue '{}' pour la जाति '{}'", arm.variant, enum_def.name)
                        })?;
                        if let Some(ref var_name) = arm.bind_var {
                            let payload_ty = variant.payload_ty.as_ref().ok_or_else(|| {
                                format!("La variante '{}' ne transporte aucune valeur à lier à '{}'", arm.variant, var_name)
                            })?;
                            arm_scope.insert(var_name.clone(), payload_ty.clone());
                        }
                    }
                    for s in &arm.body {
                        self.check_statement(s, &mut arm_scope, ret_type, fn_name)?;
                    }
                }
                Ok(())
            }
            Statement::Async { body, .. } => {
                let mut async_scope = scope.clone();
                for s in body {
                    self.check_statement(s, &mut async_scope, ret_type, fn_name)?;
                }
                Ok(())
            }
            Statement::ChanSend { channel, expr } => {
                self.check_expr(channel, scope)?;
                self.check_expr(expr, scope)?;
                Ok(())
            }
            Statement::Expr(e) => {
                self.check_expr(e, scope)?;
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
            Expr::Idam => {
                scope.get("इदम्").or_else(|| scope.get("idam")).cloned().ok_or_else(|| {
                    "Utilisation de 'इदम्' / 'idam' hors d'une méthode".to_string()
                })
            }
            Expr::StructInit { name, fields } => {
                let s_info = self.structs.get(name).ok_or_else(|| {
                    format!("Structure non déclarée : '{}'", name)
                })?;
                for (f_name, f_expr) in fields {
                    let expected_ty = s_info.fields.get(f_name).ok_or_else(|| {
                        format!("Champ inconnu '{}' pour la structure '{}'", f_name, name)
                    })?;
                    let actual_ty = self.check_expr(f_expr, scope)?;
                    if actual_ty != *expected_ty {
                        return Err(format!(
                            "Incohérence de type pour le champ '{}' de '{}' : attendu '{}', trouvé '{}'",
                            f_name, name, expected_ty, actual_ty
                        ));
                    }
                }
                Ok(Type::Custom(name.clone()))
            }
            Expr::FieldAccess { object, field } => {
                let obj_ty = self.check_expr(object, scope)?;
                match obj_ty {
                    Type::Custom(ref s_name) => {
                        let s_info = self.structs.get(s_name).ok_or_else(|| {
                            format!("Structure inconnue '{}'", s_name)
                        })?;
                        let f_ty = s_info.fields.get(field).ok_or_else(|| {
                            format!("Champ inconnu '{}' sur la structure '{}'", field, s_name)
                        })?;
                        Ok(f_ty.clone())
                    }
                    other => Err(format!(
                        "Accès au champ '{}' sur un type non-structure '{}'",
                        field, other
                    )),
                }
            }
            Expr::MethodCall { object, method, args } => {
                let obj_ty = self.check_expr(object, scope)?;
                match obj_ty {
                    Type::Shreni(elem_ty) => {
                        if method == "dairghyam" || method == "दीर्घता" || method == "len" {
                            if !args.is_empty() {
                                return Err(format!(
                                    "La méthode '{}' sur une श्रेणी n'attend aucun argument",
                                    method
                                ));
                            }
                            return Ok(Type::Purnanka);
                        }
                        if method == "yojaya" || method == "योजय" || method == "push" {
                            if args.len() != 1 {
                                return Err(format!(
                                    "La méthode '{}' (push) sur une श्रेणी attend exactement un argument",
                                    method
                                ));
                            }
                            let arg_ty = self.check_expr(&args[0], scope)?;
                            if arg_ty != *elem_ty {
                                return Err(format!(
                                    "Incohérence de type pour l'argument de '{}' : la श्रेणी contient '{}', trouvé '{}'",
                                    method, elem_ty, arg_ty
                                ));
                            }
                            return Ok(Type::Shreni(elem_ty.clone()));
                        }
                        Err(format!(
                            "Méthode inconnue '{}' sur le type श्रेणी",
                            method
                        ))
                    }
                    Type::Custom(ref s_name) => {
                        let m_info = self.methods.get(&(s_name.clone(), method.clone())).ok_or_else(|| {
                            format!("Méthode inconnue '{}' sur la structure '{}'", method, s_name)
                        })?;
                        if args.len() != m_info.param_types.len() {
                            return Err(format!(
                                "Nombre d'arguments incorrect pour la méthode '{}' de '{}' : attendu {}, trouvé {}",
                                method, s_name, m_info.param_types.len(), args.len()
                            ));
                        }
                        for (i, (arg, expected_ty)) in args.iter().zip(&m_info.param_types).enumerate() {
                            let actual_ty = self.check_expr(arg, scope)?;
                            if actual_ty != *expected_ty {
                                return Err(format!(
                                    "Incohérence de type pour l'argument {} de la méthode '{}' : attendu '{}', trouvé '{}'",
                                    i + 1, method, expected_ty, actual_ty
                                ));
                            }
                        }
                        Ok(m_info.return_type.clone())
                    }
                    other => Err(format!(
                        "Appel de méthode '{}' sur un type non-structure '{}'",
                        method, other
                    )),
                }
            }
            Expr::ArrayLit(elements) => {
                if elements.is_empty() {
                    Ok(Type::Shreni(Box::new(Type::Purnanka)))
                } else {
                    let first_ty = self.check_expr(&elements[0], scope)?;
                    for (i, elem) in elements.iter().enumerate().skip(1) {
                        let ty = self.check_expr(elem, scope)?;
                        if ty != first_ty {
                            return Err(format!(
                                "Incohérence de type dans le tableau à l'élément {} : attendu '{}', trouvé '{}'",
                                i, first_ty, ty
                            ));
                        }
                    }
                    Ok(Type::Shreni(Box::new(first_ty)))
                }
            }
            Expr::IndexAccess { array, index } => {
                let arr_ty = self.check_expr(array, scope)?;
                let idx_ty = self.check_expr(index, scope)?;
                if idx_ty != Type::Purnanka {
                    return Err(format!(
                        "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                        idx_ty
                    ));
                }
                match arr_ty {
                    Type::Shreni(elem_ty) => Ok(*elem_ty),
                    other => Err(format!(
                        "Impossible d'indexer un type qui n'est pas une श्रेणी (tableau) : '{}'",
                        other
                    )),
                }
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
                    BinOp::Add => {
                        if left_ty == Type::Purnanka && right_ty == Type::Purnanka {
                            Ok(Type::Purnanka)
                        } else if left_ty == Type::Dashamsha && right_ty == Type::Dashamsha {
                            Ok(Type::Dashamsha)
                        } else if left_ty == Type::Vakya && right_ty == Type::Vakya {
                            Ok(Type::Vakya)
                        } else {
                            Err(format!(
                                "Incohérence de type pour l'opérateur arithmétique '{:?}' : opérandes incompatibles de type '{}' et '{}'",
                                op, left_ty, right_ty
                            ))
                        }
                    }
                    BinOp::Sub | BinOp::Mul | BinOp::Div => {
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
                    BinOp::Or | BinOp::And => {
                        if left_ty == Type::Satyam && right_ty == Type::Satyam {
                            Ok(Type::Satyam)
                        } else if left_ty == Type::Purnanka && right_ty == Type::Purnanka {
                            Ok(Type::Purnanka)
                        } else {
                            Err(format!(
                                "Incohérence de type pour l'opérateur logique '{:?}' : attendu 'सत्यम्' ou 'पूर्णाङ्कः', trouvé '{}' et '{}'",
                                op, left_ty, right_ty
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
                } else if func == "smriti_upayogah" || func == "स्मृति_उपयोगः" {
                    if !args.is_empty() {
                        return Err("La fonction 'smriti_upayogah' n'attend aucun argument".to_string());
                    }
                    Ok(Type::Purnanka)
                } else if func == "dairghyam" || func == "दीर्घता" {
                    if args.len() != 1 {
                        return Err("La fonction 'dairghyam' attend exactement un argument (une श्रेणी)".to_string());
                    }
                    let arg_ty = self.check_expr(&args[0], scope)?;
                    match arg_ty {
                        Type::Shreni(_) => Ok(Type::Purnanka),
                        other => Err(format!(
                            "L'argument de 'dairghyam' doit être une श्रेणी (tableau), trouvé '{}'",
                            other
                        )),
                    }
                } else if func == "nadi_new" || func == "नाडी_नवीन" {
                    Ok(Type::Purnanka)
                } else if func == "vargamulam" || func == "वर्गमूलम्" {
                    Ok(Type::Dashamsha)
                } else if func == "ghatam" || func == "घातम्" {
                    Ok(Type::Dashamsha)
                } else if func == "paramamulyam" || func == "परममूल्यम्" {
                    Ok(Type::Purnanka)
                } else if func == "sanchika_patha" || func == "सञ्चिका_पठ" {
                    Ok(Type::Vakya)
                } else if func == "sanchika_likha" || func == "सञ्चिका_लिख" {
                    Ok(Type::Purnanka)
                } else if func == "patha_pankti" || func == "पठ_पङ्क्ति" {
                    Ok(Type::Vakya)
                } else if func == "virama" || func == "विराम" {
                    Ok(Type::Shunyam)
                } else if func == "samarpana" || func == "समर्पण" {
                    Ok(Type::Shunyam)
                } else if func == "samaya_mili" || func == "समय_मिलि" {
                    Ok(Type::Purnanka)
                } else if func == "vakya_dairghyam" || func == "वाक्य_दीर्घता" {
                    if args.len() != 1 {
                        return Err("La fonction 'vakya_dairghyam' attend 1 argument".to_string());
                    }
                    Ok(Type::Purnanka)
                } else if func == "vakya_antarbhavati" || func == "वाक्य_अंतर्भवति" {
                    if args.len() != 2 {
                        return Err("La fonction 'vakya_antarbhavati' attend 2 arguments".to_string());
                    }
                    Ok(Type::Purnanka)
                } else if func == "vakya_tulana" || func == "वाक्य_तुलना" {
                    if args.len() != 2 {
                        return Err("La fonction 'vakya_tulana' attend 2 arguments".to_string());
                    }
                    Ok(Type::Purnanka)
                } else if func == "vakya_sankhya" || func == "वाक्य_संख्या" {
                    if args.len() != 1 {
                        return Err("La fonction 'vakya_sankhya' attend 1 argument".to_string());
                    }
                    Ok(Type::Vakya)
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
            Expr::EnumVariant { enum_name, variant, payload } => {
                let enum_def = self.enums.get(enum_name).ok_or_else(|| {
                    format!("जाति (enum) inconnue '{}'", enum_name)
                })?;
                let v = enum_def.variants.iter().find(|v| &v.name == variant).ok_or_else(|| {
                    format!("Variante inconnue '{}' pour la जाति '{}'", variant, enum_name)
                })?;
                match (&v.payload_ty, payload) {
                    (Some(expected), Some(actual_expr)) => {
                        let actual = self.check_expr(actual_expr, scope)?;
                        if actual != *expected {
                            return Err(format!(
                                "Incohérence de type pour la variante '{}::{}' : attendu '{}', trouvé '{}'",
                                enum_name, variant, expected, actual
                            ));
                        }
                    }
                    (None, None) => {}
                    (Some(expected), None) => {
                        return Err(format!(
                            "La variante '{}::{}' attend une valeur de type '{}'",
                            enum_name, variant, expected
                        ));
                    }
                    (None, Some(_)) => {
                        return Err(format!(
                            "La variante '{}::{}' n'attend aucune valeur",
                            enum_name, variant
                        ));
                    }
                }
                Ok(Type::Custom(enum_name.clone()))
            }
            Expr::Await(e) => {
                self.check_expr(e, scope)?;
                Ok(Type::Purnanka)
            }
            Expr::ChanRecv(ch) => {
                self.check_expr(ch, scope)?;
                Ok(Type::Purnanka)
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
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_valid_struct_and_methods() {
        let code = r#"
        रूपम् बिन्दु {
            x: पूर्णाङ्कः,
            y: पूर्णाङ्कः
        }
        धर्म प्रदर्शक {
            कार्यम् दर्शय() -> शून्यम् ;
        }
        बिन्दु साधयति प्रदर्शक {
            कार्यम् दर्शय() -> शून्यम् {
                मुद्रय("x=%ld, y=%ld\n", इदम्.x, इदम्.y) ;
            }
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान p: बिन्दु = बिन्दु { x: १०, y: २० } ;
            p.दर्शय() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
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

    #[test]
    fn test_shreni_and_indexing() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, २०, ३०] ;
            मान x: पूर्णाङ्कः = सूची[१] ;
            सूची[१] = ५० ;
            मान l: पूर्णाङ्कः = सूची.dairghyam() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_shreni_push() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, २०] ;
            सूची.योजय(३०) ;
            सूची.push(४०) ;
            मान खाली: श्रेणी[वाक्यम्] = [] ;
            खाली.yojaya("नवीनम्") ;
            मान l: पूर्णाङ्कः = सूची.dairghyam() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_shreni_push_type_mismatch() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०] ;
            सूची.yojaya(२.५) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type pour l'argument de"));
    }

    #[test]
    fn test_shreni_push_arity() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची = [१, २] ;
            सूची.योजय() ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("exactement un argument"));
    }

    #[test]
    fn test_shreni_empty_literal_with_annotation() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान खाली: श्रेणी[दशांशः] = [] ;
            खाली.yojaya(३.१४) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_kshetram_scope_memory() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान बाह्य: पूर्णाङ्कः = १०० ;
            क्षेत्र {
                मान आन्तरिक: श्रेणी = [१, २, ३, ४] ;
                बाह्य = बाह्य + आन्तरिक[०] ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_string_concatenation() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान स१: वाक्यम् = "नमस्ते " ;
            मान स२: वाक्यम् = "अग्नि !" ;
            मान सन्देश: वाक्यम् = स१ + स२ ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_shreni_type_mismatch() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, "गलत"] ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence de type dans le tableau"));
    }

    #[test]
    fn test_enums_and_pattern_matching() {
        let code = r#"
        जाति विकल्पः {
            अस्ति(पूर्णाङ्कः),
            शून्यम्
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान v: विकल्पः = विकल्पः::अस्ति(४२) ;
            परीक्ष v {
                विकल्पः::अस्ति(val) => {
                    मुद्रय("अस्ति: %ld\n", val) ;
                },
                विकल्पः::शून्यम् => {
                    मुद्रय("शून्यम्\n") ;
                }
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_concurrency_and_channels() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान नाडी_पात्र = नाडी_नवीन(१०) ;
            असमकालिक {
                प्रेषय(नाडी_पात्र, १००) ;
            }
            मान सन्देश = स्वीकुरु(नाडी_पात्र) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_math_and_system_builtins() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान मूल = वर्गमूलम्(१६.०) ;
            मान शक्ति = घातम्(२.०, ३.०) ;
            मान निरपेक्ष = परममूल्यम्(-४२) ;
            मान समय = समय_मिलि() ;
            विराम(५) ;
            समर्पण() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_logical_operators_and_or() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान सत्य = सत्यम् || मिथ्या ;
            मान मिथ्या_मान = सत्यम् && मिथ्या ;
            मान अङ्क = १० || २० ;
            मान अङ्क_च = १० && २० ;
            यदि (सत्य && मिथ्या_मान == मिथ्या) {
                प्रतिगच्छ ० ;
            } अन्यथा {
                प्रतिगच्छ १ ;
            }
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_string_equality_and_builtins() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान वाक्य१: वाक्यम् = "अग्नि" ;
            मान वाक्य२: वाक्यम् = "अग्नि" ;
            यदि (वाक्य१ == वाक्य२) {
                मान लम्ब = वाक्य_दीर्घता(वाक्य१) ;
                मान अस्ति = वाक्य_अंतर्भवति(वाक्य१, "ग्नि") ;
                मान रूप = वाक्य_संख्या(लम्ब) ;
                प्रतिगच्छ ० ;
            } अन्यथा {
                प्रतिगच्छ १ ;
            }
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }
}
