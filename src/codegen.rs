use crate::ast::*;
use std::collections::HashMap;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct StructInfo {
    pub name: String,
    pub fields: Vec<(String, Type)>,
    pub field_indices: HashMap<String, usize>,
}

#[allow(dead_code)]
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
    function_map: HashMap<String, Function>,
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
            function_map: HashMap::new(),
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
                    name: s.name.clone(),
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

        // 3. Enregistrer les fonctions globales
        for f in &program.functions {
            self.function_map.insert(f.name.clone(), f.clone());
        }

        // Génère le corps de toutes les méthodes et fonctions
        let mut fn_output = String::new();

        for impl_block in &program.impls {
            for method in &impl_block.methods {
                self.generate_method(&impl_block.struct_name, method, &mut fn_output)?;
            }
        }

        for function in &program.functions {
            self.generate_function(function, &mut fn_output)?;
        }

        // Assemblage final du fichier .ll
        let mut full_ll = String::new();
        full_ll.push_str("; ModuleID = 'agni'\n");
        full_ll.push_str("source_filename = \"agni\"\n");
        full_ll.push_str("target triple = \"x86_64-unknown-linux-gnu\"\n\n");

        // Déclarations externes libc (printf)
        full_ll.push_str("declare i32 @printf(i8*, ...)\n\n");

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
            Type::Vakya => "i8*".to_string(),
            Type::Shunyam => "void".to_string(),
            Type::Custom(name) => format!("%struct.{}*", sanitize_ident(&name)),
        }
    }

    fn generate_method(
        &mut self,
        struct_name: &str,
        f: &Function,
        out: &mut String,
    ) -> Result<(), String> {
        self.reg_counter = 0;

        let ret_ty = match &f.return_type {
            Type::Purnanka => "i64".to_string(),
            Type::Vakya => "i8*".to_string(),
            Type::Shunyam => "void".to_string(),
            Type::Custom(name) => format!("%struct.{}*", sanitize_ident(name)),
        };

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

        // Allouer les paramètres explicites
        for p in &f.params {
            let alloca_reg = self.new_reg();
            let ty_str = self.llvm_field_type(&p.ty);
            out.push_str(&format!("  {} = alloca {}, align 8\n", alloca_reg, ty_str));
            out.push_str(&format!(
                "  store {} %arg.{}, {}* {}, align 8\n",
                ty_str,
                sanitize_ident(&p.name),
                ty_str,
                alloca_reg
            ));
            locals.insert(p.name.clone(), (alloca_reg, p.ty.clone()));
        }

        let mut terminated = false;
        for stmt in &f.body {
            terminated = self.generate_statement(stmt, &mut locals, false, out)?;
            if terminated {
                break;
            }
        }

        if !terminated {
            match f.return_type {
                Type::Purnanka => out.push_str("  ret i64 0\n"),
                Type::Vakya => out.push_str("  ret i8* null\n"),
                Type::Shunyam => out.push_str("  ret void\n"),
                Type::Custom(ref name) => {
                    out.push_str(&format!("  ret %struct.{}* null\n", sanitize_ident(name)));
                }
            }
        }

        out.push_str("}\n\n");
        Ok(())
    }

    fn generate_function(&mut self, f: &Function, out: &mut String) -> Result<(), String> {
        self.reg_counter = 0;
        let is_main = f.name == "main";

        let ret_ty = if is_main {
            "i32".to_string()
        } else {
            match &f.return_type {
                Type::Purnanka => "i64".to_string(),
                Type::Vakya => "i8*".to_string(),
                Type::Shunyam => "void".to_string(),
                Type::Custom(name) => format!("%struct.{}*", sanitize_ident(name)),
            }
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

        out.push_str(&format!(
            "define {} @{}({}) {{\n",
            ret_ty,
            fn_name,
            param_strs.join(", ")
        ));
        out.push_str("entry:\n");

        let mut locals: HashMap<String, (String, Type)> = HashMap::new();

        for p in &f.params {
            let alloca_reg = self.new_reg();
            let ty_str = self.llvm_field_type(&p.ty);
            out.push_str(&format!("  {} = alloca {}, align 8\n", alloca_reg, ty_str));
            out.push_str(&format!(
                "  store {} %arg.{}, {}* {}, align 8\n",
                ty_str,
                sanitize_ident(&p.name),
                ty_str,
                alloca_reg
            ));
            locals.insert(p.name.clone(), (alloca_reg, p.ty.clone()));
        }

        let mut terminated = false;
        for stmt in &f.body {
            terminated = self.generate_statement(stmt, &mut locals, is_main, out)?;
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
                    Type::Vakya => out.push_str("  ret i8* null\n"),
                    Type::Shunyam => out.push_str("  ret void\n"),
                    Type::Custom(ref name) => {
                        out.push_str(&format!("  ret %struct.{}* null\n", sanitize_ident(name)));
                    }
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
                let ptr = self.generate_expr(expr, locals, out)?;
                Ok((ptr, name.clone()))
            }
            Expr::FieldAccess { object, field } => {
                let (inner_ptr, inner_sname) =
                    self.resolve_struct_pointer(object, locals, out)?;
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

    fn get_expr_type(
        &self,
        expr: &Expr,
        locals: &HashMap<String, (String, Type)>,
    ) -> Result<Type, String> {
        match expr {
            Expr::Number(_) => Ok(Type::Purnanka),
            Expr::BoolLit(_) => Ok(Type::Purnanka),
            Expr::StringLit(_) => Ok(Type::Vakya),
            Expr::Variable(name) => locals
                .get(name)
                .map(|(_, ty)| ty.clone())
                .ok_or_else(|| format!("Variable non déclarée : '{}'", name)),
            Expr::Idam => locals
                .get("इदम्")
                .or_else(|| locals.get("idam"))
                .map(|(_, ty)| ty.clone())
                .ok_or_else(|| "Utilisation de 'इदम्' hors du contexte d'une méthode".to_string()),
            Expr::StructInit { name, .. } => Ok(Type::Custom(name.clone())),
            Expr::FieldAccess { object, field } => {
                let obj_ty = self.get_expr_type(object, locals)?;
                match obj_ty {
                    Type::Custom(ref struct_name) => {
                        let s_info = self
                            .struct_map
                            .get(struct_name)
                            .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?;
                        let idx = s_info
                            .field_indices
                            .get(field)
                            .ok_or_else(|| format!("Champ inconnu '{}' sur '{}'", field, struct_name))?;
                        Ok(s_info.fields[*idx].1.clone())
                    }
                    other => Err(format!(
                        "Accès au champ '{}' sur un type non-structure {:?}",
                        field, other
                    )),
                }
            }
            Expr::MethodCall { object, method, .. } => {
                let obj_ty = self.get_expr_type(object, locals)?;
                match obj_ty {
                    Type::Custom(ref struct_name) => {
                        let m_info = self
                            .method_map
                            .get(&(struct_name.clone(), method.clone()))
                            .ok_or_else(|| {
                                format!(
                                    "Méthode inconnue '{}' sur structure '{}'",
                                    method, struct_name
                                )
                            })?;
                        Ok(m_info.return_type.clone())
                    }
                    other => Err(format!(
                        "Appel de méthode '{}' sur un type non-structure {:?}",
                        method, other
                    )),
                }
            }
            Expr::Binary { .. } => Ok(Type::Purnanka),
            Expr::Call { func, .. } => {
                if func == "mudraya" {
                    Ok(Type::Purnanka)
                } else if let Some(f_info) = self.function_map.get(func) {
                    Ok(f_info.return_type.clone())
                } else {
                    Ok(Type::Purnanka)
                }
            }
        }
    }

    fn generate_statement(
        &mut self,
        stmt: &Statement,
        locals: &mut HashMap<String, (String, Type)>,
        is_main: bool,
        out: &mut String,
    ) -> Result<bool, String> {
        match stmt {
            Statement::VarDecl { name, ty, init } => {
                let inferred_ty = match ty {
                    Some(t) => t.clone(),
                    None => self.get_expr_type(init, locals)?,
                };

                match inferred_ty {
                    Type::Custom(ref struct_name) => {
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

                        if let Expr::StructInit {
                            name: s_name,
                            fields,
                        } = init
                        {
                            if s_name != struct_name {
                                return Err(format!(
                                    "Type de structure incompatible : attendu '{}', trouvé '{}'",
                                    struct_name, s_name
                                ));
                            }
                            for (idx, (f_name, _f_ty)) in s_info.fields.iter().enumerate() {
                                let f_expr = fields.iter().find(|(n, _)| n == f_name).map(|(_, e)| e);
                                let val = if let Some(e) = f_expr {
                                    self.generate_expr(e, locals, out)?
                                } else {
                                    "0".to_string()
                                };
                                let f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                                ));
                                out.push_str(&format!(
                                    "  store i64 {}, i64* {}, align 8\n",
                                    val, f_ptr
                                ));
                            }
                        } else {
                            let (src_ptr, _) =
                                self.resolve_struct_pointer(init, locals, out)?;
                            for idx in 0..s_info.fields.len() {
                                let src_f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    src_f_ptr, struct_ty_str, struct_ty_str, src_ptr, idx
                                ));
                                let val_reg = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = load i64, i64* {}, align 8\n",
                                    val_reg, src_f_ptr
                                ));
                                let dst_f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    dst_f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                                ));
                                out.push_str(&format!(
                                    "  store i64 {}, i64* {}, align 8\n",
                                    val_reg, dst_f_ptr
                                ));
                            }
                        }

                        locals.insert(name.clone(), (alloca_reg, inferred_ty));
                        Ok(false)
                    }
                    _ => {
                        let init_val = self.generate_expr(init, locals, out)?;
                        let var_ty = inferred_ty;
                        let ty_str = match var_ty {
                            Type::Purnanka => "i64",
                            Type::Vakya => "i8*",
                            Type::Shunyam => "void",
                            Type::Custom(_) => unreachable!(),
                        };

                        let alloca_reg = self.new_reg();
                        out.push_str(&format!("  {} = alloca {}, align 8\n", alloca_reg, ty_str));
                        out.push_str(&format!(
                            "  store {} {}, {}* {}, align 8\n",
                            ty_str, init_val, ty_str, alloca_reg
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

                match var_ty {
                    Type::Custom(ref struct_name) => {
                        let s_info = self
                            .struct_map
                            .get(struct_name)
                            .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                            .clone();
                        let struct_ty_str = format!("%struct.{}", sanitize_ident(struct_name));

                        if let Expr::StructInit {
                            name: s_name,
                            fields,
                        } = expr
                        {
                            if s_name != struct_name {
                                return Err(format!(
                                    "Type de structure incompatible : attendu '{}', trouvé '{}'",
                                    struct_name, s_name
                                ));
                            }
                            for (idx, (f_name, _f_ty)) in s_info.fields.iter().enumerate() {
                                let f_expr = fields.iter().find(|(n, _)| n == f_name).map(|(_, e)| e);
                                let val = if let Some(e) = f_expr {
                                    self.generate_expr(e, locals, out)?
                                } else {
                                    "0".to_string()
                                };
                                let f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                                ));
                                out.push_str(&format!(
                                    "  store i64 {}, i64* {}, align 8\n",
                                    val, f_ptr
                                ));
                            }
                        } else {
                            let (src_ptr, _) =
                                self.resolve_struct_pointer(expr, locals, out)?;
                            for idx in 0..s_info.fields.len() {
                                let src_f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    src_f_ptr, struct_ty_str, struct_ty_str, src_ptr, idx
                                ));
                                let val_reg = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = load i64, i64* {}, align 8\n",
                                    val_reg, src_f_ptr
                                ));
                                let dst_f_ptr = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                                    dst_f_ptr, struct_ty_str, struct_ty_str, alloca_reg, idx
                                ));
                                out.push_str(&format!(
                                    "  store i64 {}, i64* {}, align 8\n",
                                    val_reg, dst_f_ptr
                                ));
                            }
                        }
                        Ok(false)
                    }
                    _ => {
                        let val = self.generate_expr(expr, locals, out)?;
                        let ty_str = match var_ty {
                            Type::Purnanka => "i64",
                            Type::Vakya => "i8*",
                            Type::Shunyam => "void",
                            Type::Custom(_) => unreachable!(),
                        };
                        out.push_str(&format!(
                            "  store {} {}, {}* {}, align 8\n",
                            ty_str, val, ty_str, alloca_reg
                        ));
                        Ok(false)
                    }
                }
            }
            Statement::FieldAssign {
                object,
                field,
                expr,
            } => {
                let (obj_ptr, struct_name) =
                    self.resolve_struct_pointer(object, locals, out)?;
                let s_info = self
                    .struct_map
                    .get(&struct_name)
                    .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                    .clone();
                let idx = s_info
                    .field_indices
                    .get(field)
                    .ok_or_else(|| format!("Champ inconnu '{}' sur structure '{}'", field, struct_name))?;
                let struct_ty_str = format!("%struct.{}", sanitize_ident(&struct_name));

                let val = self.generate_expr(expr, locals, out)?;
                let f_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                    f_ptr, struct_ty_str, struct_ty_str, obj_ptr, idx
                ));
                out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", val, f_ptr));
                Ok(false)
            }
            Statement::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_val = self.generate_expr(cond, locals, out)?;
                let cond_bool = self.new_reg();
                out.push_str(&format!(
                    "  {} = icmp ne i64 {}, 0\n",
                    cond_bool, cond_val
                ));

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

                // Bloc Then
                out.push_str(&format!("{}:\n", then_lbl));
                let mut then_term = false;
                for s in then_branch {
                    then_term = self.generate_statement(s, locals, is_main, out)?;
                    if then_term {
                        break;
                    }
                }
                if !then_term {
                    out.push_str(&format!("  br label %{}\n", merge_lbl));
                }

                // Bloc Else
                let mut else_term = false;
                if let Some(else_stmts) = else_branch {
                    out.push_str(&format!("{}:\n", else_lbl));
                    for s in else_stmts {
                        else_term = self.generate_statement(s, locals, is_main, out)?;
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

                let cond_val = self.generate_expr(cond, locals, out)?;
                let cond_bool = self.new_reg();
                out.push_str(&format!(
                    "  {} = icmp ne i64 {}, 0\n",
                    cond_bool, cond_val
                ));
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cond_bool, body_lbl, end_lbl
                ));

                out.push_str(&format!("{}:\n", body_lbl));
                let mut body_term = false;
                for s in body {
                    body_term = self.generate_statement(s, locals, is_main, out)?;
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
                        let v = self.generate_expr(e, locals, out)?;
                        let trunc_reg = self.new_reg();
                        out.push_str(&format!("  {} = trunc i64 {} to i32\n", trunc_reg, v));
                        trunc_reg
                    } else {
                        "0".to_string()
                    };
                    out.push_str(&format!("  ret i32 {}\n", ret_val));
                } else if let Some(e) = expr_opt {
                    let v = self.generate_expr(e, locals, out)?;
                    let expr_ty = self.get_expr_type(e, locals)?;
                    match expr_ty {
                        Type::Purnanka => out.push_str(&format!("  ret i64 {}\n", v)),
                        Type::Vakya => out.push_str(&format!("  ret i8* {}\n", v)),
                        Type::Shunyam => out.push_str("  ret void\n"),
                        Type::Custom(ref name) => {
                            let struct_ty_str = format!("%struct.{}*", sanitize_ident(name));
                            out.push_str(&format!("  ret {} {}\n", struct_ty_str, v));
                        }
                    }
                } else {
                    out.push_str("  ret void\n");
                }
                Ok(true)
            }
            Statement::Expr(e) => {
                self.generate_expr(e, locals, out)?;
                Ok(false)
            }
        }
    }

    fn generate_expr(
        &mut self,
        expr: &Expr,
        locals: &HashMap<String, (String, Type)>,
        out: &mut String,
    ) -> Result<String, String> {
        match expr {
            Expr::Number(val) => Ok(val.to_string()),
            Expr::BoolLit(b) => Ok(if *b { "1".to_string() } else { "0".to_string() }),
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
                Ok(ptr_reg)
            }
            Expr::Variable(name) => {
                let (alloca_reg, var_ty) = locals
                    .get(name)
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                match var_ty {
                    Type::Purnanka => {
                        let load_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load i64, i64* {}, align 8\n",
                            load_reg, alloca_reg
                        ));
                        Ok(load_reg)
                    }
                    Type::Vakya => {
                        let load_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load i8*, i8** {}, align 8\n",
                            load_reg, alloca_reg
                        ));
                        Ok(load_reg)
                    }
                    Type::Custom(_) => Ok(alloca_reg.clone()),
                    Type::Shunyam => Ok("0".to_string()),
                }
            }
            Expr::Idam => {
                let (reg, _) = locals
                    .get("इदम्")
                    .or_else(|| locals.get("idam"))
                    .ok_or_else(|| {
                        "Utilisation de 'इदम्' / 'idam' hors d'une méthode".to_string()
                    })?;
                Ok(reg.clone())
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

                for (idx, (f_name, _f_ty)) in s_info.fields.iter().enumerate() {
                    let f_expr = fields.iter().find(|(n, _)| n == f_name).map(|(_, e)| e);
                    let val = if let Some(e) = f_expr {
                        self.generate_expr(e, locals, out)?
                    } else {
                        "0".to_string()
                    };
                    let f_ptr = self.new_reg();
                    out.push_str(&format!(
                        "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                        f_ptr, struct_ty_str, struct_ty_str, tmp_reg, idx
                    ));
                    out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", val, f_ptr));
                }
                Ok(tmp_reg)
            }
            Expr::FieldAccess { object, field } => {
                let (obj_ptr, struct_name) =
                    self.resolve_struct_pointer(object, locals, out)?;
                let s_info = self
                    .struct_map
                    .get(&struct_name)
                    .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?
                    .clone();
                let idx = s_info
                    .field_indices
                    .get(field)
                    .ok_or_else(|| format!("Champ inconnu '{}' sur structure '{}'", field, struct_name))?;
                let struct_ty_str = format!("%struct.{}", sanitize_ident(&struct_name));

                let f_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                    f_ptr, struct_ty_str, struct_ty_str, obj_ptr, idx
                ));
                let val_reg = self.new_reg();
                out.push_str(&format!("  {} = load i64, i64* {}, align 8\n", val_reg, f_ptr));
                Ok(val_reg)
            }
            Expr::MethodCall {
                object,
                method,
                args,
            } => {
                let (obj_ptr, struct_name) =
                    self.resolve_struct_pointer(object, locals, out)?;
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
                    let val = self.generate_expr(arg, locals, out)?;
                    let param_ty = m_info.params.get(i).map(|p| &p.ty);
                    let ty_str = match param_ty {
                        Some(Type::Purnanka) => "i64".to_string(),
                        Some(Type::Vakya) => "i8*".to_string(),
                        Some(Type::Shunyam) => "void".to_string(),
                        Some(Type::Custom(n)) => format!("%struct.{}*", sanitize_ident(n)),
                        None => "i64".to_string(),
                    };
                    arg_parts.push(format!("{} {}", ty_str, val));
                }

                match m_info.return_type {
                    Type::Shunyam => {
                        out.push_str(&format!(
                            "  call void @{}({})\n",
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok("0".to_string())
                    }
                    Type::Purnanka => {
                        let call_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @{}({})\n",
                            call_reg,
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok(call_reg)
                    }
                    Type::Vakya => {
                        let call_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i8* @{}({})\n",
                            call_reg,
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok(call_reg)
                    }
                    Type::Custom(ref ret_struct) => {
                        let ret_ty_str = format!("%struct.{}*", sanitize_ident(ret_struct));
                        let call_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call {} @{}({})\n",
                            call_reg,
                            ret_ty_str,
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok(call_reg)
                    }
                }
            }
            Expr::Binary { op, left, right } => {
                let l_val = self.generate_expr(left, locals, out)?;
                let r_val = self.generate_expr(right, locals, out)?;
                let res_reg = self.new_reg();

                match op {
                    BinOp::Add => {
                        out.push_str(&format!("  {} = add i64 {}, {}\n", res_reg, l_val, r_val));
                    }
                    BinOp::Sub => {
                        out.push_str(&format!("  {} = sub i64 {}, {}\n", res_reg, l_val, r_val));
                    }
                    BinOp::Mul => {
                        out.push_str(&format!("  {} = mul i64 {}, {}\n", res_reg, l_val, r_val));
                    }
                    BinOp::Div => {
                        out.push_str(&format!("  {} = sdiv i64 {}, {}\n", res_reg, l_val, r_val));
                    }
                    BinOp::Mod => {
                        out.push_str(&format!("  {} = srem i64 {}, {}\n", res_reg, l_val, r_val));
                    }
                    BinOp::Eq => {
                        let cmp_reg = self.new_reg();
                        out.push_str(&format!("  {} = icmp eq i64 {}, {}\n", cmp_reg, l_val, r_val));
                        out.push_str(&format!("  {} = zext i1 {} to i64\n", res_reg, cmp_reg));
                    }
                    BinOp::Ne => {
                        let cmp_reg = self.new_reg();
                        out.push_str(&format!("  {} = icmp ne i64 {}, {}\n", cmp_reg, l_val, r_val));
                        out.push_str(&format!("  {} = zext i1 {} to i64\n", res_reg, cmp_reg));
                    }
                    BinOp::Lt => {
                        let cmp_reg = self.new_reg();
                        out.push_str(&format!("  {} = icmp slt i64 {}, {}\n", cmp_reg, l_val, r_val));
                        out.push_str(&format!("  {} = zext i1 {} to i64\n", res_reg, cmp_reg));
                    }
                    BinOp::Le => {
                        let cmp_reg = self.new_reg();
                        out.push_str(&format!("  {} = icmp sle i64 {}, {}\n", cmp_reg, l_val, r_val));
                        out.push_str(&format!("  {} = zext i1 {} to i64\n", res_reg, cmp_reg));
                    }
                    BinOp::Gt => {
                        let cmp_reg = self.new_reg();
                        out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", cmp_reg, l_val, r_val));
                        out.push_str(&format!("  {} = zext i1 {} to i64\n", res_reg, cmp_reg));
                    }
                    BinOp::Ge => {
                        let cmp_reg = self.new_reg();
                        out.push_str(&format!("  {} = icmp sge i64 {}, {}\n", cmp_reg, l_val, r_val));
                        out.push_str(&format!("  {} = zext i1 {} to i64\n", res_reg, cmp_reg));
                    }
                }
                Ok(res_reg)
            }
            Expr::Call { func, args } => {
                if func == "mudraya" {
                    if args.is_empty() {
                        return Err("mudraya() attend au moins une chaîne de format".to_string());
                    }
                    let fmt_val = self.generate_expr(&args[0], locals, out)?;
                    let mut arg_parts = vec![format!("i8* {}", fmt_val)];

                    for arg in &args[1..] {
                        let val = self.generate_expr(arg, locals, out)?;
                        let arg_ty = self.get_expr_type(arg, locals)?;
                        match arg_ty {
                            Type::Vakya => arg_parts.push(format!("i8* {}", val)),
                            _ => arg_parts.push(format!("i64 {}", val)),
                        }
                    }

                    let call_reg = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call i32 (i8*, ...) @printf({})\n",
                        call_reg,
                        arg_parts.join(", ")
                    ));
                    let zext_reg = self.new_reg();
                    out.push_str(&format!("  {} = zext i32 {} to i64\n", zext_reg, call_reg));
                    Ok(zext_reg)
                } else {
                    let mut arg_vals = Vec::new();
                    for a in args {
                        let val = self.generate_expr(a, locals, out)?;
                        arg_vals.push(format!("i64 {}", val));
                    }
                    let fn_name = sanitize_symbol_name(func);
                    let call_reg = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call i64 @{}({})\n",
                        call_reg,
                        fn_name,
                        arg_vals.join(", ")
                    ));
                    Ok(call_reg)
                }
            }
        }
    }
}

// Convertit une chaîne UTF-8 en échappement hexadecimal \XX pour LLVM IR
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

fn sanitize_ident(s: &str) -> String {
    let mut res = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            res.push(c);
        } else {
            // Encode les caractères Devanāgarī en hex pour les identifiants LLVM
            res.push_str(&format!("_u{:X}_", c as u32));
        }
    }
    res
}

fn sanitize_symbol_name(s: &str) -> String {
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
