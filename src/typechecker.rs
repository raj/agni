use crate::ast::*;
use std::collections::{HashMap, HashSet};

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

/// Contexte d'analyse d'échappement (*escape analysis*) pour les blocs क्षेत्र.
///
/// La Data Stack (pile de données) est libérée par un simple retour de pointeur
/// à la sortie d'un क्षेत्र : toute donnée allouée à l'intérieur (littéral de
/// श्रेणी, concaténation de वाक्यम्, résultat de योजय / push) ne doit pas
/// survivre au bloc. Ce contexte maintient, en parallèle de `scope` :
///   - la profondeur de क्षेत्र courante (0 = corps de fonction, hors क्षेत्र) ;
///   - la profondeur de déclaration de chaque variable visible ;
///   - les variables dont la valeur courante est une allocation locale au
///     क्षेत्र actif.
#[derive(Debug, Clone, Default)]
struct EscapeCtx {
    /// Profondeur de क्षेत्र courante (क्षेत्र imbriqués).
    depth: usize,
    /// Profondeur de क्षेत्र à laquelle chaque variable visible a été déclarée.
    decl_depth: HashMap<String, usize>,
    /// Variables dont la valeur courante est allouée sur la Data Stack du
    /// क्षेत्र actif (le pointeur de pile reviendra en arrière à la sortie).
    local_alloc: HashSet<String>,
    /// Partagé entre clones (Rc) : mis à vrai dès qu'un 'प्रतिगच्छ' (return)
    /// retourne une allocation fraîche — sert à calculer la fraîcheur
    /// interprocédurale de la fonction courante.
    fresh_flag: std::rc::Rc<std::cell::RefCell<bool>>,
}

/// Nom de la méthode d'extension dynamique d'une श्रेणी (योजय / yojaya / push).
fn is_push_method(method: &str) -> bool {
    method == "yojaya" || method == "योजय" || method == "push"
}

pub struct TypeChecker {
    functions: HashMap<String, FunctionSignature>,
    structs: HashMap<String, StructTypeInfo>,
    enums: HashMap<String, EnumDef>,
    methods: HashMap<(String, String), MethodTypeInfo>,
    /// Fonctions/méthodes dont un 'प्रतिगच्छ' retourne une allocation fraîche
    /// de Data Stack (littéral de श्रेणी, concaténation, योजय, appel à une
    /// autre fonction fraîche...). Calculées par point fixe : un appel à une
    /// telle fonction alloue au niveau courant et doit respecter l'analyse
    /// d'échappement des क्षेत्र.
    fresh_returns: std::collections::HashSet<String>,
    /// Noms des méthodes (les méthodes ne bénéficient pas de la promotion au
    /// retour : leurs retours allouants depuis un क्षेत्र restent rejetés).
    method_names: std::collections::HashSet<String>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            functions: HashMap::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            methods: HashMap::new(),
            fresh_returns: std::collections::HashSet::new(),
            method_names: std::collections::HashSet::new(),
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

        // Noms des méthodes (pour distinguer le traitement des retours)
        for impl_block in &program.impls {
            for method in &impl_block.methods {
                self.method_names.insert(method.name.clone());
            }
        }

        // Étape 4+5 : vérifier les corps en CALCULANT la fraîcheur
        // interprocédurale par point fixe (un appel à une fonction fraîche
        // alloue au niveau courant ; la fraîcheur d'une fonction peut dépendre
        // de celle d'une autre, d'où l'itération jusqu'à stabilisation).
        const MAX_FRESHNESS_ROUNDS: usize = 8;
        for _round in 0..MAX_FRESHNESS_ROUNDS {
            let mut fresh: std::collections::HashSet<String> = std::collections::HashSet::new();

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
                    // Analyse d'échappement : l'instance et les paramètres sont déclarés
                    // hors de tout क्षेत्र (profondeur 0).
                    let mut esc = EscapeCtx::default();
                    esc.decl_depth.insert("इदम्".to_string(), 0);
                    esc.decl_depth.insert("idam".to_string(), 0);
                    for p in &method.params {
                        esc.decl_depth.insert(p.name.clone(), 0);
                    }
                    for stmt in &method.body {
                        self.check_statement(stmt, &mut scope, &method.return_type, &method.name, &mut esc)?;
                    }
                    if *esc.fresh_flag.borrow() {
                        fresh.insert(method.name.clone());
                    }
                }
            }

            for func in &program.functions {
                if self.check_function(func)? {
                    fresh.insert(func.name.clone());
                }
            }

            if fresh == self.fresh_returns {
                break;
            }
            self.fresh_returns = fresh;
        }

        Ok(())
    }

    /// Vérifie le corps d'une fonction ; retourne vrai si l'un de ses
    /// 'प्रतिगच्छ' (return) produit une allocation fraîche de Data Stack.
    fn check_function(&self, func: &Function) -> Result<bool, String> {
        let mut scope: HashMap<String, Type> = HashMap::new();

        // Insérer les paramètres dans le scope local
        for p in &func.params {
            scope.insert(p.name.clone(), p.ty.clone());
        }

        // Analyse d'échappement : les paramètres sont déclarés hors de tout क्षेत्र
        let mut esc = EscapeCtx::default();
        for p in &func.params {
            esc.decl_depth.insert(p.name.clone(), 0);
        }

        for stmt in &func.body {
            self.check_statement(stmt, &mut scope, &func.return_type, &func.name, &mut esc)?;
        }

        Ok(*esc.fresh_flag.borrow())
    }

    fn check_statement(
        &self,
        stmt: &Statement,
        scope: &mut HashMap<String, Type>,
        ret_type: &Type,
        fn_name: &str,
        esc: &mut EscapeCtx,
    ) -> Result<(), String> {
        match stmt {
            Statement::VarDecl { name, ty, init } => {
                let init_ty = self.check_expr(init, scope, esc)?;
                if init_ty == Type::Shunyam {
                    return Err(format!(
                        "Erreur de typage : impossible d'assigner une expression de type 'शून्यम्' (void) à la variable '{}'",
                        name
                    ));
                }

                // Analyse d'échappement : l'initialisation alloue-t-elle sur la
                // Data Stack à l'intérieur d'un क्षेत्र ? (à calculer avant que
                // `init_ty` ne soit déplacée dans le scope)
                let allocates_on_data_stack = esc.depth > 0
                    && self.expr_allocates(init, &init_ty, scope, esc);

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
                // Analyse d'échappement : mémoriser la profondeur de क्षेत्र de la
                // déclaration, et marquer la valeur comme locale au bloc si elle
                // vit sur la Data Stack du क्षेत्र actif.
                esc.decl_depth.insert(name.clone(), esc.depth);
                if allocates_on_data_stack {
                    esc.local_alloc.insert(name.clone());
                }
                Ok(())
            }
            Statement::Assign { name, expr } => {
                let var_ty = scope.get(name).cloned().ok_or_else(|| {
                    format!("Variable non déclarée : '{}'", name)
                })?;
                let expr_ty = self.check_expr(expr, scope, esc)?;

                if var_ty != expr_ty {
                    return Err(format!(
                        "Incohérence de type lors de l'assignation à '{}' : attendu '{}', trouvé '{}'",
                        name, var_ty, expr_ty
                    ));
                }

                // Analyse d'échappement : une valeur allouée dans le क्षेत्र
                // courant ne doit pas être assignée à une variable déclarée à
                // l'extérieur, car le rollback à la sortie du bloc la libérerait
                // sous les pieds de la variable qui lui survit.
                if let Some(&decl_depth) = esc.decl_depth.get(name) {
                    let allocates_on_data_stack =
                        self.expr_allocates(expr, &expr_ty, scope, esc);
                    if decl_depth < esc.depth && allocates_on_data_stack {
                        return Err(format!(
                            "Incohérence d'échappement : la valeur allouée dans le क्षेत्र serait libérée à sa sortie alors que la variable '{}' (déclarée hors du क्षेत्र) lui survit ; déclarez la श्रेणी / le वाक्यम् dans le क्षेत्र, ou allouez-la à l'extérieur avant d'y entrer",
                            name
                        ));
                    }
                    // La variable vit et meurt avec son क्षेत्र : actualiser le
                    // suivi de sa valeur courante (allocation locale ou non).
                    if decl_depth > 0 {
                        if allocates_on_data_stack {
                            esc.local_alloc.insert(name.clone());
                        } else {
                            esc.local_alloc.remove(name);
                        }
                    }
                }
                Ok(())
            }
            Statement::FieldAssign { object, field, expr } => {
                let obj_ty = self.check_expr(object, scope, esc)?;
                match obj_ty {
                    Type::Custom(ref s_name) => {
                        let s_info = self.structs.get(s_name).ok_or_else(|| {
                            format!("Structure inconnue '{}'", s_name)
                        })?;
                        let f_ty = s_info.fields.get(field).ok_or_else(|| {
                            format!("Champ inconnu '{}' sur la structure '{}'", field, s_name)
                        })?;
                        let expr_ty = self.check_expr(expr, scope, esc)?;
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
                let cond_ty = self.check_expr(cond, scope, esc)?;
                if cond_ty != Type::Satyam && cond_ty != Type::Purnanka && cond_ty != Type::Dashamsha {
                    return Err(format!(
                        "La condition d'un 'यदि' (si) doit être évaluable en vérité ('सत्यम्' ou nombre), trouvé '{}'",
                        cond_ty
                    ));
                }

                let mut then_scope = scope.clone();
                let mut then_esc = esc.clone();
                for s in then_branch {
                    self.check_statement(s, &mut then_scope, ret_type, fn_name, &mut then_esc)?;
                }

                if let Some(else_stmts) = else_branch {
                    let mut else_scope = scope.clone();
                    let mut else_esc = esc.clone();
                    for s in else_stmts {
                        self.check_statement(s, &mut else_scope, ret_type, fn_name, &mut else_esc)?;
                    }
                }

                Ok(())
            }
            Statement::While { cond, body } => {
                let cond_ty = self.check_expr(cond, scope, esc)?;
                if cond_ty != Type::Satyam && cond_ty != Type::Purnanka && cond_ty != Type::Dashamsha {
                    return Err(format!(
                        "La condition d'un 'यावत्' (tant que) doit être évaluable en vérité, trouvé '{}'",
                        cond_ty
                    ));
                }

                let mut body_scope = scope.clone();
                let mut body_esc = esc.clone();
                for s in body {
                    self.check_statement(s, &mut body_scope, ret_type, fn_name, &mut body_esc)?;
                }

                Ok(())
            }
            Statement::Return(expr_opt) => {
                let actual_ty = match expr_opt {
                    Some(e) => self.check_expr(e, scope, esc)?,
                    None => Type::Shunyam,
                };

                // Analyse d'échappement + fraîcheur interprocédurale : un
                // 'प्रतिगच्छ' (return) d'une allocation fraîche marque la
                // fonction comme « fraîche » (ses résultats allouent au niveau
                // de l'appelant et doivent respecter l'analyse des क्षेत्र).
                if let Some(e) = expr_opt {
                    let escapes = self.expr_allocates(e, &actual_ty, scope, esc)
                        || matches!(e, Expr::Variable(var) if esc.local_alloc.contains(var));
                    if escapes && self.type_holds_data_stack(ret_type) {
                        *esc.fresh_flag.borrow_mut() = true;
                    }

                    // 'प्रतिगच्छ' restaure les marques de क्षेत्र actives avant
                    // de sortir. Une श्रेणी ou un वाक्यम् retourné est désormais
                    // SÛR : le codegen le promeut (copie) au niveau de la pile
                    // appelante. Les autres types porteurs de Data Stack (une
                    // रूपम् aux champs श्रेणी/वाक्यम्) restent rejetés.
                    if esc.depth > 0 && escapes {
                        let promotable = matches!(ret_type, Type::Shreni(_) | Type::Vakya)
                            && !self.method_names.contains(fn_name);
                        if !promotable {
                            return Err(
                                "Incohérence d'échappement : 'प्रतिगच्छ' (return) à l'intérieur d'un क्षेत्र restaure la marque mémoire du bloc avant de sortir de la fonction, et la valeur retournée deviendrait un pointeur pendant ; seules une श्रेणी ou un वाक्यम् sont promus automatiquement — sortez du क्षेत्र ou retournez une valeur allouée hors du क्षेत्र".to_string(),
                            );
                        }
                    }
                }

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
                let arr_ty = self.check_expr(array, scope, esc)?;
                let idx_ty = self.check_expr(index, scope, esc)?;
                if idx_ty != Type::Purnanka {
                    return Err(format!(
                        "L'index d'un tableau doit être un entier ('पूर्णाङ्कः'), trouvé '{}'",
                        idx_ty
                    ));
                }
                match arr_ty {
                    Type::Shreni(elem_ty) => {
                        let expr_ty = self.check_expr(expr, scope, esc)?;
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
                // Analyse d'échappement : entrée dans un क्षेत्र — la profondeur
                // s'accroît et les cartes sont clonées exactement comme `scope`,
                // de sorte que les déclarations de profondeur supérieure
                // disparaissent à la sortie du bloc (nettoyage en miroir du
                // rollback du pointeur de la Data Stack).
                let mut inner_esc = esc.clone();
                inner_esc.depth += 1;
                for s in stmts {
                    self.check_statement(s, &mut scope_copy, ret_type, fn_name, &mut inner_esc)?;
                }
                Ok(())
            }
            Statement::Match { expr, arms } => {
                let expr_ty = self.check_expr(expr, scope, esc)?;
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
                    let mut arm_esc = esc.clone();
                    if !arm.is_wildcard {
                        let variant = enum_def.variants.iter().find(|v| v.name == arm.variant).ok_or_else(|| {
                            format!("Variante inconnue '{}' pour la जाति '{}'", arm.variant, enum_def.name)
                        })?;
                        if let Some(ref var_name) = arm.bind_var {
                            let payload_ty = variant.payload_ty.as_ref().ok_or_else(|| {
                                format!("La variante '{}' ne transporte aucune valeur à lier à '{}'", arm.variant, var_name)
                            })?;
                            arm_scope.insert(var_name.clone(), payload_ty.clone());
                            arm_esc.decl_depth.insert(var_name.clone(), arm_esc.depth);
                        }
                    }
                    for s in &arm.body {
                        self.check_statement(s, &mut arm_scope, ret_type, fn_name, &mut arm_esc)?;
                    }
                }
                Ok(())
            }
            Statement::Async { body, .. } => {
                let mut async_scope = scope.clone();
                let mut async_esc = esc.clone();
                for s in body {
                    self.check_statement(s, &mut async_scope, ret_type, fn_name, &mut async_esc)?;
                }
                Ok(())
            }
            Statement::ChanSend { channel, expr } => {
                self.check_expr(channel, scope, esc)?;
                self.check_expr(expr, scope, esc)?;
                Ok(())
            }
            // 'त्यज' (break) et 'पुनः' (continue) : le parser garantit déjà
            // qu'ils n'apparaissent qu'à l'intérieur d'une boucle 'यावत्'.
            Statement::Break | Statement::Continue => Ok(()),
            Statement::Expr(e) => {
                self.check_expr(e, scope, esc)?;
                Ok(())
            }
        }
    }

    /// Indique si l'évaluation de `expr` alloue sur la Data Stack (pile de
    /// données) et serait donc libérée par le rollback à la sortie du क्षेत्र
    /// courant.
    ///
    /// Un type dont les valeurs peuvent vivre sur la Data Stack (pointeurs
    /// susceptibles d'être libérés par un rollback de क्षेत्र).
    fn type_holds_data_stack(&self, ty: &Type) -> bool {
        match ty {
            Type::Shreni(_) | Type::Vakya => true,
            Type::Custom(name) => self
                .structs
                .get(name)
                .map(|s| s.fields.values().any(|f| matches!(f, Type::Shreni(_) | Type::Vakya)))
                .unwrap_or(false),
            _ => false,
        }
    }

    /// Allouent sur la pile : les littéraux de श्रेणी `[...]`, la concaténation
    /// `+` de वाक्यम्, le résultat de योजय / push, l'instanciation d'une रूपम्
    /// dont un champ vit sur la Data Stack, et les appels à des fonctions ou
    /// méthodes « fraîches » (dont un retour alloue — analysées par point fixe).
    /// En revanche, les littéraux de chaînes sont des constantes globales, et
    /// les appels à des fonctions non fraîches (ex. identité) transmettent des
    /// pointeurs préexistants : rien à signaler pour eux.
    fn expr_allocates(
        &self,
        expr: &Expr,
        ty: &Type,
        scope: &HashMap<String, Type>,
        esc: &EscapeCtx,
    ) -> bool {
        match expr {
            // Littéral de tableau : vit toujours sur la Data Stack.
            Expr::ArrayLit(_) => true,
            // Concaténation de chaînes : alloue un nouveau वाक्यम् sur la pile.
            Expr::Binary { op: BinOp::Add, .. } => *ty == Type::Vakya,
            // योजय / push : extension (ou recopie) au sommet de la Data Stack.
            Expr::MethodCall { object, method, .. } if is_push_method(method) => {
                matches!(self.check_expr(object, scope, esc), Ok(Type::Shreni(_)))
            }
            // Méthode fraîche (retour allouant) : alloue au niveau courant.
            Expr::MethodCall { method, .. } => {
                self.fresh_returns.contains(method) && self.type_holds_data_stack(ty)
            }
            // Fonction fraîche (retour allouant) : alloue au niveau courant.
            Expr::Call { func, .. } => {
                self.fresh_returns.contains(func) && self.type_holds_data_stack(ty)
            }
            // रूपम् avec au moins un champ श्रेणी/वाक्यम् : ses pointeurs
            // vivent sur la Data Stack.
            Expr::StructInit { name, .. } => {
                self.structs.get(name).map(|s| s.fields.values().any(|f| matches!(f, Type::Shreni(_) | Type::Vakya))).unwrap_or(false)
            }
            _ => false,
        }
    }

    fn check_expr(
        &self,
        expr: &Expr,
        scope: &HashMap<String, Type>,
        esc: &EscapeCtx,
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
                    let actual_ty = self.check_expr(f_expr, scope, esc)?;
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
                let obj_ty = self.check_expr(object, scope, esc)?;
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
                let obj_ty = self.check_expr(object, scope, esc)?;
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
                        if is_push_method(method) {
                            if args.len() != 1 {
                                return Err(format!(
                                    "La méthode '{}' (push) sur une श्रेणी attend exactement un argument",
                                    method
                                ));
                            }
                            let arg_ty = self.check_expr(&args[0], scope, esc)?;
                            if arg_ty != *elem_ty {
                                return Err(format!(
                                    "Incohérence de type pour l'argument de '{}' : la श्रेणी contient '{}', trouvé '{}'",
                                    method, elem_ty, arg_ty
                                ));
                            }
                            // Analyse d'échappement : étendre une श्रेणी déclarée
                            // hors du क्षेत्र courant ferait grandir le tableau
                            // au-dessus de la marque du bloc ; le rollback libérerait
                            // l'extension tandis que la श्रेणी lui survit (le
                            // runtime panique déjà dans ce cas : cette vérification
                            // statique le devance pour le cas courant).
                            if let Expr::Variable(obj_name) = object.as_ref() {
                                if let Some(&decl_depth) = esc.decl_depth.get(obj_name) {
                                    if decl_depth < esc.depth {
                                        return Err(format!(
                                            "Incohérence d'échappement : la méthode '{}' (योजय / push) étend la श्रेणी '{}' déclarée hors du क्षेत्र courant, et l'extension serait libérée au rollback de la sortie du bloc ; déclarez la श्रेणी dans le क्षेत्र, ou effectuez le push hors du क्षेत्र",
                                            method, obj_name
                                        ));
                                    }
                                }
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
                            let actual_ty = self.check_expr(arg, scope, esc)?;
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
                    let first_ty = self.check_expr(&elements[0], scope, esc)?;
                    for (i, elem) in elements.iter().enumerate().skip(1) {
                        let ty = self.check_expr(elem, scope, esc)?;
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
                let arr_ty = self.check_expr(array, scope, esc)?;
                let idx_ty = self.check_expr(index, scope, esc)?;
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
                let inner_ty = self.check_expr(expr, scope, esc)?;
                match op {
                    UnOp::Neg => match inner_ty {
                        Type::Purnanka => Ok(Type::Purnanka),
                        Type::Dashamsha => Ok(Type::Dashamsha),
                        other => Err(format!(
                            "Incohérence de type : l'opérateur unaire '-' ne peut pas s'appliquer au type '{}'",
                            other
                        )),
                    },
                    UnOp::BitNot => match inner_ty {
                        Type::Purnanka => Ok(Type::Purnanka),
                        other => Err(format!(
                            "Incohérence de type : l'opérateur unaire '~' (NON bit à bit) s'applique uniquement aux entiers ('पूर्णाङ्कः' / purnanka), trouvé '{}'",
                            other
                        )),
                    },
                }
            }
            Expr::Binary { op, left, right } => {
                let left_ty = self.check_expr(left, scope, esc)?;
                let right_ty = self.check_expr(right, scope, esc)?;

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
                    BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                        if left_ty == Type::Purnanka && right_ty == Type::Purnanka {
                            Ok(Type::Purnanka)
                        } else {
                            Err(format!(
                                "Les opérateurs bit à bit s'appliquent uniquement aux entiers ('पूर्णाङ्कः' / purnanka), trouvé '{}' et '{}'",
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
                    let fmt_ty = self.check_expr(&args[0], scope, esc)?;
                    if fmt_ty != Type::Vakya {
                        return Err(format!(
                            "Le premier argument de 'मुद्रय' (mudraya) doit être une chaîne de caractères ('वाक्यम्'), trouvé '{}'",
                            fmt_ty
                        ));
                    }
                    for arg in &args[1..] {
                        self.check_expr(arg, scope, esc)?;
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
                    let arg_ty = self.check_expr(&args[0], scope, esc)?;
                    match arg_ty {
                        Type::Shreni(_) => Ok(Type::Purnanka),
                        other => Err(format!(
                            "L'argument de 'dairghyam' doit être une श्रेणी (tableau), trouvé '{}'",
                            other
                        )),
                    }
                } else if func == "parivartaya" || func == "परिवर्तय" || func == "convert" {
                    if args.len() != 1 {
                        return Err(
                            "La fonction 'parivartaya' (परिवर्तय / convert) attend exactement un argument numérique"
                                .to_string(),
                        );
                    }
                    let arg_ty = self.check_expr(&args[0], scope, esc)?;
                    match arg_ty {
                        Type::Purnanka => Ok(Type::Dashamsha),
                        Type::Dashamsha => Ok(Type::Purnanka),
                        other => Err(format!(
                            "La fonction 'parivartaya' convertit un 'पूर्णाङ्कः' (purnanka) en 'दशांशः' (dashamsha) ou inversement, trouvé '{}'",
                            other
                        )),
                    }
                } else if func == "anka_patha" || func == "अङ्क_पठ" || func == "parse_int" {
                    if args.len() != 1 {
                        return Err("La fonction 'अङ्क_पठ' (anka_patha / parse_int) attend exactement un argument (une वाक्यम्)".to_string());
                    }
                    let arg_ty = self.check_expr(&args[0], scope, esc)?;
                    match arg_ty {
                        Type::Vakya => Ok(Type::Purnanka),
                        other => Err(format!(
                            "L'argument de 'अङ्क_पठ' (anka_patha / parse_int) doit être une chaîne ('वाक्यम्'), trouvé '{}'",
                            other
                        )),
                    }
                } else if func == "dashamsha_patha" || func == "दशांश_पठ" || func == "parse_float" {
                    if args.len() != 1 {
                        return Err("La fonction 'दशांश_पठ' (dashamsha_patha / parse_float) attend exactement un argument (une वाक्यम्)".to_string());
                    }
                    let arg_ty = self.check_expr(&args[0], scope, esc)?;
                    match arg_ty {
                        Type::Vakya => Ok(Type::Dashamsha),
                        other => Err(format!(
                            "L'argument de 'दशांश_पठ' (dashamsha_patha / parse_float) doit être une chaîne ('वाक्यम्'), trouvé '{}'",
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
                        let actual_ty = self.check_expr(arg, scope, esc)?;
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
                        let actual = self.check_expr(actual_expr, scope, esc)?;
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
                self.check_expr(e, scope, esc)?;
                Ok(Type::Purnanka)
            }
            Expr::ChanRecv(ch) => {
                self.check_expr(ch, scope, esc)?;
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

    // ===== Analyse d'échappement statique (*Escape Analysis* des क्षेत्र) =====

    #[test]
    fn test_kshetram_local_shreni_push_valid() {
        // (i) क्षेत्र avec tableau local + push local : valide, tout vit et meurt
        // avec le bloc (rollback de la Data Stack en une instruction).
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            क्षेत्र {
                मान सूची: श्रेणी[पूर्णाङ्कः] = [१०, २०] ;
                सूची.योजय(३०) ;
                सूची.push(४०) ;
                मुद्रय("%ld\n", सूची.dairghyam()) ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_return_shreni_from_kshetram_is_promoted() {
        // Depuis la promotion automatique au retour, retourner une श्रेणी ou
        // un वाक्यम् depuis l'intérieur d'un क्षेत्र est LÉGAL : le codegen
        // copie la valeur au niveau de la pile appelante avant le ret.
        let code = r#"
        कार्यम् निर्माता() -> श्रेणी[पूर्णाङ्कः] {
            क्षेत्र {
                प्रतिगच्छ [१, २, ३] ;
            }
            प्रतिगच्छ [] ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान s = निर्माता() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_return_vakya_var_from_kshetram_is_promoted() {
        // Return d'une VARIABLE marquée allocation-locale-क्षेत्र : légal et
        // promu (copie) — la concaténation survit au rollback du bloc.
        let code = r#"
        कार्यम् सन्देशक() -> वाक्यम् {
            क्षेत्र {
                मान पूर्ण: वाक्यम् = "नमस्ते " + "अग्नि" ;
                प्रतिगच्छ पूर्ण ;
            }
            प्रतिगच्छ "" ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान s = सन्देशक() ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_escape_fresh_call_assigned_to_outer_var() {
        // Appel à une fonction FRAÎCHE (retour allouant) depuis un क्षेत्र,
        // assigné à une variable externe : l'allocation vit au-dessus de la
        // marque du bloc → rejeté statiquement (fraîcheur interprocédurale).
        let code = r#"
        कार्यम् निर्माणम्() -> श्रेणी[पूर्णाङ्कः] {
            प्रतिगच्छ [१०, २०] ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान बाह्य: श्रेणी[पूर्णाङ्कः] = [] ;
            क्षेत्र {
                बाह्य = निर्माणम्() ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence d'échappement"), "message: {}", err);
    }

    #[test]
    fn test_borrowed_call_assigned_to_outer_var_valid() {
        // Une fonction NON fraîche (identité : transmet son paramètre) ne
        // réalloue pas : l'assignation depuis un क्षेत्र reste valide.
        let code = r#"
        कार्यम् आत्मा(त: श्रेणी[पूर्णाङ्कः]) -> श्रेणी[पूर्णाङ्कः] {
            प्रतिगच्छ त ;
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान बाह्य: श्रेणी[पूर्णाङ्कः] = [७, ८] ;
            क्षेत्र {
                बाह्य = आत्मा(बाह्य) ;
            }
            मुद्रय("%ld\n", बाह्य[०]) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_escape_return_ds_struct_from_kshetram_still_rejected() {
        // Une रूपम् dont un champ vit sur la Data Stack n'est pas promue :
        // son retour depuis un क्षेत्र reste rejeté.
        let code = r#"
        रूपम् व्यक्तिः {
            नाम: वाक्यम्
        }
        कार्यम् रचय() -> व्यक्तिः {
            क्षेत्र {
                प्रतिगच्छ व्यक्तिः { नाम: "अग्निः" } ;
            }
        }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence d'échappement"), "message: {}", err);
    }

    #[test]
    fn test_escape_assign_literal_to_outer_var() {
        // (iii) assignation d'un littéral de tableau à une variable externe
        // depuis un क्षेत्र : l'allocation serait libérée au rollback.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान बाह्य: श्रेणी[पूर्णाङ्कः] = [१] ;
            क्षेत्र {
                बाह्य = [२, ३] ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence d'échappement"), "message: {}", err);
        assert!(err.contains("'बाह्य'"), "message: {}", err);
        assert!(err.contains("क्षेत्र"), "message: {}", err);
    }

    #[test]
    fn test_escape_push_to_outer_shreni() {
        // (iv) push (योजय) sur un tableau déclaré hors du क्षेत्र courant :
        // l'extension grandirait au-dessus de la marque du bloc.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान बाह्य: श्रेणी[पूर्णाङ्कः] = [१, २] ;
            क्षेत्र {
                बाह्य.योजय(३) ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("Incohérence d'échappement"), "message: {}", err);
        assert!(err.contains("योजय"), "message: {}", err);
        assert!(err.contains("'बाह्य'"), "message: {}", err);
    }

    #[test]
    fn test_anka_patha_valid_and_errors() {
        let ok = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मान अङ्क: पूर्णाङ्कः = अङ्क_पठ(पाठ) ;
            मान दशा: दशांशः = दशांश_पठ("३.१४") ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(ok) {
            panic!("ERROR: {}", e);
        }

        let bad_arity = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क = अङ्क_पठ() ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(bad_arity).unwrap_err();
        assert!(err.contains("exactement un argument"), "message: {}", err);

        let bad_type = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क = parse_int(३.१४) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(bad_type).unwrap_err();
        assert!(err.contains("doit être une chaîne"), "message: {}", err);
        assert!(err.contains("वाक्यम्"), "message: {}", err);
    }

    #[test]
    fn test_kshetram_scalar_assign_to_outer_var_valid() {
        // (v) assignation d'entiers / chaînes littérales (constantes globales,
        // rien sur la Data Stack) à des variables externes depuis un क्षेत्र :
        // valide — purnanka et les littéraux de वाक्यम् n'allouent pas sur la pile.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान योग: पूर्णाङ्कः = ० ;
            मान नाम: वाक्यम् = "अग्नि" ;
            क्षेत्र {
                मान अन्त: श्रेणी[पूर्णाङ्कः] = [१, २] ;
                योग = योग + अन्त[१] ;
                नाम = "वह्निः" ;
            }
            मुद्रय("%ld %s\n", योग, नाम) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_parivartaya_conversions_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क: पूर्णाङ्कः = २२ ;
            मान भाग: दशांशः = परिवर्तय(अङ्क) / परिवर्तय(७) ;
            मान दशा: दशांशः = ३.९९ ;
            मान पूर्ण: पूर्णाङ्कः = परिवर्तय(दशा) ;
            मुद्रय("%f %ld\n", भाग, पूर्ण) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_parivartaya_non_numeric_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मान अङ्क: पूर्णाङ्कः = परिवर्तय(पाठ) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("parivartaya"), "message: {}", err);
        assert!(err.contains("पूर्णाङ्कः"), "message: {}", err);
        assert!(err.contains("दशांशः"), "message: {}", err);
    }

    #[test]
    fn test_parivartaya_arity_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान अङ्क: पूर्णाङ्कः = परिवर्तय(१, २) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("exactement un argument"), "message: {}", err);
    }

    #[test]
    fn test_bitwise_integer_ops_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान क = १२ ;
            मान ख = १० ;
            मान च = क & ख ;
            च = क | ख ;
            च = क ^ ख ;
            च = ~क ;
            च = क << २ ;
            च = क >> २ ;
            मुद्रय("%ld\n", च) ;
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_bitwise_float_operands_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मुद्रय("%ld\n", 1.5 & 2.5) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(
            err.contains("Les opérateurs bit à bit s'appliquent uniquement aux entiers ('पूर्णाङ्कः' / purnanka)"),
            "message: {}",
            err
        );
        assert!(err.contains("दशांशः"), "les types trouvés doivent être mentionnés : {}", err);
    }

    #[test]
    fn test_shift_string_operands_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मुद्रय("%ld\n", पाठ << ३) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(
            err.contains("Les opérateurs bit à bit s'appliquent uniquement aux entiers ('पूर्णाङ्कः' / purnanka)"),
            "message: {}",
            err
        );
        assert!(err.contains("वाक्यम्"), "le type fautif doit être mentionné : {}", err);
    }

    #[test]
    fn test_bitwise_not_requires_integer() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान पाठ: वाक्यम् = "४२" ;
            मुद्रय("%ld\n", ~पाठ) ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("~"), "l'opérateur fautif doit être mentionné : {}", err);
        assert!(err.contains("पूर्णाङ्कः"), "message: {}", err);
    }

    // --- त्यज (tyaj / break) & पुनः (punah / continue) ---

    #[test]
    fn test_tyaj_outside_loop_error() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            त्यज ;
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("त्यज"), "message: {}", err);
        assert!(err.contains("tyaj"), "message: {}", err);
    }

    #[test]
    fn test_punah_outside_loop_error() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            punah ;
            pratigaccha 0 ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("पुनः"), "message: {}", err);
        assert!(err.contains("punah"), "message: {}", err);
    }

    #[test]
    fn test_tyaj_and_punah_inside_yavat_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान गणकः: पूर्णाङ्कः = ० ;
            यावत् (गणकः < १०) {
                गणकः = गणकः + १ ;
                यदि (गणकः % २ == ०) {
                    पुनः ;
                }
                यदि (गणकः == ७) {
                    त्यज ;
                }
            }
            प्रतिगच्छ गणकः ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_tyaj_inside_kshetram_inside_loop_valid() {
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान गणकः: पूर्णाङ्कः = ० ;
            यावत् (गणकः < ५) {
                क्षेत्र {
                    मान आन्तरिकी: श्रेणी[पूर्णाङ्कः] = [गणकः, गणकः * २] ;
                    मुद्रय("%ld\n", आन्तरिकी[०]) ;
                    त्यज ;
                }
                गणकः = गणकः + १ ;
            }
            प्रतिगच्छ ० ;
        }
        "#;
        if let Err(e) = parse_and_check(code) {
            panic!("ERROR: {}", e);
        }
    }

    #[test]
    fn test_tyaj_inside_asamakalika_error() {
        // Sécurité IR : le corps d'un 'असमकालिक' est abaissé dans une fonction
        // séparée — 'त्यज' y serait un branchement invalide.
        let code = r#"
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            यावत् (मिथ्या) {
                असमकालिक {
                    त्यज ;
                }
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("त्यज"), "message: {}", err);
    }

    #[test]
    fn test_tyaj_inside_match_arm_error() {
        // Sécurité IR : les bras d'un परीक्ष sont abaissés comme blocs séparés
        // (switch + merge) — 'त्यज' y serait un branchement hors de portée.
        let code = r#"
        जाति फलम् { अ, ब }
        कार्यम् मुख्यम्() -> पूर्णाङ्कः {
            मान च: फलम् = फलम्::अ ;
            यावत् (मिथ्या) {
                परीक्ष (च) {
                    अ => { त्यज ; }
                    _ => { }
                }
            }
            प्रतिगच्छ ० ;
        }
        "#;
        let err = parse_and_check(code).unwrap_err();
        assert!(err.contains("en dehors d'une boucle"), "message: {}", err);
        assert!(err.contains("त्यज"), "message: {}", err);
    }
}
