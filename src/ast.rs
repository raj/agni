use crate::diag::Span;
use crate::ty::{FloatKind, IntKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// Entier de largeur et de signe fixées (`i8`…`u64`) ;
    /// `पूर्णाङ्कः` / `purnanka` est `i64`.
    Int(IntKind),
    /// Flottant (`f32`, `f64`) ; `दशांशः` / `dashamsha` est `f64`.
    Float(FloatKind),
    Satyam, // सत्यम् / bool
    // `वाक्यम्` / `vakyam` n'est plus un type à part (étape 11) : alias de
    // `श्रेणी[u8]` — voir le parseur.
    Shunyam,        // शून्यम् / Void
    Custom(String), // Nom de structure (ex: "बिन्दु" / "bindu")
    /// Paramètre de type générique (`T` dans `karyam f<T>(x: T)`).
    /// Résolu avant monomorphisation ; absent après.
    TypeParam(String),
    /// Type générique appliqué (`Option<i64>`, `Box<T>`).
    /// Remplacé par `Type::Custom(nom_spécialisé)` à la monomorphisation.
    Generic {
        name: String,
        args: Vec<Type>,
    },
    Shreni(Box<Type>), // श्रेणी[T] ≡ T[>..] : tableau croissant (pile propre, étape 8)
    /// Tableau fixe `T[k]` : `k` éléments en ligne (étape 8).
    FixedArray(Box<Type>, u64),
    /// Tableau à capacité bornée `T[..k]` (P2 vague 9) : `k` éléments en
    /// ligne précédés d'une longueur `i64` en en-tête.
    BoundedArray(Box<Type>, u64),
    /// Tableau figé `T[]` (P2 vague 10) : dimensionné à la construction
    /// puis longueur fixe ; poignée `i64*` vers `[len][éléments…]`
    /// exactement dimensionné sur la pile de données (comme `श्रेणी`).
    FrozenArray(Box<Type>),
    /// Tableau à capacité runtime `T[..]` (P2 vague 12) : poignée `i64*`
    /// vers `[len][cap][cap × elem]` exactement dimensionné à la
    /// construction sur la pile de données ; adresse stable.
    DynBoundedArray(Box<Type>),
    /// Tableau à longueur varint `u8[varint]` (P2 vague 13) : poignée
    /// `i64*` vers `[en-tête LEB128 10 o][octets…]` ; élément `u8`
    /// uniquement en vague 1.
    VarintArray(Box<Type>),
    /// Tableau croissant-rétrécissant `T[>..<]` (P2 vague 14) : mêmes
    /// pile propre et représentation que `श्रेणी[T]`, mais seul type
    /// `<`-croissant autorisant `pop`/`clear`/`resize`.
    GrowShrinkArray(Box<Type>),
    /// File typée `नाडी[T]` (P2 vague 29) : poignée opaque `i8*` vers
    /// une file d'octets runtime générique (cf. `Type::Nadi` i64).
    Queue(Box<Type>),
    /// Référence `T&` / `const T&` (étape 9) : pointeur vers le stockage du
    /// type désigné (`pointee`), accès transparent, racine = variable hôte.
    Ref {
        pointee: Box<Type>,
        is_const: bool,
        /// Référence optionnelle `T?` (P2 vague 2) : la valeur peut être
        /// l'adresse 0 (`null`), inutilisable sans rétrécissement.
        optional: bool,
    },
    /// Type fonction `vidhi[T1, T2] -> R` (P2 vague 6) : pointeur de
    /// fonction capturé sans fermeture, passé aux appels indirects.
    Vidhi {
        params: Vec<Type>,
        ret: Box<Type>,
    },
    /// Tranche `T[:]` (étape 10) : vue `(adresse, longueur)` sur un tableau,
    /// sans possession — les règles de racine de l'étape 9 s'appliquent.
    Slice(Box<Type>),
    Nadi, // नाडी / nadi : canal (CSP) d'entiers पूर्णाङ्कः
    /// Poignée de tâche `असमकालिक` : `Pratijna(T)` rend `T` à l'attente
    /// (`pratikshasva`) ; `pratijna` nu ≡ `Pratijna(purnanka)` (rétro-compatible).
    Pratijna(Box<Type>),
    /// Agrégat de plusieurs valeurs de retour (`-> T1, T2`). Interne : il
    /// n'apparaît que comme type de retour d'une fonction, jamais comme type
    /// de variable, de paramètre ou de champ.
    Tuple(Vec<Type>),
    /// Référence relative à un pool (P3) : offset (`bits` bits) depuis la
    /// base de la variable `pool`, ex. `purnanka&<u32 in pool>`.
    RelRef {
        pointee: Box<Type>,
        bits: u32,
        signed: bool,
        pool: String,
        is_const: bool,
    },
    /// Type d'index (P3) : entier `base` prouvé dans les bornes du conteneur
    /// nommé `container` (variable en portée, ex. `u32 in a`).
    Index {
        container: String,
        base: Box<Type>,
    },
}

/// Origine d'une déclaration (P2 vague 5, visibilité) : privée au fichier
/// (`गुप्त`) ou publique (défaut), et fichier déclarant (identifiant
/// interné + 1 ; 0 = inconnu — ASTs synthétiques, jamais refusés).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Origin {
    pub private: bool,
    pub file: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructField {
    pub name: String,
    pub ty: Type,
    pub origin: Origin,
    /// Valeur par défaut (`champ: Type = expr`, P2 vague 3) : évaluée au
    /// site d'instanciation quand le champ est omis.
    pub default: Option<Box<Expr>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    pub name: String,
    /// Alignement déclaré `align(N)` (P3 ; 0 = naturel).
    pub align: u64,
    /// Marqueur `root` (P3) : chaque champ croissant a sa pile propre.
    pub root: bool,
    pub type_params: Vec<String>,
    pub fields: Vec<StructField>,
    /// Espace de noms de la déclaration (`None` = espace global).
    pub namespace: Option<String>,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub payload_ty: Option<Type>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDef {
    pub name: String,
    pub type_params: Vec<String>,
    pub variants: Vec<EnumVariant>,
    pub namespace: Option<String>,
    pub origin: Origin,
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
    pub namespace: Option<String>,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    pub struct_name: String,
    pub type_params: Vec<String>,
    pub trait_name: Option<String>,
    pub methods: Vec<Function>,
    pub namespace: Option<String>,
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Int(IntKind::I64) => write!(f, "पूर्णाङ्कः (purnanka / entier)"),
            Type::Int(IntKind::Varint) => write!(f, "varint (entier LEB128 non signé)"),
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
            Type::Shunyam => write!(f, "शून्यम् (shunyam / vide)"),
            Type::Custom(name) | Type::TypeParam(name) => write!(f, "{}", name),
            Type::Generic { name, args } => write!(
                f,
                "{}<{}>",
                name,
                args.iter()
                    .map(|t| t.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Type::Shreni(elem) => write!(f, "श्रेणी[{}]", elem),
            Type::FixedArray(elem, k) => write!(f, "{}[{}]", elem, k),
            Type::BoundedArray(elem, k) => write!(f, "{}[..{}]", elem, k),
            Type::FrozenArray(elem) => write!(f, "{}[]", elem),
            Type::DynBoundedArray(elem) => write!(f, "{}[..]", elem),
            Type::VarintArray(elem) => write!(f, "{}[varint]", elem),
            Type::GrowShrinkArray(elem) => write!(f, "{}[>..<]", elem),
            Type::Queue(elem) => write!(f, "नाडी[{}]", elem),
            Type::Ref {
                pointee,
                is_const,
                optional,
            } => {
                if *is_const {
                    write!(f, "const {}", pointee)?;
                } else {
                    write!(f, "{}", pointee)?;
                }
                if *optional {
                    write!(f, "?")
                } else {
                    write!(f, "&")
                }
            }
            Type::Vidhi { params, ret } => write!(
                f,
                "vidhi[{}] -> {}",
                params
                    .iter()
                    .map(|t| t.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                ret
            ),
            Type::Slice(elem) => write!(f, "{}[:]", elem),
            Type::Nadi => write!(f, "नाडी (nadi / canal)"),
            Type::Pratijna(elem) => {
                if **elem == Type::Int(crate::ty::IntKind::I64) {
                    write!(f, "प्रतिज्ञा (pratijna / tâche)")
                } else {
                    write!(f, "प्रतिज्ञा<{}>", elem)
                }
            }
            Type::RelRef {
                pointee,
                bits,
                signed,
                pool,
                is_const,
            } => write!(
                f,
                "{}{}&<{}{} in {}>",
                if *is_const { "const " } else { "" },
                pointee,
                if *signed { "i" } else { "u" },
                bits,
                pool
            ),
            Type::Index { container, base } => write!(f, "{} in {}", base, container),
            Type::Tuple(types) => {
                write!(
                    f,
                    "({})",
                    types
                        .iter()
                        .map(|t| t.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,    // -
    BitNot, // ~ (NON bit à bit, complément à un)
    Not,    // ! (NON logique)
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
    RefEq,  // .== (identité de références)
    RefNe,  // .!=
}

/// Nature d'une expression. Voir [`Expr`], qui l'accompagne de sa position.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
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
    /// Littéral `null` / `रिक्तम्` (P2 vague 2) : référence optionnelle
    /// nulle, sans type propre (typé par le contexte attendu).
    Null,
    Variable(String),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    /// `const yadi (cond) { … } anyatha { … }` (P2 vague 4) : condition
    /// constante à la compilation ; la branche non retenue n'est ni
    /// typée ni générée.
    ConstIf {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Option<Box<Expr>>,
    },
    /// `&emplacement` (étape 9) : référence vers le stockage de l'expression
    /// (variable, champ ou élément — jamais une valeur temporaire).
    RefOf(Box<Expr>),
    Idam,
    StructInit {
        name: String,
        type_args: Vec<Type>,
        fields: Vec<(String, Expr)>,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    MethodCall {
        object: Box<Expr>,
        method: String,
        type_args: Vec<Type>,
        args: Vec<Expr>,
    },
    ArrayLit(Vec<Expr>),
    /// `[val; count]` (P2 vague 2) : `val` évalué une fois, copié `count` fois.
    RepeatLit {
        value: Box<Expr>,
        count: Box<Expr>,
    },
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
        type_args: Vec<Type>,
        args: Vec<Expr>,
    },
    /// Lambda `(params) => corps` (P2 vague 6) : sans capture, soulevée
    /// en fonction synthétique par la monomorphisation.
    Lambda {
        params: Vec<Param>,
        body: Box<Expr>,
    },
    /// Appel indirect `callee(args)` où le callee n'est pas un simple nom
    /// (expression de type `vidhi`, lambda immédiate…).
    CallValue {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    EnumVariant {
        enum_name: String,
        type_args: Vec<Type>,
        variant: String,
        payload: Option<Box<Expr>>,
    },
    Await(Box<Expr>),
    ChanRecv(Box<Expr>),
    /// Bloc `{ … }` en expression. Sa valeur est la dernière expression du
    /// bloc quand elle n'a pas de terminateur (`has_value`) ; sinon il n'en a
    /// pas. Les variables déclarées dedans lui sont locales.
    Block {
        stmts: Vec<Statement>,
        has_value: bool,
    },
    /// `यदि (cond) { … } अन्यथा { … }` en expression : la valeur de la branche
    /// prise. `अन्यथा यदि …` imbrique un `If` dans `else_branch`.
    If {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Option<Box<Expr>>,
    },
    /// `परीक्ष` en expression : la valeur du bras pris.
    Match {
        expr: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    /// Intervalle `a..b` / `a..=b`, bornes éventuellement omises (`..b`,
    /// `a..`, `..` — tranches, étape 10). Pas de type propre : accepté dans
    /// l'en-tête d'une boucle `प्रति`, un motif, ou un index de tranche.
    Range {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        inclusive: bool,
    },
    /// `प्रतिगच्छ a, b;` : les valeurs d'un retour multiple, réunies en un
    /// agrégat. Ce n'est pas une valeur de première classe : seuls
    /// `प्रतिगच्छ` et la déconstruction d'une déclaration l'acceptent.
    TupleLit(Vec<Expr>),
    /// `मात्रा(T)` / `sizeof(T)` : taille en octets du type `T`, constante de
    /// compilation. Résultat `पूर्णाङ्कः`.
    SizeOf {
        ty: Type,
    },
    /// `विस्थापनम्(T, champ)` / `offsetof(T, champ)` : décalage en octets du
    /// champ `champ` dans la structure `T`, constante de compilation.
    /// Résultat `पूर्णाङ्कः`.
    OffsetOf {
        ty: Type,
        field: String,
    },
}

/// Une expression : sa nature et la portion de source qui la produit.
#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Expr {
        Expr { kind, span }
    }

    pub fn kind(&self) -> &ExprKind {
        &self.kind
    }
}

/// Deux expressions sont égales par leur nature : la position ne compte pas.
impl PartialEq for Expr {
    fn eq(&self, other: &Expr) -> bool {
        self.kind == other.kind
    }
}

/// Une instruction : sa nature et la portion de source qui la produit.
#[derive(Debug, Clone)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

impl Statement {
    pub fn new(kind: StatementKind, span: Span) -> Statement {
        Statement { kind, span }
    }

    pub fn kind(&self) -> &StatementKind {
        &self.kind
    }
}

impl From<ExprKind> for Expr {
    /// Nature sans position : pour les tests et les nœuds fabriqués.
    fn from(kind: ExprKind) -> Expr {
        Expr::new(kind, Span::NONE)
    }
}

impl PartialEq<ExprKind> for Expr {
    fn eq(&self, other: &ExprKind) -> bool {
        self.kind == *other
    }
}

impl PartialEq<Expr> for ExprKind {
    fn eq(&self, other: &Expr) -> bool {
        *self == other.kind
    }
}

impl From<StatementKind> for Statement {
    /// Nature sans position : pour les tests et les nœuds fabriqués.
    fn from(kind: StatementKind) -> Statement {
        Statement::new(kind, Span::NONE)
    }
}

impl PartialEq<StatementKind> for Statement {
    fn eq(&self, other: &StatementKind) -> bool {
        self.kind == *other
    }
}

impl PartialEq<Statement> for StatementKind {
    fn eq(&self, other: &Statement) -> bool {
        *self == other.kind
    }
}

/// Deux instructions sont égales par leur nature : la position ne compte pas.
impl PartialEq for Statement {
    fn eq(&self, other: &Statement) -> bool {
        self.kind == other.kind
    }
}

/// Motif d'un bras de `परीक्ष`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    /// `_` / `अन्यथा` : toutes les valeurs restantes.
    Wildcard,
    /// Variante d'une जाति : `वर्णः::रक्त`, ou `रक्त` si le type est connu,
    /// avec liaison éventuelle du payload `(x)`.
    Variant {
        enum_name: Option<String>,
        type_args: Vec<Type>,
        variant: String,
        bind_var: Option<String>,
    },
    /// Entier littéral : `0`, `-1`.
    Int(i64),
    /// Intervalle d'entiers : `1..10` (exclusif) ou `1..=10` (inclusif).
    IntRange {
        start: i64,
        end: i64,
        inclusive: bool,
    },
    /// Alternatives : `1 | 2`, `रक्त | हरित`.
    Or(Vec<Pattern>),
    /// Motif par référence : `&motif` / `const &motif` (P2 vague 3) — une
    /// couche de déréférencement du scrutinee.
    Ref { inner: Box<Pattern>, is_const: bool },
    /// Déconstruction de structure : `Nom { champ: motif, … }`.
    Struct {
        name: String,
        type_args: Vec<Type>,
        fields: Vec<(String, Pattern)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    /// Corps du bras, en expression : presque toujours un bloc.
    pub body: Box<Expr>,
}

/// Nature d'une instruction. Voir [`Statement`], qui l'accompagne de sa position.
/// Source d'un `const prati` : noms de champs d'une `रूपम्` ou noms de
/// variantes d'une `जाति`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstForKind {
    Fields,
    Variants,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatementKind {
    /// `मान x = e;` (immuable) ou `परिवर्त्य x = e;` (réassignable).
    VarDecl {
        name: String,
        ty: Option<Type>,
        init: Expr,
        /// Vrai pour `परिवर्त्य` / `parivartya` : la variable peut être réaffectée.
        mutable: bool,
    },
    /// `मान a, b = f();` : déconstruction d'un retour multiple. `None` est le
    /// joker `_`, qui ignore la valeur correspondante.
    TupleDecl {
        names: Vec<Option<String>>,
        init: Expr,
        /// Vrai pour `परिवर्त्य` / `parivartya` : toutes les variables liées
        /// peuvent être réaffectées.
        mutable: bool,
    },
    Assign {
        name: String,
        expr: Expr,
    },
    /// `r .= &x` (étape 9) : réaffectation de la référence elle-même
    /// (par opposition à `r = v` qui écrit au travers : déréférencement).
    /// La cible est une place : variable (`r`), champ (`b.r`) ou élément
    /// (`tab[i]`) de type référence.
    RefAssign {
        place: Expr,
        expr: Expr,
    },
    /// `x op= e` (par exemple `x += 1`) : lecture-modification-écriture sur une
    /// variable. `x++` / `x--` en sont des cas particuliers (`op = +` / `-`, `e = 1`).
    AssignOp {
        name: String,
        op: BinOp,
        expr: Expr,
    },
    FieldAssign {
        object: Expr,
        field: String,
        expr: Expr,
    },
    /// `p.f op= e`
    FieldAssignOp {
        object: Expr,
        field: String,
        op: BinOp,
        expr: Expr,
    },
    IndexAssign {
        array: Expr,
        index: Expr,
        expr: Expr,
    },
    /// `a[i] op= e`
    IndexAssignOp {
        array: Expr,
        index: Expr,
        op: BinOp,
        expr: Expr,
    },
    Scope(Vec<Statement>),
    /// `प्रति i अनु <itérable> { … }` : la variable de boucle est immuable et
    /// limitée au corps. L'itérable est un intervalle, un entier (0..n) ou une
    /// श्रेणी (parcours par valeur).
    For {
        var: String,
        iter: Expr,
        body: Vec<Statement>,
    },
    Async {
        task_var: Option<String>,
        /// Type du résultat rendu par la tâche (`प्रतिज्ञा<T>` annoté, sinon
        /// `purnanka`) : source unique pour typeur, monomorphisation, codegen.
        result_ty: Type,
        body: Vec<Statement>,
    },
    ChanSend {
        channel: Expr,
        expr: Expr,
    },
    /// `रक्षा (guard) (cond) anyatha { else_body }` (P2 vague 3) : si la
    /// condition est fausse, le bloc `else` s'exécute — il doit se terminer
    /// par une sortie abrupte (return/break/continue), vérifié au typage ;
    /// la condition vraie raffine la suite (rétrécissement `T?`).
    Guard {
        cond: Expr,
        else_body: Vec<Statement>,
    },
    /// `const prati nom anu fields(T) { … }` (P2 vague 4) : boucle déroulée
    /// à la compilation sur les noms de champs (`fields`) ou de variantes
    /// (`variants`) du type source ; expansée par la monomorphisation.
    ConstFor {
        var: String,
        kind: ConstForKind,
        source_ty: Type,
        body: Vec<Statement>,
    },
    /// `स्थगितम् { … }` / `defer { … }` (P2 vague 4) : le corps enregistré
    /// s'exécute à toute sortie de la portée lexicale englobante (fin
    /// normale, `त्यज`, `पुनः`, `प्रतिगच्छ`), en LIFO par portée.
    Defer {
        body: Vec<Statement>,
    },
    While {
        cond: Expr,
        body: Vec<Statement>,
    },
    Return(Option<Expr>),
    /// Retour longue distance `प्रतिगच्छ expr from fn ;` (P3) : propage
    /// directement `expr` vers le cadre de la fonction englobante `target`.
    ReturnFrom {
        expr: Option<Expr>,
        target: String,
    },
    // Contrôle de boucle 'यावत्' (while) — valides uniquement à l'intérieur
    // d'une boucle (garanti par le parser via loop_depth).
    Break,    // त्यज / tyaj / break
    Continue, // पुनः / punah / continue
    /// `निश्चयम्` / `assert(cond)` : abandonne l'exécution (avec la position
    /// source) si `cond` est faux. La condition doit être évaluable en vérité.
    Assert {
        cond: Expr,
        line: usize,
        col: usize,
    },
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    /// Span du nom du paramètre dans le source (P3, LSP : définition/rename).
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    /// Marqueur `recursive` (P3) : la fonction promet de ne pas conserver de
    /// conteneur croissant local vivant à travers ses appels récursifs.
    pub recursive: bool,
    /// Marqueur `export` (P3) : fonction exposée en ABI C (`--shared`).
    pub exported: bool,
    /// Marqueur `checkfree` (P3) : erreur si un bounds-check subsiste.
    pub checkfree: bool,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub return_type: Type,
    pub body: Vec<Statement>,
    pub namespace: Option<String>,
    pub origin: Origin,
}

/// Déclaration de fonction externe (FFI vague 1, `docs/PLAN_P2A.md` III) :
/// signature sans corps, liée à l'édition de liens. Le nom est le symbole C
/// (latin, non qualifié) ; `lib` vaut la chaîne du bloc
/// `extern "lib" { … }` (`-l<lib>`), ou `None` pour un `extern fn` isolé
/// (libc / libm, déjà liées).
#[derive(Debug, Clone, PartialEq)]
pub struct ExternDef {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Type,
    pub lib: Option<String>,
    pub namespace: Option<String>,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Espace de noms du fichier courant (`None` = espace global).
    pub namespace: Option<String>,
    pub structs: Vec<StructDef>,
    pub enums: Vec<EnumDef>,
    pub traits: Vec<TraitDef>,
    pub impls: Vec<ImplBlock>,
    pub functions: Vec<Function>,
    /// Déclarations externes `बाह्यम्` / `extern fn` (FFI vague 1).
    pub extern_fns: Vec<ExternDef>,
    /// Variables globales par thread (`global …`, P2 vague 7).
    pub globals: Vec<GlobalDef>,
    /// Constantes globales `नित्यम्` / `const` : nom, type et valeur
    /// (expression constante, évaluée à la compilation).
    pub consts: Vec<ConstDef>,
    /// Alias de types `प्रकार` / `type` : nom → type visé.
    pub type_aliases: Vec<TypeAlias>,
}

/// Variable globale par thread (`global mana|parivartya …`, P2 vague 7).
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalDef {
    pub name: String,
    /// Span du nom dans le source (LSP inter-fichiers, P3).
    pub span: Span,
    /// Type, déduit par le typeur quand non annoté à la déclaration.
    pub ty: Option<Type>,
    pub init: Expr,
    pub mutable: bool,
    pub namespace: Option<String>,
    pub origin: Origin,
}

/// Constante globale `नित्यम्` / `const`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDef {
    pub name: String,
    pub origin: Origin,
    /// Span du nom déclaré (navigation LSP inter-fichiers).
    pub span: crate::diag::Span,
    /// Type, déduit par le typeur quand non annoté à la déclaration.
    pub ty: Option<Type>,
    pub value: Expr,
    pub namespace: Option<String>,
}

/// Alias de type `प्रकार Nom = T;` / `type Nom = T;`.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeAlias {
    pub name: String,
    pub ty: Type,
    pub namespace: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_ref_prints_pointee_exactly_once() {
        let pt = || Box::new(Type::Custom("Pt".to_string()));
        assert_eq!(
            Type::Ref {
                pointee: pt(),
                is_const: true,
                optional: false
            }
            .to_string(),
            "const Pt&"
        );
        assert_eq!(
            Type::Ref {
                pointee: pt(),
                is_const: false,
                optional: false
            }
            .to_string(),
            "Pt&"
        );
        assert_eq!(
            Type::Ref {
                pointee: pt(),
                is_const: true,
                optional: true
            }
            .to_string(),
            "const Pt?"
        );
        assert_eq!(
            Type::Ref {
                pointee: pt(),
                is_const: false,
                optional: true
            }
            .to_string(),
            "Pt?"
        );
    }
}
