use crate::ast::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FnSig {
    pub params: Vec<Type>,
    pub return_type: Type,
}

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
        // Collecte des signatures de toutes les fonctions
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

        // En-tête standard LLVM IR
        let mut fn_output = String::new();

        // Génère d'abord toutes les fonctions pour collecter les chaînes littérales
        for function in &program.functions {
            self.generate_function(function, &fn_sigs, &mut fn_output)?;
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

    fn generate_function(
        &mut self,
        f: &Function,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<(), String> {
        self.reg_counter = 0;
        let is_main = f.name == "main";

        // Types de retour
        let ret_ty = if is_main {
            "i32"
        } else {
            llvm_type(&f.return_type)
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
            let ty_str = llvm_type(&p.ty);
            param_strs.push(format!("{} %arg.{}", ty_str, sanitize_ident(&p.name)));
        }

        out.push_str(&format!("define {} @{}({}) {{\n", ret_ty, fn_name, param_strs.join(", ")));
        out.push_str("entry:\n");

        // Table des symboles pour les variables locales (nom -> (registre alloca, type))
        let mut locals: HashMap<String, (String, Type)> = HashMap::new();

        // Allouer les paramètres
        for p in &f.params {
            let alloca_reg = self.new_reg();
            let ty_str = llvm_type(&p.ty);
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

        // Si le bloc n'est pas terminé, ajoute un retour par défaut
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
        ret_type: &Type,
        fn_sigs: &HashMap<String, FnSig>,
        out: &mut String,
    ) -> Result<bool, String> {
        match stmt {
            Statement::VarDecl { name, ty, init } => {
                let (init_val, init_ty) = self.generate_expr(init, locals, fn_sigs, out)?;
                let var_ty = ty.clone().unwrap_or(init_ty);
                let ty_str = llvm_type(&var_ty);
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
            Statement::Assign { name, expr } => {
                let (alloca_reg, var_ty) = locals
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                let (val, _) = self.generate_expr(expr, locals, fn_sigs, out)?;
                let ty_str = llvm_type(&var_ty);
                let align = llvm_align(&var_ty);
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align {}\n",
                    ty_str, val, ty_str, alloca_reg, align
                ));
                Ok(false)
            }
            Statement::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let (cond_val, cond_ty) = self.generate_expr(cond, locals, fn_sigs, out)?;
                let cond_bool = if cond_ty == Type::Satyam {
                    cond_val
                } else {
                    let b = self.new_reg();
                    out.push_str(&format!("  {} = icmp ne i64 {}, 0\n", b, cond_val));
                    b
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

                // Bloc Then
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

                // Bloc Else (si présent)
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

                let (cond_val, cond_ty) = self.generate_expr(cond, locals, fn_sigs, out)?;
                let cond_bool = if cond_ty == Type::Satyam {
                    cond_val
                } else {
                    let b = self.new_reg();
                    out.push_str(&format!("  {} = icmp ne i64 {}, 0\n", b, cond_val));
                    b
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
                        let (v, ty) = self.generate_expr(e, locals, fn_sigs, out)?;
                        if ty == Type::Purnanka {
                            let trunc_reg = self.new_reg();
                            out.push_str(&format!("  {} = trunc i64 {} to i32\n", trunc_reg, v));
                            trunc_reg
                        } else {
                            v
                        }
                    } else {
                        "0".to_string()
                    };
                    out.push_str(&format!("  ret i32 {}\n", ret_val));
                } else if let Some(e) = expr_opt {
                    let (v, _) = self.generate_expr(e, locals, fn_sigs, out)?;
                    let ty_str = llvm_type(ret_type);
                    out.push_str(&format!("  ret {} {}\n", ty_str, v));
                } else {
                    out.push_str("  ret void\n");
                }
                Ok(true)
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
                let ty_str = llvm_type(var_ty);
                let align = llvm_align(var_ty);
                let load_reg = self.new_reg();
                out.push_str(&format!(
                    "  {} = load {}, {}* {}, align {}\n",
                    load_reg, ty_str, ty_str, alloca_reg, align
                ));
                Ok((load_reg, var_ty.clone()))
            }
            Expr::Unary { op, expr } => {
                let (val, ty) = self.generate_expr(expr, locals, fn_sigs, out)?;
                let res_reg = self.new_reg();
                match op {
                    UnOp::Neg => match ty {
                        Type::Purnanka => {
                            out.push_str(&format!("  {} = sub i64 0, {}\n", res_reg, val));
                            Ok((res_reg, Type::Purnanka))
                        }
                        Type::Dashamsha => {
                            out.push_str(&format!("  {} = fsub double -0.0, {}\n", res_reg, val));
                            Ok((res_reg, Type::Dashamsha))
                        }
                        _ => Err("Négation unaire impossible sur ce type".to_string()),
                    },
                }
            }
            Expr::Binary { op, left, right } => {
                let (l_val, l_ty) = self.generate_expr(left, locals, fn_sigs, out)?;
                let (r_val, r_ty) = self.generate_expr(right, locals, fn_sigs, out)?;
                let res_reg = self.new_reg();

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
                    // Opérations entières (i64)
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
                    // Appel spécial à printf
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
                            Type::Purnanka => {
                                arg_parts.push(format!("i64 {}", val));
                            }
                            Type::Satyam => {
                                let ext_reg = self.new_reg();
                                out.push_str(&format!("  {} = zext i1 {} to i32\n", ext_reg, val));
                                arg_parts.push(format!("i32 {}", ext_reg));
                            }
                            Type::Vakya => {
                                arg_parts.push(format!("i8* {}", val));
                            }
                            Type::Shunyam => {}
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
                    Ok((zext_reg, Type::Purnanka))
                } else {
                    let sig = fn_sigs.get(func).cloned().ok_or_else(|| {
                        format!("Fonction non déclarée : '{}'", func)
                    })?;

                    let mut arg_parts = Vec::new();
                    for (arg_expr, expected_ty) in args.iter().zip(sig.params.iter()) {
                        let (val, _) = self.generate_expr(arg_expr, locals, fn_sigs, out)?;
                        let ty_str = llvm_type(expected_ty);
                        arg_parts.push(format!("{} {}", ty_str, val));
                    }

                    let fn_name = sanitize_symbol_name(func);
                    let ret_ty_str = llvm_type(&sig.return_type);

                    if sig.return_type == Type::Shunyam {
                        out.push_str(&format!(
                            "  call void @{}({})\n",
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok(("".to_string(), Type::Shunyam))
                    } else {
                        let call_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call {} @{}({})\n",
                            call_reg,
                            ret_ty_str,
                            fn_name,
                            arg_parts.join(", ")
                        ));
                        Ok((call_reg, sig.return_type.clone()))
                    }
                }
            }
        }
    }
}

fn llvm_type(ty: &Type) -> &'static str {
    match ty {
        Type::Purnanka => "i64",
        Type::Dashamsha => "double",
        Type::Satyam => "i1",
        Type::Vakya => "i8*",
        Type::Shunyam => "void",
    }
}

fn llvm_align(ty: &Type) -> usize {
    match ty {
        Type::Purnanka | Type::Dashamsha | Type::Vakya => 8,
        Type::Satyam => 1,
        Type::Shunyam => 1,
    }
}

fn format_llvm_float(val: f64) -> String {
    let mut s = val.to_string();
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s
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
