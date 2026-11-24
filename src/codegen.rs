use crate::ast::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FnSig {
    pub params: Vec<Type>,
    pub return_type: Type,
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub _name: String,
    pub fields: Vec<(String, Type)>,
    pub field_indices: HashMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct MethodInfo {
    pub mangled_name: String,
    pub return_type: Type,
    pub params: Vec<Param>,
}

/// Labels d'une boucle 'यावत्' (while) en cours de génération, utilisés par
/// 'त्यज' (tyaj / break) et 'पुनः' (punah / continue).
#[derive(Debug, Clone)]
struct LoopLabels {
    /// Label de ré-évaluation de la condition (cible de 'पुनः').
    cond_label: String,
    /// Label de sortie de boucle (cible de 'त्यज').
    end_label: String,
    /// Profondeur de self.scope_stack à l'entrée de la boucle : les marques de
    /// क्षेत्र ouverts dans le corps doivent être restaurées avant de sauter.
    entry_scope_depth: usize,
}

pub struct CodeGen {
    /// Mode debug : émission des contrôles arithmétiques (débordement i64,
    /// division par zéro) autour des opérations sur पूर्णाङ्कः.
    debug_checks: bool,
    /// Vrai dès qu'un intrinsic d'arithmétique vérifiée a été émis (pour ne
    /// déclarer les @llvm.s*.with.overflow que s'ils sont réellement utilisés).
    used_overflow_intrinsics: bool,
    strings: Vec<String>,
    string_map: HashMap<String, usize>,
    label_counter: usize,
    reg_counter: usize,
    struct_map: HashMap<String, StructInfo>,
    enum_map: HashMap<String, EnumDef>,
    method_map: HashMap<(String, String), MethodInfo>,
    aux_functions: String,
    scope_stack: Vec<String>,
    /// Pile des boucles 'यावत्' en cours de génération (pour 'त्यज' / 'पुनः').
    loop_stack: Vec<LoopLabels>,
    /// Allocas de variables en attente d'être hoistés vers le bloc 'entry' de
    /// la fonction en cours de génération (une declaration dans un corps de
    /// boucle émettrait sinon un alloca par itération et épuiserait la pile
    /// d'appels).
    pending_allocas: Vec<String>,
    /// Pour la promotion au retour : registres (sommet de pile à l'entrée,
    /// profondeur des marques à l'entrée) de la fonction courante, quand son
    /// type de retour est une श्रेणी ou un वाक्यम् (données de la Data Stack).
    fn_entry: Option<(String, String)>,
}

impl CodeGen {
    pub fn new(debug_checks: bool) -> Self {
        Self {
            debug_checks,
            used_overflow_intrinsics: false,
            strings: Vec::new(),
            string_map: HashMap::new(),
            label_counter: 0,
            reg_counter: 0,
            struct_map: HashMap::new(),
            enum_map: HashMap::new(),
            method_map: HashMap::new(),
            aux_functions: String::new(),
            scope_stack: Vec::new(),
            loop_stack: Vec::new(),
            pending_allocas: Vec::new(),
            fn_entry: None,
        }
    }

    fn new_reg(&mut self) -> String {
        self.reg_counter += 1;
        format!("%r{}", self.reg_counter)
    }

    fn new_label(&mut self, prefix: &str) -> String {
        self.label_counter += 1;
        format!("{}.{}", prefix, self.label_counter)
    }

    fn get_or_create_string(&mut self, s: &str) -> usize {
        if let Some(&idx) = self.string_map.get(s) {
            return idx;
        }
        let idx = self.strings.len();
        self.strings.push(s.to_string());
        self.string_map.insert(s.to_string(), idx);
        idx
    }

    pub fn generate(mut self, program: &Program) -> Result<String, String> {
        // 1. Enregistrer toutes les structures et enums
        for s in &program.structs {
            let mut fields = Vec::new();
            let mut field_indices = HashMap::new();
            for (idx, f) in s.fields.iter().enumerate() {
                fields.push((f.name.clone(), f.ty.clone()));
                field_indices.insert(f.name.clone(), idx);
            }
            self.struct_map.insert(
                s.name.clone(),
                StructInfo {
                    _name: s.name.clone(),
                    fields,
                    field_indices,
                },
            );
        }

        for e in &program.enums {
            self.enum_map.insert(e.name.clone(), e.clone());
        }

        // 2. Enregistrer toutes les méthodes des blocs d'implémentation
        for impl_block in &program.impls {
            for method in &impl_block.methods {
                let mangled_name = format!(
                    "agni_fn_{}_{}",
                    sanitize_ident(&impl_block.struct_name),
                    sanitize_ident(&method.name)
                );
                self.method_map.insert(
                    (impl_block.struct_name.clone(), method.name.clone()),
                    MethodInfo {
                        mangled_name,
                        return_type: method.return_type.clone(),
                        params: method.params.clone(),
                    },
                );
            }
        }

        // 3. Collecte des signatures de toutes les fonctions globales
        let mut fn_sigs: HashMap<String, FnSig> = HashMap::new();
        for function in &program.functions {
            fn_sigs.insert(
                function.name.clone(),
                FnSig {
                    params: function.params.iter().map(|p| p.ty.clone()).collect(),
                    return_type: function.return_type.clone(),
                },
            );
        }

        let mut fn_output = String::new();

        // 4. Générer toutes les méthodes
        for impl_block in &program.impls {
            for method in &impl_block.methods {
                self.generate_method(&impl_block.struct_name, method, &fn_sigs, &mut fn_output)?;
            }
        }

        // 5. Générer toutes les fonctions globales
        for function in &program.functions {
            self.generate_function(function, &fn_sigs, &mut fn_output)?;
        }

        // Assemblage final du fichier .ll
        let mut full_ll = String::new();
        full_ll.push_str("; ModuleID = 'agni'\n");
        full_ll.push_str("source_filename = \"agni\"\n");
        full_ll.push_str("target triple = \"x86_64-unknown-linux-gnu\"\n\n");

        // Déclarations externes libc (printf, fflush) et runtime Agni (Goose Data Stack)
        full_ll.push_str("declare i32 @printf(i8*, ...)\n");
        full_ll.push_str("declare i32 @fflush(i8*)\n");
        full_ll.push_str("declare void @agni_init()\n");
        full_ll.push_str("declare i64 @agni_stack_save()\n");
        full_ll.push_str("declare void @agni_stack_restore(i64)\n");
        full_ll.push_str("declare i8* @agni_stack_alloc(i64)\n");
        full_ll.push_str("declare i64 @agni_stack_used()\n");
        full_ll.push_str("declare i64 @agni_mark_depth()\n");
        full_ll.push_str("declare i64* @agni_array_promote(i64*, i64, i64)\n");
        full_ll.push_str("declare i8* @agni_vakya_promote(i8*, i64, i64)\n");
        full_ll.push_str("declare void @agni_bounds_check(i64, i64)\n");
        full_ll.push_str("declare i8* @agni_string_concat(i8*, i8*)\n");
        full_ll.push_str("declare i64* @agni_array_new(i64)\n");
        full_ll.push_str("declare i64 @agni_array_len(i64*)\n");
        full_ll.push_str("declare i64 @agni_array_get(i64*, i64)\n");
        full_ll.push_str("declare void @agni_array_set(i64*, i64, i64)\n");
        full_ll.push_str("declare i64* @agni_array_push(i64*, i64)\n");
        full_ll.push_str("declare void @agni_panic(i8*)\n");
        full_ll.push_str("declare i8* @agni_task_spawn(i8*, i8*)\n");
        full_ll.push_str("declare i64 @agni_task_await(i8*)\n");
        full_ll.push_str("declare i8* @agni_nadi_new(i64)\n");
        full_ll.push_str("declare void @agni_nadi_send(i8*, i64)\n");
        full_ll.push_str("declare i64 @agni_nadi_recv(i8*)\n");
        full_ll.push_str("declare double @agni_vargamulam(double)\n");
        full_ll.push_str("declare double @agni_ghatam(double, double)\n");
        full_ll.push_str("declare i64 @agni_paramamulyam(i64)\n");
        full_ll.push_str("declare void @agni_virama(i64)\n");
        full_ll.push_str("declare void @agni_samarpana()\n");
        full_ll.push_str("declare i64 @agni_samaya_mili()\n");
        full_ll.push_str("declare i8* @agni_sanchika_patha(i8*)\n");
        full_ll.push_str("declare i64 @agni_sanchika_likha(i8*, i8*)\n");
        full_ll.push_str("declare i8* @agni_patha_pankti()\n");
        full_ll.push_str("declare i64 @agni_vakya_dairghyam(i8*)\n");
        full_ll.push_str("declare i64 @agni_vakya_antarbhavati(i8*, i8*)\n");
        full_ll.push_str("declare i64 @agni_vakya_tulana(i8*, i8*)\n");
        full_ll.push_str("declare i8* @agni_vakya_sankhya(i64)\n");
        full_ll.push_str("declare i64 @agni_anka_patha(i8*)\n");
        full_ll.push_str("declare double @agni_dashamsha_patha(i8*)\n");
        full_ll.push_str("declare i8* @agni_env_alloc(i64)\n");
        full_ll.push_str("declare void @agni_env_free(i8*)\n\n");

        // Intrinsic LLVM d'arithmétique vérifiée (mode debug uniquement) :
        // chaque appel retourne { résultat, bit de débordement }.
        if self.debug_checks && self.used_overflow_intrinsics {
            full_ll.push_str("declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)\n");
            full_ll.push_str("declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)\n");
            full_ll.push_str("declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)\n\n");
        }

        // Déclarations des types de structures
        for s in &program.structs {
            let s_info = &self.struct_map[&s.name];
            let field_tys: Vec<String> = s_info
                .fields
                .iter()
                .map(|(_, ty)| self.llvm_field_type(ty))
                .collect();
            let struct_ty_str = format!("%struct.{}", sanitize_ident(&s.name));
            full_ll.push_str(&format!(
                "{} = type {{ {} }}\n",
                struct_ty_str,
                field_tys.join(", ")
            ));
        }
        if !program.structs.is_empty() {
            full_ll.push('\n');
        }

        // Déclarations des types d'énumérations (जाति)
        for e in &program.enums {
            let enum_ty_str = format!("%enum.{}", sanitize_ident(&e.name));
            full_ll.push_str(&format!("{} = type {{ i64, i64 }}\n", enum_ty_str));
        }
        if !program.enums.is_empty() {
            full_ll.push('\n');
        }

        // Émission des chaînes de caractères globales
        for (i, s) in self.strings.iter().enumerate() {
            let (llvm_str, byte_len) = escape_llvm_string(s);
            full_ll.push_str(&format!(
                "@str.{} = private unnamed_addr constant [{} x i8] c\"{}\\00\", align 1\n",
                i,
                byte_len + 1,
                llvm_str
            ));
        }
        if !self.strings.is_empty() {
            full_ll.push('\n');
        }

        full_ll.push_str(&self.aux_functions);
        full_ll.push_str(&fn_output);
        Ok(full_ll)
    }

    fn llvm_field_type(&self, ty: &Type) -> String {
        match ty {
            Type::Purnanka => "i64".to_string(),
            Type::Dashamsha => "double".to_string(),
            Type::Satyam => "i1".to_string(),
            Type::Vakya => "i8*".to_string(),
            Type::Shunyam => "void".to_string(),
            Type::Custom(name) => {
                if self.enum_map.contains_key(name) {
                    format!("%enum.{}*", sanitize_ident(name))
                } else {
                    format!("%struct.{}*", sanitize_ident(name))
                }
            }
            Type::Shreni(_) => "i64*".to_string(),
            Type::Nadi | Type::Pratijna => "i8*".to_string(),
        }
    }

    fn generate_method(
        &mut self,
        struct_name: &str,
        f: &Function,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(), String> {
        self.reg_counter = 0;

        let ret_ty = self.llvm_field_type(&f.return_type);
        let fn_name = format!(
            "agni_fn_{}_{}",
            sanitize_ident(struct_name),
            sanitize_ident(&f.name)
        );
        let struct_ty_str = format!("%struct.{}", sanitize_ident(struct_name));

        // Début du texte de cette méthode dans `out` (hoisting des allocas).
        let fn_out_start = out.len();

        // Premier paramètre : pointeur sur l'instance courante (%arg.idam)
        let mut param_strs = vec![format!("{}* %arg.idam", struct_ty_str)];
        for p in &f.params {
            let ty_str = self.llvm_field_type(&p.ty);
            param_strs.push(format!("{} %arg.{}", ty_str, sanitize_ident(&p.name)));
        }

        out.push_str(&format!(
            "define {} @{}({}) {{\n",
            ret_ty,
            fn_name,
            param_strs.join(", ")
        ));
        out.push_str("entry:\n");
        self.scope_stack.clear();
        self.loop_stack.clear();
        self.fn_entry = None;

        // Promotion au retour : mémoriser le niveau d'entrée quand la fonction
        // retourne une valeur vivant sur la Data Stack (श्रेणी / वाक्यम्).
        if matches!(f.return_type, Type::Shreni(_) | Type::Vakya) {
            let entry_top = self.new_reg();
            out.push_str(&format!("  {} = call i64 @agni_stack_used()\n", entry_top));
            let marks0 = self.new_reg();
            out.push_str(&format!("  {} = call i64 @agni_mark_depth()\n", marks0));
            self.fn_entry = Some((entry_top, marks0));
        }

        let mut locals: HashMap<String, (String, Type)> = HashMap::new();

        // Enregistrer 'इदम्' et 'idam' comme pointeur direct sur l'objet
        locals.insert(
            "इदम्".to_string(),
            (
                "%arg.idam".to_string(),
                Type::Custom(struct_name.to_string()),
            ),
        );
        locals.insert(
            "idam".to_string(),
            (
                "%arg.idam".to_string(),
                Type::Custom(struct_name.to_string()),
            ),
        );

        for p in &f.params {
            let alloca_reg = self.new_reg();
            let ty_str = self.llvm_field_type(&p.ty);
            let align = llvm_align(&p.ty);
            out.push_str(&format!(
                "  {} = alloca {}, align {}\n",
                alloca_reg, ty_str, align
            ));
            out.push_str(&format!(
                "  store {} %arg.{}, {}* {}, align {}\n",
                ty_str,
                sanitize_ident(&p.name),
                ty_str,
                alloca_reg,
                align
            ));
            locals.insert(p.name.clone(), (alloca_reg, p.ty.clone()));
        }

        let mut terminated = false;
        for stmt in &f.body {
            terminated = self.generate_statement(stmt, &mut locals, false, &f.return_type, fn_sigs, out)?;
            if terminated {
                break;
            }
        }

        if !terminated {
            match f.return_type {
                Type::Purnanka => out.push_str("  ret i64 0\n"),
                Type::Dashamsha => out.push_str("  ret double 0.0\n"),
                Type::Satyam => out.push_str("  ret i1 0\n"),
                Type::Vakya => out.push_str("  ret i8* null\n"),
                Type::Shunyam => out.push_str("  ret void\n"),
                Type::Custom(ref name) => {
                    out.push_str(&format!("  ret %struct.{}* null\n", sanitize_ident(name)));
                }
                Type::Shreni(_) => out.push_str("  ret i64* null\n"),
                Type::Nadi | Type::Pratijna => out.push_str("  ret i8* null\n"),
            }
        }

        out.push_str("}\n\n");

        // Hoisting des allocas de variables vers le bloc 'entry' de CETTE
        // méthode (elles ne doivent pas fuiter vers la fonction suivante).
        let allocas = std::mem::take(&mut self.pending_allocas);
        splice_allocas_after_entry(out, fn_out_start, &allocas);
        self.fn_entry = None;
        Ok(())
    }

    fn generate_function(
        &mut self,
        f: &Function,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(), String> {
        self.reg_counter = 0;
        self.scope_stack.clear();
        self.loop_stack.clear();
        let is_main = f.name == "main";

        let ret_ty = if is_main {
            "i32".to_string()
        } else {
            self.llvm_field_type(&f.return_type)
        };

        let fn_name = if is_main {
            "main".to_string()
        } else {
            sanitize_symbol_name(&f.name)
        };

        let mut param_strs = Vec::new();
        for p in &f.params {
            let ty_str = self.llvm_field_type(&p.ty);
            param_strs.push(format!("{} %arg.{}", ty_str, sanitize_ident(&p.name)));
        }

        // Début du texte de cette fonction dans `out` (pour le hoisting final
        // des allocas de variables vers le bloc 'entry').
        let fn_out_start = out.len();
        out.push_str(&format!("define {} @{}({}) {{\n", ret_ty, fn_name, param_strs.join(", ")));
        out.push_str("entry:\n");
        if is_main {
            out.push_str("  call void @agni_init()\n");
        }
        self.fn_entry = None;

        // Promotion au retour : mémoriser le niveau d'entrée quand la fonction
        // retourne une valeur vivant sur la Data Stack (श्रेणी / वाक्यम्).
        if !is_main && matches!(f.return_type, Type::Shreni(_) | Type::Vakya) {
            let entry_top = self.new_reg();
            out.push_str(&format!("  {} = call i64 @agni_stack_used()\n", entry_top));
            let marks0 = self.new_reg();
            out.push_str(&format!("  {} = call i64 @agni_mark_depth()\n", marks0));
            self.fn_entry = Some((entry_top, marks0));
        }

        let mut locals: HashMap<String, (String, Type)> = HashMap::new();

        for p in &f.params {
            let alloca_reg = self.new_reg();
            let ty_str = self.llvm_field_type(&p.ty);
            let align = llvm_align(&p.ty);
            out.push_str(&format!("  {} = alloca {}, align {}\n", alloca_reg, ty_str, align));
            out.push_str(&format!(
                "  store {} %arg.{}, {}* {}, align {}\n",
                ty_str,
                sanitize_ident(&p.name),
                ty_str,
                alloca_reg,
                align
            ));
            locals.insert(p.name.clone(), (alloca_reg, p.ty.clone()));
        }

        let mut terminated = false;
        for stmt in &f.body {
            terminated = self.generate_statement(stmt, &mut locals, is_main, &f.return_type, fn_sigs, out)?;
            if terminated {
                break;
            }
        }

        if !terminated {
            if is_main {
                out.push_str("  ret i32 0\n");
            } else {
                match f.return_type {
                    Type::Purnanka => out.push_str("  ret i64 0\n"),
                    Type::Dashamsha => out.push_str("  ret double 0.0\n"),
                    Type::Satyam => out.push_str("  ret i1 0\n"),
                    Type::Vakya => out.push_str("  ret i8* null\n"),
                    Type::Shunyam => out.push_str("  ret void\n"),
                    Type::Custom(ref name) => {
                        out.push_str(&format!("  ret %struct.{}* null\n", sanitize_ident(name)));
                    }
                    Type::Shreni(_) => out.push_str("  ret i64* null\n"),
                    Type::Nadi | Type::Pratijna => out.push_str("  ret i8* null\n"),
                }
            }
        }

        out.push_str("}\n\n");

        // Hoisting : les allocas de variables (émis dans pending_allocas par
        // Statement::VarDecl) sont insérés au bloc 'entry', qui domine tous
        // les autres — une declaration dans un corps de boucle n'épuise plus
        // la pile d'appels à chaque itération.
        let allocas = std::mem::take(&mut self.pending_allocas);
        splice_allocas_after_entry(out, fn_out_start, &allocas);
        Ok(())
    }

    fn resolve_struct_pointer(
        &mut self,
        expr: &Expr,
        locals: &HashMap<String, (String, Type)>,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(String, String), String> {
        match expr {
            Expr::Variable(name) => {
                let (reg, ty) = locals
                    .get(name)
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                match ty {
                    Type::Custom(s_name) => Ok((reg.clone(), s_name.clone())),
                    other => Err(format!(
                        "La variable '{}' n'est pas une structure ({:?})",
                        name, other
                    )),
                }
            }
            Expr::Idam => {
                let (reg, ty) = locals
                    .get("इदम्")
                    .or_else(|| locals.get("idam"))
                    .ok_or_else(|| {
                        "Utilisation de 'इदम्' / 'idam' hors d'une méthode".to_string()
                    })?;
                match ty {
                    Type::Custom(s_name) => Ok((reg.clone(), s_name.clone())),
                    other => Err(format!("'इदम्' n'est pas une structure ({:?})", other)),
                }
            }
            Expr::StructInit { name, .. } => {
                let (ptr, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                Ok((ptr, name.clone()))
            }
            Expr::EnumVariant { enum_name, .. } => {
                let (ptr, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                Ok((ptr, enum_name.clone()))
            }
            Expr::IndexAccess { .. } => {
                let (ptr, ty) = self.generate_expr(expr, locals, fn_sigs, out)?;
                match ty {
                    Type::Custom(sname) => Ok((ptr, sname)),
                    other => Err(format!("L'élément du tableau n'est pas une structure ({:?})", other)),
                }
            }
            Expr::FieldAccess { object, field } => {
                let (inner_ptr, inner_sname) =
                    self.resolve_struct_pointer(object, locals, fn_sigs, out)?;
                let inner_info = self
                    .struct_map
                    .get(&inner_sname)
                    .ok_or_else(|| format!("Structure inconnue '{}'", inner_sname))?
                    .clone();
                let idx = inner_info
                    .field_indices
                    .get(field)
                    .ok_or_else(|| format!("Champ inconnu '{}' sur '{}'", field, inner_sname))?;
                let field_ty = &inner_info.fields[*idx].1;
                match field_ty {
                    Type::Custom(nested_sname) => {
                        let struct_ty_str = format!("%struct.{}", sanitize_ident(&inner_sname));
                        let f_ptr = self.new_reg();
                        out.push_str(&format!(
                            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                            f_ptr, struct_ty_str, struct_ty_str, inner_ptr, idx
                        ));
                        Ok((f_ptr, nested_sname.clone()))
                    }
                    other => Err(format!(
                        "Le champ '{}' n'est pas une structure ({:?})",
                        field, other
                    )),
                }
            }
            _ => Err(format!(
                "Impossible de résoudre le pointeur d'objet pour {:?}",
                expr
            )),
        }
    }

    fn generate_statement(
        &mut self,
        stmt: &Statement,
        locals: &mut HashMap<String, (String, Type)>,
        is_main: bool,
        ret_type: &Type,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<bool, String> {
        match stmt {
            Statement::VarDecl { name, ty, init } => {
                if let Expr::StructInit { name: struct_name, fields } = init {
                    let s_info = self
                        .struct_map
                        .get(struct_name)
                        .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                        .clone();
                    let struct_ty_str = format!("%struct.{}", sanitize_ident(struct_name));
                    let alloca_reg = self.new_reg();
                    self.pending_allocas.push(format!(
                        "  {} = alloca {}, align 8\n",
                        alloca_reg, struct_ty_str
                    ));

                    for (idx, (f_name, f_ty)) in s_info.fields.iter().enumerate() {
                        let f_expr = fields.iter().find(|(n, _)| n == f_name).map(|(_, e)| e);
                        let (val, _) = if let Some(e) = f_expr {
                            self.generate_expr(e, locals, fn_sigs, out)?
                        } else {
                            ("0".to_string(), f_ty.clone())
                        };
                        let f_ptr = self.new_reg();
                        let f_ty_str = self.llvm_field_type(f_ty);
                        let align = llvm_align(f_ty);
                        out.push_str(&format!(
                            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                            f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                        ));
                        out.push_str(&format!(
                            "  store {} {}, {}* {}, align {}\n",
                            f_ty_str, val, f_ty_str, f_ptr, align
                        ));
                    }
                    locals.insert(name.clone(), (alloca_reg, Type::Custom(struct_name.clone())));
                    Ok(false)
                } else {
                    let (init_val, init_ty) = self.generate_expr(init, locals, fn_sigs, out)?;
                    let var_ty = ty.clone().unwrap_or(init_ty);

                    if let Type::Custom(ref struct_name) = var_ty {
                        if self.enum_map.contains_key(struct_name) {
                            let ty_str = format!("%enum.{}*", sanitize_ident(struct_name));
                            let alloca_reg = self.new_reg();
                            self.pending_allocas.push(format!("  {} = alloca {}, align 8\n", alloca_reg, ty_str));
                            out.push_str(&format!(
                                "  store {} {}, {}* {}, align 8\n",
                                ty_str, init_val, ty_str, alloca_reg
                            ));
                            locals.insert(name.clone(), (alloca_reg, var_ty));
                            Ok(false)
                        } else {
                            let s_info = self
                                .struct_map
                                .get(struct_name)
                                .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                                .clone();
                            let struct_ty_str = format!("%struct.{}", sanitize_ident(struct_name));
                            let alloca_reg = self.new_reg();
                            self.pending_allocas.push(format!(
                                "  {} = alloca {}, align 8\n",
                                alloca_reg, struct_ty_str
                            ));

                            let (src_ptr, _) = self.resolve_struct_pointer(init, locals, fn_sigs, out)?;
                            for (idx, (_, f_ty)) in s_info.fields.iter().enumerate() {
                                let f_ty_str = self.llvm_field_type(f_ty);
                                let align = llvm_align(f_ty);
                                let src_f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    src_f_ptr, struct_ty_str, struct_ty_str, src_ptr, idx
                                ));
                                let val_reg = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = load {}, {}* {}, align {}\n",
                                    val_reg, f_ty_str, f_ty_str, src_f_ptr, align
                                ));
                                let dst_f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    dst_f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                                ));
                                out.push_str(&format!(
                                    "  store {} {}, {}* {}, align {}\n",
                                    f_ty_str, val_reg, f_ty_str, dst_f_ptr, align
                                ));
                            }
                            locals.insert(name.clone(), (alloca_reg, var_ty));
                            Ok(false)
                        }
                    } else {
                        let ty_str = self.llvm_field_type(&var_ty);
                        let align = llvm_align(&var_ty);
                        let alloca_reg = self.new_reg();
                        self.pending_allocas.push(format!("  {} = alloca {}, align {}\n", alloca_reg, ty_str, align));
                        out.push_str(&format!(
                            "  store {} {}, {}* {}, align {}\n",
                            ty_str, init_val, ty_str, alloca_reg, align
                        ));
                        locals.insert(name.clone(), (alloca_reg, var_ty));
                        Ok(false)
                    }
                }
            }
            Statement::Assign { name, expr } => {
                let (alloca_reg, var_ty) = locals
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;

                if let Type::Custom(ref struct_name) = var_ty {
                    if self.enum_map.contains_key(struct_name) {
                        let (val, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                        let ty_str = format!("%enum.{}*", sanitize_ident(struct_name));
                        out.push_str(&format!(
                            "  store {} {}, {}* {}, align 8\n",
                            ty_str, val, ty_str, alloca_reg
                        ));
                        return Ok(false);
                    }
                    let s_info = self
                        .struct_map
                        .get(struct_name)
                        .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                        .clone();
                    let struct_ty_str = format!("%struct.{}", sanitize_ident(struct_name));

                    if let Expr::StructInit { name: s_name, fields } = expr {
                        if s_name != struct_name {
                            return Err(format!(
                                "Type de structure incompatible : attendu '{}', trouvé '{}'",
                                struct_name, s_name
                            ));
                        }
                        for (idx, (f_name, f_ty)) in s_info.fields.iter().enumerate() {
                            let f_expr = fields.iter().find(|(n, _)| n == f_name).map(|(_, e)| e);
                            let (val, _) = if let Some(e) = f_expr {
                                self.generate_expr(e, locals, fn_sigs, out)?
                            } else {
                                ("0".to_string(), f_ty.clone())
                            };
                            let f_ptr = self.new_reg();
                            let f_ty_str = self.llvm_field_type(f_ty);
                            let align = llvm_align(f_ty);
                            out.push_str(&format!(
                                "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                            ));
                            out.push_str(&format!(
                                "  store {} {}, {}* {}, align {}\n",
                                f_ty_str, val, f_ty_str, f_ptr, align
                            ));
                        }
                    } else {
                        let (src_ptr, _) = self.resolve_struct_pointer(expr, locals, fn_sigs, out)?;
                        for (idx, (_, f_ty)) in s_info.fields.iter().enumerate() {
                            let f_ty_str = self.llvm_field_type(f_ty);
                            let align = llvm_align(f_ty);
                            let src_f_ptr = self.new_reg();
                            out.push_str(&format!(
                                "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                src_f_ptr, struct_ty_str, struct_ty_str, src_ptr, idx
                            ));
                            let val_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = load {}, {}* {}, align {}\n",
                                val_reg, f_ty_str, f_ty_str, src_f_ptr, align
                            ));
                            let dst_f_ptr = self.new_reg();
                            out.push_str(&format!(
                                "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                dst_f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                            ));
                            out.push_str(&format!(
                                "  store {} {}, {}* {}, align {}\n",
                                f_ty_str, val_reg, f_ty_str, dst_f_ptr, align
                            ));
                        }
                    }
                    Ok(false)
                } else {
                    let (val, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                    let ty_str = self.llvm_field_type(&var_ty);
                    let align = llvm_align(&var_ty);
                    out.push_str(&format!(
                        "  store {} {}, {}* {}, align {}\n",
                        ty_str, val, ty_str, alloca_reg, align
                    ));
                    Ok(false)
                }
            }
            Statement::FieldAssign { object, field, expr } => {
                let (obj_ptr, struct_name) =
                    self.resolve_struct_pointer(object, locals, fn_sigs, out)?;
                let s_info = self
                    .struct_map
                    .get(&struct_name)
                    .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                    .clone();
                let idx = s_info
                    .field_indices
                    .get(field)
                    .ok_or_else(|| format!("Champ inconnu '{}' sur structure '{}'", field, struct_name))?;
                let f_ty = &s_info.fields[*idx].1;
                let f_ty_str = self.llvm_field_type(f_ty);
                let align = llvm_align(f_ty);
                let struct_ty_str = format!("%struct.{}", sanitize_ident(&struct_name));

                let (val, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                let f_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                    f_ptr, struct_ty_str, struct_ty_str, obj_ptr, idx
                ));
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align {}\n",
                    f_ty_str, val, f_ty_str, f_ptr, align
                ));
                Ok(false)
            }
            Statement::If { cond, then_branch, else_branch } => {
                let (cond_val, cond_ty) = self.generate_expr(cond, locals, fn_sigs, out)?;
                let cond_bool = if cond_ty == Type::Satyam {
                    cond_val
                } else if cond_ty == Type::Dashamsha {
                    let cmp_reg = self.new_reg();
                    out.push_str(&format!("  {} = fcmp one double {}, 0.0\n", cmp_reg, cond_val));
                    cmp_reg
                } else {
                    let cmp_reg = self.new_reg();
                    out.push_str(&format!("  {} = icmp ne i64 {}, 0\n", cmp_reg, cond_val));
                    cmp_reg
                };

                let then_lbl = self.new_label("then");
                let else_lbl = self.new_label("else");
                let merge_lbl = self.new_label("merge");

                if else_branch.is_some() {
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cond_bool, then_lbl, else_lbl
                    ));
                } else {
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cond_bool, then_lbl, merge_lbl
                    ));
                }

                out.push_str(&format!("{}:\n", then_lbl));
                let mut then_term = false;
                for s in then_branch {
                    then_term = self.generate_statement(s, locals, is_main, ret_type, fn_sigs, out)?;
                    if then_term {
                        break;
                    }
                }
                if !then_term {
                    out.push_str(&format!("  br label %{}\n", merge_lbl));
                }

                let mut else_term = false;
                if let Some(else_stmts) = else_branch {
                    out.push_str(&format!("{}:\n", else_lbl));
                    for s in else_stmts {
                        else_term = self.generate_statement(s, locals, is_main, ret_type, fn_sigs, out)?;
                        if else_term {
                            break;
                        }
                    }
                    if !else_term {
                        out.push_str(&format!("  br label %{}\n", merge_lbl));
                    }
                }

                if then_term && else_term {
                    Ok(true)
                } else {
                    out.push_str(&format!("{}:\n", merge_lbl));
                    Ok(false)
                }
            }
            Statement::While { cond, body } => {
                let cond_lbl = self.new_label("while.cond");
                let body_lbl = self.new_label("while.body");
                let end_lbl = self.new_label("while.end");

                out.push_str(&format!("  br label %{}\n", cond_lbl));
                out.push_str(&format!("{}:\n", cond_lbl));

                let (cond_val, cond_ty) = self.generate_expr(cond, locals, fn_sigs, out)?;
                let cond_bool = if cond_ty == Type::Satyam {
                    cond_val
                } else if cond_ty == Type::Dashamsha {
                    let cmp_reg = self.new_reg();
                    out.push_str(&format!("  {} = fcmp one double {}, 0.0\n", cmp_reg, cond_val));
                    cmp_reg
                } else {
                    let cmp_reg = self.new_reg();
                    out.push_str(&format!("  {} = icmp ne i64 {}, 0\n", cmp_reg, cond_val));
                    cmp_reg
                };

                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cond_bool, body_lbl, end_lbl
                ));

                out.push_str(&format!("{}:\n", body_lbl));
                // Enregistrer les labels de cette boucle pour 'त्यज' / 'पुनः'
                // avant de générer le corps (entry_scope_depth capture les
                // क्षेत्र déjà ouverts, à ne PAS restaurer au moment du saut).
                self.loop_stack.push(LoopLabels {
                    cond_label: cond_lbl.clone(),
                    end_label: end_lbl.clone(),
                    entry_scope_depth: self.scope_stack.len(),
                });
                let mut body_term = false;
                for s in body {
                    body_term = self.generate_statement(s, locals, is_main, ret_type, fn_sigs, out)?;
                    if body_term {
                        break;
                    }
                }
                self.loop_stack.pop();
                if !body_term {
                    out.push_str(&format!("  br label %{}\n", cond_lbl));
                }

                out.push_str(&format!("{}:\n", end_lbl));
                Ok(false)
            }
            Statement::Break => {
                let loop_info = self.loop_stack.last().cloned().ok_or_else(|| {
                    "Erreur interne : 'त्यज' (tyaj / break) rencontré en dehors de toute boucle 'यावत्' (while)".to_string()
                })?;
                // Rollback des क्षेत्र ouverts dans le corps de la boucle
                // (du plus profond au plus externe) avant de sauter.
                for mark in self.scope_stack[loop_info.entry_scope_depth..].iter().rev() {
                    out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark));
                }
                out.push_str(&format!("  br label %{}\n", loop_info.end_label));
                Ok(true)
            }
            Statement::Continue => {
                let loop_info = self.loop_stack.last().cloned().ok_or_else(|| {
                    "Erreur interne : 'पुनः' (punah / continue) rencontré en dehors de toute boucle 'यावत्' (while)".to_string()
                })?;
                // Même rollback que 'त्यज' : les क्षेत्र du corps doivent être
                // quittés proprement avant de ré-évaluer la condition.
                for mark in self.scope_stack[loop_info.entry_scope_depth..].iter().rev() {
                    out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark));
                }
                out.push_str(&format!("  br label %{}\n", loop_info.cond_label));
                Ok(true)
            }
            Statement::Return(expr_opt) => {
                if is_main {
                    let ret_val = if let Some(e) = expr_opt {
                        let (v, v_ty) = self.generate_expr(e, locals, fn_sigs, out)?;
                        if v_ty == Type::Purnanka {
                            let trunc_reg = self.new_reg();
                            out.push_str(&format!("  {} = trunc i64 {} to i32\n", trunc_reg, v));
                            trunc_reg
                        } else {
                            "0".to_string()
                        }
                    } else {
                        "0".to_string()
                    };
                    for mark in self.scope_stack.iter().rev() {
                        out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark));
                    }
                    out.push_str(&format!("  ret i32 {}\n", ret_val));
                } else if let Some(e) = expr_opt {
                    let (v, _) = self.generate_expr(e, locals, fn_sigs, out)?;
                    let ty_str = self.llvm_field_type(ret_type);

                    // Promotion au retour : si des क्षेत्र sont encore actifs et
                    // que la valeur vit sur la Data Stack, la copier au niveau
                    // de la pile appelante AVANT le ret (sinon le rollback des
                    // blocs libérerait la valeur retournée). agni_*_promote
                    // restaure lui-même le pointeur au niveau d'entrée : ne pas
                    // réémettre les restaurations par marque ici.
                    let promotable = matches!(ret_type, Type::Shreni(_) | Type::Vakya);
                    if !self.scope_stack.is_empty() && promotable {
                        if let Some((entry_top, marks0)) = self.fn_entry.clone() {
                            let ret_val = match ret_type {
                                Type::Shreni(_) => {
                                    let p = self.new_reg();
                                    out.push_str(&format!(
                                        "  {} = call i64* @agni_array_promote(i64* {}, i64 {}, i64 {})\n",
                                        p, v, entry_top, marks0
                                    ));
                                    p
                                }
                                _ => {
                                    let p = self.new_reg();
                                    out.push_str(&format!(
                                        "  {} = call i8* @agni_vakya_promote(i8* {}, i64 {}, i64 {})\n",
                                        p, v, entry_top, marks0
                                    ));
                                    p
                                }
                            };
                            out.push_str(&format!("  ret {} {}\n", ty_str, ret_val));
                            return Ok(true);
                        }
                    }

                    for mark in self.scope_stack.iter().rev() {
                        out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark));
                    }
                    out.push_str(&format!("  ret {} {}\n", ty_str, v));
                } else {
                    for mark in self.scope_stack.iter().rev() {
                        out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark));
                    }
                    out.push_str("  ret void\n");
                }
                Ok(true)
            }
            Statement::Scope(stmts) => {
                let mark_reg = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_stack_save()\n", mark_reg));
                self.scope_stack.push(mark_reg.clone());

                let mut scope_locals = locals.clone();
                let mut terminated = false;
                for s in stmts {
                    terminated = self.generate_statement(s, &mut scope_locals, is_main, ret_type, fn_sigs, out)?;
                    if terminated {
                        break;
                    }
                }

                self.scope_stack.pop();
                if !terminated {
                    out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark_reg));
                }
                Ok(terminated)
            }
            Statement::IndexAssign { array, index, expr } => {
                let (arr_val, _) = self.generate_expr(array, locals, fn_sigs, out)?;
                let (idx_val, _) = self.generate_expr(index, locals, fn_sigs, out)?;
                let (val, val_ty) = self.generate_expr(expr, locals, fn_sigs, out)?;
                let val_i64 = self.coerce_to_i64_slot(val, &val_ty, out);

                out.push_str(&format!(
                    "  call void @agni_array_set(i64* {}, i64 {}, i64 {})\n",
                    arr_val, idx_val, val_i64
                ));
                Ok(false)
            }
            Statement::Match { expr, arms } => {
                let (enum_ptr, enum_ty) = self.generate_expr(expr, locals, fn_sigs, out)?;
                let enum_name = match enum_ty {
                    Type::Custom(ref n) => n.clone(),
                    _ => return Err("Match attend une जाति (enum)".to_string()),
                };
                let enum_def = self.enum_map.get(&enum_name).ok_or_else(|| {
                    format!("जाति inconnue '{}'", enum_name)
                })?.clone();

                let enum_ty_str = format!("%enum.{}", sanitize_ident(&enum_name));
                let tag_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    tag_ptr, enum_ty_str, enum_ty_str, enum_ptr
                ));
                let tag_val = self.new_reg();
                out.push_str(&format!(
                    "  {} = load i64, i64* {}, align 8\n",
                    tag_val, tag_ptr
                ));

                let default_lbl = self.new_label("match.default");
                let merge_lbl = self.new_label("match.merge");

                let mut case_labels = Vec::new();
                let mut switch_cases = Vec::new();

                for (idx, _arm) in arms.iter().enumerate() {
                    let case_lbl = self.new_label(&format!("match.case{}", idx));
                    case_labels.push(case_lbl.clone());
                }

                for (arm, case_lbl) in arms.iter().zip(&case_labels) {
                    if !arm.is_wildcard {
                        if let Some((v_idx, _)) = enum_def.variants.iter().enumerate().find(|(_, v)| v.name == arm.variant) {
                            switch_cases.push(format!("i64 {}, label %{}", v_idx, case_lbl));
                        }
                    }
                }

                out.push_str(&format!(
                    "  switch i64 {}, label %{} [ {} ]\n",
                    tag_val,
                    default_lbl,
                    switch_cases.join(" ")
                ));

                let mut all_terminated = true;

                for (arm, case_lbl) in arms.iter().zip(&case_labels) {
                    out.push_str(&format!("{}:\n", case_lbl));
                    let mut arm_locals = locals.clone();

                    if !arm.is_wildcard {
                        if let Some((_, v)) = enum_def.variants.iter().enumerate().find(|(_, v)| v.name == arm.variant) {
                            if let (Some(var_name), Some(payload_ty)) = (&arm.bind_var, &v.payload_ty) {
                                let payload_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1\n",
                                    payload_ptr, enum_ty_str, enum_ty_str, enum_ptr
                                ));
                                let raw_payload = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = load i64, i64* {}, align 8\n",
                                    raw_payload, payload_ptr
                                ));

                                let (cast_val, p_ty_str) = match payload_ty {
                                    Type::Purnanka => (raw_payload, "i64".to_string()),
                                    Type::Dashamsha => {
                                        let b_reg = self.new_reg();
                                        out.push_str(&format!("  {} = bitcast i64 {} to double\n", b_reg, raw_payload));
                                        (b_reg, "double".to_string())
                                    }
                                    Type::Satyam => {
                                        let t_reg = self.new_reg();
                                        out.push_str(&format!("  {} = trunc i64 {} to i1\n", t_reg, raw_payload));
                                        (t_reg, "i1".to_string())
                                    }
                                    Type::Vakya => {
                                        let p_reg = self.new_reg();
                                        out.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", p_reg, raw_payload));
                                        (p_reg, "i8*".to_string())
                                    }
                                    _ => (raw_payload, "i64".to_string()),
                                };

                                let alloca_reg = self.new_reg();
                                out.push_str(&format!("  {} = alloca {}, align 8\n", alloca_reg, p_ty_str));
                                out.push_str(&format!("  store {} {}, {}* {}, align 8\n", p_ty_str, cast_val, p_ty_str, alloca_reg));
                                arm_locals.insert(var_name.clone(), (alloca_reg, payload_ty.clone()));
                            }
                        }
                    }

                    let mut term = false;
                    for s in &arm.body {
                        term = self.generate_statement(s, &mut arm_locals, is_main, ret_type, fn_sigs, out)?;
                        if term {
                            break;
                        }
                    }
                    if !term {
                        all_terminated = false;
                        out.push_str(&format!("  br label %{}\n", merge_lbl));
                    }
                }

                out.push_str(&format!("{}:\n", default_lbl));
                let wildcard_arm = arms.iter().find(|a| a.is_wildcard);
                if let Some(w_arm) = wildcard_arm {
                    let mut w_locals = locals.clone();
                    let mut term = false;
                    for s in &w_arm.body {
                        term = self.generate_statement(s, &mut w_locals, is_main, ret_type, fn_sigs, out)?;
                        if term {
                            break;
                        }
                    }
                    if !term {
                        all_terminated = false;
                        out.push_str(&format!("  br label %{}\n", merge_lbl));
                    }
                } else {
                    out.push_str(&format!("  br label %{}\n", merge_lbl));
                    all_terminated = false;
                }

                if !all_terminated {
                    out.push_str(&format!("{}:\n", merge_lbl));
                    Ok(false)
                } else {
                    Ok(true)
                }
            }
            Statement::Async { body, .. } => {
                let task_fn_name = format!("agni_async_task_{}", self.label_counter);
                self.label_counter += 1;

                let env_count = locals.len().max(1);
                let env_bytes = env_count * 8;
                let env_raw_ptr = self.new_reg();
                out.push_str(&format!("  {} = call i8* @agni_env_alloc(i64 {})\n", env_raw_ptr, env_bytes));
                let env_ptr_i64 = self.new_reg();
                out.push_str(&format!("  {} = bitcast i8* {} to i64*\n", env_ptr_i64, env_raw_ptr));

                let mut env_names: Vec<(String, Type)> = Vec::new();
                for (idx, (name, (reg, ty))) in locals.iter().enumerate() {
                    let ty_str = self.llvm_field_type(ty);
                    let align = llvm_align(ty);
                    let loaded_val = self.new_reg();
                    out.push_str(&format!("  {} = load {}, {}* {}, align {}\n", loaded_val, ty_str, ty_str, reg, align));
                    let cast_val = match ty {
                        Type::Purnanka => loaded_val,
                        Type::Vakya | Type::Custom(_) | Type::Shreni(_) => {
                            let p2i = self.new_reg();
                            out.push_str(&format!("  {} = ptrtoint {} {} to i64\n", p2i, ty_str, loaded_val));
                            p2i
                        }
                        _ => loaded_val,
                    };
                    let slot_ptr = self.new_reg();
                    out.push_str(&format!("  {} = getelementptr inbounds i64, i64* {}, i32 {}\n", slot_ptr, env_ptr_i64, idx));
                    out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", cast_val, slot_ptr));
                    env_names.push((name.clone(), ty.clone()));
                }

                let mut task_fn_str = format!("define i8* @{}(i8* %raw_arg) {{\nentry:\n", task_fn_name);
                let env_cast = "%env_cast";
                task_fn_str.push_str(&format!("  {} = bitcast i8* %raw_arg to i64*\n", env_cast));

                let mut async_locals: HashMap<String, (String, Type)> = HashMap::new();
                for (idx, (name, ty)) in env_names.iter().enumerate() {
                    let slot_ptr = format!("%slot.{}", idx);
                    task_fn_str.push_str(&format!("  {} = getelementptr inbounds i64, i64* {}, i32 {}\n", slot_ptr, env_cast, idx));
                    let raw_val = format!("%raw.{}", idx);
                    task_fn_str.push_str(&format!("  {} = load i64, i64* {}, align 8\n", raw_val, slot_ptr));

                    let ty_str = self.llvm_field_type(ty);
                    let (cast_val, final_ty_str) = match ty {
                        Type::Purnanka => (raw_val, "i64".to_string()),
                        Type::Vakya => {
                            let i2p = format!("%i2p.{}", idx);
                            task_fn_str.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", i2p, raw_val));
                            (i2p, "i8*".to_string())
                        }
                        Type::Custom(sname) => {
                            let i2p = format!("%i2p.{}", idx);
                            let target_ty = if self.enum_map.contains_key(sname) {
                                format!("%enum.{}*", sanitize_ident(sname))
                            } else {
                                format!("%struct.{}*", sanitize_ident(sname))
                            };
                            task_fn_str.push_str(&format!("  {} = inttoptr i64 {} to {}\n", i2p, raw_val, target_ty));
                            (i2p, target_ty)
                        }
                        Type::Shreni(_) => {
                            let i2p = format!("%i2p.{}", idx);
                            task_fn_str.push_str(&format!("  {} = inttoptr i64 {} to i64*\n", i2p, raw_val));
                            (i2p, "i64*".to_string())
                        }
                        _ => (raw_val, ty_str),
                    };

                    let alloca_reg = format!("%var.{}", sanitize_ident(name));
                    task_fn_str.push_str(&format!("  {} = alloca {}, align 8\n", alloca_reg, final_ty_str));
                    task_fn_str.push_str(&format!("  store {} {}, {}* {}, align 8\n", final_ty_str, cast_val, final_ty_str, alloca_reg));
                    async_locals.insert(name.clone(), (alloca_reg, ty.clone()));
                }

                // Libérer immédiatement l'environnement heap une fois déballé dans la pile locale du worker
                task_fn_str.push_str("  call void @agni_env_free(i8* %raw_arg)\n");

                // Corps de la tâche : isoler les allocas de CETTE fonction
                // (imbrication async possible dans une fonction en cours).
                let saved_pending = std::mem::take(&mut self.pending_allocas);
                for s in body {
                    self.generate_statement(s, &mut async_locals, false, &Type::Shunyam, fn_sigs, &mut task_fn_str)?;
                }
                let async_allocas = std::mem::replace(&mut self.pending_allocas, saved_pending);
                splice_allocas_after_entry(&mut task_fn_str, 0, &async_allocas);
                task_fn_str.push_str("  ret i8* null\n}\n\n");
                self.aux_functions.push_str(&task_fn_str);

                out.push_str(&format!(
                    "  call i8* @agni_task_spawn(i8* bitcast (i8* (i8*)* @{} to i8*), i8* {})\n",
                    task_fn_name, env_raw_ptr
                ));
                Ok(false)
            }
            Statement::ChanSend { channel, expr } => {
                let (ch_val, _) = self.generate_expr(channel, locals, fn_sigs, out)?;
                let (val, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                let ch_ptr = self.new_reg();
                out.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", ch_ptr, ch_val));
                out.push_str(&format!(
                    "  call void @agni_nadi_send(i8* {}, i64 {})\n",
                    ch_ptr, val
                ));
                Ok(false)
            }
            Statement::Expr(e) => {
                // Push dynamique (योजय) en position d'instruction : réécriture du
                // pointeur (déplacé en cas de recopie) dans le conteneur d'origine.
                if let Expr::MethodCall { object, method, args } = e {
                    if method == "yojaya" || method == "योजय" || method == "push" {
                        let (new_ptr, _) = self.generate_shreni_push(object, args, locals, fn_sigs, out)?;
                        match object.as_ref() {
                            // Variable locale : stockage du pointeur étendu dans l'alloca
                            Expr::Variable(name) => {
                                let (alloca_reg, var_ty) = locals
                                    .get(name)
                                    .cloned()
                                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                                if !matches!(var_ty, Type::Shreni(_)) {
                                    return Err(format!(
                                        "La méthode 'योजय' (push) cible une variable non-tableau : '{}'",
                                        name
                                    ));
                                }
                                out.push_str(&format!(
                                    "  store i64* {}, i64** {}, align 8\n",
                                    new_ptr, alloca_reg
                                ));
                            }
                            // Case de tableau imbriqué : réécriture via agni_array_set
                            Expr::IndexAccess { array, index } => {
                                let (outer_val, _) = self.generate_expr(array, locals, fn_sigs, out)?;
                                let (idx_val, _) = self.generate_expr(index, locals, fn_sigs, out)?;
                                let p2i_reg = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = ptrtoint i64* {} to i64\n",
                                    p2i_reg, new_ptr
                                ));
                                out.push_str(&format!(
                                    "  call void @agni_array_set(i64* {}, i64 {}, i64 {})\n",
                                    outer_val, idx_val, p2i_reg
                                ));
                            }
                            // Champ de structure : stockage dans le créneau du champ
                            Expr::FieldAccess { object: f_obj, field } => {
                                let (obj_ptr, struct_name) =
                                    self.resolve_struct_pointer(f_obj, locals, fn_sigs, out)?;
                                let s_info = self
                                    .struct_map
                                    .get(&struct_name)
                                    .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                                    .clone();
                                let idx = s_info
                                    .field_indices
                                    .get(field)
                                    .ok_or_else(|| {
                                        format!("Champ inconnu '{}' sur structure '{}'", field, struct_name)
                                    })?;
                                let f_ty = s_info.fields[*idx].1.clone();
                                if !matches!(f_ty, Type::Shreni(_)) {
                                    return Err(format!(
                                        "Le champ '{}' n'est pas une श्रेणी (tableau)",
                                        field
                                    ));
                                }
                                let struct_ty_str = format!("%struct.{}", sanitize_ident(&struct_name));
                                let f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    f_ptr, struct_ty_str, struct_ty_str, obj_ptr, idx
                                ));
                                out.push_str(&format!(
                                    "  store i64* {}, i64** {}, align 8\n",
                                    new_ptr, f_ptr
                                ));
                            }
                            other => {
                                return Err(format!(
                                    "Le push ('योजय') en instruction doit cibler une variable, une case de tableau ou un champ ; cible non supportée : {:?}",
                                    other
                                ));
                            }
                        }
                        return Ok(false);
                    }
                }
                self.generate_expr(e, locals, fn_sigs, out)?;
                Ok(false)
            }
        }
    }

    /// Convertit une valeur LLVM quelconque en créneau i64 (format de stockage
    /// universel des éléments de श्रेणी / structures plates) : bitcast pour les
    /// flottants, zext pour les booléens, ptrtoint pour les pointeurs.
    fn coerce_to_i64_slot(&mut self, val: String, val_ty: &Type, out: &mut String) -> String {
        match val_ty {
            Type::Purnanka => val,
            Type::Dashamsha => {
                let bit_reg = self.new_reg();
                out.push_str(&format!("  {} = bitcast double {} to i64\n", bit_reg, val));
                bit_reg
            }
            Type::Satyam => {
                let zext_reg = self.new_reg();
                out.push_str(&format!("  {} = zext i1 {} to i64\n", zext_reg, val));
                zext_reg
            }
            Type::Vakya => {
                let p2i_reg = self.new_reg();
                out.push_str(&format!("  {} = ptrtoint i8* {} to i64\n", p2i_reg, val));
                p2i_reg
            }
            Type::Custom(sname) => {
                let p2i_reg = self.new_reg();
                let struct_ty = format!("%struct.{}*", sanitize_ident(sname));
                out.push_str(&format!("  {} = ptrtoint {} {} to i64\n", p2i_reg, struct_ty, val));
                p2i_reg
            }
            Type::Shreni(_) => {
                let p2i_reg = self.new_reg();
                out.push_str(&format!("  {} = ptrtoint i64* {} to i64\n", p2i_reg, val));
                p2i_reg
            }
            Type::Shunyam => "0".to_string(),
            Type::Nadi | Type::Pratijna => {
                let p2i_reg = self.new_reg();
                out.push_str(&format!("  {} = ptrtoint i8* {} to i64\n", p2i_reg, val));
                p2i_reg
            }
        }
    }

    /// Génère l'appel au push dynamique (योजय / yojaya / push) sur une श्रेणी.
    /// Retourne le registre du tableau étendu (nouveau pointeur en cas de recopie).
    fn generate_shreni_push(
        &mut self,
        object: &Expr,
        args: &[Expr],
        locals: &HashMap<String, (String, Type)>,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(String, Type), String> {
        let (obj_val, obj_ty) = self.generate_expr(object, locals, fn_sigs, out)?;
        let elem_ty = match obj_ty {
            Type::Shreni(e) => *e,
            other => {
                return Err(format!(
                    "La méthode 'योजय' (yojaya / push) s'applique à une श्रेणी (tableau), trouvé '{}'",
                    other
                ))
            }
        };
        if args.len() != 1 {
            return Err(
                "La méthode 'योजय' (yojaya / push) attend exactement un argument".to_string(),
            );
        }
        let (val, val_ty) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
        let val_i64 = self.coerce_to_i64_slot(val, &val_ty, out);
        let new_reg = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64* @agni_array_push(i64* {}, i64 {})\n",
            new_reg, obj_val, val_i64
        ));
        Ok((new_reg, Type::Shreni(Box::new(elem_ty))))
    }

    /// Émet un appel de panique runtime (🔥 अग्नि-प्रमाद) suivi de `unreachable`.
    /// Doit être appelé à l'intérieur d'un bloc de débordement dédié.
    fn emit_debug_panic(&mut self, msg: &str, out: &mut String) {
        let idx = self.get_or_create_string(msg);
        let (_, byte_len) = escape_llvm_string(msg);
        out.push_str(&format!(
            "  call void @agni_panic(i8* getelementptr inbounds ([{} x i8], [{} x i8]* @str.{}, i32 0, i32 0))\n",
            byte_len + 1,
            byte_len + 1,
            idx
        ));
        out.push_str("  unreachable\n");
    }

    /// Arithmétique 64 bits vérifiée (mode debug) pour les पूर्णाङ्कः :
    /// - `+ - *` : intrinsics `@llvm.s*.with.overflow.i64`, le résultat est le
    ///   champ 0 de la paire ; si le bit de débordement (champ 1) est levé, on
    ///   branche vers un bloc de panique puis `unreachable`, sinon vers le bloc
    ///   de continuation où se poursuit la génération.
    /// - `/ %` : contrôle explicite de la division par zéro puis du cas
    ///   i64.MIN / -1 (piège matériel idiv) ; l'opération réelle (sdiv/srem)
    ///   est ensuite émise normalement par l'appelant dans le bloc de suite.
    ///
    /// Retourne `Some(registre_résultat)` quand l'opération est déjà calculée
    /// (add/sub/mul), `None` sinon (div/mod : seuls les gardes sont émis, et
    /// pour les autres opérateurs aucun contrôle n'est requis).
    fn generate_checked_i64_binop(
        &mut self,
        op: &BinOp,
        l_val: &str,
        r_val: &str,
        out: &mut String,
    ) -> Result<Option<String>, String> {
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => {
                let (intrinsic, op_label) = match op {
                    BinOp::Add => ("llvm.sadd.with.overflow.i64", "addition"),
                    BinOp::Sub => ("llvm.ssub.with.overflow.i64", "soustraction"),
                    _ => ("llvm.smul.with.overflow.i64", "multiplication"),
                };
                self.used_overflow_intrinsics = true;
                let pair_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = call {{ i64, i1 }} @{}(i64 {}, i64 {})\n",
                    pair_reg, intrinsic, l_val, r_val
                ));
                let val_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = extractvalue {{ i64, i1 }} {}, 0\n",
                    val_reg, pair_reg
                ));
                let ov_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = extractvalue {{ i64, i1 }} {}, 1\n",
                    ov_reg, pair_reg
                ));
                let ovf_lbl = self.new_label("ovf");
                let cont_lbl = self.new_label("cont");
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    ov_reg, ovf_lbl, cont_lbl
                ));
                out.push_str(&format!("{}:\n", ovf_lbl));
                self.emit_debug_panic(
                    &format!(
                        "Débordement arithmétique : {} de पूर्णाङ्कः (i64) hors limites",
                        op_label
                    ),
                    out,
                );
                out.push_str(&format!("{}:\n", cont_lbl));
                Ok(Some(val_reg))
            }
            BinOp::Div | BinOp::Mod => {
                let op_label = if matches!(op, BinOp::Div) {
                    "division"
                } else {
                    "modulo"
                };

                // 1. Division par zéro
                let zero_reg = self.new_reg();
                out.push_str(&format!("  {} = icmp eq i64 {}, 0\n", zero_reg, r_val));
                let div0_lbl = self.new_label("div0");
                let dz_ok_lbl = self.new_label("div.ok");
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    zero_reg, div0_lbl, dz_ok_lbl
                ));
                out.push_str(&format!("{}:\n", div0_lbl));
                self.emit_debug_panic(
                    &format!("Division par zéro : {} de पूर्णाङ्कः (i64)", op_label),
                    out,
                );
                out.push_str(&format!("{}:\n", dz_ok_lbl));

                // 2. Débordement i64.MIN / -1 (et i64.MIN % -1) : trap idiv
                let min_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = icmp eq i64 {}, -9223372036854775808\n",
                    min_reg, l_val
                ));
                let neg1_reg = self.new_reg();
                out.push_str(&format!("  {} = icmp eq i64 {}, -1\n", neg1_reg, r_val));
                let bad_div_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = and i1 {}, {}\n",
                    bad_div_reg, min_reg, neg1_reg
                ));
                let ovf_lbl = self.new_label("ovf");
                let cont_lbl = self.new_label("cont");
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    bad_div_reg, ovf_lbl, cont_lbl
                ));
                out.push_str(&format!("{}:\n", ovf_lbl));
                self.emit_debug_panic(
                    &format!(
                        "Débordement arithmétique : {} de पूर्णाङ्कः (i64) hors limites (i64.MIN / -1)",
                        op_label
                    ),
                    out,
                );
                out.push_str(&format!("{}:\n", cont_lbl));
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn generate_expr(
        &mut self,
        expr: &Expr,
        locals: &HashMap<String, (String, Type)>,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(String, Type), String> {
        match expr {
            Expr::Number(val) => Ok((val.to_string(), Type::Purnanka)),
            Expr::Float(val) => Ok((format_llvm_float(*val), Type::Dashamsha)),
            Expr::BoolLit(b) => Ok((if *b { "1".to_string() } else { "0".to_string() }, Type::Satyam)),
            Expr::StringLit(s) => {
                let idx = self.get_or_create_string(s);
                let (_, byte_len) = escape_llvm_string(s);
                let ptr_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds [{} x i8], [{} x i8]* @str.{}, i32 0, i32 0\n",
                    ptr_reg,
                    byte_len + 1,
                    byte_len + 1,
                    idx
                ));
                Ok((ptr_reg, Type::Vakya))
            }
            Expr::Variable(name) => {
                let (alloca_reg, var_ty) = locals
                    .get(name)
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                match var_ty {
                    Type::Custom(c_name) => {
                        if self.struct_map.contains_key(c_name) {
                            Ok((alloca_reg.clone(), var_ty.clone()))
                        } else {
                            let ty_str = format!("%enum.{}*", sanitize_ident(c_name));
                            let load_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = load {}, {}* {}, align 8\n",
                                load_reg, ty_str, ty_str, alloca_reg
                            ));
                            Ok((load_reg, var_ty.clone()))
                        }
                    }
                    _ => {
                        let ty_str = self.llvm_field_type(var_ty);
                        let align = llvm_align(var_ty);
                        let load_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load {}, {}* {}, align {}\n",
                            load_reg, ty_str, ty_str, alloca_reg, align
                        ));
                        Ok((load_reg, var_ty.clone()))
                    }
                }
            }
            Expr::Idam => {
                let (reg, ty) = locals
                    .get("इदम्")
                    .or_else(|| locals.get("idam"))
                    .ok_or_else(|| {
                        "Utilisation de 'इदम्' / 'idam' hors d'une méthode".to_string()
                    })?;
                Ok((reg.clone(), ty.clone()))
            }
            Expr::StructInit { name, fields } => {
                let s_info = self
                    .struct_map
                    .get(name)
                    .ok_or_else(|| format!("Structure inconnue '{}'", name))?
                    .clone();
                let struct_ty_str = format!("%struct.{}", sanitize_ident(name));
                let tmp_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = alloca {}, align 8\n",
                    tmp_reg, struct_ty_str
                ));

                for (idx, (f_name, f_ty)) in s_info.fields.iter().enumerate() {
                    let f_expr = fields.iter().find(|(n, _)| n == f_name).map(|(_, e)| e);
                    let (val, _) = if let Some(e) = f_expr {
                        self.generate_expr(e, locals, fn_sigs, out)?
                    } else {
                        ("0".to_string(), f_ty.clone())
                    };
                    let f_ptr = self.new_reg();
                    let f_ty_str = self.llvm_field_type(f_ty);
                    let align = llvm_align(f_ty);
                    out.push_str(&format!(
                        "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                        f_ptr, struct_ty_str, struct_ty_str, tmp_reg, idx
                    ));
                    out.push_str(&format!(
                        "  store {} {}, {}* {}, align {}\n",
                        f_ty_str, val, f_ty_str, f_ptr, align
                    ));
                }
                Ok((tmp_reg, Type::Custom(name.clone())))
            }
            Expr::FieldAccess { object, field } => {
                let (obj_ptr, struct_name) =
                    self.resolve_struct_pointer(object, locals, fn_sigs, out)?;
                let s_info = self
                    .struct_map
                    .get(&struct_name)
                    .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                    .clone();
                let idx = s_info
                    .field_indices
                    .get(field)
                    .ok_or_else(|| format!("Champ inconnu '{}' sur structure '{}'", field, struct_name))?;
                let f_ty = &s_info.fields[*idx].1;
                let f_ty_str = self.llvm_field_type(f_ty);
                let align = llvm_align(f_ty);
                let struct_ty_str = format!("%struct.{}", sanitize_ident(&struct_name));

                let f_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                    f_ptr, struct_ty_str, struct_ty_str, obj_ptr, idx
                ));
                match f_ty {
                    Type::Custom(_) => Ok((f_ptr, f_ty.clone())),
                    _ => {
                        let val_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load {}, {}* {}, align {}\n",
                            val_reg, f_ty_str, f_ty_str, f_ptr, align
                        ));
                        Ok((val_reg, f_ty.clone()))
                    }
                }
            }
            Expr::MethodCall { object, method, args } => {
                if method == "dairghyam" || method == "दीर्घता" || method == "len" {
                    let (obj_val, obj_ty) = self.generate_expr(object, locals, fn_sigs, out)?;
                    if let Type::Shreni(_) = obj_ty {
                        let len_reg = self.new_reg();
                        out.push_str(&format!("  {} = call i64 @agni_array_len(i64* {})\n", len_reg, obj_val));
                        return Ok((len_reg, Type::Purnanka));
                    }
                }
                if method == "yojaya" || method == "योजय" || method == "push" {
                    // Push dynamique : étend la श्रेणी et retourne le tableau étendu
                    return self.generate_shreni_push(object, args, locals, fn_sigs, out);
                }
                let (obj_ptr, struct_name) =
                    self.resolve_struct_pointer(object, locals, fn_sigs, out)?;
                let m_info = self
                    .method_map
                    .get(&(struct_name.clone(), method.clone()))
                    .ok_or_else(|| {
                        format!(
                            "Méthode inconnue '{}' sur structure '{}'",
                            method, struct_name
                        )
                    })?
                    .clone();

                let fn_name = m_info.mangled_name;
                let struct_ty_str = format!("%struct.{}", sanitize_ident(&struct_name));

                let mut arg_parts = vec![format!("{}* {}", struct_ty_str, obj_ptr)];
                for (i, arg) in args.iter().enumerate() {
                    let (val, arg_ty) = self.generate_expr(arg, locals, fn_sigs, out)?;
                    let param_ty = m_info.params.get(i).map(|p| &p.ty).unwrap_or(&arg_ty);
                    let ty_str = self.llvm_field_type(param_ty);
                    arg_parts.push(format!("{} {}", ty_str, val));
                }

                let ret_ty_str = self.llvm_field_type(&m_info.return_type);
                match m_info.return_type {
                    Type::Shunyam => {
                        out.push_str(&format!(
                            "  call void @{}({})\n",
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok(("0".to_string(), Type::Shunyam))
                    }
                    _ => {
                        let call_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call {} @{}({})\n",
                            call_reg,
                            ret_ty_str,
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok((call_reg, m_info.return_type.clone()))
                    }
                }
            }
            Expr::Unary { op, expr } => {
                let (val, ty) = self.generate_expr(expr, locals, fn_sigs, out)?;
                match op {
                    UnOp::Neg => match ty {
                        Type::Purnanka => {
                            // Mode debug : -i64.MIN déborde (aucun opposé positif)
                            if self.debug_checks {
                                let min_reg = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = icmp eq i64 {}, -9223372036854775808\n",
                                    min_reg, val
                                ));
                                let ovf_lbl = self.new_label("ovf");
                                let cont_lbl = self.new_label("cont");
                                out.push_str(&format!(
                                    "  br i1 {}, label %{}, label %{}\n",
                                    min_reg, ovf_lbl, cont_lbl
                                ));
                                out.push_str(&format!("{}:\n", ovf_lbl));
                                self.emit_debug_panic(
                                    "Débordement arithmétique : négation de पूर्णाङ्कः (i64) hors limites (-i64.MIN)",
                                    out,
                                );
                                out.push_str(&format!("{}:\n", cont_lbl));
                            }
                            let res_reg = self.new_reg();
                            out.push_str(&format!("  {} = sub i64 0, {}\n", res_reg, val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        Type::Dashamsha => {
                            let res_reg = self.new_reg();
                            out.push_str(&format!("  {} = fsub double -0.0, {}\n", res_reg, val));
                            Ok((res_reg, Type::Dashamsha))
                        }
                        other => Err(format!(
                            "L'opérateur '-' ne peut pas s'appliquer au type '{:?}'",
                            other
                        )),
                    },
                    UnOp::BitNot => match ty {
                        // Complément à un : ~x == x ^ -1 (tous les bits inversés)
                        Type::Purnanka => {
                            let res_reg = self.new_reg();
                            out.push_str(&format!("  {} = xor i64 {}, -1\n", res_reg, val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        other => Err(format!(
                            "L'opérateur '~' ne peut pas s'appliquer au type '{:?}'",
                            other
                        )),
                    },
                }
            }
            Expr::Binary { op, left, right } => {
                let (l_val, l_ty) = self.generate_expr(left, locals, fn_sigs, out)?;
                let (r_val, r_ty) = self.generate_expr(right, locals, fn_sigs, out)?;
                let res_reg = self.new_reg();

                if l_ty == Type::Vakya && r_ty == Type::Vakya {
                    match op {
                        BinOp::Add => {
                            out.push_str(&format!(
                                "  {} = call i8* @agni_string_concat(i8* {}, i8* {})\n",
                                res_reg, l_val, r_val
                            ));
                            return Ok((res_reg, Type::Vakya));
                        }
                        BinOp::Eq => {
                            let cmp_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = call i64 @agni_vakya_tulana(i8* {}, i8* {})\n",
                                cmp_reg, l_val, r_val
                            ));
                            out.push_str(&format!("  {} = icmp eq i64 {}, 0\n", res_reg, cmp_reg));
                            return Ok((res_reg, Type::Satyam));
                        }
                        BinOp::Ne => {
                            let cmp_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = call i64 @agni_vakya_tulana(i8* {}, i8* {})\n",
                                cmp_reg, l_val, r_val
                            ));
                            out.push_str(&format!("  {} = icmp ne i64 {}, 0\n", res_reg, cmp_reg));
                            return Ok((res_reg, Type::Satyam));
                        }
                        _ => return Err(format!("Opération binaire non supportée sur वाक्यम् : {:?}", op)),
                    }
                }

                if l_ty == Type::Dashamsha || r_ty == Type::Dashamsha {
                    match op {
                        BinOp::Add => {
                            out.push_str(&format!("  {} = fadd double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Dashamsha))
                        }
                        BinOp::Sub => {
                            out.push_str(&format!("  {} = fsub double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Dashamsha))
                        }
                        BinOp::Mul => {
                            out.push_str(&format!("  {} = fmul double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Dashamsha))
                        }
                        BinOp::Div => {
                            out.push_str(&format!("  {} = fdiv double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Dashamsha))
                        }
                        BinOp::Mod => {
                            Err("L'opérateur modulo '%' n'est pas supporté sur les flottants ('दशांशः')".to_string())
                        }
                        BinOp::Eq => {
                            out.push_str(&format!("  {} = fcmp oeq double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Ne => {
                            out.push_str(&format!("  {} = fcmp one double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Lt => {
                            out.push_str(&format!("  {} = fcmp olt double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Le => {
                            out.push_str(&format!("  {} = fcmp ole double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Gt => {
                            out.push_str(&format!("  {} = fcmp ogt double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Ge => {
                            out.push_str(&format!("  {} = fcmp oge double {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Or | BinOp::And => Err("Opérateurs logiques non supportés sur les flottants".to_string()),
                        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                            Err("Les opérateurs bit à bit ne sont pas supportés sur les flottants ('दशांशः')".to_string())
                        }
                    }
                } else if l_ty == Type::Satyam || r_ty == Type::Satyam {
                    match op {
                        BinOp::Or => {
                            out.push_str(&format!("  {} = or i1 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::And => {
                            out.push_str(&format!("  {} = and i1 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Eq => {
                            out.push_str(&format!("  {} = icmp eq i1 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Ne => {
                            out.push_str(&format!("  {} = icmp ne i1 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        _ => Err("Opération non supportée sur les booléens".to_string()),
                    }
                } else {
                    // Mode debug : arithmétique पूर्णाङ्कः vérifiée (débordement,
                    // division par zéro). Pour + - *, le résultat vérifié est
                    // directement retourné ; pour / %, seules les gardes sont
                    // émises et l'opération réelle suit dans le bloc cont.
                    if self.debug_checks {
                        if let Some(val_reg) =
                            self.generate_checked_i64_binop(op, &l_val, &r_val, out)?
                        {
                            return Ok((val_reg, Type::Purnanka));
                        }
                    }
                    match op {
                        BinOp::Or => {
                            out.push_str(&format!("  {} = or i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::And => {
                            out.push_str(&format!("  {} = and i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::BitOr => {
                            out.push_str(&format!("  {} = or i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::BitAnd => {
                            out.push_str(&format!("  {} = and i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::BitXor => {
                            out.push_str(&format!("  {} = xor i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Shl => {
                            // LLVM rend poison si le compteur >= 64 : masquage à la
                            // Rust (cnt & 63), aucun débordement possible ensuite
                            let masked_reg = self.new_reg();
                            out.push_str(&format!("  {} = and i64 {}, 63\n", masked_reg, r_val));
                            out.push_str(&format!("  {} = shl i64 {}, {}\n", res_reg, l_val, masked_reg));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Shr => {
                            // Décalage arithmétique (propage le bit de signe) pour le
                            // पूर्णाङ्कः signé ; compteur masqué (cnt & 63) façon Rust
                            let masked_reg = self.new_reg();
                            out.push_str(&format!("  {} = and i64 {}, 63\n", masked_reg, r_val));
                            out.push_str(&format!("  {} = ashr i64 {}, {}\n", res_reg, l_val, masked_reg));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Add => {
                            out.push_str(&format!("  {} = add i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Sub => {
                            out.push_str(&format!("  {} = sub i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Mul => {
                            out.push_str(&format!("  {} = mul i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Div => {
                            out.push_str(&format!("  {} = sdiv i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Mod => {
                            out.push_str(&format!("  {} = srem i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        BinOp::Eq => {
                            out.push_str(&format!("  {} = icmp eq i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Ne => {
                            out.push_str(&format!("  {} = icmp ne i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Lt => {
                            out.push_str(&format!("  {} = icmp slt i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Le => {
                            out.push_str(&format!("  {} = icmp sle i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Gt => {
                            out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                        BinOp::Ge => {
                            out.push_str(&format!("  {} = icmp sge i64 {}, {}\n", res_reg, l_val, r_val));
                            Ok((res_reg, Type::Satyam))
                        }
                    }
                }
            }
            Expr::Call { func, args } => {
                if func == "mudraya" {
                    if args.is_empty() {
                        return Err("mudraya() attend au moins une chaîne de format".to_string());
                    }
                    let (fmt_val, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let mut arg_parts = vec![format!("i8* {}", fmt_val)];

                    for arg in &args[1..] {
                        let (val, ty) = self.generate_expr(arg, locals, fn_sigs, out)?;
                        match ty {
                            Type::Dashamsha => {
                                arg_parts.push(format!("double {}", val));
                            }
                            Type::Satyam => {
                                let zext_reg = self.new_reg();
                                out.push_str(&format!("  {} = zext i1 {} to i32\n", zext_reg, val));
                                arg_parts.push(format!("i32 {}", zext_reg));
                            }
                            Type::Vakya => {
                                arg_parts.push(format!("i8* {}", val));
                            }
                            _ => {
                                arg_parts.push(format!("i64 {}", val));
                            }
                        }
                    }

                    let call_reg = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call i32 (i8*, ...) @printf({})\n",
                        call_reg,
                        arg_parts.join(", ")
                    ));
                    out.push_str("  call i32 @fflush(i8* null)\n");
                    Ok((call_reg, Type::Purnanka))
                } else if func == "smriti_upayogah" || func == "स्मृति_उपयोगः" {
                    let used_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_stack_used()\n", used_reg));
                    Ok((used_reg, Type::Purnanka))
                } else if func == "dairghyam" || func == "दीर्घता" {
                    let (arr_val, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let len_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_array_len(i64* {})\n", len_reg, arr_val));
                    Ok((len_reg, Type::Purnanka))
                } else if func == "nadi_new" || func == "नाडी_नवीन" {
                    let (cap_val, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i8* @agni_nadi_new(i64 {})\n", call_reg, cap_val));
                    let p2i = self.new_reg();
                    out.push_str(&format!("  {} = ptrtoint i8* {} to i64\n", p2i, call_reg));
                    Ok((p2i, Type::Purnanka))
                } else if func == "vargamulam" || func == "वर्गमूलम्" {
                    let (v, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call double @agni_vargamulam(double {})\n", call_reg, v));
                    Ok((call_reg, Type::Dashamsha))
                } else if func == "ghatam" || func == "घातम्" {
                    let (b, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let (e, _) = self.generate_expr(&args[1], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call double @agni_ghatam(double {}, double {})\n", call_reg, b, e));
                    Ok((call_reg, Type::Dashamsha))
                } else if func == "paramamulyam" || func == "परममूल्यम्" {
                    let (v, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_paramamulyam(i64 {})\n", call_reg, v));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "parivartaya" || func == "परिवर्तय" || func == "convert" {
                    let (v, ty) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    match ty {
                        Type::Purnanka => {
                            // पूर्णाङ्कः -> दशांशः : conversion exacte (tout i64 est représentable en f64 proche)
                            let res = self.new_reg();
                            out.push_str(&format!("  {} = sitofp i64 {} to double\n", res, v));
                            Ok((res, Type::Dashamsha))
                        }
                        Type::Dashamsha => {
                            // दशांशः -> पूर्णाङ्कः : troncature vers zéro avec saturation aux bornes
                            // (sémantique Rust `as` : NaN -> 0, hors bornes -> MIN/MAX, jamais de UB)
                            let trunc_reg = self.new_reg();
                            out.push_str(&format!("  {} = fptosi double {} to i64\n", trunc_reg, v));
                            // NaN : seul NaN est != de lui-même
                            let nan_reg = self.new_reg();
                            out.push_str(&format!("  {} = fcmp une double {}, {}\n", nan_reg, v, v));
                            let nan_sel = self.new_reg();
                            out.push_str(&format!("  {} = select i1 {}, i64 0, i64 {}\n", nan_sel, nan_reg, trunc_reg));
                            // Borne basse : -2^63 est exactement représentable, en dessous -> MIN
                            let under_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = fcmp olt double {}, -9.223372036854775808e18\n",
                                under_reg, v
                            ));
                            let min_sel = self.new_reg();
                            out.push_str(&format!(
                                "  {} = select i1 {}, i64 -9223372036854775808, i64 {}\n",
                                min_sel, under_reg, nan_sel
                            ));
                            // Borne haute : 2^63 (le premier f64 au-dessus de i64.MAX) et au-delà -> MAX
                            let over_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = fcmp oge double {}, 9.223372036854775808e18\n",
                                over_reg, v
                            ));
                            let res = self.new_reg();
                            out.push_str(&format!(
                                "  {} = select i1 {}, i64 9223372036854775807, i64 {}\n",
                                res, over_reg, min_sel
                            ));
                            Ok((res, Type::Purnanka))
                        }
                        other => Err(format!(
                            "La fonction 'parivartaya' convertit un 'पूर्णाङ्कः' (purnanka) en 'दशांशः' (dashamsha) ou inversement, trouvé '{:?}'",
                            other
                        )),
                    }
                } else if func == "anka_patha" || func == "अङ्क_पठ" || func == "parse_int" {
                    let (v, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_anka_patha(i8* {})\n", call_reg, v));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "dashamsha_patha" || func == "दशांश_पठ" || func == "parse_float" {
                    let (v, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call double @agni_dashamsha_patha(i8* {})\n",
                        call_reg, v
                    ));
                    Ok((call_reg, Type::Dashamsha))
                } else if func == "sanchika_patha" || func == "सञ्चिका_पठ" {
                    let (p, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i8* @agni_sanchika_patha(i8* {})\n", call_reg, p));
                    Ok((call_reg, Type::Vakya))
                } else if func == "sanchika_likha" || func == "सञ्चिका_लिख" {
                    let (p, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let (c, _) = self.generate_expr(&args[1], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_sanchika_likha(i8* {}, i8* {})\n", call_reg, p, c));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "patha_pankti" || func == "पठ_पङ्क्ति" {
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i8* @agni_patha_pankti()\n", call_reg));
                    Ok((call_reg, Type::Vakya))
                } else if func == "virama" || func == "विराम" {
                    let (ms, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    out.push_str(&format!("  call void @agni_virama(i64 {})\n", ms));
                    Ok(("0".to_string(), Type::Shunyam))
                } else if func == "samarpana" || func == "समर्पण" {
                    out.push_str("  call void @agni_samarpana()\n");
                    Ok(("0".to_string(), Type::Shunyam))
                } else if func == "samaya_mili" || func == "समय_मिलि" {
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_samaya_mili()\n", call_reg));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "vakya_dairghyam" || func == "वाक्य_दीर्घता" {
                    let (s, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_vakya_dairghyam(i8* {})\n", call_reg, s));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "vakya_antarbhavati" || func == "वाक्य_अंतर्भवति" {
                    let (h, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let (n, _) = self.generate_expr(&args[1], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_vakya_antarbhavati(i8* {}, i8* {})\n", call_reg, h, n));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "vakya_tulana" || func == "वाक्य_तुलना" {
                    let (s1, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let (s2, _) = self.generate_expr(&args[1], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_vakya_tulana(i8* {}, i8* {})\n", call_reg, s1, s2));
                    Ok((call_reg, Type::Purnanka))
                } else if func == "vakya_sankhya" || func == "वाक्य_संख्या" {
                    let (n, _) = self.generate_expr(&args[0], locals, fn_sigs, out)?;
                    let call_reg = self.new_reg();
                    out.push_str(&format!("  {} = call i8* @agni_vakya_sankhya(i64 {})\n", call_reg, n));
                    Ok((call_reg, Type::Vakya))
                } else {
                    let sig = fn_sigs
                        .get(func)
                        .ok_or_else(|| format!("Fonction inconnue : '{}'", func))?
                        .clone();

                    let mut arg_vals = Vec::new();
                    for (i, a) in args.iter().enumerate() {
                        let (val, _actual_ty) = self.generate_expr(a, locals, fn_sigs, out)?;
                        let expected_ty = sig.params.get(i).unwrap_or(&Type::Purnanka);
                        let ty_str = self.llvm_field_type(expected_ty);
                        arg_vals.push(format!("{} {}", ty_str, val));
                    }

                    let fn_name = sanitize_symbol_name(func);
                    let ret_ty_str = self.llvm_field_type(&sig.return_type);

                    match sig.return_type {
                        Type::Shunyam => {
                            out.push_str(&format!(
                                "  call void @{}({})\n",
                                fn_name,
                                arg_vals.join(", ")
                            ));
                            Ok(("0".to_string(), Type::Shunyam))
                        }
                        _ => {
                            let call_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = call {} @{}({})\n",
                                call_reg,
                                ret_ty_str,
                                fn_name,
                                arg_vals.join(", ")
                            ));
                            Ok((call_reg, sig.return_type))
                        }
                    }
                }
            }
            Expr::ArrayLit(elements) => {
                let count = elements.len() as i64;
                let arr_reg = self.new_reg();
                out.push_str(&format!("  {} = call i64* @agni_array_new(i64 {})\n", arr_reg, count));
                let mut inferred_elem_ty = Type::Purnanka;

                for (i, elem) in elements.iter().enumerate() {
                    let (val, val_ty) = self.generate_expr(elem, locals, fn_sigs, out)?;
                    if i == 0 {
                        inferred_elem_ty = val_ty.clone();
                    }
                    let val_i64 = self.coerce_to_i64_slot(val, &val_ty, out);
                    out.push_str(&format!(
                        "  call void @agni_array_set(i64* {}, i64 {}, i64 {})\n",
                        arr_reg, i, val_i64
                    ));
                }
                Ok((arr_reg, Type::Shreni(Box::new(inferred_elem_ty))))
            }
            Expr::IndexAccess { array, index } => {
                let (arr_val, arr_ty) = self.generate_expr(array, locals, fn_sigs, out)?;
                let (idx_val, _) = self.generate_expr(index, locals, fn_sigs, out)?;
                let elem_ty = match arr_ty {
                    Type::Shreni(e) => *e,
                    _ => Type::Purnanka,
                };
                let raw_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_get(i64* {}, i64 {})\n",
                    raw_reg, arr_val, idx_val
                ));

                match elem_ty {
                    Type::Purnanka => Ok((raw_reg, Type::Purnanka)),
                    Type::Dashamsha => {
                        let bit_reg = self.new_reg();
                        out.push_str(&format!("  {} = bitcast i64 {} to double\n", bit_reg, raw_reg));
                        Ok((bit_reg, Type::Dashamsha))
                    }
                    Type::Satyam => {
                        let trunc_reg = self.new_reg();
                        out.push_str(&format!("  {} = trunc i64 {} to i1\n", trunc_reg, raw_reg));
                        Ok((trunc_reg, Type::Satyam))
                    }
                    Type::Vakya => {
                        let i2p_reg = self.new_reg();
                        out.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", i2p_reg, raw_reg));
                        Ok((i2p_reg, Type::Vakya))
                    }
                    Type::Custom(ref sname) => {
                        let i2p_reg = self.new_reg();
                        let struct_ty = format!("%struct.{}*", sanitize_ident(sname));
                        out.push_str(&format!("  {} = inttoptr i64 {} to {}\n", i2p_reg, raw_reg, struct_ty));
                        Ok((i2p_reg, elem_ty))
                    }
                    Type::Shreni(ref inner) => {
                        let i2p_reg = self.new_reg();
                        out.push_str(&format!("  {} = inttoptr i64 {} to i64*\n", i2p_reg, raw_reg));
                        Ok((i2p_reg, Type::Shreni(inner.clone())))
                    }
                    Type::Shunyam => Ok(("0".to_string(), Type::Shunyam)),
                    Type::Nadi | Type::Pratijna => {
                        let i2p_reg = self.new_reg();
                        out.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", i2p_reg, raw_reg));
                        Ok((i2p_reg, elem_ty))
                    }
                }
            }
            Expr::EnumVariant { enum_name, variant, payload } => {
                let enum_def = self.enum_map.get(enum_name).ok_or_else(|| {
                    format!("जाति inconnue '{}'", enum_name)
                })?.clone();

                let (v_idx, _) = enum_def.variants.iter().enumerate().find(|(_, v)| &v.name == variant).ok_or_else(|| {
                    format!("Variante inconnue '{}' pour la जाति '{}'", variant, enum_name)
                })?;

                let payload_val = if let Some(p) = payload {
                    let (val, ty) = self.generate_expr(p, locals, fn_sigs, out)?;
                    match ty {
                        Type::Purnanka => val,
                        Type::Dashamsha => {
                            let bit_reg = self.new_reg();
                            out.push_str(&format!("  {} = bitcast double {} to i64\n", bit_reg, val));
                            bit_reg
                        }
                        Type::Satyam => {
                            let zext_reg = self.new_reg();
                            out.push_str(&format!("  {} = zext i1 {} to i64\n", zext_reg, val));
                            zext_reg
                        }
                        Type::Vakya => {
                            let p2i = self.new_reg();
                            out.push_str(&format!("  {} = ptrtoint i8* {} to i64\n", p2i, val));
                            p2i
                        }
                        _ => val,
                    }
                } else {
                    "0".to_string()
                };

                let enum_ty_str = format!("%enum.{}", sanitize_ident(enum_name));
                let tmp_reg = self.new_reg();
                out.push_str(&format!("  {} = alloca {}, align 8\n", tmp_reg, enum_ty_str));

                let tag_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    tag_ptr, enum_ty_str, enum_ty_str, tmp_reg
                ));
                out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", v_idx, tag_ptr));

                let payload_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1\n",
                    payload_ptr, enum_ty_str, enum_ty_str, tmp_reg
                ));
                out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", payload_val, payload_ptr));

                Ok((tmp_reg, Type::Custom(enum_name.clone())))
            }
            Expr::Await(e) => {
                let (task_val, _) = self.generate_expr(e, locals, fn_sigs, out)?;
                let task_ptr = self.new_reg();
                out.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", task_ptr, task_val));
                let res_reg = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_task_await(i8* {})\n", res_reg, task_ptr));
                Ok((res_reg, Type::Purnanka))
            }
            Expr::ChanRecv(ch) => {
                let (ch_val, _) = self.generate_expr(ch, locals, fn_sigs, out)?;
                let ch_ptr = self.new_reg();
                out.push_str(&format!("  {} = inttoptr i64 {} to i8*\n", ch_ptr, ch_val));
                let res_reg = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_nadi_recv(i8* {})\n", res_reg, ch_ptr));
                Ok((res_reg, Type::Purnanka))
            }
        }
    }
}

fn llvm_align(ty: &Type) -> usize {
    match ty {
        Type::Purnanka => 8,
        Type::Dashamsha => 8,
        Type::Satyam => 1,
        Type::Vakya => 8,
        Type::Shunyam => 1,
        Type::Custom(_) => 8,
        Type::Shreni(_) => 8,
        Type::Nadi | Type::Pratijna => 8,
    }
}

/// Insère des lignes d'allocation juste après le label d'entrée d'un corps
/// de fonction déjà généré. Le bloc 'entry' domine tous les autres : les
/// allocas y sont toujours valides, et ils ne s'exécutent qu'une seule fois
/// quelle que soit la structure de contrôle (boucles comprises).
fn splice_allocas_after_entry(body: &mut String, fn_start: usize, allocas: &[String]) {
    if allocas.is_empty() {
        return;
    }
    if let Some(rel) = body[fn_start..].find("entry:\n") {
        let insert_at = fn_start + rel + "entry:\n".len();
        let mut block = String::new();
        for a in allocas {
            block.push_str(a);
        }
        body.insert_str(insert_at, &block);
    }
}

fn format_llvm_float(f: f64) -> String {
    if !f.is_finite() {
        // LLVM exige le format hexadécimal IEEE 754 pour inf/NaN
        return format!("0x{:016X}", f.to_bits());
    }
    // Représentation la plus courte qui re-round-trip exactement en f64
    // (`{:?}` évite la perte de précision qu'aurait un arrondi à 6 décimales)
    let mut s = format!("{:?}", f);
    if s.contains('e') && !s.contains('.') {
        // LLVM préfère "1.0e300" à "1e300"
        s = s.replace('e', ".0e");
    }
    s
}

fn escape_llvm_string(s: &str) -> (String, usize) {
    let mut out = String::new();
    let bytes = s.as_bytes();
    for &b in bytes {
        match b {
            b'\\' => out.push_str("\\5C"),
            b'"' => out.push_str("\\22"),
            b'\n' => out.push_str("\\0A"),
            b'\t' => out.push_str("\\09"),
            b'\r' => out.push_str("\\0D"),
            32..=126 => out.push(b as char),
            _ => out.push_str(&format!("\\{:02X}", b)),
        }
    }
    (out, bytes.len())
}

pub fn sanitize_ident(s: &str) -> String {
    let mut res = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            res.push(c);
        } else {
            res.push_str(&format!("_u{:X}_", c as u32));
        }
    }
    res
}

pub fn sanitize_symbol_name(s: &str) -> String {
    if s == "main" {
        return "main".to_string();
    }
    let mut res = String::from("agni_fn_");
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            res.push(c);
        } else {
            res.push_str(&format!("_u{:X}_", c as u32));
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;
    use crate::typechecker::TypeChecker;

    /// Lexer -> Parser -> TypeChecker -> CodeGen, comme le fait Compiler::compile.
    fn generate_ir(code: &str, debug_checks: bool) -> String {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        let program = parser.parse_program().unwrap();
        let typechecker = TypeChecker::new();
        typechecker.check(&program).unwrap();
        let codegen = CodeGen::new(debug_checks);
        codegen.generate(&program).unwrap()
    }

    const OVERFLOW_SRC: &str = r#"
        karyam mukhyam() -> purnanka {
            mana x = 9223372036854775807 ;
            mana y = x + 1 ;
            mudraya("%ld\n", y) ;
            pratigaccha 0 ;
        }
        "#;

    #[test]
    fn test_debug_mode_emits_sadd_overflow_intrinsic() {
        let ir = generate_ir(OVERFLOW_SRC, true);
        assert!(
            ir.contains("call { i64, i1 } @llvm.sadd.with.overflow.i64(i64"),
            "l'IR debug doit appeler l'intrinsic sadd.with.overflow :\n{}",
            ir
        );
        assert!(ir.contains("extractvalue { i64, i1 }"), "champs de paire extraits");
        assert!(ir.contains("call void @agni_panic("), "panic runtime appelée");
        assert!(ir.contains("unreachable"), "bloc de débordement terminé par unreachable");
        // Le message FR est échappé octet par octet dans l'IR ('é' -> \C3\A9),
        // on vérifie donc un préfixe ASCII pur.
        assert!(ir.contains("bordement arithm"), "message FR présent (échappé)");
    }

    #[test]
    fn test_release_mode_has_no_overflow_checks() {
        let ir = generate_ir(OVERFLOW_SRC, false);
        assert!(
            !ir.contains("with.overflow"),
            "l'IR non-debug ne doit contenir aucun intrinsic d'overflow :\n{}",
            ir
        );
        assert!(
            !ir.contains("call void @agni_panic("),
            "l'IR non-debug ne doit pas appeler agni_panic"
        );
        assert!(ir.contains(" = add i64 "), "addition i64 brute (wrap silencieux)");
    }

    #[test]
    fn test_debug_mode_division_and_modulo_checks() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana a = 10 ;
            mana b = 0 ;
            mana c = a / b ;
            mana d = a % b ;
            mudraya("%ld %ld\n", c, d) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, true);
        // Garde division par zéro
        assert!(ir.contains("icmp eq i64"), "comparaison explicite du diviseur");
        assert!(ir.contains("Division par z"), "message division par zéro présent");
        // Garde i64.MIN / -1
        assert!(
            ir.contains("-9223372036854775808"),
            "constante i64.MIN comparée"
        );
        // Les opérations réelles survivent dans les blocs de continuation
        assert!(ir.contains(" = sdiv i64 "), "sdiv toujours émis après les gardes");
        assert!(ir.contains(" = srem i64 "), "srem toujours émis après les gardes");
        // Aucun intrinsic d'overflow requis pour / et %
        assert!(!ir.contains("with.overflow"));
    }

    #[test]
    fn test_debug_mode_negation_overflow_check() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana x = 5 ;
            mana y = -x ;
            pratigaccha y ;
        }
        "#;
        let ir = generate_ir(code, true);
        assert!(
            ir.contains(", -9223372036854775808"),
            "négation debug : comparaison à i64.MIN"
        );
        assert!(ir.contains("call void @agni_panic("), "panic sur -i64.MIN");
        assert!(ir.contains(" = sub i64 0, "), "négation émise après la garde");
    }

    #[test]
    fn test_debug_mode_leaves_floats_unchecked() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana x: dashamsha = 1.5e308 ;
            mana y: dashamsha = x * x ;
            mudraya("%f\n", y) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, true);
        assert!(
            !ir.contains("with.overflow"),
            "les दशांशः (IEEE 754) ne sont jamais vérifiés :\n{}",
            ir
        );
        assert!(ir.contains(" = fmul double "), "fmul inchangé");
    }

    #[test]
    fn test_parivartaya_int_to_float_uses_sitofp() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana n = 22 ;
            mana f: dashamsha = parivartaya(n) ;
            mudraya("%f\n", f) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains(" = sitofp i64 "), "conversion i64 -> double par sitofp :\n{}", ir);
        assert!(!ir.contains("fptosi"), "aucune conversion inverse attendue");
    }

    #[test]
    fn test_anka_patha_emits_runtime_calls() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana n: purnanka = anka_patha("42") ;
            mana f: dashamsha = parse_float("3.5") ;
            mudraya("%ld %f\n", n, f) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(
            ir.contains(" = call i64 @agni_anka_patha(i8* "),
            "appel parse_int attendu :\n{}",
            ir
        );
        assert!(
            ir.contains(" = call double @agni_dashamsha_patha(i8* "),
            "appel parse_float attendu :\n{}",
            ir
        );
    }

    #[test]
    fn test_var_allocas_hoisted_to_entry() {
        // Un 'mana' dans un corps de boucle doit produire UN SEUL alloca,
        // placé dans le bloc entry (jamais dans le corps de la boucle).
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana i = 0 ;
            yavat (i < 5) {
                mana v = i * 2 ;
                mudraya("%ld\n", v) ;
                i = i + 1 ;
            }
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        let alloca_pos = ir.find(" = alloca i64,").expect("au moins un alloca i64");
        let loop_pos = ir.find("while.cond").expect("label de boucle présent");
        assert!(
            alloca_pos < loop_pos,
            "les allocas doivent précéder la boucle (entry) :\n{}",
            ir
        );
        assert_eq!(
            ir.matches(" = alloca i64,").count(),
            2,
            "exactement deux allocas (i et v), quel que soit le nombre d'itérations"
        );
    }

    #[test]
    fn test_parivartaya_float_to_int_truncates_and_saturates() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana x: dashamsha = 3.99 ;
            mana n: purnanka = parivartaya(x) ;
            mana big: dashamsha = 1.0e300 ;
            mana m: purnanka = parivartaya(big) ;
            mudraya("%ld %ld\n", n, m) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains(" = fptosi double "), "conversion double -> i64 par fptosi");
        // Saturation aux bornes (sémantique Rust `as`, jamais de UB)
        assert!(ir.contains("fcmp une double"), "garde NaN (x != x)");
        assert!(ir.contains("fcmp olt double"), "garde borne basse (-2^63)");
        assert!(ir.contains("fcmp oge double"), "garde borne haute (2^63)");
        assert!(ir.contains("9223372036854775807"), "saturation à i64.MAX");
    }

    #[test]
    fn test_bitwise_and_or_xor_emit_i64_ops() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana a = 12 ;
            mana b = 10 ;
            mana c = a & b ;
            mana d = a | b ;
            mana e = a ^ b ;
            mudraya("%ld %ld %ld\n", c, d, e) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains(" = and i64 "), "ET bit à bit sur पूर्णाङ्कः :\n{}", ir);
        assert!(ir.contains(" = or i64 "), "OU bit à bit sur पूर्णाङ्कः :\n{}", ir);
        assert!(ir.contains(" = xor i64 "), "XOR bit à bit sur पूर्णाङ्कः :\n{}", ir);
    }

    #[test]
    fn test_bitwise_not_emits_xor_minus_one() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana v = 21 ;
            mudraya("%ld\n", ~v) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains(" = xor i64 "), "complément à un (~x == x ^ -1) :\n{}", ir);
        assert!(ir.contains(" = xor i64 %"), "compteur et opérande réels :\n{}", ir);
        assert!(ir.contains("-1"), "masque tous bits à 1 :\n{}", ir);
    }

    #[test]
    fn test_shift_masks_count_rust_style() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana v = 21 ;
            mana x = v << 1 ;
            mana y = v >> 1 ;
            mudraya("%ld %ld\n", x, y) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        // LLVM rend poison si le compteur >= 64 : compteur masqué façon Rust (cnt & 63)
        assert!(
            ir.contains(" = and i64 ") && ir.contains(", 63"),
            "compteur masqué 'and i64 ..., 63' :\n{}",
            ir
        );
        assert!(ir.contains(" = shl i64 "), "décalage à gauche :\n{}", ir);
        assert!(ir.contains(" = ashr i64 "), "décalage arithmétique à droite pour le signé :\n{}", ir);
        assert!(!ir.contains(" = lshr i64 "), "pas de décalage logique pour पूर्णाङ्कः (i64 signé)");
    }

    #[test]
    fn test_bitwise_ops_need_no_debug_guards() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana a = 12 ;
            mana b = 10 ;
            mudraya("%ld\n", (a & b) | (a ^ b)) ;
            mudraya("%ld\n", a << 3) ;
            mudraya("%ld\n", ~a) ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, true);
        assert!(
            !ir.contains("with.overflow"),
            "aucune garde de débordement pour les opérateurs bit à bit (aucun débordement possible après masquage) :\n{}",
            ir
        );
        assert!(!ir.contains("call void @agni_panic("), "aucun appel de panique émis :\n{}", ir);
        assert!(ir.contains(" = and i64 "), "les opérations bit à bit restent émises en mode debug :\n{}", ir);
    }

    // --- त्यज (tyaj / break) & पुनः (punah / continue) ---

    /// Extrait le label « <prefix>.N » défini dans l'IR (ligne « <prefix>.N: »).
    fn find_label<'a>(ir: &'a str, prefix: &str) -> &'a str {
        ir.lines()
            .find_map(|l| {
                let t = l.trim();
                t.strip_suffix(':').filter(|n| n.starts_with(prefix))
            })
            .unwrap_or_else(|| panic!("label '{}' absent de l'IR :\n{}", prefix, ir))
    }

    #[test]
    fn test_break_branches_to_while_end_label() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana i = 0 ;
            yavat (i < 10) {
                yadi (i == 5) {
                    tyaj ;
                }
                i = i + 1 ;
            }
            pratigaccha i ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains("while.cond."), "labels while.cond présents :\n{}", ir);
        let end_label = find_label(&ir, "while.end").to_string();
        // 'tyaj' émet un branchement INCONDITIONNEL vers while.end (le
        // branchement naturel vers while.end est conditionnel : `br i1 ...`).
        assert!(
            ir.contains(&format!("br label %{}", end_label)),
            "tyaj doit sauter inconditionnellement vers {} :\n{}",
            end_label,
            ir
        );
    }

    #[test]
    fn test_break_inside_kshetram_restores_stack_before_branch() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana i = 0 ;
            yavat (i < 5) {
                kshetram {
                    mana antarani: shreni[purnanka] = [i, i * 2] ;
                    mudraya("%ld\n", antarani[0]) ;
                    tyaj ;
                }
                i = i + 1 ;
            }
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        let end_label = find_label(&ir, "while.end").to_string();
        let lines: Vec<&str> = ir.lines().collect();
        let br_idx = lines
            .iter()
            .position(|l| l.trim() == format!("br label %{}", end_label))
            .unwrap_or_else(|| panic!("branchement tyaj vers {} absent :\n{}", end_label, ir));
        // Le rollback de la marque du क्षेत्र doit précéder immédiatement le saut.
        let prev = lines[br_idx - 1].trim();
        assert!(
            prev.starts_with("call void @agni_stack_restore("),
            "agni_stack_restore attendu juste avant le branchement, trouvé : {}\n{}",
            prev,
            ir
        );
    }

    #[test]
    fn test_punah_branches_back_to_while_cond() {
        // Corps réduit à 'punah' : le rebouclage naturel (`br cond` en fin de
        // corps) est supprimé car le corps est terminé — il ne reste donc que
        // l'entrée dans la boucle et le saut de 'punah' vers while.cond.
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana i = 0 ;
            yavat (i < 10) {
                punah ;
            }
            pratigaccha i ;
        }
        "#;
        let ir = generate_ir(code, false);
        let cond_label = find_label(&ir, "while.cond").to_string();
        let count = ir.matches(format!("br label %{}", cond_label).as_str()).count();
        assert_eq!(
            count, 2,
            "entrée de boucle + punah attendus comme branchements vers {} :\n{}",
            cond_label, ir
        );
    }
}
