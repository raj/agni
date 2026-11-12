use crate::ast::*;
use std::collections::HashMap;

pub struct CodeGen {
    strings: Vec<String>,
    string_map: HashMap<String, usize>,
    label_counter: usize,
    reg_counter: usize,
}

impl CodeGen {
    pub fn new() -> Self {
        Self {
            strings: Vec::new(),
            string_map: HashMap::new(),
            label_counter: 0,
            reg_counter: 0,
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
        // En-tête standard LLVM IR
        let mut fn_output = String::new();

        // Génère d'abord toutes les fonctions pour collecter les chaînes littérales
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

    fn generate_function(&mut self, f: &Function, out: &mut String) -> Result<(), String> {
        self.reg_counter = 0;
        let is_main = f.name == "main";

        // Types de retour
        let ret_ty = if is_main {
            "i32"
        } else {
            match f.return_type {
                Type::Purnanka => "i64",
                Type::Vakya => "i8*",
                Type::Shunyam => "void",
            }
        };

        // Nom LLVM mangled si nécessaire
        let fn_name = if is_main {
            "main".to_string()
        } else {
            sanitize_symbol_name(&f.name)
        };

        // Paramètres
        let mut param_strs = Vec::new();
        for p in &f.params {
            let ty_str = match p.ty {
                Type::Purnanka => "i64",
                Type::Vakya => "i8*",
                Type::Shunyam => "void",
            };
            param_strs.push(format!("{} %arg.{}", ty_str, sanitize_ident(&p.name)));
        }

        out.push_str(&format!("define {} @{}({}) {{\n", ret_ty, fn_name, param_strs.join(", ")));
        out.push_str("entry:\n");

        // Table des symboles pour les variables locales (nom -> nom de registre alloca)
        let mut locals: HashMap<String, (String, Type)> = HashMap::new();

        // Allouer les paramètres
        for p in &f.params {
            let alloca_reg = self.new_reg();
            let ty_str = match p.ty {
                Type::Purnanka => "i64",
                Type::Vakya => "i8*",
                Type::Shunyam => "void",
            };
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

        // Si le bloc n'est pas terminé, ajoute un retour par défaut
        if !terminated {
            if is_main {
                out.push_str("  ret i32 0\n");
            } else {
                match f.return_type {
                    Type::Purnanka => out.push_str("  ret i64 0\n"),
                    Type::Vakya => out.push_str("  ret i8* null\n"),
                    Type::Shunyam => out.push_str("  ret void\n"),
                }
            }
        }

        out.push_str("}\n\n");
        Ok(())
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
                let init_val = self.generate_expr(init, locals, out)?;
                let var_ty = ty.clone().unwrap_or(Type::Purnanka);
                let ty_str = match var_ty {
                    Type::Purnanka => "i64",
                    Type::Vakya => "i8*",
                    Type::Shunyam => "void",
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
            Statement::Assign { name, expr } => {
                let (alloca_reg, var_ty) = locals
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                let val = self.generate_expr(expr, locals, out)?;
                let ty_str = match var_ty {
                    Type::Purnanka => "i64",
                    Type::Vakya => "i8*",
                    Type::Shunyam => "void",
                };
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align 8\n",
                    ty_str, val, ty_str, alloca_reg
                ));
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

                // Bloc Else (si présent)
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

                // Si les deux branches terminent avec un return, pas de merge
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
                    out.push_str(&format!("  ret i64 {}\n", v));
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
                let ty_str = match var_ty {
                    Type::Purnanka => "i64",
                    Type::Vakya => "i8*",
                    Type::Shunyam => "void",
                };
                let load_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = load {}, {}* {}, align 8\n",
                    load_reg, ty_str, ty_str, alloca_reg
                ));
                Ok(load_reg)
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
                    // Appel spécial à printf
                    if args.is_empty() {
                        return Err("mudraya() attend au moins une chaîne de format".to_string());
                    }
                    let fmt_val = self.generate_expr(&args[0], locals, out)?;
                    let mut arg_parts = vec![format!("i8* {}", fmt_val)];

                    for arg in &args[1..] {
                        let val = self.generate_expr(arg, locals, out)?;
                        // Si c'est un pointeur de chaîne ou un nombre
                        if val.starts_with("%r") && out.contains(&format!("{} = getelementptr", val)) {
                            arg_parts.push(format!("i8* {}", val));
                        } else {
                            arg_parts.push(format!("i64 {}", val));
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
            // Encode les caractères Devanāgarī en hex pour les noms de variables LLVM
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
