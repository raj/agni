use crate::ty::{FloatKind, IntKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// Entier de largeur et de signe fixées (`i8`…`u64`) ;
    /// `पूर्णाङ्कः` / `purnanka` est `i64`.
    Int(IntKind),
    /// Flottant (`f32`, `f64`) ; `दशांशः` / `dashamsha` est `f64`.
    Float(FloatKind),
    Satyam,            // सत्यम् / bool
    Vakya,             // वाक्यम् / String (i8*)
    Shunyam,           // शून्यम् / Void
    Custom(String),    // Nom de structure (ex: "बिन्दु" / "bindu")
    Shreni(Box<Type>), // श्रेणी / Tableau sur Data Stack
    Nadi,              // नाडी / nadi : canal (CSP) d'entiers पूर्णाङ्कः
    Pratijna,          // प्रतिज्ञा / pratijna : poignée de tâche असमकालिक (await → पूर्णाङ्कः)
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructField {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<StructField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub payload_ty: Option<Type>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<EnumVariant>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MethodSignature {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Type,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraitDef {
    pub name: String,
    pub methods: Vec<MethodSignature>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    pub struct_name: String,
    pub trait_name: Option<String>,
    pub methods: Vec<Function>,
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Int(IntKind::I64) => write!(f, "पूर्णाङ्कः (purnanka / entier)"),
            Type::Int(k) => write!(
                f,
                "{} (entier {} bits, {})",
                k.name(),
                k.bits(),
                if k.is_signed() {
                    "signé"
                } else {
                    "non signé"
                }
            ),
            Type::Float(FloatKind::F64) => write!(f, "दशांशः (dashamsha / flottant f64)"),
            Type::Float(FloatKind::F32) => write!(f, "f32 (flottant 32 bits)"),
            Type::Satyam => write!(f, "सत्यम् (satyam / booléen)"),
            Type::Vakya => write!(f, "वाक्यम् (vakyam / chaîne)"),
            Type::Shunyam => write!(f, "शून्यम् (shunyam / vide)"),
            Type::Custom(name) => write!(f, "{}", name),
            Type::Shreni(elem) => write!(f, "श्रेणी[{}]", elem),
            Type::Nadi => write!(f, "नाडी (nadi / canal)"),
            Type::Pratijna => write!(f, "प्रतिज्ञा (pratijna / tâche)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,    // -
    BitNot, // ~ (NON bit à bit, complément à un)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Or,
    And,
    BitAnd, // &
    BitOr,  // |
    BitXor, // ^
    Shl,    // <<
    Shr,    // >>
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(i64),
    /// Littéral entier au-dessus de `i64::MAX` (jusqu'à `u64::MAX`) : constante `u64`.
    BigInt(u64),
    /// Littéral flottant : valeur, et texte du source (chiffres en ASCII, sans
    /// signe). Le texte sert à émettre la constante directement en `f32`, sans
    /// double arrondi.
    FloatLit {
        value: f64,
        text: Box<str>,
    },
    /// Conversion explicite `expr as Type` (vérifiée en mode debug) ou
    /// `expr as! Type` (jamais vérifiée).
    Cast {
        expr: Box<Expr>,
        ty: Type,
        checked: bool,
    },
    StringLit(String),
    BoolLit(bool),
    Variable(String),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Idam,
    StructInit {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    MethodCall {
        object: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    ArrayLit(Vec<Expr>),
    IndexAccess {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        func: String,
        args: Vec<Expr>,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
        payload: Option<Box<Expr>>,
    },
    Await(Box<Expr>),
    ChanRecv(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub enum_name: Option<String>,
    pub variant: String,
    pub bind_var: Option<String>,
    pub is_wildcard: bool,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    /// `मान x = e;` (immuable) ou `परिवर्त्य x = e;` (réassignable).
    VarDecl {
        name: String,
        ty: Option<Type>,
        init: Expr,
        /// Vrai pour `परिवर्त्य` / `parivartya` : la variable peut être réaffectée.
        mutable: bool,
    },
    Assign {
        name: String,
        expr: Expr,
    },
    FieldAssign {
        object: Expr,
        field: String,
        expr: Expr,
    },
    IndexAssign {
        array: Expr,
        index: Expr,
        expr: Expr,
    },
    Scope(Vec<Statement>),
    Match {
        expr: Expr,
        arms: Vec<MatchArm>,
    },
    Async {
        task_var: Option<String>,
        body: Vec<Statement>,
    },
    ChanSend {
        channel: Expr,
        expr: Expr,
    },
    If {
        cond: Expr,
        then_branch: Vec<Statement>,
        else_branch: Option<Vec<Statement>>,
    },
    While {
        cond: Expr,
        body: Vec<Statement>,
    },
    Return(Option<Expr>),
    // Contrôle de boucle 'यावत्' (while) — valides uniquement à l'intérieur
    // d'une boucle (garanti par le parser via loop_depth).
    Break,    // त्यज / tyaj / break
    Continue, // पुनः / punah / continue
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Type,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub structs: Vec<StructDef>,
    pub enums: Vec<EnumDef>,
    pub traits: Vec<TraitDef>,
    pub impls: Vec<ImplBlock>,
    pub functions: Vec<Function>,
}
