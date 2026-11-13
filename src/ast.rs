#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Purnanka,  // पूर्णाङ्कः / i64
    Dashamsha, // दशांशः / f64 (double)
    Satyam,    // सत्यम् / bool
    Vakya,     // वाक्यम् / String (i8*)
    Shunyam,   // शून्यम् / Void
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Purnanka => write!(f, "पूर्णाङ्कः (purnanka / entier)"),
            Type::Dashamsha => write!(f, "दशांशः (dashamsha / flottant f64)"),
            Type::Satyam => write!(f, "सत्यम् (satyam / booléen)"),
            Type::Vakya => write!(f, "वाक्यम् (vakyam / chaîne)"),
            Type::Shunyam => write!(f, "शून्यम् (shunyam / vide)"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnOp {
    Neg, // -
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(i64),
    Float(f64),
    StringLit(String),
    BoolLit(bool),
    Variable(String),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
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
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    VarDecl {
        name: String,
        ty: Option<Type>,
        init: Expr,
    },
    Assign {
        name: String,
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
    pub functions: Vec<Function>,
}
