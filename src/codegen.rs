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

pub struct CodeGen {
    strings: Vec<String>,
    string_map: HashMap<String, usize>,
    label_counter: usize,
    reg_counter: usize,
    struct_map: HashMap<String, StructInfo>,
    method_map: HashMap<(String, String), MethodInfo>,
}

impl CodeGen {
    pub fn new() -> Self {
        Self {
            strings: Vec::new(),
            string_map: HashMap::new(),
            label_counter: 0,
            reg_counter: 0,
            struct_map: HashMap::new(),
            method_map: HashMap::new(),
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
        // 1. Enregistrer toutes les structures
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

        // Déclarations externes libc (printf) et runtime Agni (Goose Data Stack)
        full_ll.push_str("declare i32 @printf(i8*, ...)\n");
        full_ll.push_str("declare void @agni_init()\n");
        full_ll.push_str("declare i64 @agni_stack_save()\n");
        full_ll.push_str("declare void @agni_stack_restore(i64)\n");
        full_ll.push_str("declare i8* @agni_stack_alloc(i64)\n");
        full_ll.push_str("declare i64 @agni_stack_used()\n");
        full_ll.push_str("declare void @agni_bounds_check(i64, i64)\n");
        full_ll.push_str("declare i8* @agni_string_concat(i8*, i8*)\n");
        full_ll.push_str("declare i64* @agni_array_new(i64)\n");
        full_ll.push_str("declare i64 @agni_array_len(i64*)\n");
        full_ll.push_str("declare i64 @agni_array_get(i64*, i64)\n");
        full_ll.push_str("declare void @agni_array_set(i64*, i64, i64)\n");
        full_ll.push_str("declare void @agni_panic(i8*)\n\n");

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
            Type::Custom(name) => format!("%struct.{}*", sanitize_ident(name)),
            Type::Shreni(_) => "i64*".to_string(),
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
            }
        }

        out.push_str("}\n\n");
        Ok(())
    }

    fn generate_function(
        &mut self,
        f: &Function,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(), String> {
        self.reg_counter = 0;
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

        out.push_str(&format!("define {} @{}({}) {{\n", ret_ty, fn_name, param_strs.join(", ")));
        out.push_str("entry:\n");
        if is_main {
            out.push_str("  call void @agni_init()\n");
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
                }
            }
        }

        out.push_str("}\n\n");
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
                    out.push_str(&format!(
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
                        let s_info = self
                            .struct_map
                            .get(struct_name)
                            .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                            .clone();
                        let struct_ty_str = format!("%struct.{}", sanitize_ident(struct_name));
                        let alloca_reg = self.new_reg();
                        out.push_str(&format!(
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
                    } else {
                        let ty_str = self.llvm_field_type(&var_ty);
                        let align = llvm_align(&var_ty);
                        let alloca_reg = self.new_reg();
                        out.push_str(&format!("  {} = alloca {}, align {}\n", alloca_reg, ty_str, align));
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
                let mut body_term = false;
                for s in body {
                    body_term = self.generate_statement(s, locals, is_main, ret_type, fn_sigs, out)?;
                    if body_term {
                        break;
                    }
                }
                if !body_term {
                    out.push_str(&format!("  br label %{}\n", cond_lbl));
                }

                out.push_str(&format!("{}:\n", end_lbl));
                Ok(false)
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
                    out.push_str(&format!("  ret i32 {}\n", ret_val));
                } else if let Some(e) = expr_opt {
                    let (v, _) = self.generate_expr(e, locals, fn_sigs, out)?;
                    let ty_str = self.llvm_field_type(ret_type);
                    out.push_str(&format!("  ret {} {}\n", ty_str, v));
                } else {
                    out.push_str("  ret void\n");
                }
                Ok(true)
            }
            Statement::Scope(stmts) => {
                let mark_reg = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_stack_save()\n", mark_reg));

                let mut scope_locals = locals.clone();
                let mut terminated = false;
                for s in stmts {
                    terminated = self.generate_statement(s, &mut scope_locals, is_main, ret_type, fn_sigs, out)?;
                    if terminated {
                        break;
                    }
                }

                if !terminated {
                    out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark_reg));
                }
                Ok(terminated)
            }
            Statement::IndexAssign { array, index, expr } => {
                let (arr_val, _) = self.generate_expr(array, locals, fn_sigs, out)?;
                let (idx_val, _) = self.generate_expr(index, locals, fn_sigs, out)?;
                let (val, val_ty) = self.generate_expr(expr, locals, fn_sigs, out)?;

                let val_i64 = match val_ty {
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
                    Type::Custom(ref sname) => {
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
                };

                out.push_str(&format!(
                    "  call void @agni_array_set(i64* {}, i64 {}, i64 {})\n",
                    arr_val, idx_val, val_i64
                ));
                Ok(false)
            }
            Statement::Expr(e) => {
                self.generate_expr(e, locals, fn_sigs, out)?;
                Ok(false)
            }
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
                    Type::Custom(_) => Ok((alloca_reg.clone(), var_ty.clone())),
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
                }
            }
            Expr::Binary { op, left, right } => {
                let (l_val, l_ty) = self.generate_expr(left, locals, fn_sigs, out)?;
                let (r_val, r_ty) = self.generate_expr(right, locals, fn_sigs, out)?;
                let res_reg = self.new_reg();

                if l_ty == Type::Vakya && r_ty == Type::Vakya && *op == BinOp::Add {
                    out.push_str(&format!(
                        "  {} = call i8* @agni_string_concat(i8* {}, i8* {})\n",
                        res_reg, l_val, r_val
                    ));
                    return Ok((res_reg, Type::Vakya));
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
                    }
                } else if l_ty == Type::Satyam || r_ty == Type::Satyam {
                    match op {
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
                    match op {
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
                    let val_i64 = match val_ty {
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
                        Type::Custom(ref sname) => {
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
                    };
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
                }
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
    }
}

fn format_llvm_float(f: f64) -> String {
    let s = format!("{:.6}", f);
    if !s.contains('.') {
        format!("{}.0", s)
    } else {
        s
    }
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
