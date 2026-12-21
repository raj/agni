use crate::ast::*;
use crate::diag::{Diag, Err, Span, set_current};
use crate::token::{Token, TokenKind};
use crate::ty::{FloatKind, IntKind};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn token_to_name(tok: &Token) -> Option<String> {
    match &tok.kind {
        TokenKind::Ident(s) => Some(s.clone()),
        TokenKind::Shunyam => Some("शून्यम्".to_string()),
        TokenKind::Satyam => Some("सत्यम्".to_string()),
        TokenKind::Mithya => Some("मिथ्या".to_string()),
        TokenKind::Kshetram => Some("क्षेत्र".to_string()),
        _ => None,
    }
}

/// Nature d'une expression, pour les messages d'erreur (jamais son dump
/// interne : `Span { file: 0, … }` ne dit rien à l'utilisateur).
fn describe_expr(kind: &ExprKind) -> &'static str {
    match kind {
        ExprKind::Number(_) | ExprKind::BigInt(_) => "un littéral entier",
        ExprKind::FloatLit { .. } => "un littéral flottant",
        ExprKind::StringLit(_) => "un littéral de chaîne",
        ExprKind::BoolLit(_) => "un littéral booléen",
        ExprKind::Null => "la littérale null",
        ExprKind::Idam => "इदम् (idam)",
        ExprKind::Unary { .. } => "une opération unaire",
        ExprKind::Binary { .. } => "une opération binaire",
        ExprKind::Cast { .. } => "une conversion `as`",
        ExprKind::RefOf(_) => "une prise de référence `&…`",
        ExprKind::Call { .. } | ExprKind::CallValue { .. } => "un appel de fonction",
        ExprKind::MethodCall { .. } => "un appel de méthode",
        ExprKind::StructInit { .. } | ExprKind::EnumVariant { .. } => {
            "une construction de structure ou de variante"
        }
        ExprKind::ArrayLit(_) | ExprKind::RepeatLit { .. } | ExprKind::TupleLit(_) => {
            "un littéral de tableau ou de n-uplet"
        }
        ExprKind::Block { .. } => "un bloc",
        ExprKind::If { .. } | ExprKind::ConstIf { .. } => "un conditionnel",
        ExprKind::Match { .. } => "un filtrage परीक्ष",
        ExprKind::Range { .. } => "un intervalle",
        ExprKind::Lambda { .. } => "une lambda",
        ExprKind::Await(_) => "une attente de tâche",
        ExprKind::ChanRecv(_) => "une réception sur canal",
        ExprKind::SizeOf { .. } | ExprKind::OffsetOf { .. } => "une constante de layout",
        ExprKind::Variable(_) | ExprKind::FieldAccess { .. } | ExprKind::IndexAccess { .. } => {
            "une variable, un champ ou un élément"
        }
    }
}

/// Erreur « cible d'assignation invalide » : nature de la cible en clair et
/// annotation sur la cible elle-même (pas sur le terminateur qui la suit).
fn invalid_assign_target(target: &Expr, what: &str) -> Diag {
    let mut diag = diag_at(
        target.span,
        format!(
            "Cible d'{what} invalide : {} — une variable, un champ ou un élément de tableau est attendu",
            describe_expr(&target.kind)
        ),
    );
    diag.labels[0].1 = "ne peut pas être affecté".to_string();
    diag
}

/// Erreur réduite à son message, annotée sur `span` et rien d'autre (la
/// portion « en cours » — souvent le terminateur qui suit — n'est pas
/// répétée comme annotation secondaire muette).
fn diag_at(span: Span, message: String) -> Diag {
    let mut diag = Diag::error(message);
    diag.labels = vec![(span, String::new())];
    diag
}

/// Erreur « élément inattendu au niveau supérieur » : le jeton est décrit
/// par son texte (`Display`), pas par sa forme interne.
fn unexpected_item(tok: &Token) -> Diag {
    format!(
        "Élément inattendu au niveau supérieur : {} à {}:{}",
        tok.kind, tok.line, tok.col
    )
    .into()
}

fn is_reserved_type_name(s: &str) -> bool {
    matches!(
        s,
        "purnanka"
            | "ankah"
            | "int"
            | "dashamsha"
            | "dashamshah"
            | "float"
            | "double"
            | "satyam"
            | "bool"
            | "boolean"
            | "vakyam"
            | "string"
            | "str"
            | "shunyam"
            | "void"
            | "pratijna"
            | "प्रतिज्ञा"
            | "task"
            | "shreni"
            | "const"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "varint"
            | "f32"
            | "f64"
    )
}

/// Répertoire de la bibliothèque standard (मूल / mūla) : variable
/// d'environnement `AGNI_STD_DIR`, sinon le dossier `std/` situé à côté de
/// l'exécutable `agnic` (distribution binaire : `<bin>/std`) ou dans son
/// parent (layout `target/<profil>/agnic` sur un dépôt), sinon le dossier
/// `std/` du dépôt figé au moment du build (développement).
pub fn std_dir() -> PathBuf {
    match std::env::var_os("AGNI_STD_DIR") {
        Some(dir) if !dir.is_empty() => return PathBuf::from(dir),
        _ => {}
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(found) = std_dir_from_exe_dir(exe.parent())
    {
        return found;
    }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/std"))
}

/// Cherche `std/` à côté d'un exécutable, puis dans son dossier parent.
/// Cœur pur (testable) de [`std_dir`].
fn std_dir_from_exe_dir(exe_dir: Option<&Path>) -> Option<PathBuf> {
    let exe_dir = exe_dir?;
    let beside = exe_dir.join("std");
    if beside.is_dir() {
        return Some(beside);
    }
    let parent = exe_dir.parent()?.join("std");
    if parent.is_dir() {
        return Some(parent);
    }
    let grandparent = exe_dir.parent()?.parent()?.join("std");
    if grandparent.is_dir() {
        return Some(grandparent);
    }
    None
}

/// Résolution d'un chemin d'आयात (import) :
/// - chemin absolu : tel quel ;
/// - préfixe `std/` : relatif au répertoire de la bibliothèque standard ;
/// - sinon : relatif au répertoire du fichier qui importe (`base_dir`).
///
/// Il n'y a PAS de repli sur le répertoire courant : la compilation ne dépend
/// pas de l'endroit d'où l'on lance `agni`. (Sans `base_dir`, cas des tests
/// unitaires qui parsent une chaîne, le chemin est pris tel quel.)
fn resolve_import_path(path_str: &str, base_dir: Option<&Path>) -> PathBuf {
    resolve_import_path_in(path_str, base_dir, &std_dir())
}

/// Candidats de résolution d'un import versionné `nom from "source@version"`
/// (P2 vague 28), par ordre de priorité : la version est validée
/// (`v?N(.N)*`) puis ignorée en résolution locale — le premier candidat est
/// le chemin du source (paquet `<source>/<nom>.ag`, ou fichier direct si
/// `.ag`), viennent ensuite les paquets installés dans le `.agni-packages`
/// du dossier importeur puis de ses ancêtres (un paquet installé importe
/// transitivement ses dépendances, qui sont ses frères dans le
/// `.agni-packages` du projet). Chemin d'installation construit par
/// [`crate::fetch::package_install_path`], seule source de vérité.
///
/// Source de vérité partagée par le parseur et le serveur LSP (graphe
/// d'imports) : toute divergence entre les deux ferait diagnostiquer par le
/// LSP un autre fichier que celui que compile `agnic`.
pub(crate) fn versioned_import_candidates_in(
    source: &str,
    nom: &str,
    base_dir: Option<&Path>,
    std_dir: &Path,
) -> Result<Vec<PathBuf>, String> {
    let Some((repo, version)) = source.rsplit_once('@') else {
        return std::result::Result::Err(format!(
            "import versionné invalide : '{source}' ne contient pas de '@version' (ex. \"repo@v1\")"
        ));
    };
    let version_digits = version.strip_prefix('v').unwrap_or(version);
    let valid = !version_digits.is_empty()
        && version_digits
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    if !valid {
        return std::result::Result::Err(format!(
            "version invalide '{version}' dans l'import versionné '{source}' : attendu v<chiffres>(.<chiffres>)* (ex. v1, 1.2.3)"
        ));
    }
    if repo.is_empty()
        || Path::new(repo).is_absolute()
        || repo.contains("..")
        || repo.contains('\\')
    {
        return std::result::Result::Err(format!(
            "import versionné invalide : source '{repo}' non autorisée dans '{source}'"
        ));
    }
    let mut candidates = Vec::new();
    if repo.ends_with(".ag") {
        candidates.push(resolve_import_path_in(repo, base_dir, std_dir));
    } else {
        candidates.push(resolve_import_path_in(
            &format!("{repo}/{nom}.ag"),
            base_dir,
            std_dir,
        ));
    }
    if let Some(base) = base_dir {
        for anc in base.ancestors() {
            let installed = crate::fetch::package_install_path(anc, repo, version);
            // Paquet répertoire : le module importé y est `<nom>.ag`.
            candidates.push(if repo.ends_with(".ag") {
                installed
            } else {
                installed.join(format!("{nom}.ag"))
            });
        }
    }
    Ok(candidates)
}

/// Résolution d'un import versionné `nom from "source@version"`
/// (P2 vague 28) : le premier candidat existant de
/// [`versioned_import_candidates_in`].
fn resolve_versioned_import(
    source: &str,
    nom: &str,
    base_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    resolve_versioned_import_in(source, nom, base_dir, &std_dir())
}

fn resolve_versioned_import_in(
    source: &str,
    nom: &str,
    base_dir: Option<&Path>,
    std_dir: &Path,
) -> Result<PathBuf, String> {
    let candidates = versioned_import_candidates_in(source, nom, base_dir, std_dir)?;
    // Premier candidat existant ; sinon le chemin du source (pour un
    // diagnostic qui désigne where le module était attendu).
    Ok(candidates
        .iter()
        .find(|p| p.exists())
        .cloned()
        .unwrap_or_else(|| candidates[0].clone()))
}

/// Résolution d'un chemin d'आयात (import) :
/// - chemin absolu : tel quel ;
/// - préfixe `std/` : relatif au répertoire de la bibliothèque standard ;
/// - sinon : relatif au répertoire du fichier qui importe (`base_dir`).
///
/// Il n'y a PAS de repli sur le répertoire courant : la compilation ne dépend
/// pas de l'endroit d'où l'on lance `agnic`. (Sans `base_dir`, cas des tests
/// unitaires qui parsent une chaîne, le chemin est pris tel quel.) Partagé
/// avec le serveur LSP, qui doit désigner les mêmes fichiers.
pub(crate) fn resolve_import_path_in(
    path_str: &str,
    base_dir: Option<&Path>,
    std_dir: &Path,
) -> PathBuf {
    let raw_path = Path::new(path_str);
    if raw_path.is_absolute() {
        return raw_path.to_path_buf();
    }
    if let Some(rest) = path_str.strip_prefix("std/") {
        return std_dir.join(rest);
    }
    match base_dir {
        Some(base) => base.join(raw_path),
        None => raw_path.to_path_buf(),
    }
}

/// Profondeur d'imbrication maximale acceptée par le parseur.
///
/// L'unité est le pas de descente du parseur : instruction, expression
/// parenthésée ou en argument, préfixe unaire, conversion `as`, opération
/// binaire enchaînée, suffixe `.f` / `[i]` / `(…)`, type, suffixe de type,
/// motif, import — soit, à une unité près, la profondeur de l'arbre
/// construit. Le compteur ne la sous-estime jamais : il borne aussi la
/// propre récursion du parseur, dont la pile doit l'être autant que celle
/// des passes suivantes.
///
/// Le parseur, le résolveur, le typeur, le codegen et les `Drop` dérivés de
/// l'AST descendent tous récursivement : sans borne, un source forgé
/// (200 000 parenthèses, ou autant de `+`) fait déborder la pile — un abort
/// du compilateur ou du serveur LSP, sans diagnostic — et le seuil dépend
/// de la pile du thread appelant. Un AST qui respecte cette limite est
/// borné pour toutes les passes suivantes, qui n'ont pas besoin de garde
/// propre. Seules deux récursions ne viennent pas de la syntaxe : celle de
/// `const_eval` (évaluations imbriquées, qui a sa propre borne) et le
/// calcul de layout des types, dont la profondeur est le nombre de types
/// d'une chaîne de champs — lui-même borné par la taille du source.
///
/// Marge mesurée : le corpus du dépôt n'excède pas 24 unités, et des
/// programmes de 4 096 niveaux compilent en debug comme en release sur le
/// thread à grande pile du pilote (512 Mio).
pub const MAX_NESTING_DEPTH: usize = 1024;

/// Alignement maximal déclarable `align(N)` (puissance de deux). Au-delà,
/// le bourrage du type fait exploser `opt` (tué par manque de mémoire) ou
/// faire planter `llc` : mesuré dès 65 536, pour quelques lignes de source.
/// 4 096 (une page) couvre les usages réels — ligne de cache, vecteurs,
/// pages — et compile en -O0 comme en -O2.
pub const MAX_DECLARED_ALIGN: u64 = 4096;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    base_dir: Option<PathBuf>,
    /// Textes d'imports déjà ouverts par l'appelant (LSP multi-documents) :
    /// chemin canonisé -> source, prioritaire sur le disque.
    overlays: Rc<HashMap<PathBuf, String>>,
    imported_files: Rc<RefCell<HashSet<PathBuf>>>,
    /// Fichiers en cours d'analyse (chaîne d'imports), partagé avec les
    /// sous-parseurs : détection des imports circulaires.
    import_stack: Rc<RefCell<HashSet<PathBuf>>>,
    /// Profondeur de boucles 'यावत्' (while) imbriquées en cours de parsing :
    /// 'त्यज' (tyaj / break) et 'पुनः' (punah / continue) ne sont valides
    /// qu'à l'intérieur d'une boucle. Remis à zéro dans les corps abaissés
    /// séparément (bras de परीक्ष, blocs असमकालिक).
    loop_depth: usize,
    /// Vrai quand l'instruction qu'on vient de lire était une expression sans
    /// terminateur en fin de bloc : la valeur du bloc.
    last_stmt_was_value: bool,
    /// Espace de noms du fichier courant (`None` = espace global), lu en tête
    /// de fichier depuis `namespace` / `नामस्थानम्`.
    current_namespace: Option<String>,
    /// Jeton synthétique dédoublé (ex. `>>` ou `>=` en fermeture d'arguments de
    /// type `<...>`), consommé avant `tokens[pos]`.
    pending_tok: Option<Token>,
    /// Profondeur d'imbrication en cours (voir [`MAX_NESTING_DEPTH`]).
    depth: usize,
    /// Mode fichier seul (`agnic parse`, plan selfhost) : un import y est
    /// une erreur dédiée au lieu d'être suivi et inliné. Sans ce mode, un
    /// parseur sans `base_dir` suivrait quand même les imports.
    follow_imports: bool,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self::build(
            tokens,
            None,
            Rc::new(HashMap::new()),
            Rc::new(RefCell::new(HashSet::new())),
            Rc::new(RefCell::new(HashSet::new())),
        )
    }

    /// Fournit des textes de fichiers importés (buffers ouverts du LSP).
    pub fn with_virtual_files(mut self, overlays: HashMap<PathBuf, String>) -> Self {
        self.overlays = Rc::new(overlays);
        self
    }

    pub fn with_base_dir(tokens: Vec<Token>, base_dir: PathBuf) -> Self {
        Self::build(
            tokens,
            Some(base_dir),
            Rc::new(HashMap::new()),
            Rc::new(RefCell::new(HashSet::new())),
            Rc::new(RefCell::new(HashSet::new())),
        )
    }

    /// Constructeur unique. Les jetons sont sanitisés : la chaîne du
    /// parseur suppose toujours un `Eof` final (un appelant de la
    /// bibliothèque peut passer un vecteur vide) — [`Parser::peek`] ne
    /// panique ainsi sur aucune entrée.
    fn build(
        mut tokens: Vec<Token>,
        base_dir: Option<PathBuf>,
        overlays: Rc<HashMap<PathBuf, String>>,
        imported_files: Rc<RefCell<HashSet<PathBuf>>>,
        import_stack: Rc<RefCell<HashSet<PathBuf>>>,
    ) -> Self {
        if !matches!(tokens.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
            // Position de l'éventuel dernier jeton, pour un diagnostic
            // cohérent ; `Span::NONE` sinon.
            let (line, col, span) = match tokens.last() {
                Some(t) => (t.line, t.col, t.span),
                None => (1, 1, Span::NONE),
            };
            tokens.push(Token {
                kind: TokenKind::Eof,
                line,
                col,
                span,
            });
        }
        Self {
            tokens,
            pos: 0,
            base_dir,
            overlays,
            imported_files,
            import_stack,
            loop_depth: 0,
            last_stmt_was_value: false,
            current_namespace: None,
            pending_tok: None,
            depth: 0,
            follow_imports: true,
        }
    }

    /// Mode fichier seul : les imports rendent une erreur dédiée au lieu
    /// d'être suivis (`agnic parse`, référence du parseur auto-hébergé).
    pub fn single_file(mut self) -> Self {
        self.follow_imports = false;
        self
    }

    /// Descend d'un niveau d'imbrication ; au-delà de [`MAX_NESTING_DEPTH`],
    /// erreur de syntaxe positionnée — jamais un débordement de pile.
    fn enter_depth(&mut self) -> Result<(), Diag> {
        self.depth += 1;
        if self.depth > MAX_NESTING_DEPTH {
            self.depth -= 1;
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur de syntaxe à {}:{} : imbrication trop profonde (plus de {} niveaux d'instructions, d'expressions, de types ou de motifs) — découpez l'expression ou la structure",
                tok.line, tok.col, MAX_NESTING_DEPTH
            ));
        }
        Ok(())
    }

    /// Exécute `f` en la faisant descendre d'un niveau d'imbrication, et
    /// restaure la profondeur à la sortie (erreur `?` comprise, y compris
    /// celle que le retour-arrière des lambdas et des arguments de type
    /// avalerait).
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Diag>) -> Result<T, Diag> {
        self.enter_depth()?;
        let depth_before = self.depth - 1;
        let result = f(self);
        self.depth = depth_before;
        result
    }

    /// Jeton courant. C'est aussi la portion de source « en cours » : une
    /// erreur levée juste après le signale.
    fn peek(&self) -> &Token {
        let tok = match &self.pending_tok {
            Some(t) => t,
            None => &self.tokens[self.pos.min(self.tokens.len() - 1)],
        };
        set_current(tok.span);
        tok
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn advance(&mut self) -> Token {
        if let Some(tok) = self.pending_tok.take() {
            set_current(tok.span);
            return tok;
        }
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        self.peek_kind() == kind
    }

    fn match_token(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, msg: &str) -> Result<Token, Diag> {
        let tok = self.peek().clone();
        if &tok.kind == kind {
            self.advance();
            Ok(tok)
        } else {
            Err(format!(
                "Erreur de syntaxe à {}:{} : attendu {}, trouvé {} ({})",
                tok.line, tok.col, kind, tok.kind, msg
            ))
        }
    }

    fn check_gt(&self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::Greater | TokenKind::Shr | TokenKind::GreaterEqual | TokenKind::ShrEqual
        )
    }

    /// Consomme une fermeture `>` d'arguments ou de paramètres de type, en
    /// dédoublant `>>` (`Shr`) et `>=` (`GreaterEqual`) sans modifier `tokens`.
    fn expect_gt(&mut self, msg: &str) -> Result<(), Diag> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Greater => {
                self.advance();
                Ok(())
            }
            TokenKind::Shr => {
                self.advance();
                self.pending_tok = Some(Token {
                    kind: TokenKind::Greater,
                    line: tok.line,
                    col: tok.col + 1,
                    // Le jeton dédoublé est le second caractère de `>>`,
                    // `>=` ou `>>=` : la position pointe sur lui seul.
                    span: Span {
                        start: tok.span.start + 1,
                        ..tok.span
                    },
                });
                Ok(())
            }
            TokenKind::GreaterEqual => {
                self.advance();
                self.pending_tok = Some(Token {
                    kind: TokenKind::Equal,
                    line: tok.line,
                    col: tok.col + 1,
                    // Le jeton dédoublé est le second caractère de `>>`,
                    // `>=` ou `>>=` : la position pointe sur lui seul.
                    span: Span {
                        start: tok.span.start + 1,
                        ..tok.span
                    },
                });
                Ok(())
            }
            TokenKind::ShrEqual => {
                self.advance();
                self.pending_tok = Some(Token {
                    kind: TokenKind::GreaterEqual,
                    line: tok.line,
                    col: tok.col + 1,
                    // Le jeton dédoublé est le second caractère de `>>`,
                    // `>=` ou `>>=` : la position pointe sur lui seul.
                    span: Span {
                        start: tok.span.start + 1,
                        ..tok.span
                    },
                });
                Ok(())
            }
            _ => Err(format!(
                "Erreur de syntaxe à {}:{} : attendu '>', trouvé {} ({})",
                tok.line, tok.col, tok.kind, msg
            )),
        }
    }

    /// Portée du jeton courant.
    fn peek_span(&self) -> Span {
        match &self.pending_tok {
            Some(t) => t.span,
            None => self.tokens.get(self.pos).map_or(Span::NONE, |t| t.span),
        }
    }

    /// Portée du dernier jeton consommé.
    fn prev_span(&self) -> Span {
        self.pos
            .checked_sub(1)
            .and_then(|i| self.tokens.get(i))
            .map_or(Span::NONE, |t| t.span)
    }

    /// Analyse un fichier (et ses imports) puis résout ses noms.
    pub fn parse_program(&mut self) -> Result<Program, Diag> {
        let mut program = self.parse_program_unresolved()?;
        // Les noms sont résolus (alias développés, espaces de noms qualifiés)
        // avant que le typeur ou le codegen ne voient le programme.
        crate::resolve::resolve_program(&mut program)?;
        Ok(program)
    }

    /// Analyse un fichier et ses imports, sans résoudre les noms. C'est la
    /// forme utilisée pour un fichier importé : résolu isolément, il ne
    /// connaîtrait pas les déclarations de l'importeura et `::nom` n'y
    /// trouverait pas sa cible. Tout le programme est résolu d'un seul bloc
    /// par [`Self::parse_program`].
    pub fn parse_program_unresolved(&mut self) -> Result<Program, Diag> {
        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut traits = Vec::new();
        let mut impls = Vec::new();
        let mut functions = Vec::new();
        let mut extern_fns = Vec::new();
        let mut globals = Vec::new();
        let mut consts = Vec::new();
        let mut type_aliases = Vec::new();

        // En-tête optionnelle : `namespace image;` / `नामस्थानम् image ;`
        if self.check(&TokenKind::Namespace) {
            self.advance(); // consume 'namespace' / 'नामस्थानम्'
            let ns_tok = self.advance();
            let ns = match ns_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom d'espace de noms attendu après 'नामस्थानम्' (namespace), trouvé {} à {}:{}",
                        other, ns_tok.line, ns_tok.col
                    ));
                }
            };
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après le nom de l'espace de noms",
            )?;
            self.current_namespace = Some(ns);
        }

        while !self.check(&TokenKind::Eof) {
            match self.peek_kind() {
                TokenKind::Rupam => {
                    structs.push(self.parse_struct()?);
                }
                TokenKind::Jati => {
                    enums.push(self.parse_enum()?);
                }
                TokenKind::Ayaata => {
                    self.parse_import(
                        &mut structs,
                        &mut enums,
                        &mut traits,
                        &mut impls,
                        &mut functions,
                        &mut extern_fns,
                        &mut globals,
                        &mut consts,
                        &mut type_aliases,
                    )?;
                }
                TokenKind::Dharma => {
                    traits.push(self.parse_trait()?);
                }
                TokenKind::Karyam => {
                    functions.push(self.parse_function()?);
                }
                TokenKind::Gupta | TokenKind::Prakata => {
                    // La visibilité précède la déclaration ; le jeton suivant
                    // décide de l'analyseur (chacun relit le préfixe).
                    let next_kind = self.tokens.get(self.pos + 1).map(|t| t.kind.clone());
                    let next_is_extern =
                        matches!(next_kind, Some(TokenKind::Bahyam)) || self.extern_latin_at(1);
                    match next_kind {
                        Some(TokenKind::Rupam) => structs.push(self.parse_struct()?),
                        Some(TokenKind::Jati) => enums.push(self.parse_enum()?),
                        Some(TokenKind::Dharma) => traits.push(self.parse_trait()?),
                        Some(TokenKind::Karyam) => functions.push(self.parse_function()?),
                        Some(TokenKind::Ident(s)) if Self::is_fn_marker(&s) => {
                            functions.push(self.parse_function()?);
                        }
                        Some(TokenKind::Ident(s)) if s == "casefn" => {
                            functions.push(self.parse_case_function()?);
                        }
                        Some(TokenKind::Ident(s)) if s == "root" => {
                            structs.push(self.parse_struct()?);
                        }
                        Some(TokenKind::Nityam) => consts.push(self.parse_const()?),
                        Some(TokenKind::Global) => globals.push(self.parse_global()?),
                        Some(TokenKind::Bahyam) | Some(TokenKind::Ident(_)) if next_is_extern => {
                            extern_fns.extend(self.parse_extern_decl_block()?);
                        }
                        other => {
                            // Le jeton fautif est celui qui suit le préfixe
                            // (encore en cours) : c'est lui qui est pointé.
                            let (next, found) = match other {
                                Some(kind) => {
                                    let tok = self.tokens[self.pos + 1].clone();
                                    (tok, kind.to_string())
                                }
                                // Fin de fichier juste après le préfixe.
                                None => (self.peek().clone(), "fin de fichier".to_string()),
                            };
                            return Err(diag_at(
                                next.span,
                                format!(
                                    "Erreur à {}:{} : un préfixe de visibilité ('गुप्त' / 'प्रकट') doit précéder une déclaration (fonction, structure, जाति, धर्म, constante, externe), trouvé {} après le préfixe",
                                    next.line, next.col, found
                                ),
                            ));
                        }
                    }
                }
                TokenKind::Bahyam => {
                    extern_fns.extend(self.parse_extern_decl_block()?);
                }
                TokenKind::Global => {
                    globals.push(self.parse_global()?);
                }
                TokenKind::Ident(s) if s == "extern" || s == "bahyam" => {
                    extern_fns.extend(self.parse_extern_decl_block()?);
                }
                TokenKind::Nityam => {
                    consts.push(self.parse_const()?);
                }
                TokenKind::Prakara => {
                    type_aliases.push(self.parse_type_alias()?);
                }
                TokenKind::Sadhayati => {
                    impls.push(self.parse_impl()?);
                }
                TokenKind::Ident(s) if s == "root" => {
                    structs.push(self.parse_struct()?);
                }
                TokenKind::Ident(s) if s == "casefn" => {
                    functions.push(self.parse_case_function()?);
                }
                TokenKind::Ident(s) if Self::is_fn_marker(s) => {
                    functions.push(self.parse_function()?);
                }
                TokenKind::Ident(_) => {
                    if self.looks_like_impl_after_ident() {
                        impls.push(self.parse_impl()?);
                    } else {
                        return Err(unexpected_item(self.peek()));
                    }
                }
                TokenKind::Semicolon => {
                    self.advance();
                }
                _ => return Err(unexpected_item(self.peek())),
            }
        }

        let program = Program {
            namespace: self.current_namespace.clone(),
            structs,
            enums,
            traits,
            impls,
            functions,
            extern_fns,
            globals,
            consts,
            type_aliases,
        };
        Ok(program)
    }

    /// Estampille d'origine d'une déclaration (P2 vague 5) : fichier du
    /// jeton courant (identifiant interné + 1 ; 0 resterait « inconnu »).
    fn origin_here(&self, private: bool) -> Origin {
        Origin {
            private,
            file: self.peek_span().file as u32 + 1,
        }
    }

    /// Préfixe de visibilité éventuel : `गुप्त` (privé) ou `प्रकट` (public
    /// explicite) ; rend `private`. Sans préfixe : public (défaut).
    fn parse_visibility_prefix(&mut self) -> bool {
        if self.match_token(&TokenKind::Gupta) {
            true
        } else {
            self.match_token(&TokenKind::Prakata);
            false
        }
    }

    /// `प्रकार Nom = T;` / `type Nom = T;` : alias de type.
    fn parse_type_alias(&mut self) -> Result<TypeAlias, Diag> {
        self.advance(); // consume 'प्रकार' / 'prakara' / 'type'
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom d'alias de type attendu après 'प्रकार' (prakara / type), trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };
        self.expect(
            &TokenKind::Equal,
            "attendu '=' après le nom de l'alias de type",
        )?;
        let ty = self.parse_type()?;
        self.expect(
            &TokenKind::Semicolon,
            "attendu ';' ou '॥' après l'alias de type",
        )?;
        Ok(TypeAlias {
            name,
            ty,
            namespace: self.current_namespace.clone(),
        })
    }

    /// `नित्यम्` / `const name = expr;` (optionnellement `name: type = expr;`).
    /// Le type est déduit par le typeur quand il n'est pas annoté.
    /// `global mana|parivartya nom [: Type] = expr;` (P2 vague 7) :
    /// variable globale par thread, initialisée une fois par thread.
    fn parse_global(&mut self) -> Result<GlobalDef, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        self.expect(
            &TokenKind::Global,
            "attendu 'वैश्विकम्' (global) pour une variable globale",
        )?;
        let mutable = if self.match_token(&TokenKind::Mana) {
            false
        } else if self.match_token(&TokenKind::Parivartya) {
            true
        } else {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur à {}:{} : attendu 'मान' (mana) ou 'परिवर्त्य' (parivartya) après 'global', trouvé {}",
                tok.line, tok.col, tok.kind
            ));
        };
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de variable globale attendu après 'global', trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };
        let ty = if self.match_token(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(
            &TokenKind::Equal,
            "attendu '=' après le nom de la globale (initialisation obligatoire)",
        )?;
        let init = self.parse_expr(0)?;
        self.expect(
            &TokenKind::Semicolon,
            "attendu ';' ou '॥' après la déclaration globale",
        )?;
        Ok(GlobalDef {
            name,
            span: name_tok.span,
            ty,
            init,
            mutable,
            namespace: self.current_namespace.clone(),
            origin,
        })
    }

    fn parse_const(&mut self) -> Result<ConstDef, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        self.advance(); // consume 'नित्यम्' / 'const'
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de constante attendu après 'नित्यम्' (nityam / const), trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };
        let mut ty = None;
        if self.match_token(&TokenKind::Colon) {
            ty = Some(self.parse_type()?);
        }
        self.expect(
            &TokenKind::Equal,
            "attendu '=' après le nom de la constante",
        )?;
        let value = self.parse_expr(0)?;
        self.expect(
            &TokenKind::Semicolon,
            "attendu ';' ou '॥' après la constante",
        )?;
        Ok(ConstDef {
            name,
            origin,
            span: name_tok.span,
            ty,
            value,
            namespace: self.current_namespace.clone(),
        })
    }

    fn parse_enum(&mut self) -> Result<EnumDef, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        self.advance(); // consume 'jati'
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            other => return Err(format!("Nom de जाति (enum) attendu, trouvé {}", other)),
        };
        let type_params = self.parse_optional_type_params()?;
        self.expect(&TokenKind::LBrace, "attendu '{' après le nom de जाति")?;
        let mut variants = Vec::new();
        if !self.check(&TokenKind::RBrace) {
            loop {
                let v_tok = self.advance();
                let v_name = match token_to_name(&v_tok) {
                    Some(n) => n,
                    None => {
                        return Err(format!(
                            "Nom de variante d'enum attendu, trouvé {}",
                            v_tok.kind
                        ));
                    }
                };
                let mut payload_ty = None;
                if self.match_token(&TokenKind::LParen) {
                    payload_ty = Some(self.parse_type()?);
                    self.expect(
                        &TokenKind::RParen,
                        "attendu ')' après le type de la variante",
                    )?;
                }
                variants.push(EnumVariant {
                    name: v_name,
                    payload_ty,
                });
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant la जाति")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(EnumDef {
            name,
            type_params,
            variants,
            namespace: self.current_namespace.clone(),
            origin,
        })
    }

    /// `आयात "fichier.ag" ;` : le fichier importé est analysé et TOUTES ses
    /// déclarations sont ajoutées à celles du fichier courant.
    #[allow(clippy::too_many_arguments)]
    /// Import : le fichier importé est analysé par un sous-parseur, dans la
    /// foulée — chaque maillon d'une chaîne d'imports descend d'un niveau.
    fn parse_import(
        &mut self,
        structs: &mut Vec<StructDef>,
        enums: &mut Vec<EnumDef>,
        traits: &mut Vec<TraitDef>,
        impls: &mut Vec<ImplBlock>,
        functions: &mut Vec<Function>,
        extern_fns: &mut Vec<ExternDef>,
        globals: &mut Vec<GlobalDef>,
        consts: &mut Vec<ConstDef>,
        type_aliases: &mut Vec<TypeAlias>,
    ) -> Result<(), Diag> {
        self.nested(|p| {
            p.parse_import_inner(
                structs,
                enums,
                traits,
                impls,
                functions,
                extern_fns,
                globals,
                consts,
                type_aliases,
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_import_inner(
        &mut self,
        structs: &mut Vec<StructDef>,
        enums: &mut Vec<EnumDef>,
        traits: &mut Vec<TraitDef>,
        impls: &mut Vec<ImplBlock>,
        functions: &mut Vec<Function>,
        extern_fns: &mut Vec<ExternDef>,
        globals: &mut Vec<GlobalDef>,
        consts: &mut Vec<ConstDef>,
        type_aliases: &mut Vec<TypeAlias>,
    ) -> Result<(), Diag> {
        self.advance(); // consume 'aayaata'
        // Mode fichier seul : ne pas suivre l'import (comparaison du
        // parseur par fichier, plan selfhost).
        if !self.follow_imports {
            let tok = self.peek().clone();
            return Err(format!(
                "import non suivi en mode fichier seul à {}:{}",
                tok.line, tok.col
            ));
        }
        // Forme versionnée : `aayaata <nom> from "<source>@<version>";`
        let versioned_name = match self.peek_kind().clone() {
            TokenKind::Ident(nom) => Some(nom),
            _ => None,
        };
        let (path_str, resolved_path) = if let Some(nom) = versioned_name {
            self.advance(); // le nom
            let from_tok = self.advance();
            match &from_tok.kind {
                TokenKind::Ident(s) if s == "from" => {}
                other => {
                    return Err(format!(
                        "attendu 'from' après le nom d'import versionné '{nom}', trouvé {}",
                        other
                    ));
                }
            }
            let path_tok = self.advance();
            let source = match path_tok.kind {
                TokenKind::StringLit(s) => s,
                other => {
                    return Err(format!(
                        "Source attendue sous forme de chaîne après 'from', trouvé {}",
                        other
                    ));
                }
            };
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après l'import versionné",
            )?;
            let resolved = resolve_versioned_import(&source, &nom, self.base_dir.as_deref())
                .map_err(|e| format!("{e} à {}:{}", path_tok.line, path_tok.col))?;
            (source, resolved)
        } else {
            let path_tok = self.advance();
            let path_str = match path_tok.kind {
                TokenKind::StringLit(s) => s,
                other => {
                    return Err(format!(
                        "Chemin de fichier attendu sous forme de chaîne après 'आयात', trouvé {}",
                        other
                    ));
                }
            };
            self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après आयात")?;
            let resolved = resolve_import_path(&path_str, self.base_dir.as_deref());
            (path_str, resolved)
        };

        let canonical = match std::fs::canonicalize(&resolved_path) {
            Ok(p) => p,
            Result::Err(_) => resolved_path.clone(),
        };

        // Détection d'import circulaire : le fichier est déjà en cours
        // d'analyse dans la chaîne. L'ensemble des fichiers en cours est
        // partagé avec les sous-parseurs (insertion/retrait, jamais de copie
        // de toute la pile à chaque niveau : une chaîne de N imports se
        // traite en O(N), plus en O(N²)).
        {
            let mut in_progress = self.import_stack.borrow_mut();
            if in_progress.contains(&canonical) {
                return Err(format!(
                    "Import circulaire détecté : le fichier '{}' ({:?}) est déjà en cours d'analyse",
                    path_str, canonical
                ));
            }
            in_progress.insert(canonical.clone());
        }
        // Déduplication : si le fichier a déjà été importé, ignorer sans erreur
        if self.imported_files.borrow().contains(&canonical) {
            self.import_stack.borrow_mut().remove(&canonical);
            return Ok(());
        }
        self.imported_files.borrow_mut().insert(canonical.clone());

        let imported = self.parse_imported_file(&path_str, &resolved_path, &canonical);
        self.import_stack.borrow_mut().remove(&canonical);
        let imported_prog = imported?;

        structs.extend(imported_prog.structs);
        enums.extend(imported_prog.enums);
        traits.extend(imported_prog.traits);
        impls.extend(imported_prog.impls);
        functions.extend(imported_prog.functions);
        extern_fns.extend(imported_prog.extern_fns);
        globals.extend(imported_prog.globals);
        consts.extend(imported_prog.consts);
        type_aliases.extend(imported_prog.type_aliases);

        Ok(())
    }

    /// Lit et analyse le fichier importé `resolved_path` — ou son texte en
    /// mémoire (buffer ouvert du LSP, indexé par chemin canonisé) ; `path_str`
    /// est le chemin tel qu'écrit dans l'import, pour les messages.
    fn parse_imported_file(
        &self,
        path_str: &str,
        resolved_path: &Path,
        canonical: &Path,
    ) -> Result<Program, Diag> {
        let code = match self.overlays.get(canonical) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(resolved_path) {
                Ok(text) => text,
                Result::Err(e) => {
                    return Err(format!(
                        "Impossible d'importer le module '{}' ({:?}): {}",
                        path_str, resolved_path, e
                    ));
                }
            },
        };
        self.parse_imported_source(path_str, resolved_path, code)
    }

    /// Analyse le texte d'un fichier importé, dans un sous-parseur qui
    /// partage les fichiers déjà vus, la chaîne en cours et la profondeur.
    fn parse_imported_source(
        &self,
        path_str: &str,
        resolved_path: &Path,
        code: String,
    ) -> Result<Program, Diag> {
        let mut lexer = crate::lexer::Lexer::named(path_str, &code);
        let tokens = lexer.tokenize()?;
        let mut sub_parser = Parser::build(
            tokens,
            resolved_path.parent().map(|p| p.to_path_buf()),
            Rc::clone(&self.overlays),
            Rc::clone(&self.imported_files),
            Rc::clone(&self.import_stack),
        );
        sub_parser.depth = self.depth;
        // Seulement analysé : les noms sont résolus plus tard, sur le
        // programme complet (imports compris).
        sub_parser.parse_program_unresolved()
    }

    fn parse_struct(&mut self) -> Result<StructDef, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        // Marqueur `root` (P3) : `root rupam Nom { … }`.
        let root = if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "root") {
            self.advance();
            true
        } else {
            false
        };
        self.expect(&TokenKind::Rupam, "attendu mot-clé 'रूपम्' ou 'rupam'")?;
        // Alignement déclaré optionnel : `rupam align(16)Nom { … }` (P3).
        let mut align: u64 = 0;
        if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "align")
            && matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                Some(TokenKind::LParen)
            )
        {
            self.advance();
            self.expect(&TokenKind::LParen, "attendu '(' après 'align'")?;
            let atok = self.advance();
            align = match atok.kind {
                TokenKind::IntLit(v) if v > 0 => v as u64,
                TokenKind::IntLitU64(v) if v > 0 => v,
                other => {
                    return Err(format!(
                        "Alignement invalide {} à {}:{} (entier strictement positif attendu)",
                        other, atok.line, atok.col
                    ));
                }
            };
            if align > MAX_DECLARED_ALIGN {
                return Err(format!(
                    "Erreur de syntaxe à {}:{} : l'alignement {} dépasse le maximum de {} octets",
                    atok.line, atok.col, align, MAX_DECLARED_ALIGN
                ));
            }
            if !align.is_power_of_two() {
                return Err(format!(
                    "Erreur à {}:{} : l'alignement {} doit être une puissance de deux",
                    atok.line, atok.col, align
                ));
            }
            self.expect(&TokenKind::RParen, "attendu ')' après l'alignement")?;
        }
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            TokenKind::Kshetram => "क्षेत्र".to_string(),
            other => {
                return Err(format!(
                    "Nom de structure attendu, trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };
        let type_params = self.parse_optional_type_params()?;

        self.expect(&TokenKind::LBrace, "attendu '{' après le nom de structure")?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let field_origin = Origin {
                private: self.parse_visibility_prefix(),
                file: origin.file,
            };
            let f_tok = self.advance();
            let f_name = match f_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de champ attendu, trouvé {} à {}:{}",
                        other, f_tok.line, f_tok.col
                    ));
                }
            };

            self.expect(&TokenKind::Colon, "attendu ':' après le nom de champ")?;
            let ty = self.parse_type()?;
            let default = if self.match_token(&TokenKind::Equal) {
                Some(Box::new(self.parse_expr(0)?))
            } else {
                None
            };
            fields.push(StructField {
                name: f_name,
                ty,
                origin: field_origin,
                default,
            });

            if !self.match_token(&TokenKind::Comma) {
                self.match_token(&TokenKind::Semicolon);
            }
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant la structure")?;
        self.match_token(&TokenKind::Semicolon);

        Ok(StructDef {
            name,
            root,
            align,
            type_params,
            fields,
            namespace: self.current_namespace.clone(),
            origin,
        })
    }

    fn parse_trait(&mut self) -> Result<TraitDef, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        self.expect(&TokenKind::Dharma, "attendu mot-clé 'धर्म' ou 'dharma'")?;
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            TokenKind::Kshetram => "क्षेत्र".to_string(),
            other => {
                return Err(format!(
                    "Nom de trait attendu, trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };

        self.expect(&TokenKind::LBrace, "attendu '{' après le nom du trait")?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            self.expect(
                &TokenKind::Karyam,
                "attendu 'कार्यम्' pour déclarer une méthode de trait",
            )?;
            let m_name_tok = self.advance();
            let m_name = match m_name_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de méthode attendu, trouvé {} à {}:{}",
                        other, m_name_tok.line, m_name_tok.col
                    ));
                }
            };

            self.expect(&TokenKind::LParen, "attendu '(' après le nom de méthode")?;
            let mut dummy_tp = Vec::new();
            let params = self.parse_params(false, &mut dummy_tp)?;
            self.expect(&TokenKind::RParen, "attendu ')' après les paramètres")?;

            let mut return_type = Type::Shunyam;
            if self.match_token(&TokenKind::Arrow) || self.match_token(&TokenKind::Colon) {
                return_type = self.parse_return_type()?;
            }

            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après la signature de la méthode",
            )?;

            methods.push(MethodSignature {
                name: m_name,
                params,
                return_type,
            });
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant le trait")?;
        self.match_token(&TokenKind::Semicolon);

        Ok(TraitDef {
            name,
            methods,
            namespace: self.current_namespace.clone(),
            origin,
        })
    }

    fn looks_like_impl_after_ident(&self) -> bool {
        let mut i = self.pos + 1;
        if i >= self.tokens.len() {
            return false;
        }
        if self.tokens[i].kind == TokenKind::Sadhayati {
            return true;
        }
        if self.tokens[i].kind != TokenKind::Less {
            return false;
        }
        let mut depth = 1usize;
        i += 1;
        while i < self.tokens.len() && depth > 0 {
            match self.tokens[i].kind {
                TokenKind::Less => depth += 1,
                TokenKind::Greater => depth -= 1,
                TokenKind::Shr => depth = depth.saturating_sub(2),
                TokenKind::Ident(_) | TokenKind::Comma => {}
                _ => return false,
            }
            i += 1;
        }
        depth == 0
            && self
                .tokens
                .get(i)
                .is_some_and(|t| t.kind == TokenKind::Sadhayati)
    }

    fn parse_impl(&mut self) -> Result<ImplBlock, Diag> {
        let (struct_name, type_params, trait_name) = if self.check(&TokenKind::Sadhayati) {
            self.advance(); // consume 'sadhayati'
            let s_tok = self.advance();
            let s_name = match s_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de structure attendu après sadhayati, trouvé {} à {}:{}",
                        other, s_tok.line, s_tok.col
                    ));
                }
            };
            let tp = self.parse_optional_type_params()?;
            let mut t_name = None;
            if let TokenKind::Ident(_) = self.peek_kind()
                && let TokenKind::Ident(n) = self.advance().kind
            {
                t_name = Some(n);
            }
            (s_name, tp, t_name)
        } else {
            // StructName[<T>] sadhayati [TraitName]
            let s_tok = self.advance();
            let s_name = match s_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de structure attendu, trouvé {} à {}:{}",
                        other, s_tok.line, s_tok.col
                    ));
                }
            };
            let tp = self.parse_optional_type_params()?;
            self.expect(&TokenKind::Sadhayati, "attendu 'साधयति' ou 'sadhayati'")?;
            let mut t_name = None;
            if let TokenKind::Ident(_) = self.peek_kind()
                && let TokenKind::Ident(n) = self.advance().kind
            {
                t_name = Some(n);
            }
            (s_name, tp, t_name)
        };

        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour le bloc d'implémentation",
        )?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            if self.extern_ahead() {
                let tok = self.peek().clone();
                return Err(format!(
                    "Erreur à {}:{} : une méthode externe 'बाह्यम्' (extern) n'est pas admise dans un bloc 'साधयति' (impl) ; déclarez-la au niveau supérieur",
                    tok.line, tok.col
                ));
            }
            methods.push(self.parse_function()?);
            self.match_token(&TokenKind::Semicolon);
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le bloc d'implémentation",
        )?;
        self.match_token(&TokenKind::Semicolon);

        Ok(ImplBlock {
            struct_name,
            type_params,
            trait_name,
            methods,
            namespace: self.current_namespace.clone(),
        })
    }

    fn parse_function(&mut self) -> Result<Function, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        // Marqueurs contextuels `recursive` / `export` (P3), dans tout ordre.
        let mut recursive = false;
        let mut exported = false;
        let mut checkfree = false;
        loop {
            match self.peek().kind.clone() {
                TokenKind::Ident(s) if Self::is_fn_marker(&s) => {
                    match s.as_str() {
                        "recursive" => recursive = true,
                        "export" => exported = true,
                        _ => checkfree = true,
                    }
                    self.advance();
                }
                _ => break,
            }
        }
        self.expect(&TokenKind::Karyam, "attendu mot-clé 'कार्यम्' ou 'karyam'")?;

        // Nom de la fonction (soit un identifiant, soit 'mukhyam' / 'मुख्यम्' qui correspond à main)
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Mukhyam => "main".to_string(),
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de fonction invalide {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };

        let mut type_params = self.parse_optional_type_params()?;

        self.expect(&TokenKind::LParen, "attendu '(' après le nom de fonction")?;
        let params = self.parse_params(true, &mut type_params)?;
        self.expect(&TokenKind::RParen, "attendu ')' après les paramètres")?;

        let mut return_type = Type::Shunyam;
        if self.match_token(&TokenKind::Arrow) || self.match_token(&TokenKind::Colon) {
            return_type = self.parse_return_type()?;
        }

        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour le corps de la fonction",
        )?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le corps de la fonction",
        )?;

        Ok(Function {
            name,
            recursive,
            exported,
            checkfree,
            type_params,
            params,
            return_type,
            body,
            namespace: self.current_namespace.clone(),
            origin,
        })
    }

    /// Fonction `case` (P3) : `casefn nom(p: T) -> R { Variante(x) => expr; … }`
    /// désucrée en fonction ordinaire dont le corps est
    /// `return pariksha(p) { … }` — l'exhaustivité suit celle du match.
    fn parse_case_function(&mut self) -> Result<Function, Diag> {
        let private = self.parse_visibility_prefix();
        let origin = self.origin_here(private);
        self.advance(); // consume 'casefn'
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Mukhyam => "main".to_string(),
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de fonction 'case' invalide {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };
        let mut type_params = self.parse_optional_type_params()?;
        self.expect(
            &TokenKind::LParen,
            "attendu '(' après le nom de la fonction 'case'",
        )?;
        let params = self.parse_params(true, &mut type_params)?;
        self.expect(&TokenKind::RParen, "attendu ')' après les paramètres")?;
        if params.len() != 1 {
            return Err(format!(
                "Erreur à {}:{} : une fonction 'case' prend exactement un paramètre à dispatcher",
                name_tok.line, name_tok.col
            ));
        }
        let mut return_type = Type::Shunyam;
        if self.match_token(&TokenKind::Arrow) || self.match_token(&TokenKind::Colon) {
            return_type = self.parse_return_type()?;
        }
        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour ouvrir les bras de la fonction 'case'",
        )?;
        let mut arms = Vec::new();
        self.without_loops(|p| {
            while !p.check(&TokenKind::RBrace) && !p.check(&TokenKind::Eof) {
                arms.push(p.parse_match_arm()?);
                p.match_token(&TokenKind::Comma);
                p.match_token(&TokenKind::Semicolon);
            }
            Ok(())
        })?;
        let end_span = self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant les bras de la fonction 'case'",
        )?;
        let scrut = Expr::new(ExprKind::Variable(params[0].name.clone()), name_tok.span);
        let match_expr = Expr::new(
            ExprKind::Match {
                expr: Box::new(scrut),
                arms,
            },
            name_tok.span.to(end_span.span),
        );
        Ok(Function {
            name,
            recursive: false,
            exported: false,
            checkfree: false,
            type_params,
            params,
            return_type,
            body: vec![Statement::new(
                StatementKind::Return(Some(match_expr)),
                name_tok.span.to(end_span.span),
            )],
            namespace: self.current_namespace.clone(),
            origin,
        })
    }

    /// Vrai si le jeton courant ouvre une déclaration externe : mot-clé
    /// devanāgarī `बाह्यम्`, ou identifiant latin `extern` / `bahyam` suivi
    /// de `fn`, `कार्यम्` ou d'une chaîne (nom de bibliothèque). Les formes
    /// latines restent utilisables comme noms de variables ailleurs.
    fn extern_ahead(&self) -> bool {
        match self.peek_kind() {
            TokenKind::Bahyam => true,
            TokenKind::Ident(s) if s == "extern" || s == "bahyam" => {
                match self.tokens.get(self.pos + 1).map(|t| &t.kind) {
                    Some(TokenKind::Karyam | TokenKind::StringLit(_)) => true,
                    Some(TokenKind::Ident(n)) => n == "fn",
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Les trois marqueurs contextuels de fonction (P3) : `recursive`,
    /// `export`, `checkfree` — identifiants latins, dans tout ordre avant
    /// `कार्यम्`. Source de vérité unique du dispatch de déclaration et de
    /// la boucle de consommation de [`Self::parse_function`].
    fn is_fn_marker(s: &str) -> bool {
        s == "recursive" || s == "export" || s == "checkfree"
    }

    /// Exécute `f` avec `loop_depth` à zéro : les corps abaissés dans une
    /// fonction séparée (bra de परीक्ष, tâche असमकालिक, स्थगितम्, fonction
    /// case) n'ont pas de boucle englobante — un 'त्यज' / 'पुनः' y serait un
    /// branchement hors de portée et est rejeté à la parse. Le compteur est
    /// restauré en sortie (erreur `?` comprise, cf. [`Self::nested`]).
    fn without_loops<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Diag>,
    ) -> Result<T, Diag> {
        let saved = self.loop_depth;
        self.loop_depth = 0;
        let result = f(self);
        self.loop_depth = saved;
        result
    }

    /// Vrai si le jeton à `offset` du courant est la forme latine du mot
    /// d'extern (`extern` / `bahyam`) — pour les sites qui regardent le
    /// jeton SUIVANT (après un préfixe de visibilité déjà consommé).
    /// Source de vérité unique des quatre sites de dispatch de déclaration.
    fn extern_latin_at(&self, offset: usize) -> bool {
        matches!(
            self.tokens.get(self.pos + offset).map(|t| &t.kind),
            Some(TokenKind::Ident(s)) if s == "extern" || s == "bahyam"
        )
    }

    /// Déclaration(s) externe(s) (FFI vague 1) : `extern fn nom(sig) -> R ;`
    /// ou bloc `extern "lib" { fn … ; }`. Le mot-clé `fn` (identifiant latin)
    /// et `karyam` / `कार्यम्` sont acceptés ; la signature réutilise celle
    /// des fonctions Agni, sans corps.
    fn parse_extern_decl_block(&mut self) -> Result<Vec<ExternDef>, Diag> {
        let private = self.parse_visibility_prefix();
        let block_origin = self.origin_here(private);
        self.advance(); // consume 'बाह्यम्' / 'extern'
        if let TokenKind::StringLit(lib) = self.peek_kind().clone() {
            let lib_tok = self.advance();
            // Règle partagée avec le lieur natif et le mode JIT : un nom
            // refusé plus tard (`+`, par exemple) ne passe pas `agnic check`.
            if !crate::compiler::is_valid_extern_lib_name(&lib) {
                return Err(format!(
                    "Erreur à {}:{} : nom de bibliothèque invalide {:?} pour 'extern' — attendu un nom de lien simple (ex. \"m\", \"c\", \"sqlite3\"), passé tel quel à l'éditeur de liens en '-l{}'",
                    lib_tok.line, lib_tok.col, lib, lib
                ));
            }
            let lib = Some(lib);
            self.expect(
                &TokenKind::LBrace,
                "attendu '{' après le nom de bibliothèque",
            )?;
            let mut decls = Vec::new();
            while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                decls.push(self.parse_extern_decl(lib.clone(), block_origin)?);
            }
            self.expect(&TokenKind::RBrace, "attendu '}' fermant le bloc 'extern'")?;
            self.match_token(&TokenKind::Semicolon);
            Ok(decls)
        } else {
            Ok(vec![self.parse_extern_decl(None, block_origin)?])
        }
    }

    /// Une déclaration externe : `(fn | karyam) nom(params) [-> retour] ;`
    /// sans corps — un `{` ici est l'erreur de grammaire dédiée.
    fn parse_extern_decl(
        &mut self,
        lib: Option<String>,
        block_origin: Origin,
    ) -> Result<ExternDef, Diag> {
        let kw = self.peek().clone();
        match &kw.kind {
            TokenKind::Karyam => {
                self.advance();
            }
            TokenKind::Ident(s) if s == "fn" => {
                self.advance();
            }
            other => {
                if lib.is_some() {
                    return Err(format!(
                        "Erreur à {}:{} : attendu 'fn' ou 'कार्यम्' (karyam) dans le bloc 'extern', trouvé {}",
                        kw.line, kw.col, other
                    ));
                }
                return Err(format!(
                    "Erreur à {}:{} : attendu 'fn' ou 'कार्यम्' (karyam) après 'बाह्यम्' (extern), trouvé {}",
                    kw.line, kw.col, other
                ));
            }
        }
        let name_tok = self.advance();
        let name = match name_tok.kind {
            TokenKind::Ident(n) => n,
            // `mudraya` / `मुद्रय` et `mukhyam` sont des jetons-mots-clés :
            // les accepter comme noms pour que le typeur prononce ses refus
            // dédiés (builtin réservé, symbole 'main' réservé).
            TokenKind::Mudraya => "mudraya".to_string(),
            TokenKind::Mukhyam => "main".to_string(),
            other => {
                return Err(format!(
                    "Nom de symbole externe attendu, trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };
        let is_c_symbol = {
            let mut chars = name.chars();
            matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        if !is_c_symbol {
            return Err(format!(
                "Erreur à {}:{} : le symbole externe '{}' doit être un nom C (latin ASCII : lettre ou '_' puis lettres, chiffres, '_') ; les éditeurs de liens ne garantissent pas les symboles non latins",
                name_tok.line, name_tok.col, name
            ));
        }
        if name == "main" {
            return Err(format!(
                "Erreur à {}:{} : le symbole externe ne peut pas s'appeler 'main' (réservé à la fonction principale Agni)",
                name_tok.line, name_tok.col
            ));
        }
        if self.check(&TokenKind::Less) {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur à {}:{} : une déclaration externe n'admet pas de paramètres de type ('<...>')",
                tok.line, tok.col
            ));
        }
        self.expect(
            &TokenKind::LParen,
            "attendu '(' après le nom du symbole externe",
        )?;
        let mut dummy_tp = Vec::new();
        let params = self.parse_params(false, &mut dummy_tp)?;
        self.expect(&TokenKind::RParen, "attendu ')' après les paramètres")?;
        let mut return_type = Type::Shunyam;
        if self.match_token(&TokenKind::Arrow) || self.match_token(&TokenKind::Colon) {
            return_type = self.parse_return_type()?;
        }
        if self.check(&TokenKind::LBrace) {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur à {}:{} : une déclaration 'बाह्यम्' (extern) n'a pas de corps ; terminez la signature par ';' (le corps serait celui d'une fonction Agni 'karyam')",
                tok.line, tok.col
            ));
        }
        self.expect(
            &TokenKind::Semicolon,
            "attendu ';' ou '॥' après la déclaration externe",
        )?;
        Ok(ExternDef {
            name,
            params,
            return_type,
            lib,
            namespace: self.current_namespace.clone(),
            origin: Origin {
                private: block_origin.private,
                file: block_origin.file,
            },
        })
    }

    /// Liste optionnelle de paramètres de type `<T, U>` sur une déclaration.
    fn parse_optional_type_params(&mut self) -> Result<Vec<String>, Diag> {
        if !self.match_token(&TokenKind::Less) {
            return Ok(Vec::new());
        }
        let mut params = Vec::new();
        // Ensemble des noms déjà lus : le contrôle de doublon reste en O(1)
        // par paramètre (une signature générée peut en avoir des milliers).
        let mut seen = HashSet::new();
        if self.check_gt() {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur de syntaxe à {}:{} : la liste des paramètres de type '<...>' ne peut pas être vide",
                tok.line, tok.col
            ));
        }
        loop {
            let tok = self.advance();
            let name = match tok.kind {
                TokenKind::Ident(n) => {
                    if is_reserved_type_name(&n) {
                        return Err(format!(
                            "Erreur de syntaxe à {}:{} : '{}' est un nom de type réservé, pas un paramètre de type",
                            tok.line, tok.col, n
                        ));
                    }
                    n
                }
                other => {
                    return Err(format!(
                        "Erreur de syntaxe à {}:{} : nom de paramètre de type attendu après '<', trouvé {}",
                        tok.line, tok.col, other
                    ));
                }
            };
            if !seen.insert(name.clone()) {
                return Err(format!(
                    "Erreur de syntaxe à {}:{} : paramètre de type en double '{}'",
                    tok.line, tok.col, name
                ));
            }
            params.push(name);
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_gt("attendu '>' après les paramètres de type")?;
        Ok(params)
    }

    /// Liste d'arguments de type `<T1, T2>` (le `<` d'ouverture a déjà été consommé).
    fn parse_type_args(&mut self) -> Result<Vec<Type>, Diag> {
        if self.check_gt() {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur de syntaxe à {}:{} : la liste des arguments de type '<...>' ne peut pas être vide",
                tok.line, tok.col
            ));
        }
        let mut args = Vec::new();
        loop {
            args.push(self.parse_type()?);
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_gt("attendu '>' après les arguments de type")?;
        Ok(args)
    }

    /// Tente de lire `<T1, T2>` suivi immédiatement de `(`, `::` ou `{` (init
    /// de structure) en expression. Revient en arrière sinon (`a < b`).
    fn try_parse_generic_args(&mut self) -> Option<Vec<Type>> {
        if !self.check(&TokenKind::Less) {
            return None;
        }
        let saved_pos = self.pos;
        let saved_pending = self.pending_tok.clone();
        self.advance(); // consume '<'
        if let Ok(args) = self.parse_type_args()
            && (self.check(&TokenKind::LParen)
                || self.check(&TokenKind::DoubleColon)
                || (self.check(&TokenKind::LBrace) && self.looks_like_struct_init()))
        {
            return Some(args);
        }
        self.pos = saved_pos;
        self.pending_tok = saved_pending;
        None
    }

    /// Liste de paramètres (sans les parenthèses) d'une fonction, d'une méthode
    /// ou d'une signature de धर्म. Dans une fonction / méthode (`allow_untyped`),
    /// un paramètre sans `: type` devient un paramètre polymorphe (N10) ; dans
    /// un धर्म, `: type` reste obligatoire. `->` est réservé au type de retour.
    fn parse_params(
        &mut self,
        allow_untyped: bool,
        auto_type_params: &mut Vec<String>,
    ) -> Result<Vec<Param>, Diag> {
        let mut params = Vec::new();
        if self.check(&TokenKind::RParen) {
            return Ok(params);
        }
        loop {
            let p_tok = self.advance();
            let p_name = match p_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Paramètre invalide {} à {}:{} (attendu : nom)",
                        other, p_tok.line, p_tok.col
                    ));
                }
            };

            let sep = self.peek().clone();
            let ty = match sep.kind {
                TokenKind::Colon => {
                    self.advance();
                    self.parse_type()?
                }
                TokenKind::Arrow => {
                    return Err(format!(
                        "Erreur de syntaxe à {}:{} : le type du paramètre '{}' s'écrit avec ':' (ex. '{}: पूर्णाङ्कः') — '->' est réservé au type de retour",
                        sep.line, sep.col, p_name, p_name
                    ));
                }
                TokenKind::Comma | TokenKind::RParen if allow_untyped => {
                    // Le nom synthétique s'incrémente avec la liste : `$`
                    // ne peut pas apparaître dans un identifiant source, un
                    // tel nom n'est donc jamais déjà pris par un paramètre
                    // explicite (et la liste ne contient que des synthétiques).
                    let syn = format!("$T{}", auto_type_params.len());
                    auto_type_params.push(syn.clone());
                    Type::TypeParam(syn)
                }
                _ => {
                    return Err(format!(
                        "Erreur de syntaxe à {}:{} : type obligatoire pour le paramètre '{}' (ex. '{}: पूर्णाङ्कः' / '{}: purnanka')",
                        p_tok.line, p_tok.col, p_name, p_name, p_name
                    ));
                }
            };
            params.push(Param {
                name: p_name,
                ty,
                span: p_tok.span,
            });

            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        Ok(params)
    }

    /// Type de retour : un seul type, ou la liste `T1, T2, …` d'un retour
    /// multiple, réunie en `Type::Tuple`.
    fn parse_return_type(&mut self) -> Result<Type, Diag> {
        let first = self.parse_type()?;
        if !self.match_token(&TokenKind::Comma) {
            return Ok(first);
        }
        let mut types = vec![first];
        loop {
            types.push(self.parse_type()?);
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        Ok(Type::Tuple(types))
    }

    /// Type avec suffixes (étapes 8-9) : `T[>..]` (croissant, alias de
    /// `श्रेणी[T]`), `T[k]` (fixe) et `T&` / `const T&` (référence).
    /// Répétables : `i32[2][3]`, `i32[>..][4]`…
    /// Type, suffixes compris. Point de passage de tout type imbriqué
    /// (argument générique, élément) ; chaque suffixe (`&`, `?`, `[…]`) est
    /// un niveau de plus, compté dans la boucle et restauré ici.
    fn parse_type(&mut self) -> Result<Type, Diag> {
        self.nested(|p| p.parse_type_suffixes())
    }

    fn parse_type_suffixes(&mut self) -> Result<Type, Diag> {
        let mut pending_const = matches!(self.peek_kind(), TokenKind::Ident(s) if s == "const");
        if pending_const {
            self.advance();
        }
        let mut ty = self.parse_primary_type()?;
        loop {
            // Référence relative `T&<u32 in pool>` (P3) : suffixe après le `&`.
            if self.check(&TokenKind::Less)
                && matches!(
                    &ty,
                    Type::Ref {
                        optional: false,
                        ..
                    }
                )
            {
                let saved = self.pos;
                self.advance(); // consume '<'
                let bits_tok = self.advance();
                let (bits, signed) = match &bits_tok.kind {
                    TokenKind::Ident(n) if n == "u32" => (32, false),
                    TokenKind::Ident(n) if n == "i32" => (32, true),
                    TokenKind::Ident(n) if n == "u16" => (16, false),
                    TokenKind::Ident(n) if n == "i16" => (16, true),
                    TokenKind::Ident(n) if n == "u64" => (64, false),
                    TokenKind::Ident(n) if n == "i64" => (64, true),
                    _ => {
                        self.pos = saved;
                        break;
                    }
                };
                let pool = if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "in") {
                    self.advance();
                    let pool_tok = self.advance();
                    match pool_tok.kind {
                        TokenKind::Ident(n) => n,
                        other => {
                            return Err(format!(
                                "Nom de pool attendu dans la référence relative, trouvé {} à {}:{}",
                                other, pool_tok.line, pool_tok.col
                            ));
                        }
                    }
                } else {
                    String::new() // auto-relative au champ (P3)
                };
                // `expect_gt` : la fermeture peut être la moitié d'un `>>`
                // (`Holder<T&<u32 in pool>>`).
                self.expect_gt("attendu '>' fermant la référence relative")?;
                let (pointee, is_const) = match ty {
                    Type::Ref {
                        pointee, is_const, ..
                    } => (pointee, is_const),
                    _ => unreachable!(),
                };
                ty = Type::RelRef {
                    pointee,
                    bits,
                    signed,
                    pool,
                    is_const,
                };
                self.enter_depth()?;
                continue;
            }
            // Type d'index `u32 in conteneur` (P3) : base entière + variable conteneur.
            if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "in")
                && matches!(ty, Type::Int(_))
            {
                self.advance();
                let ctok = self.advance();
                let container = match ctok.kind {
                    TokenKind::Ident(n) => n,
                    other => {
                        return Err(format!(
                            "Nom de conteneur attendu après 'in' dans le type d'index, trouvé {} à {}:{}",
                            other, ctok.line, ctok.col
                        ));
                    }
                };
                ty = Type::Index {
                    container,
                    base: Box::new(ty),
                };
                self.enter_depth()?;
                continue;
            }
            if self.match_token(&TokenKind::BitAnd) {
                ty = Type::Ref {
                    pointee: Box::new(ty),
                    is_const: pending_const,
                    optional: false,
                };
                pending_const = false;
                self.enter_depth()?;
                continue;
            }
            if self.match_token(&TokenKind::Question) {
                // `T?` / `T&?` (P2 vague 2) : référence optionnelle.
                ty = match ty {
                    Type::Ref {
                        pointee, is_const, ..
                    } => Type::Ref {
                        pointee,
                        is_const,
                        optional: true,
                    },
                    other => Type::Ref {
                        pointee: Box::new(other),
                        is_const: pending_const,
                        optional: true,
                    },
                };
                pending_const = false;
                self.enter_depth()?;
                continue;
            }
            let saved = self.pos;
            if !self.match_token(&TokenKind::LBracket) {
                break;
            }
            if self.match_token(&TokenKind::Colon) {
                // `T[:]` (étape 10) : tranche.
                self.expect(&TokenKind::RBracket, "attendu ']' après '[:'")?;
                ty = Type::Slice(Box::new(ty));
                self.enter_depth()?;
                continue;
            }
            if self.match_token(&TokenKind::Greater) {
                self.expect(&TokenKind::DotDot, "attendu '..' dans la syntaxe '[>..]'")?;
                if self.match_token(&TokenKind::Less) {
                    // `T[>..<]` (P2 vague 14) : croissant et rétrécissant.
                    self.expect(&TokenKind::RBracket, "attendu ']' après '[>..<'")?;
                    ty = Type::GrowShrinkArray(Box::new(ty));
                } else {
                    self.expect(&TokenKind::RBracket, "attendu ']' après '[>..'")?;
                    ty = Type::Shreni(Box::new(ty));
                }
                self.enter_depth()?;
                continue;
            }
            if self.match_token(&TokenKind::DotDot) {
                // `T[..k]` (P2 vague 9) : capacité bornée statique. `T[..]`
                if self.match_token(&TokenKind::RBracket) {
                    // `T[..]` (P2 vague 12) : capacité runtime fixée à la
                    // construction.
                    ty = Type::DynBoundedArray(Box::new(ty));
                    self.enter_depth()?;
                    continue;
                }
                let n = match self.peek_kind().clone() {
                    TokenKind::IntLit(v) if v >= 0 => v as u64,
                    TokenKind::IntLitU64(v) => v,
                    other => {
                        let tok = self.peek().clone();
                        return Err(format!(
                            "Erreur de syntaxe à {}:{} : capacité attendue (entier) après '[..', trouvé {}",
                            tok.line, tok.col, other
                        ));
                    }
                };
                self.advance();
                self.expect(
                    &TokenKind::RBracket,
                    "attendu ']' après la capacité du tableau borné",
                )?;
                ty = Type::BoundedArray(Box::new(ty), n);
                self.enter_depth()?;
                continue;
            }
            if self.match_token(&TokenKind::RBracket) {
                // `T[]` (P2 vague 10) : tableau figé à la construction.
                ty = Type::FrozenArray(Box::new(ty));
                self.enter_depth()?;
                continue;
            }
            if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "varint") {
                // `T[varint]` (P2 vague 13) : longueur LEB128 en en-tête.
                self.advance();
                self.expect(&TokenKind::RBracket, "attendu ']' après '[varint'")?;
                ty = Type::VarintArray(Box::new(ty));
                self.enter_depth()?;
                continue;
            }
            let n = match self.peek_kind().clone() {
                TokenKind::IntLit(v) if v >= 0 => Some(v as u64),
                TokenKind::IntLitU64(v) => Some(v),
                _ => None,
            };
            match n {
                Some(n) => {
                    self.advance();
                    self.expect(
                        &TokenKind::RBracket,
                        "attendu ']' après la taille du tableau fixe",
                    )?;
                    self.enter_depth()?;
                    ty = Type::FixedArray(Box::new(ty), n);
                }
                None => {
                    self.pos = saved;
                    break;
                }
            }
        }
        if pending_const {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur de syntaxe à {}:{} : 'const' doit précéder un type référence ('const T&')",
                tok.line, tok.col
            ));
        }
        Ok(ty)
    }

    fn parse_primary_type(&mut self) -> Result<Type, Diag> {
        // `::Nom` : type de l'espace global, désigné explicitement. La marque
        // est conservée pour les noms personnalisés (résolus plus tard).
        let global = self.match_token(&TokenKind::DoubleColon);
        let tok = self.advance();
        match tok.kind {
            TokenKind::Nadi => {
                if self.match_token(&TokenKind::Less) {
                    let inner = self.parse_type()?;
                    self.expect_gt("attendu '>' après le type d'élément de नाडी<...>")?;
                    Ok(Type::Queue(Box::new(inner)))
                } else {
                    Ok(Type::Nadi)
                }
            }
            TokenKind::Purnanka => Ok(Type::Int(IntKind::I64)),
            TokenKind::Dashamsha => Ok(Type::Float(FloatKind::F64)),
            TokenKind::Satyam => Ok(Type::Satyam),
            // `वाक्यम्` est un alias de `श्रेणी[u8]` (étape 11).
            TokenKind::Vakya => Ok(Type::Shreni(Box::new(Type::Int(IntKind::U8)))),
            TokenKind::Vidhi => {
                // `vidhi[T1, T2] -> R` (P2 vague 6).
                self.expect(&TokenKind::LBracket, "attendu '[' après 'विधिः' (vidhi)")?;
                let mut params = Vec::new();
                if !self.check(&TokenKind::RBracket) {
                    loop {
                        params.push(self.parse_type()?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.expect(
                    &TokenKind::RBracket,
                    "attendu ']' après les paramètres du vidhi",
                )?;
                self.expect(&TokenKind::Arrow, "attendu '->' après 'vidhi[...]'")?;
                let ret = self.parse_type()?;
                Ok(Type::Vidhi {
                    params,
                    ret: Box::new(ret),
                })
            }
            TokenKind::Shunyam => Ok(Type::Shunyam),
            TokenKind::Shreni => {
                if self.match_token(&TokenKind::LBracket) {
                    let inner = self.parse_type()?;
                    self.expect(
                        &TokenKind::RBracket,
                        "attendu ']' après le type d'élément de श्रेणी",
                    )?;
                    Ok(Type::Shreni(Box::new(inner)))
                } else {
                    Ok(Type::Shreni(Box::new(Type::Int(IntKind::I64))))
                }
            }
            TokenKind::LBracket => {
                let inner = self.parse_type()?;
                self.expect(&TokenKind::RBracket, "attendu ']' après le type d'élément")?;
                Ok(Type::Shreni(Box::new(inner)))
            }
            TokenKind::Ident(ref s) => match s.as_str() {
                "purnanka" | "i64" | "int" | "ankah" | "पूर्णाङ्कः" => {
                    Ok(Type::Int(IntKind::I64))
                }
                "dashamsha" | "dashamshah" | "f64" | "float" | "double" | "दशांशः" => {
                    Ok(Type::Float(FloatKind::F64))
                }
                "satyam" | "bool" | "boolean" | "सत्यम्" => Ok(Type::Satyam),
                "vakyam" | "string" | "str" | "वाक्यम्" => {
                    Ok(Type::Shreni(Box::new(Type::Int(IntKind::U8))))
                }
                "shunyam" | "void" | "शून्यम्" => Ok(Type::Shunyam),
                "pratijna" | "प्रतिज्ञा" | "task" => {
                    if self.match_token(&TokenKind::Less) {
                        let args = self.parse_type_args()?;
                        if args.len() != 1 {
                            let tok = self.peek().clone();
                            return Err(format!(
                                "Erreur de syntaxe à {}:{} : प्रतिज्ञा (pratijna) attend exactement un type de résultat (ex. pratijna<dashamsha>)",
                                tok.line, tok.col
                            ));
                        }
                        Ok(Type::Pratijna(Box::new(args.into_iter().next().unwrap())))
                    } else {
                        Ok(Type::Pratijna(Box::new(Type::Int(IntKind::I64))))
                    }
                }
                "shreni" | "श्रेणी" => {
                    if self.match_token(&TokenKind::LBracket) {
                        let inner = self.parse_type()?;
                        self.expect(
                            &TokenKind::RBracket,
                            "attendu ']' après le type d'élément de श्रेणी",
                        )?;
                        Ok(Type::Shreni(Box::new(inner)))
                    } else {
                        Ok(Type::Shreni(Box::new(Type::Int(IntKind::I64))))
                    }
                }
                // `i8`…`u64` et `f32` : sinon, un nom de रूपम् / जाति,
                // éventuellement qualifié d'un espace de noms (`image::Pixel`).
                other => {
                    let prefix = if global { "::" } else { "" };
                    let full_name = if self.match_token(&TokenKind::DoubleColon) {
                        let second_tok = self.advance();
                        let second = match second_tok.kind {
                            TokenKind::Ident(n) => n,
                            other2 => {
                                return Err(format!(
                                    "Nom de type attendu après '::', trouvé {} à {}:{}",
                                    other2, second_tok.line, second_tok.col
                                ));
                            }
                        };
                        format!("{}{}::{}", prefix, other, second)
                    } else {
                        match IntKind::from_name(other)
                            .map(Type::Int)
                            .or_else(|| FloatKind::from_name(other).map(Type::Float))
                        {
                            Some(ty) => {
                                if self.check(&TokenKind::Less) {
                                    return Err(format!(
                                        "Le type primitif '{}' n'est pas générique",
                                        other
                                    ));
                                }
                                return Ok(ty);
                            }
                            None => format!("{}{}", prefix, other),
                        }
                    };
                    if self.match_token(&TokenKind::Less) {
                        let args = self.parse_type_args()?;
                        Ok(Type::Generic {
                            name: full_name,
                            args,
                        })
                    } else {
                        Ok(Type::Custom(full_name))
                    }
                }
            },
            other => Err(format!("Type inconnu {} à {}:{}", other, tok.line, tok.col)),
        }
    }

    /// Une instruction : sa nature, et la portion de source qui va de son
    /// premier jeton au dernier.
    /// Une instruction, dans un contexte d'instructions : elle se termine par
    /// `;`, un danda, ou une accolade fermante de bloc.
    fn parse_statement(&mut self) -> Result<Statement, Diag> {
        self.parse_statement_in(false)
    }

    /// `allow_value` : dans un bloc en expression, la dernière instruction peut
    /// être une expression sans terminateur, qui devient la valeur du bloc.
    fn parse_statement_in(&mut self, allow_value: bool) -> Result<Statement, Diag> {
        let start = self.peek_span();
        self.last_stmt_was_value = false;
        // Point de passage de toute instruction imbriquée (corps de bloc, de
        // boucle, de tâche) : chaque niveau de corps descend d'un niveau.
        let kind = self.nested(|p| p.parse_statement_kind(allow_value))?;
        let span = start.to(self.prev_span());
        Ok(Statement::new(kind, span))
    }

    fn parse_statement_kind(&mut self, allow_value: bool) -> Result<StatementKind, Diag> {
        match self.peek_kind() {
            TokenKind::Bahyam => {
                let tok = self.peek().clone();
                Err(format!(
                    "Erreur à {}:{} : 'बाह्यम्' (extern) déclare une fonction C au niveau supérieur seulement, pas dans un corps de fonction",
                    tok.line, tok.col
                ))
            }
            TokenKind::Ident(s) if (s == "extern" || s == "bahyam") && self.extern_ahead() => {
                let tok = self.peek().clone();
                Err(format!(
                    "Erreur à {}:{} : 'बाह्यम्' (extern) déclare une fonction C au niveau supérieur seulement, pas dans un corps de fonction",
                    tok.line, tok.col
                ))
            }
            TokenKind::Mana | TokenKind::Parivartya => self.parse_var_decl(),
            TokenKind::Ident(s)
                if s == "const"
                    && matches!(
                        self.tokens.get(self.pos + 1).map(|t| &t.kind),
                        Some(TokenKind::Prati)
                    ) =>
            {
                self.parse_const_for()
            }
            TokenKind::Ident(s)
                if s == "const"
                    && matches!(
                        self.tokens.get(self.pos + 1).map(|t| &t.kind),
                        Some(TokenKind::Yadi)
                    ) =>
            {
                // `const yadi …` en instruction : même terminaison que `yadi`.
                let expr = self.parse_expr(0)?;
                let had_semicolon = self.match_token(&TokenKind::Semicolon);
                if allow_value && !had_semicolon && self.check(&TokenKind::RBrace) {
                    self.last_stmt_was_value = true;
                }
                Ok(StatementKind::Expr(expr))
            }
            TokenKind::Yadi | TokenKind::Pariksha => {
                let expr = self.parse_expr(0)?;
                // En position d'instruction, le `;` après le bloc est facultatif.
                let had_semicolon = self.match_token(&TokenKind::Semicolon);
                // Dernier élément d'un bloc en expression : il en est la valeur.
                if allow_value && !had_semicolon && self.check(&TokenKind::RBrace) {
                    self.last_stmt_was_value = true;
                }
                Ok(StatementKind::Expr(expr))
            }
            TokenKind::Yavat => self.parse_while(),
            TokenKind::Guard => self.parse_guard(),
            TokenKind::Defer => self.parse_defer(),
            TokenKind::Prati => self.parse_for(),
            // Bloc nu `{ … }` en instruction : sa valeur est ignorée, le `;`
            // est facultatif — sauf s'il est la valeur d'un bloc en expression.
            TokenKind::LBrace => {
                let expr = self.parse_block_expression("attendu '{'")?;
                let had_semicolon = self.match_token(&TokenKind::Semicolon);
                if allow_value && !had_semicolon && self.check(&TokenKind::RBrace) {
                    self.last_stmt_was_value = true;
                }
                Ok(StatementKind::Expr(expr))
            }
            TokenKind::Pratigaccha => self.parse_return(),
            TokenKind::Asamakalika => self.parse_async(),
            TokenKind::Preshaya => self.parse_chan_send(),
            TokenKind::Tyaj => {
                let tok = self.advance();
                self.expect(
                    &TokenKind::Semicolon,
                    "attendu ';' ou '॥' après 'त्यज' (tyaj / break)",
                )?;
                if self.loop_depth == 0 {
                    return Err(format!(
                        "Erreur à {}:{} : 'त्यज' (tyaj / break) utilisé en dehors d'une boucle 'यावत्' (while)",
                        tok.line, tok.col
                    ));
                }
                Ok(StatementKind::Break)
            }
            TokenKind::Punah => {
                let tok = self.advance();
                self.expect(
                    &TokenKind::Semicolon,
                    "attendu ';' ou '॥' après 'पुनः' (punah / continue)",
                )?;
                if self.loop_depth == 0 {
                    return Err(format!(
                        "Erreur à {}:{} : 'पुनः' (punah / continue) utilisé en dehors d'une boucle 'यावत्' (while)",
                        tok.line, tok.col
                    ));
                }
                Ok(StatementKind::Continue)
            }
            TokenKind::Nishchayam => self.parse_assert(),
            TokenKind::Kshetram => {
                if self.pos + 1 < self.tokens.len()
                    && self.tokens[self.pos + 1].kind == TokenKind::LBrace
                {
                    self.parse_scope()
                } else {
                    self.parse_expr_or_assign(allow_value)
                }
            }
            _ => self.parse_expr_or_assign(allow_value),
        }
    }

    /// `प्रति i अनु <itérable> { … }` : la variable est immuable et limitée au
    /// corps. L'itérable est un intervalle, un entier (0..n) ou une श्रेणी.
    /// `const prati nom anu fields(T) { … }` / `variants(T)` (P2 vague 4) :
    /// déroulée à la compilation par la monomorphisation.
    fn parse_const_for(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'const'
        self.advance(); // consume 'prati'
        let var_tok = self.advance();
        let var = match var_tok.kind {
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de variable attendu après 'const prati', trouvé {} à {}:{}",
                    other, var_tok.line, var_tok.col
                ));
            }
        };
        self.expect(
            &TokenKind::Anu,
            "attendu 'अनु' (anu) après la variable du 'const prati'",
        )?;
        let src_tok = self.advance();
        let kind = match &src_tok.kind {
            TokenKind::Ident(s) if s == "fields" => ConstForKind::Fields,
            TokenKind::Ident(s) if s == "variants" => ConstForKind::Variants,
            other => {
                return Err(format!(
                    "Source de 'const prati' attendue : 'fields(Type)' ou 'variants(Type)', trouvé {} à {}:{}",
                    other, src_tok.line, src_tok.col
                ));
            }
        };
        self.expect(&TokenKind::LParen, "attendu '(' après 'fields'/'variants'")?;
        let source_ty = self.parse_type()?;
        self.expect(
            &TokenKind::RParen,
            "attendu ')' après le type source du 'const prati'",
        )?;
        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour ouvrir le corps du 'const prati'",
        )?;
        self.loop_depth += 1;
        let mut body = Vec::new();
        let body_result = (|| -> Result<(), Diag> {
            while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                body.push(self.parse_statement()?);
            }
            Ok(())
        })();
        self.loop_depth -= 1;
        body_result?;
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' pour fermer le corps du 'const prati'",
        )?;
        self.match_token(&TokenKind::Semicolon);
        Ok(StatementKind::ConstFor {
            var,
            kind,
            source_ty,
            body,
        })
    }

    fn parse_for(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'prati'
        let var_tok = self.advance();
        let var = match var_tok.kind {
            TokenKind::Ident(n) => n,
            other => {
                return Err(format!(
                    "Nom de variable de boucle attendu après 'प्रति' (prati), trouvé {} à {}:{}",
                    other, var_tok.line, var_tok.col
                ));
            }
        };
        self.expect(
            &TokenKind::Anu,
            "attendu 'अनु' (anu) après la variable de boucle",
        )?;
        let iter = self.parse_expr(0)?;
        self.expect(
            &TokenKind::LBrace,
            "attendu '{' pour ouvrir le corps de la boucle 'प्रति' (prati)",
        )?;
        self.loop_depth += 1;
        let mut body = Vec::new();
        let body_result = (|| -> Result<(), Diag> {
            while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                body.push(self.parse_statement()?);
            }
            Ok(())
        })();
        self.loop_depth -= 1;
        body_result?;
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' pour fermer le corps de la boucle 'प्रति' (prati)",
        )?;
        self.match_token(&TokenKind::Semicolon);
        Ok(StatementKind::For { var, iter, body })
    }

    fn parse_match(&mut self) -> Result<Expr, Diag> {
        let start = self.peek_span();
        self.advance(); // consume 'pariksha'
        let has_paren = self.match_token(&TokenKind::LParen);
        let expr = self.parse_expr(0)?;
        if has_paren {
            self.expect(
                &TokenKind::RParen,
                "attendu ')' après l'expression de परीक्ष",
            )?;
        }
        self.expect(&TokenKind::LBrace, "attendu '{' pour ouvrir le bloc परीक्ष")?;
        let mut arms = Vec::new();
        // Sécurité IR : les bras d'un परीक्ष sont abaissés comme blocs séparés
        // (switch + merge) — 'त्यज' / 'पुनः' y référenceraient des labels hors
        // de portée ; on les rejette à la parse avec un message clair.
        self.without_loops(|p| {
            while !p.check(&TokenKind::RBrace) && !p.check(&TokenKind::Eof) {
                let arm = p.parse_match_arm()?;
                arms.push(arm);
                p.match_token(&TokenKind::Comma);
            }
            Ok(())
        })?;
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer le bloc परीक्ष")?;
        Ok(Expr::new(
            ExprKind::Match {
                expr: Box::new(expr),
                arms,
            },
            start.to(self.prev_span()),
        ))
    }

    fn parse_match_arm(&mut self) -> Result<MatchArm, Diag> {
        let pattern = self.parse_pattern()?;
        self.expect(&TokenKind::FatArrow, "attendu '=>' dans la branche परीक्ष")?;
        let body = self.parse_match_arm_body()?;
        Ok(MatchArm { pattern, body })
    }

    /// Motif d'un bras : `_` / `अन्यथा`, un entier, un intervalle, une variante
    /// de जाति, ou des alternatives séparées par `|`.
    fn parse_pattern(&mut self) -> Result<Pattern, Diag> {
        let mut pats = vec![self.parse_pattern_atom()?];
        while self.match_token(&TokenKind::BitOr) {
            pats.push(self.parse_pattern_atom()?);
        }
        if pats.len() == 1 {
            Ok(pats.pop().expect("un motif"))
        } else {
            Ok(Pattern::Or(pats))
        }
    }

    /// Atome de motif : point de passage de tout motif imbriqué (`&motif`,
    /// champs d'une variante).
    fn parse_pattern_atom(&mut self) -> Result<Pattern, Diag> {
        self.nested(|p| p.parse_pattern_atom_inner())
    }

    fn parse_pattern_atom_inner(&mut self) -> Result<Pattern, Diag> {
        // Motifs par référence : `&motif` / `const &motif` (P2 vague 3).
        if self.match_token(&TokenKind::BitAnd) {
            let inner = self.parse_pattern_atom()?;
            return Ok(Pattern::Ref {
                inner: Box::new(inner),
                is_const: false,
            });
        }
        if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "const")
            && matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                Some(TokenKind::BitAnd)
            )
        {
            self.advance(); // const
            self.advance(); // &
            let inner = self.parse_pattern_atom()?;
            return Ok(Pattern::Ref {
                inner: Box::new(inner),
                is_const: true,
            });
        }
        if self.match_token(&TokenKind::Underscore) || self.match_token(&TokenKind::Anyatha) {
            return Ok(Pattern::Wildcard);
        }

        // Nombre, éventuellement négatif, puis intervalle éventuel.
        let negative = self.match_token(&TokenKind::Minus);
        match self.peek_kind().clone() {
            TokenKind::IntLit(v) => {
                self.advance();
                let start = if negative { -v } else { v };
                return self.parse_pattern_range_tail(start);
            }
            TokenKind::IntLitMinMagnitude if negative => {
                self.advance();
                return self.parse_pattern_range_tail(i64::MIN);
            }
            _ if negative => {
                let tok = self.peek().clone();
                return Err(format!(
                    "Nombre attendu après '-' dans un motif, trouvé {} à {}:{}",
                    tok.kind, tok.line, tok.col
                ));
            }
            _ => {}
        }

        let first_tok = self.advance();
        let first_name = match token_to_name(&first_tok) {
            Some(n) => n,
            None => {
                return Err(format!(
                    "Motif attendu dans परीक्ष (nombre, intervalle, variante ou '_'), trouvé {} à {}:{}",
                    first_tok.kind, first_tok.line, first_tok.col
                ));
            }
        };

        // `Nom<T> { champ: motif, … }` : déconstruction générique sans `::`.
        let (enum_name, type_args, variant) = if self.match_token(&TokenKind::Less) {
            let type_args = self.parse_type_args()?;
            if self.match_token(&TokenKind::LBrace) {
                let fields = self.parse_pattern_fields()?;
                return Ok(Pattern::Struct {
                    name: first_name,
                    type_args,
                    fields,
                });
            }
            self.expect(
                &TokenKind::DoubleColon,
                "attendu '::' après '<...>' dans le motif",
            )?;
            let e_tok = self.advance();
            let variant = match token_to_name(&e_tok) {
                Some(n) => n,
                None => {
                    return Err(format!(
                        "Nom de variante attendu après '::', trouvé {}",
                        e_tok.kind
                    ));
                }
            };
            (Some(first_name), type_args, variant)
        } else if self.match_token(&TokenKind::DoubleColon) {
            let v_tok = self.advance();
            let v_name = match token_to_name(&v_tok) {
                Some(n) => n,
                None => {
                    return Err(format!(
                        "Nom de variante attendu après '::', trouvé {}",
                        v_tok.kind
                    ));
                }
            };
            if self.match_token(&TokenKind::Less) {
                let type_args = self.parse_type_args()?;
                self.expect(
                    &TokenKind::DoubleColon,
                    "attendu '::' après '<...>' dans le motif",
                )?;
                let e_tok = self.advance();
                let variant = match token_to_name(&e_tok) {
                    Some(n) => n,
                    None => {
                        return Err(format!(
                            "Nom de variante attendu après '::', trouvé {}",
                            e_tok.kind
                        ));
                    }
                };
                (
                    Some(format!("{}::{}", first_name, v_name)),
                    type_args,
                    variant,
                )
            } else if self.match_token(&TokenKind::DoubleColon) {
                // `a::b::v` : espace de noms `a`, जाति `b`, variante `v`.
                let e_tok = self.advance();
                let variant = match token_to_name(&e_tok) {
                    Some(n) => n,
                    None => {
                        return Err(format!(
                            "Nom de variante attendu après '::', trouvé {}",
                            e_tok.kind
                        ));
                    }
                };
                (
                    Some(format!("{}::{}", first_name, v_name)),
                    Vec::new(),
                    variant,
                )
            } else {
                (Some(first_name), Vec::new(), v_name)
            }
        } else {
            (None, Vec::new(), first_name)
        };

        if self.match_token(&TokenKind::LBrace) {
            let fields = self.parse_pattern_fields()?;
            let name = match &enum_name {
                Some(e) => format!("{}::{}", e, variant),
                None => variant,
            };
            return Ok(Pattern::Struct {
                name,
                type_args,
                fields,
            });
        }

        let mut bind_var = None;
        if self.match_token(&TokenKind::LParen) {
            let b_tok = self.advance();
            let b_name = match b_tok.kind {
                TokenKind::Ident(n) => n,
                TokenKind::Underscore => "_".to_string(),
                other => {
                    return Err(format!(
                        "Nom de variable attendu pour lier la valeur, trouvé {}",
                        other
                    ));
                }
            };
            bind_var = Some(b_name);
            self.expect(&TokenKind::RParen, "attendu ')' après le nom de variable")?;
        }

        Ok(Pattern::Variant {
            enum_name,
            type_args,
            variant,
            bind_var,
        })
    }

    /// Champs d'un motif de déconstruction (`{ champ: motif, … }`), le
    /// `{` déjà consommé ; consomme le `}` fermant.
    fn parse_pattern_fields(&mut self) -> Result<Vec<(String, Pattern)>, Diag> {
        let mut fields = Vec::new();
        if self.match_token(&TokenKind::RBrace) {
            return Ok(fields);
        }
        loop {
            let f_tok = self.advance();
            let f_name = match f_tok.kind {
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de champ attendu dans le motif de déconstruction, trouvé {} à {}:{}",
                        other, f_tok.line, f_tok.col
                    ));
                }
            };
            self.expect(
                &TokenKind::Colon,
                "attendu ':' après le nom de champ du motif",
            )?;
            let sub = self.parse_pattern()?;
            fields.push((f_name, sub));
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
            if self.check(&TokenKind::RBrace) {
                break;
            }
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le motif de déconstruction",
        )?;
        Ok(fields)
    }

    /// Après le début d'un motif entier : `..` / `..=` éventuel puis la fin.
    fn parse_pattern_range_tail(&mut self, start: i64) -> Result<Pattern, Diag> {
        let inclusive = if self.match_token(&TokenKind::DotDot) {
            false
        } else if self.match_token(&TokenKind::DotDotEqual) {
            true
        } else {
            return Ok(Pattern::Int(start));
        };
        let negative = self.match_token(&TokenKind::Minus);
        let tok = self.advance();
        let end = match tok.kind {
            TokenKind::IntLit(v) => {
                if negative {
                    -v
                } else {
                    v
                }
            }
            TokenKind::IntLitMinMagnitude if negative => i64::MIN,
            other => {
                return Err(format!(
                    "Fin d'intervalle entière attendue après '{}', trouvé {} à {}:{}",
                    if inclusive { "..=" } else { ".." },
                    other,
                    tok.line,
                    tok.col
                ));
            }
        };
        Ok(Pattern::IntRange {
            start,
            end,
            inclusive,
        })
    }

    /// Corps d'un bras de परीक्ष : un bloc, ou une expression seule (`=> a + 1`).
    fn parse_match_arm_body(&mut self) -> Result<Box<Expr>, Diag> {
        if self.check(&TokenKind::LBrace) {
            return Ok(Box::new(
                self.parse_block_expression("attendu '{' pour le corps du bras")?,
            ));
        }
        let expr = self.parse_expr(0)?;
        let span = expr.span;
        Ok(Box::new(Expr::new(
            ExprKind::Block {
                stmts: vec![Statement::new(StatementKind::Expr(expr), span)],
                has_value: true,
            },
            span,
        )))
    }

    /// `असमकालिक { ... }` sans poignée : tâche lancée puis jointe
    /// automatiquement (concurrence structurée).
    fn parse_async(&mut self) -> Result<StatementKind, Diag> {
        self.parse_async_with(None, Type::Int(IntKind::I64))
    }

    /// Corps d'un `असमकालिक` ; `task_var` = nom de la poignée pour
    /// `मान t = असमकालिक { ... };` (type `pratijna<T>`, `result_ty` = `T`).
    fn parse_async_with(
        &mut self,
        task_var: Option<String>,
        result_ty: Type,
    ) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'asamakalika'
        self.expect(&TokenKind::LBrace, "attendu '{' après 'असमकालिक'")?;
        let mut body = Vec::new();
        // Sécurité IR : le corps d'un 'असमकालिक' est abaissé dans une fonction
        // séparée — un 'त्यज' / 'पुनः' y serait un branchement vers un label
        // d'une autre fonction ; on le rejette à la parse avec un message clair.
        self.without_loops(|p| {
            while !p.check(&TokenKind::RBrace) && !p.check(&TokenKind::Eof) {
                body.push(p.parse_statement()?);
            }
            Ok(())
        })?;
        self.expect(&TokenKind::RBrace, "attendu '}' fermant le bloc 'असमकालिक'")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(StatementKind::Async {
            task_var,
            result_ty,
            body,
        })
    }

    fn parse_chan_send(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'preshaya'
        self.expect(&TokenKind::LParen, "attendu '(' après 'प्रेषय'")?;
        let channel = self.parse_expr(0)?;
        self.expect(&TokenKind::Comma, "attendu ',' entre le canal et la valeur")?;
        let expr = self.parse_expr(0)?;
        self.expect(&TokenKind::RParen, "attendu ')' après la valeur")?;
        self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après प्रेषय")?;
        Ok(StatementKind::ChanSend { channel, expr })
    }

    fn parse_expr_or_assign(&mut self, allow_value: bool) -> Result<StatementKind, Diag> {
        let expr = self.parse_expr(0)?;
        if self.match_token(&TokenKind::DotEqual) {
            // `r .= &x` (étape 9) : réaffectation de la référence elle-même.
            let rhs = self.parse_expr(0)?;
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après la réaffectation de référence",
            )?;
            return match expr.kind {
                ExprKind::Variable(_)
                | ExprKind::FieldAccess { .. }
                | ExprKind::IndexAccess { .. } => Ok(StatementKind::RefAssign {
                    place: expr,
                    expr: rhs,
                }),
                other => Err(invalid_assign_target(
                    &Expr::new(other, expr.span),
                    "réaffectation de référence",
                )),
            };
        }
        if self.match_token(&TokenKind::Equal) {
            let rhs = self.parse_expr(0)?;
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après l'assignation",
            )?;
            match expr.kind {
                ExprKind::Variable(name) => Ok(StatementKind::Assign { name, expr: rhs }),
                ExprKind::FieldAccess { object, field } => Ok(StatementKind::FieldAssign {
                    object: *object,
                    field,
                    expr: rhs,
                }),
                ExprKind::IndexAccess { array, index } => Ok(StatementKind::IndexAssign {
                    array: *array,
                    index: *index,
                    expr: rhs,
                }),
                other => Err(invalid_assign_target(
                    &Expr::new(other, expr.span),
                    "assignation",
                )),
            }
        } else if let Some(op) = self.parse_compound_op() {
            let rhs = self.parse_expr(0)?;
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après l'assignation composée",
            )?;
            self.assign_op_target(expr, op, rhs)
        } else if self.match_token(&TokenKind::PlusPlus) {
            self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après '++'")?;
            self.assign_op_target(expr, BinOp::Add, ExprKind::Number(1).into())
        } else if self.match_token(&TokenKind::MinusMinus) {
            self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après '--'")?;
            self.assign_op_target(expr, BinOp::Sub, ExprKind::Number(1).into())
        } else if allow_value && self.check(&TokenKind::RBrace) {
            // Dernière expression d'un bloc en expression, sans terminateur :
            // c'est la valeur du bloc.
            self.last_stmt_was_value = true;
            Ok(StatementKind::Expr(expr))
        } else {
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après l'instruction",
            )?;
            Ok(StatementKind::Expr(expr))
        }
    }

    /// Construit une assignation composée (`x op= e`, `x++`, `x--`) sur la cible
    /// analysée : variable, champ ou indice.
    fn assign_op_target(
        &mut self,
        expr: Expr,
        op: BinOp,
        rhs: Expr,
    ) -> Result<StatementKind, Diag> {
        match expr.kind {
            ExprKind::Variable(name) => Ok(StatementKind::AssignOp {
                name,
                op,
                expr: rhs,
            }),
            ExprKind::FieldAccess { object, field } => Ok(StatementKind::FieldAssignOp {
                object: *object,
                field,
                op,
                expr: rhs,
            }),
            ExprKind::IndexAccess { array, index } => Ok(StatementKind::IndexAssignOp {
                array: *array,
                index: *index,
                op,
                expr: rhs,
            }),
            other => Err(invalid_assign_target(
                &Expr::new(other, expr.span),
                "assignation composée",
            )),
        }
    }

    /// Reconnaît un opérateur d'assignation composée (`+=`, `-=`, …) et avance.
    fn parse_compound_op(&mut self) -> Option<BinOp> {
        let op = match self.peek_kind() {
            TokenKind::PlusEqual => BinOp::Add,
            TokenKind::MinusEqual => BinOp::Sub,
            TokenKind::StarEqual => BinOp::Mul,
            TokenKind::SlashEqual => BinOp::Div,
            TokenKind::PercentEqual => BinOp::Mod,
            TokenKind::BitAndEqual => BinOp::BitAnd,
            TokenKind::BitOrEqual => BinOp::BitOr,
            TokenKind::BitXorEqual => BinOp::BitXor,
            TokenKind::ShlEqual => BinOp::Shl,
            TokenKind::ShrEqual => BinOp::Shr,
            _ => return None,
        };
        self.advance();
        Some(op)
    }

    fn parse_scope(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'kshetram' / 'क्षेत्र'
        self.expect(&TokenKind::LBrace, "attendu '{' pour ouvrir le bloc 'क्षेत्र'")?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer le bloc 'क्षेत्र'")?;
        self.match_token(&TokenKind::Semicolon);
        Ok(StatementKind::Scope(body))
    }

    fn parse_var_decl(&mut self) -> Result<StatementKind, Diag> {
        // मान / mana : immuable ; परिवर्त्य / parivartya : réassignable.
        let mutable = self.advance().kind == TokenKind::Parivartya;
        let name_tok = self.advance();
        let first = match name_tok.kind {
            TokenKind::Ident(n) => Some(n),
            TokenKind::Kshetram => Some("क्षेत्र".to_string()),
            TokenKind::Underscore => None,
            other => {
                return Err(format!(
                    "Nom de variable attendu, trouvé {} à {}:{}",
                    other, name_tok.line, name_tok.col
                ));
            }
        };

        // Déconstruction d'un retour multiple : `mana a, b = f();`.
        if self.check(&TokenKind::Comma) {
            let mut names = vec![first];
            while self.match_token(&TokenKind::Comma) {
                let tok = self.advance();
                let name = match tok.kind {
                    TokenKind::Ident(n) => Some(n),
                    TokenKind::Kshetram => Some("क्षेत्र".to_string()),
                    TokenKind::Underscore => None,
                    other => {
                        return Err(format!(
                            "Nom de variable attendu dans la déconstruction, trouvé {} à {}:{}",
                            other, tok.line, tok.col
                        ));
                    }
                };
                names.push(name);
            }
            if self.check(&TokenKind::Colon) {
                let tok = self.peek().clone();
                return Err(format!(
                    "Erreur de syntaxe à {}:{} : une déconstruction `mana a, b = ...` ne s'annote pas ; les types viennent des retours de la fonction",
                    tok.line, tok.col
                ));
            }
            self.expect(
                &TokenKind::Equal,
                "attendu '=' pour initialiser la déconstruction",
            )?;
            let init = self.parse_expr(0)?;
            self.expect(
                &TokenKind::Semicolon,
                "attendu ';' ou '॥' après la déconstruction",
            )?;
            return Ok(StatementKind::TupleDecl {
                names,
                init,
                mutable,
            });
        }

        let Some(name) = first else {
            return Err(format!(
                "Erreur de syntaxe à {}:{} : '_' n'est permis que dans une déconstruction `mana a, _ = ...`",
                name_tok.line, name_tok.col
            ));
        };

        let mut ty = None;
        if self.check(&TokenKind::Arrow) {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur de syntaxe à {}:{} : l'annotation de type de la variable '{}' s'écrit avec ':' (ex. 'मान {}: पूर्णाङ्कः = ...') — '->' est réservé au type de retour",
                tok.line, tok.col, name, name
            ));
        }
        if self.match_token(&TokenKind::Colon) {
            ty = Some(self.parse_type()?);
        }

        self.expect(
            &TokenKind::Equal,
            "attendu '=' pour initialiser la variable",
        )?;

        // Tâche avec poignée : `मान t = असमकालिक { ... };`
        // (annotation optionnelle `मान t: प्रतिज्ञा = ...`).
        if self.check(&TokenKind::Asamakalika) {
            let result_ty = match &ty {
                Some(Type::Pratijna(elem)) => (**elem).clone(),
                Some(t) => {
                    return Err(format!(
                        "Erreur de type à {}:{} : la variable '{}' reçoit une tâche असमकालिक, son type doit être प्रतिज्ञा (pratijna), pas {}",
                        name_tok.line, name_tok.col, name, t
                    ));
                }
                None => Type::Int(IntKind::I64),
            };
            return self.parse_async_with(Some(name), result_ty);
        }

        let init = self.parse_expr(0)?;
        self.expect(
            &TokenKind::Semicolon,
            "attendu ';' ou '॥' après la déclaration",
        )?;

        Ok(StatementKind::VarDecl {
            name,
            ty,
            init,
            mutable,
        })
    }

    /// `यदि (cond) { … } अन्यथा { … }` en expression. Les bras sont des blocs ;
    /// `अन्यथा यदि …` imbrique un `यदि` dans le bras sinon.
    /// `const yadi (cond) { … } anyatha { … }` (P2 vague 4) : comme un
    /// `yadi`, mais la condition est constante et la branche morte est
    /// ignorée au typage comme au codegen.
    fn parse_const_if(&mut self) -> Result<Expr, Diag> {
        let start = self.peek_span();
        self.advance(); // consume 'const'
        let if_expr = self.parse_if()?;
        let (cond, then_branch, else_branch) = match if_expr.kind {
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => (cond, then_branch, else_branch),
            _ => unreachable!("parse_if ne produit que des ExprKind::If"),
        };
        Ok(Expr::new(
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            },
            start.to(self.prev_span()),
        ))
    }

    fn parse_if(&mut self) -> Result<Expr, Diag> {
        let start = self.peek_span();
        self.advance(); // consume 'yadi'

        let has_paren = self.match_token(&TokenKind::LParen);
        let cond = self.parse_expr(0)?;
        if has_paren {
            self.expect(&TokenKind::RParen, "attendu ')' après la condition du si")?;
        }

        // Le mot-clé 'tarhi' (तर्हि / then) est optionnel avant l'accolade
        self.match_token(&TokenKind::Tarhi);

        let then_branch = self.parse_block_expression("attendu '{' pour le bloc alors")?;

        let mut else_branch = None;
        if self.check(&TokenKind::Anyatha) {
            self.advance(); // consume 'anyatha'
            if self.check(&TokenKind::Yadi) {
                else_branch = Some(Box::new(self.nested(|p| p.parse_if())?));
            } else {
                else_branch = Some(Box::new(
                    self.parse_block_expression("attendu '{' pour le bloc sinon")?,
                ));
            }
        }

        Ok(Expr::new(
            ExprKind::If {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch,
            },
            start.to(self.prev_span()),
        ))
    }

    /// Bloc `{ … }` en expression. La dernière instruction peut être une
    /// expression sans terminateur : c'est la valeur du bloc.
    fn parse_block_expression(&mut self, missing: &str) -> Result<Expr, Diag> {
        let start = self.peek_span();
        self.expect(&TokenKind::LBrace, missing)?;
        let mut stmts = Vec::new();
        let mut has_value = false;
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            stmts.push(self.parse_statement_in(true)?);
            has_value = std::mem::take(&mut self.last_stmt_was_value);
        }
        self.expect(&TokenKind::RBrace, "attendu '}' fermant le bloc")?;
        Ok(Expr::new(
            ExprKind::Block { stmts, has_value },
            start.to(self.prev_span()),
        ))
    }

    /// `स्थगितम् { … }` / `defer { … }` (P2 vague 4) : enregistre un bloc
    /// exécuté à la sortie de la portée englobante. Le corps est analysé
    /// hors de toute boucle (`loop_depth` remis à 0) : `त्यज`/`पुनः` n'y
    /// sont légaux que dans une boucle imbriquée au corps lui-même.
    fn parse_defer(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'स्थगितम्' / 'defer'
        self.expect(&TokenKind::LBrace, "attendu '{' après 'स्थगितम्' (defer)")?;
        let mut body = Vec::new();
        self.without_loops(|p| {
            while !p.check(&TokenKind::RBrace) && !p.check(&TokenKind::Eof) {
                body.push(p.parse_statement()?);
            }
            Ok(())
        })?;
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le bloc 'स्थगितम्' (defer)",
        )?;
        self.match_token(&TokenKind::Semicolon);
        Ok(StatementKind::Defer { body })
    }

    /// `रक्षा (guard) (cond) anyatha { … }` (P2 vague 3) : garde à sortie
    /// abrupte — le bloc `else` s'exécute quand la condition est fausse.
    fn parse_guard(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'रक्षा' / 'guard'
        let has_paren = self.match_token(&TokenKind::LParen);
        let cond = self.parse_expr(0)?;
        if has_paren {
            self.expect(
                &TokenKind::RParen,
                "attendu ')' après la condition du garde (guard)",
            )?;
        }
        let is_else_ident = matches!(self.peek_kind(), TokenKind::Ident(s) if s == "else");
        if self.match_token(&TokenKind::Anyatha)
            || is_else_ident && {
                self.advance();
                true
            }
        {
            // 'anyatha' / 'else' consommé
        } else {
            let tok = self.peek().clone();
            return Err(format!(
                "Erreur à {}:{} : attendu 'अन्यथा' (else) après la condition du garde 'रक्षा' (guard)",
                tok.line, tok.col
            ));
        }
        self.expect(&TokenKind::LBrace, "attendu '{' pour le bloc else du garde")?;
        let mut else_body = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            else_body.push(self.parse_statement()?);
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant le bloc else du garde",
        )?;
        self.match_token(&TokenKind::Semicolon);
        Ok(StatementKind::Guard { cond, else_body })
    }

    fn parse_while(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'yavat'

        let has_paren = self.match_token(&TokenKind::LParen);
        let cond = self.parse_expr(0)?;
        if has_paren {
            self.expect(
                &TokenKind::RParen,
                "attendu ')' après la condition du tant que",
            )?;
        }

        self.expect(&TokenKind::LBrace, "attendu '{' pour le corps de la boucle")?;
        let mut body = Vec::new();
        // 'त्यज' / 'पुनः' sont licites dans le corps de cette boucle.
        self.loop_depth += 1;
        let body_result = (|| -> Result<(), Diag> {
            while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                body.push(self.parse_statement()?);
            }
            Ok(())
        })();
        self.loop_depth -= 1;
        body_result?;
        self.expect(&TokenKind::RBrace, "attendu '}' pour fermer la boucle")?;

        Ok(StatementKind::While { cond, body })
    }

    /// `निश्चयम्` / `assert(cond)` : la condition doit être évaluable en
    /// vérité (`सत्यम्` ou nombre).
    fn parse_assert(&mut self) -> Result<StatementKind, Diag> {
        let tok = self.advance(); // consume 'निश्चयम्' / 'assert'
        self.expect(
            &TokenKind::LParen,
            "attendu '(' après 'निश्चयम्' (nishchayam / assert)",
        )?;
        let cond = self.parse_expr(0)?;
        self.expect(
            &TokenKind::RParen,
            "attendu ')' après la condition de l'assertion",
        )?;
        self.expect(
            &TokenKind::Semicolon,
            "attendu ';' ou '॥' après l'assertion",
        )?;
        Ok(StatementKind::Assert {
            cond,
            line: tok.line,
            col: tok.col,
        })
    }

    fn parse_return(&mut self) -> Result<StatementKind, Diag> {
        self.advance(); // consume 'pratigaccha'
        let mut exprs = Vec::new();
        let is_from = |p: &Self| matches!(p.peek_kind(), TokenKind::Ident(s) if s == "from");
        if !self.check(&TokenKind::Semicolon) && !is_from(self) {
            exprs.push(self.parse_expr(0)?);
            while self.match_token(&TokenKind::Comma) {
                exprs.push(self.parse_expr(0)?);
            }
        }
        let target = if is_from(self) {
            self.advance(); // consume 'from'
            let tok = self.advance();
            let name = match tok.kind {
                TokenKind::Mukhyam => "main".to_string(),
                TokenKind::Ident(n) => n,
                other => {
                    return Err(format!(
                        "Nom de fonction cible attendu après 'from' dans 'प्रतिगच्छ', trouvé {} à {}:{}",
                        other, tok.line, tok.col
                    ));
                }
            };
            Some(name)
        } else {
            None
        };
        self.expect(&TokenKind::Semicolon, "attendu ';' ou '॥' après return")?;
        let expr = match exprs.len() {
            0 => None,
            1 => exprs.pop(),
            _ => {
                let span = exprs.first().unwrap().span.to(exprs.last().unwrap().span);
                Some(Expr::new(ExprKind::TupleLit(exprs), span))
            }
        };
        if let Some(target) = target {
            Ok(StatementKind::ReturnFrom { expr, target })
        } else {
            Ok(StatementKind::Return(expr))
        }
    }

    // Parsing d'expressions par précédence (Pratt), alignée sur Rust, du plus
    // fort au plus faible :
    //   unaire - ~  >  * / %  >  + -  >  << >>  >  &  >  ^  >  |
    //   >  comparaisons == != < <= > >= (NON associatives)  >  &&  >  ||
    /// Expression, intervalles compris : `a..b` et `a..=b` ne sont reconnus
    /// qu'au niveau le plus bas (pas dans un opérande), et ne s'enchaînent pas.
    ///
    /// Point de passage de toute expression imbriquée (arguments, indices,
    /// parenthèses, bras) : chaque passage descend d'un niveau.
    fn parse_expr(&mut self, min_bp: u8) -> Result<Expr, Diag> {
        self.nested(|p| p.parse_expr_inner(min_bp))
    }

    fn parse_expr_inner(&mut self, min_bp: u8) -> Result<Expr, Diag> {
        let lhs = self.parse_binary_expr(min_bp)?;
        if min_bp == 0 && matches!(self.peek_kind(), TokenKind::DotDot | TokenKind::DotDotEqual) {
            let inclusive = self.advance().kind == TokenKind::DotDotEqual;
            // Borne de fin omise (`a..`, `a..=`) si un terminateur suit.
            let end = if matches!(
                self.peek_kind(),
                TokenKind::RBracket
                    | TokenKind::RBrace
                    | TokenKind::Comma
                    | TokenKind::Semicolon
                    | TokenKind::Eof
            ) {
                None
            } else {
                Some(Box::new(self.parse_binary_expr(0)?))
            };
            let span = end
                .as_ref()
                .map(|e| lhs.span.to(e.span))
                .unwrap_or(lhs.span);
            return Ok(Expr::new(
                ExprKind::Range {
                    start: Some(Box::new(lhs)),
                    end,
                    inclusive,
                },
                span,
            ));
        }
        Ok(lhs)
    }

    /// Chaîne d'opérateurs binaires. Chaque maillon enveloppe `lhs` d'un
    /// niveau de plus (associativité à gauche : `a + b + c` lit
    /// `(a + b) + c`) sans récursion du parseur — d'où le comptage explicite,
    /// restauré ici à la sortie.
    fn parse_binary_expr(&mut self, min_bp: u8) -> Result<Expr, Diag> {
        let depth_before = self.depth;
        let result = self.parse_binary_chain(min_bp);
        self.depth = depth_before;
        result
    }

    fn parse_binary_chain(&mut self, min_bp: u8) -> Result<Expr, Diag> {
        let mut lhs = self.parse_unary()?;
        // Vrai si `lhs` est une comparaison construite dans CETTE boucle :
        // `a < b < c` / `a == b == c` sont rejetés (écrire `(a < b) == c`).
        let mut lhs_is_comparison = false;

        loop {
            let op_tok = self.peek().clone();
            let (op, l_bp, r_bp) = match op_tok.kind {
                TokenKind::LogicalOr => (BinOp::Or, 1, 2),
                TokenKind::LogicalAnd => (BinOp::And, 3, 4),
                TokenKind::EqualEqual => (BinOp::Eq, 5, 6),
                TokenKind::BangEqual => (BinOp::Ne, 5, 6),
                TokenKind::DotEqEq => (BinOp::RefEq, 5, 6),
                TokenKind::DotBangEq => (BinOp::RefNe, 5, 6),
                TokenKind::Less => (BinOp::Lt, 5, 6),
                TokenKind::LessEqual => (BinOp::Le, 5, 6),
                TokenKind::Greater => (BinOp::Gt, 5, 6),
                TokenKind::GreaterEqual => (BinOp::Ge, 5, 6),
                TokenKind::BitOr => (BinOp::BitOr, 7, 8),
                TokenKind::BitXor => (BinOp::BitXor, 9, 10),
                TokenKind::BitAnd => (BinOp::BitAnd, 11, 12),
                TokenKind::Shl => (BinOp::Shl, 13, 14),
                TokenKind::Shr => (BinOp::Shr, 13, 14),
                TokenKind::Plus => (BinOp::Add, 15, 16),
                TokenKind::Minus => (BinOp::Sub, 15, 16),
                TokenKind::Star => (BinOp::Mul, 17, 18),
                TokenKind::Slash => (BinOp::Div, 17, 18),
                TokenKind::Percent => (BinOp::Mod, 17, 18),
                _ => break,
            };

            if l_bp < min_bp {
                break;
            }

            let is_comparison = matches!(
                op,
                BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::RefEq
                    | BinOp::RefNe
            );
            if is_comparison && lhs_is_comparison {
                return Err(format!(
                    "Erreur de syntaxe à {}:{} : les opérateurs de comparaison ne sont pas associatifs ('a < b < c' est interdit) — utilisez des parenthèses ou '&&'",
                    op_tok.line, op_tok.col
                ));
            }

            self.advance(); // consume operator
            self.enter_depth()?;
            let rhs = self.parse_binary_expr(r_bp)?;
            let span = lhs.span.to(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
                span,
            );
            lhs_is_comparison = is_comparison;
        }

        Ok(lhs)
    }

    /// Opérateurs unaires préfixes `-` et `~` : ils lient plus fort que tout
    /// opérateur binaire (`-a * b` = `(-a) * b`) mais moins que les suffixes
    /// (`-a.b` = `-(a.b)`, `-t[i]` = `-(t[i])`). Le moins appliqué à un
    /// littéral est plié (`-5` → Number(-5)), ce qui permet d'écrire
    /// `-9223372036854775808` (i64::MIN).
    fn parse_unary(&mut self) -> Result<Expr, Diag> {
        let depth_before = self.depth;
        let result = self.parse_unary_casts();
        self.depth = depth_before;
        result
    }

    /// Opérande unaire puis ses conversions `as` : chaque conversion emballe
    /// l'expression d'un niveau de plus, sans récursion du parseur — le
    /// comptage est restauré par [`Parser::parse_unary`].
    fn parse_unary_casts(&mut self) -> Result<Expr, Diag> {
        let mut expr = self.parse_unary_operand()?;
        // Conversions explicites `as` (vérifiée en mode debug) et `as!` (jamais
        // vérifiée) : plus serrées que tout opérateur binaire (`a + b as u8`
        // = `a + (b as u8)`), plus lâches que les unaires (`-x as u8` =
        // `(-x) as u8`). Elles s'enchaînent : `x as u32 as f32`.
        loop {
            let checked = match self.peek_kind() {
                TokenKind::As => true,
                TokenKind::AsBang => false,
                _ => break,
            };
            self.advance();
            self.enter_depth()?;
            let ty = self.parse_type()?;
            let span = expr.span.to(self.prev_span());
            expr = Expr::new(
                ExprKind::Cast {
                    expr: Box::new(expr),
                    ty,
                    checked,
                },
                span,
            );
        }
        Ok(expr)
    }

    /// Opérande d'un opérateur binaire : un préfixe unaire (qui imbrique son
    /// opérande d'un niveau) ou un primaire.
    fn parse_unary_operand(&mut self) -> Result<Expr, Diag> {
        match self.peek_kind() {
            TokenKind::Minus => {
                let minus = self.peek_span();
                self.advance();
                if self.check(&TokenKind::IntLitMinMagnitude) {
                    let lit = self.peek_span();
                    self.advance();
                    return Ok(Expr::new(ExprKind::Number(i64::MIN), minus.to(lit)));
                }
                let inner = self.nested(|p| p.parse_unary_operand())?;
                let span = minus.to(inner.span);
                let kind = match inner.kind {
                    ExprKind::Number(n) if n != i64::MIN => ExprKind::Number(-n),
                    ExprKind::FloatLit { value, text } => ExprKind::FloatLit {
                        value: -value,
                        // Le signe fait partie du texte : la valeur d'un
                        // littéral destiné à `f32` est relue depuis lui à
                        // l'émission (un texte « sans signe » la perdrait).
                        text: text
                            .strip_prefix('-')
                            .map_or_else(|| format!("-{text}"), |s| s.to_string())
                            .into(),
                    },
                    other => ExprKind::Unary {
                        op: UnOp::Neg,
                        expr: Box::new(Expr::new(other, inner.span)),
                    },
                };
                Ok(Expr::new(kind, span))
            }
            TokenKind::Bang => {
                let bang = self.peek_span();
                self.advance();
                let inner = self.nested(|p| p.parse_unary_operand())?;
                let span = bang.to(inner.span);
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnOp::Not,
                        expr: Box::new(inner),
                    },
                    span,
                ))
            }
            TokenKind::BitAnd => {
                // `&emplacement` (étape 9) : référence vers un stockage.
                let amp = self.peek_span();
                self.advance();
                let inner = self.nested(|p| p.parse_unary_operand())?;
                let span = amp.to(inner.span);
                Ok(Expr::new(ExprKind::RefOf(Box::new(inner)), span))
            }
            TokenKind::BitNot => {
                let tilde = self.peek_span();
                self.advance();
                let inner = self.nested(|p| p.parse_unary_operand())?;
                let span = tilde.to(inner.span);
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnOp::BitNot,
                        expr: Box::new(inner),
                    },
                    span,
                ))
            }
            _ => self.parse_primary(),
        }
    }

    /// Primaire, puis ses suffixes. Chaque suffixe (`.f`, `.m(…)`, `[i]`,
    /// `(…)`) enveloppe l'expression d'un niveau de plus sans récursion du
    /// parseur : compté dans la boucle, restauré ici.
    fn parse_primary(&mut self) -> Result<Expr, Diag> {
        let depth_before = self.depth;
        let result = self.parse_primary_postfixes();
        self.depth = depth_before;
        result
    }

    fn parse_primary_postfixes(&mut self) -> Result<Expr, Diag> {
        let mut expr = self.parse_base_primary()?;

        // Postfix loop : .field, .method(...) ou [index]
        loop {
            if self.match_token(&TokenKind::Dot) {
                self.enter_depth()?;
                let member_tok = self.advance();
                let member_name = match member_tok.kind {
                    TokenKind::Ident(n) => n,
                    other => {
                        return Err(format!(
                            "Nom de champ ou de méthode attendu après '.', trouvé {} à {}:{}",
                            other, member_tok.line, member_tok.col
                        ));
                    }
                };

                let type_args = self.try_parse_method_generic_args().unwrap_or_default();
                if self.match_token(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expr(0)?);
                            if !self.match_token(&TokenKind::Comma) {
                                break;
                            }
                            // Virgule finale acceptée (`a.m(x,)`), comme
                            // dans `parse_call_args`.
                            if self.check(&TokenKind::RParen) {
                                break;
                            }
                        }
                    }
                    self.expect(
                        &TokenKind::RParen,
                        "attendu ')' après les arguments de méthode",
                    )?;
                    let span = expr.span.to(self.prev_span());
                    expr = Expr::new(
                        ExprKind::MethodCall {
                            object: Box::new(expr),
                            method: member_name,
                            type_args,
                            args,
                        },
                        span,
                    );
                } else {
                    let span = expr.span.to(self.prev_span());
                    expr = Expr::new(
                        ExprKind::FieldAccess {
                            object: Box::new(expr),
                            field: member_name,
                        },
                        span,
                    );
                }
            } else if self.check(&TokenKind::LParen) {
                // Appel indirect `(callee)(args)` (P2 vague 6) : le callee
                // n'est pas un simple nom (déjà consommé par parse_name_tail).
                self.enter_depth()?;
                self.advance(); // '('
                let mut args = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        args.push(self.parse_expr(0)?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                        // Virgule finale acceptée (`(f)(x,)`), comme dans
                        // `parse_call_args`.
                        if self.check(&TokenKind::RParen) {
                            break;
                        }
                    }
                }
                self.expect(
                    &TokenKind::RParen,
                    "attendu ')' après les arguments de l'appel indirect",
                )?;
                let span = expr.span.to(self.prev_span());
                expr = Expr::new(
                    ExprKind::CallValue {
                        callee: Box::new(expr),
                        args,
                    },
                    span,
                );
            } else if self.match_token(&TokenKind::LBracket) {
                self.enter_depth()?;
                // Tranche complète ou borne de début omise (étape 10) :
                // `arr[:]`, `arr[..b]`, `arr[..=b]`, `arr[..]`.
                let index = if self.match_token(&TokenKind::Colon) {
                    Expr::new(
                        ExprKind::Range {
                            start: None,
                            end: None,
                            inclusive: false,
                        },
                        expr.span,
                    )
                } else if matches!(self.peek_kind(), TokenKind::DotDot | TokenKind::DotDotEqual) {
                    let inclusive = self.advance().kind == TokenKind::DotDotEqual;
                    let end = if self.check(&TokenKind::RBracket) {
                        None
                    } else {
                        Some(Box::new(self.parse_expr(0)?))
                    };
                    Expr::new(
                        ExprKind::Range {
                            start: None,
                            end,
                            inclusive,
                        },
                        expr.span,
                    )
                } else {
                    self.parse_expr(0)?
                };
                self.expect(&TokenKind::RBracket, "attendu ']' après l'index du tableau")?;
                let span = expr.span.to(self.prev_span());
                expr = Expr::new(
                    ExprKind::IndexAccess {
                        array: Box::new(expr),
                        index: Box::new(index),
                    },
                    span,
                );
            } else {
                break;
            }
        }

        Ok(expr)
    }

    /// Un primaire : sa nature, et la portion de source qui va de son premier
    /// jeton au dernier (parenthèses comprises).
    fn parse_base_primary(&mut self) -> Result<Expr, Diag> {
        let start = self.peek_span();
        let kind = self.parse_base_primary_kind()?;
        let span = start.to(self.prev_span());
        Ok(Expr::new(kind, span))
    }

    /// Tente `(params) => corps` (P2 vague 6) avec retour-arrière complet
    /// en cas d'échec (expression parenthésée ordinaire). Exception : une
    /// erreur d'imbrication trop profonde est PROPAGÉE, pas avalée — sinon
    /// le reparse en expression parenthésée produisait un diagnostic
    /// trompeur (« attendu ';' … trouvé => ») à la place de la vraie cause.
    fn try_parse_lambda(&mut self) -> Result<Option<ExprKind>, Diag> {
        let saved_pos = self.pos;
        let saved_pending = self.pending_tok.clone();
        let saved_depth = self.depth;
        // Le '(' est déjà consommé par l'appelant (bras LParen).
        let attempt = (|| -> Result<ExprKind, Diag> {
            let mut dummy_tp = Vec::new();
            let params = self.parse_params(true, &mut dummy_tp)?;
            self.expect(
                &TokenKind::RParen,
                "attendu ')' après les paramètres de la lambda",
            )?;
            if !self.match_token(&TokenKind::FatArrow) {
                return Err("pas une lambda".to_string());
            }
            let body = self.parse_expr(0)?;
            Ok(ExprKind::Lambda {
                params,
                body: Box::new(body),
            })
        })();
        match attempt {
            Ok(kind) => Ok(Some(kind)),
            Result::Err(e) => {
                self.pos = saved_pos;
                self.pending_tok = saved_pending;
                self.depth = saved_depth;
                if e.to_string().contains("imbrication trop profonde") {
                    Err(e)
                } else {
                    Ok(None)
                }
            }
        }
    }

    fn parse_base_primary_kind(&mut self) -> Result<ExprKind, Diag> {
        // यदि, परीक्ष et un bloc nu sont des expressions ; ils gèrent eux-mêmes
        // leur position.
        match self.peek_kind() {
            TokenKind::Ident(s) if s == "const" => {
                // `const yadi …` : le jeton suivant doit être le यदि.
                let next_is_yadi = matches!(
                    self.tokens.get(self.pos + 1).map(|t| &t.kind),
                    Some(TokenKind::Yadi)
                );
                if next_is_yadi {
                    return Ok(self.parse_const_if()?.kind);
                }
                // Sinon `const` suit le chemin ordinaire (erreur d'expression).
                let tok = self.advance();
                return Err(format!(
                    "Expression attendue, trouvé {} à {}:{}",
                    tok.kind, tok.line, tok.col
                ));
            }
            TokenKind::Yadi => return Ok(self.parse_if()?.kind),
            TokenKind::Pariksha => return Ok(self.parse_match()?.kind),
            TokenKind::LBrace => return Ok(self.parse_block_expression("attendu '{'")?.kind),
            _ => {}
        }
        let tok = self.advance();
        match tok.kind {
            TokenKind::IntLit(val) => Ok(ExprKind::Number(val)),
            TokenKind::IntLitU64(val) => Ok(ExprKind::BigInt(val)),
            // Seul, 2^63 est une constante `u64` ; précédé de '-', c'est i64.MIN.
            TokenKind::IntLitMinMagnitude => Ok(ExprKind::BigInt(1u64 << 63)),
            TokenKind::FloatLit { value, text } => Ok(ExprKind::FloatLit {
                value,
                text: text.into(),
            }),
            TokenKind::StringLit(s) => Ok(ExprKind::StringLit(s)),
            TokenKind::Satyam => Ok(ExprKind::BoolLit(true)),
            TokenKind::Null => Ok(ExprKind::Null),
            TokenKind::Mithya => Ok(ExprKind::BoolLit(false)),
            TokenKind::Idam => Ok(ExprKind::Idam),
            TokenKind::Kshetram => Ok(ExprKind::Variable("क्षेत्र".to_string())),
            TokenKind::LBracket => {
                if self.check(&TokenKind::RBracket) {
                    self.advance();
                    return Ok(ExprKind::ArrayLit(Vec::new()));
                }
                let first = self.parse_expr(0)?;
                // `[val; count]` (P2 vague 2) : initialisation par répétition.
                if self.match_token(&TokenKind::Semicolon) {
                    let count = self.parse_expr(0)?;
                    self.expect(
                        &TokenKind::RBracket,
                        "attendu ']' après le compte de la répétition '[val; count]'",
                    )?;
                    return Ok(ExprKind::RepeatLit {
                        value: Box::new(first),
                        count: Box::new(count),
                    });
                }
                let mut elements = vec![first];
                while self.match_token(&TokenKind::Comma) {
                    if self.check(&TokenKind::RBracket) {
                        break;
                    }
                    elements.push(self.parse_expr(0)?);
                }
                self.expect(&TokenKind::RBracket, "attendu ']' pour fermer le tableau")?;
                Ok(ExprKind::ArrayLit(elements))
            }
            TokenKind::Mudraya => {
                // मुद्रय(...) correspond à mudraya(args...)
                self.expect(&TokenKind::LParen, "attendu '(' après 'मुद्रय'")?;
                let mut args = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        args.push(self.parse_expr(0)?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                        // Virgule finale acceptée (`मुद्रय("%d", x,)`).
                        if self.check(&TokenKind::RParen) {
                            break;
                        }
                    }
                }
                self.expect(
                    &TokenKind::RParen,
                    "attendu ')' après les arguments de मुद्रय",
                )?;
                Ok(ExprKind::Call {
                    func: "mudraya".to_string(),
                    type_args: Vec::new(),
                    args,
                })
            }
            TokenKind::Pratikshasva => {
                self.expect(&TokenKind::LParen, "attendu '(' après 'प्रतीक्षस्व'")?;
                let e = self.parse_expr(0)?;
                self.expect(
                    &TokenKind::RParen,
                    "attendu ')' après l'expression de प्रतीक्षस्व",
                )?;
                Ok(ExprKind::Await(Box::new(e)))
            }
            TokenKind::Svikuru => {
                self.expect(&TokenKind::LParen, "attendu '(' après 'स्वीकुरु'")?;
                let ch = self.parse_expr(0)?;
                self.expect(&TokenKind::RParen, "attendu ')' après le canal de स्वीकुरु")?;
                Ok(ExprKind::ChanRecv(Box::new(ch)))
            }
            TokenKind::Samarpana => {
                if self.match_token(&TokenKind::LParen) {
                    self.expect(&TokenKind::RParen, "attendu ')' après 'समर्पण'")?;
                }
                Ok(ExprKind::Call {
                    func: "samarpana".to_string(),
                    type_args: Vec::new(),
                    args: Vec::new(),
                })
            }
            TokenKind::Matra => {
                self.expect(
                    &TokenKind::LParen,
                    "attendu '(' après 'मात्रा' (matra / sizeof)",
                )?;
                let ty = self.parse_type()?;
                self.expect(
                    &TokenKind::RParen,
                    "attendu ')' après le type dans 'मात्रा' (matra / sizeof)",
                )?;
                Ok(ExprKind::SizeOf { ty })
            }
            TokenKind::Visthapanam => {
                self.expect(
                    &TokenKind::LParen,
                    "attendu '(' après 'विस्थापनम्' (visthapanam / offsetof)",
                )?;
                let ty = self.parse_type()?;
                if !matches!(
                    ty,
                    Type::Custom(_) | Type::Generic { .. } | Type::TypeParam(_)
                ) {
                    return Err(format!(
                        "Erreur de syntaxe : 'विस्थापनम्' (visthapanam / offsetof) attend une structure en premier argument, trouvé '{}'",
                        ty
                    ));
                }
                self.expect(
                    &TokenKind::Comma,
                    "attendu ',' après le type dans 'विस्थापनम्' (visthapanam / offsetof)",
                )?;
                let field_tok = self.advance();
                let field = match field_tok.kind {
                    TokenKind::Ident(n) => n,
                    other => {
                        return Err(format!(
                            "Nom de champ attendu dans 'विस्थापनम्' (visthapanam / offsetof), trouvé {} à {}:{}",
                            other, field_tok.line, field_tok.col
                        ));
                    }
                };
                self.expect(
                    &TokenKind::RParen,
                    "attendu ')' après le champ dans 'विस्थापनम्' (visthapanam / offsetof)",
                )?;
                Ok(ExprKind::OffsetOf { ty, field })
            }
            TokenKind::Ident(name) => self.parse_name_tail(name, false),
            // `::nom` : déclaration de l'espace global, désignée explicitement.
            TokenKind::DoubleColon => {
                let tok = self.advance();
                match tok.kind {
                    TokenKind::Ident(name) => self.parse_name_tail(name, true),
                    other => Err(format!(
                        "Nom attendu après '::' (espace global), trouvé {} à {}:{}",
                        other, tok.line, tok.col
                    )),
                }
            }
            TokenKind::LParen => {
                let lambda = self.try_parse_lambda()?;
                if let Some(lambda) = lambda {
                    return Ok(lambda);
                }
                let inner = self.parse_expr(0)?;
                self.expect(&TokenKind::RParen, "attendu ')' fermante")?;
                Ok(inner.kind)
            }
            other => Err(format!(
                "Expression attendue, trouvé {} à {}:{}",
                other, tok.line, tok.col
            )),
        }
    }

    /// Suite d'un nom en expression : `nom`, `nom::suite`, un appel `nom(…)`
    /// ou une instanciation `Nom { … }`.
    ///
    /// `a::b(…)` est syntaxiquement ambigu : variante d'une जाति `a`, ou
    /// fonction `b` de l'espace de noms `a`. Le parseur tranche sur la forme
    /// — une variante qui transporte une valeur a exactement une expression
    /// entre parenthèses — et reconnaît un appel à un argument dans
    /// [`crate::resolve`], qui connaît les déclarations.
    ///
    /// `global` : le nom est précédé de `::` et désigne l'espace global ; il
    /// garde cette marque (les noms d'expressions sont résolus plus tard).
    fn try_parse_method_generic_args(&mut self) -> Option<Vec<Type>> {
        if !self.check(&TokenKind::Less) {
            return None;
        }
        let saved_pos = self.pos;
        let saved_pending = self.pending_tok.clone();
        self.advance(); // consume '<'
        if let Ok(args) = self.parse_type_args()
            && self.check(&TokenKind::LParen)
        {
            return Some(args);
        }
        self.pos = saved_pos;
        self.pending_tok = saved_pending;
        None
    }

    fn parse_variant_tail(
        &mut self,
        enum_name: String,
        type_args: Vec<Type>,
    ) -> Result<ExprKind, Diag> {
        let e_tok = self.advance();
        let variant = match token_to_name(&e_tok) {
            Some(n) => n,
            None => {
                return Err(format!(
                    "Nom de variante attendu après '::', trouvé {} à {}:{}",
                    e_tok.kind, e_tok.line, e_tok.col
                ));
            }
        };
        let payload = if self.match_token(&TokenKind::LParen) {
            let mut args = self.parse_call_args()?;
            if args.len() != 1 {
                return Err(format!(
                    "Une variante de जाति transporte exactement une valeur, {} reçues à {}:{}",
                    args.len(),
                    e_tok.line,
                    e_tok.col
                ));
            }
            Some(Box::new(args.pop().expect("une valeur")))
        } else {
            None
        };
        Ok(ExprKind::EnumVariant {
            enum_name,
            type_args,
            variant,
            payload,
        })
    }

    fn parse_name_tail(&mut self, name: String, global: bool) -> Result<ExprKind, Diag> {
        let name = if global { format!("::{}", name) } else { name };
        if self.match_token(&TokenKind::DoubleColon) {
            let v_tok = self.advance();
            let second = match token_to_name(&v_tok) {
                Some(n) => n,
                None => {
                    return Err(format!(
                        "Nom de variante attendu après '::', trouvé {} à {}:{}",
                        v_tok.kind, v_tok.line, v_tok.col
                    ));
                }
            };
            let qualified = format!("{}::{}", name, second);
            // `a::b::v` : espace de noms `a`, जाति `b`, variante `v`.
            if self.match_token(&TokenKind::DoubleColon) {
                return self.parse_variant_tail(qualified, Vec::new());
            }
            if let Some(type_args) = self.try_parse_generic_args() {
                if self.match_token(&TokenKind::DoubleColon) {
                    return self.parse_variant_tail(qualified, type_args);
                }
                if self.check(&TokenKind::LBrace) && self.looks_like_struct_init() {
                    return self.parse_struct_init(qualified, type_args);
                }
                if self.match_token(&TokenKind::LParen) {
                    let args = self.parse_call_args()?;
                    return Ok(ExprKind::Call {
                        func: qualified,
                        type_args,
                        args,
                    });
                }
            }
            if self.check(&TokenKind::LBrace) && self.looks_like_struct_init() {
                return self.parse_struct_init(qualified, Vec::new());
            }
            if self.match_token(&TokenKind::LParen) {
                let mut args = self.parse_call_args()?;
                return if args.len() == 1 {
                    Ok(ExprKind::EnumVariant {
                        enum_name: name,
                        type_args: Vec::new(),
                        variant: second,
                        payload: Some(Box::new(args.pop().expect("un argument"))),
                    })
                } else {
                    Ok(ExprKind::Call {
                        func: qualified,
                        type_args: Vec::new(),
                        args,
                    })
                };
            }
            return Ok(ExprKind::EnumVariant {
                enum_name: name,
                type_args: Vec::new(),
                variant: second,
                payload: None,
            });
        }
        if let Some(type_args) = self.try_parse_generic_args() {
            if self.match_token(&TokenKind::DoubleColon) {
                return self.parse_variant_tail(name, type_args);
            }
            if self.check(&TokenKind::LBrace) && self.looks_like_struct_init() {
                return self.parse_struct_init(name, type_args);
            }
            if self.match_token(&TokenKind::LParen) {
                let args = self.parse_call_args()?;
                return Ok(ExprKind::Call {
                    func: name,
                    type_args,
                    args,
                });
            }
        }
        if self.match_token(&TokenKind::LParen) {
            let args = self.parse_call_args()?;
            return Ok(ExprKind::Call {
                func: name,
                type_args: Vec::new(),
                args,
            });
        }
        if self.check(&TokenKind::LBrace) && self.looks_like_struct_init() {
            return self.parse_struct_init(name, Vec::new());
        }
        Ok(ExprKind::Variable(name))
    }

    /// Liste d'arguments `( a, b, … )`, éventuellement vide.
    fn parse_call_args(&mut self) -> Result<Vec<Expr>, Diag> {
        let mut args = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                args.push(self.parse_expr(0)?);
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
                // Virgule finale acceptée (`f(a,)`), cohérente avec les
                // littéraux de tableau et l'instanciation de रूपम्.
                if self.check(&TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "attendu ')' après les arguments")?;
        Ok(args)
    }

    /// `Nom { champ: valeur, … }`, le `{` étant déjà consommé par l'appelant.
    fn parse_struct_init(&mut self, name: String, type_args: Vec<Type>) -> Result<ExprKind, Diag> {
        self.advance(); // consume '{'
        let mut fields = Vec::new();
        if !self.check(&TokenKind::RBrace) {
            loop {
                let f_tok = self.advance();
                let f_name = match f_tok.kind {
                    TokenKind::Ident(n) => n,
                    other => {
                        return Err(format!(
                            "Nom de champ attendu, trouvé {} à {}:{}",
                            other, f_tok.line, f_tok.col
                        ));
                    }
                };
                self.expect(&TokenKind::Colon, "attendu ':' après le nom de champ")?;
                let f_expr = self.parse_expr(0)?;
                fields.push((f_name, f_expr));
                if !self.match_token(&TokenKind::Comma) {
                    self.match_token(&TokenKind::Semicolon);
                    if self.check(&TokenKind::RBrace) {
                        break;
                    }
                    // Deux champs sans séparateur (`Pt { x: 1 y: 2 }`) sont
                    // une erreur — comme dans les appels (`parse_call_args`).
                    let tok = self.peek().clone();
                    return Err(format!(
                        "Erreur de syntaxe à {}:{} : attendu ',' entre les champs de '{}' (ou '}}' pour fermer l'instanciation)",
                        tok.line, tok.col, name
                    ));
                }
                // Virgule finale acceptée (`Pt { x: 1, }`).
                if self.check(&TokenKind::RBrace) {
                    break;
                }
            }
        }
        self.expect(
            &TokenKind::RBrace,
            "attendu '}' fermant l'instanciation de structure",
        )?;
        Ok(ExprKind::StructInit {
            name,
            type_args,
            fields,
        })
    }

    fn looks_like_struct_init(&self) -> bool {
        let next_pos = self.pos + 1;
        if next_pos >= self.tokens.len() {
            return false;
        }
        match &self.tokens[next_pos].kind {
            TokenKind::RBrace => true,
            TokenKind::Ident(_) => {
                let next2 = next_pos + 1;
                next2 < self.tokens.len() && self.tokens[next2].kind == TokenKind::Colon
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Analyse une expression sur un thread à grande pile, comme le pilote
    /// `agnic` : en debug, quelques centaines de niveaux d'imbrication
    /// dépassent la pile par défaut (2 Mio) des threads de test.
    fn expr_of(code: &str) -> Result<Expr, Diag> {
        let code = code.to_string();
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(move || {
                let tokens = crate::lexer::Lexer::new(&code).tokenize()?;
                Parser::new(tokens).parse_expr(0)
            })
            .unwrap()
            .join()
            .unwrap()
    }

    /// Analyse un corps de fonction sur un thread à grande pile (cf.
    /// [`expr_of`]) et rend l'erreur attendue avec le texte du source (le
    /// registre des sources est local au thread qui a lexé).
    fn body_err(body: &str) -> (Diag, String) {
        let code = format!("karyam m() -> purnanka {{ {body} }}");
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(move || {
                let tokens = crate::lexer::Lexer::new(&code).tokenize().unwrap();
                let err = Parser::new(tokens)
                    .parse_program()
                    .expect_err("accepté à tort");
                (err, code)
            })
            .unwrap()
            .join()
            .unwrap()
    }

    #[test]
    fn test_empty_token_stream_does_not_panic() {
        // Un appelant de la bibliothèque peut passer un vecteur vide ou non
        // terminé par `Eof` : le parseur ne doit jamais paniquer.
        let mut parser = Parser::new(Vec::new());
        let prog = parser.parse_program().expect("programme vide");
        assert!(prog.functions.is_empty());
        let tokens = crate::lexer::Lexer::new("karyam").tokenize().unwrap();
        let mut parser = Parser::new(tokens[..tokens.len() - 1].to_vec());
        assert!(parser.parse_program().is_err());
    }

    #[test]
    fn test_nesting_depth_is_bounded_without_stack_overflow() {
        // Chaque forme d'imbrication profonde est rejetée par un diagnostic
        // (et non par un débordement de pile) : parenthèses, chaîne
        // d'opérateurs (arbre accroché à gauche), préfixes, conversions,
        // suffixes, types, motifs et corps de blocs.
        let expect_too_deep = |err: Diag, what: &str| {
            assert!(
                err.contains("imbrication trop profonde"),
                "{what} : message inattendu : {err}"
            );
        };
        expect_too_deep(
            expr_of(&("(".repeat(1100) + "1" + &")".repeat(1100))).unwrap_err(),
            "parenthèses",
        );
        expect_too_deep(
            expr_of(&("1 + ".repeat(1100) + "1")).unwrap_err(),
            "opérateurs",
        );
        expect_too_deep(expr_of(&("- ".repeat(1100) + "1")).unwrap_err(), "préfixes");
        expect_too_deep(
            expr_of(&format!("1{}", " as purnanka".repeat(1100))).unwrap_err(),
            "conversions",
        );
        expect_too_deep(
            expr_of(&format!("a{}", ".f".repeat(1100))).unwrap_err(),
            "suffixes",
        );
        expect_too_deep(
            body_err(&format!(
                "mana x: {}purnanka{} = 0;",
                "shreni[".repeat(1100),
                "]".repeat(1100)
            ))
            .0,
            "types",
        );
        expect_too_deep(
            body_err(&format!(
                "mana i = 0; pariksha i {{ {}_{} => 0, _ => 1 }}",
                "A { f: ".repeat(1100),
                " }".repeat(1100)
            ))
            .0,
            "motifs",
        );
        expect_too_deep(
            body_err(&format!("{}{}", "{".repeat(1100), "}".repeat(1100))).0,
            "blocs",
        );
    }

    #[test]
    fn test_nesting_depth_allows_deep_programs_and_is_restored_on_backtrack() {
        // Une imbrication profonde mais sous la limite passe (1 000
        // parenthèses, soit ~1 000 unités)…
        let ok = "(".repeat(1000) + "1" + &")".repeat(1000);
        assert!(expr_of(&ok).is_ok());
        // …et le compteur est bien restauré par les tentatives avortées
        // (lambda `(a) =>` tentée puis repliée en expression parenthésée) :
        // sinon la profondeur s'accumulerait et ce programme (600 unités)
        // serait refusé.
        let shallower = "(".repeat(500) + "1" + &")".repeat(500);
        let code = "(a) + ".repeat(100) + &shallower;
        assert!(expr_of(&code).is_ok(), "profondeur non restaurée");
        // Le premier dépassement rend bien un diagnostic, le second aussi.
        let too_deep = "(".repeat(1100) + "1" + &")".repeat(1100);
        for _ in 0..2 {
            assert!(expr_of(&too_deep).is_err());
        }
        assert!(expr_of(&ok).is_ok());
    }

    #[test]
    fn test_invalid_assignment_target_is_described_and_pointed() {
        let (err, text) = body_err("1 + 2 = x;");
        assert!(err.message.contains("une opération binaire"), "{err}");
        assert!(
            !err.message.contains("ExprKind") && !err.message.contains("Span {"),
            "{err}"
        );
        // L'annotation principale couvre la cible (`1 + 2`), pas le `;`.
        let (span, _) = &err.labels[0];
        assert_eq!(&text[span.start..span.end], "1 + 2");
        let (err, _) = body_err("1 + 2 += 1;");
        assert!(err.message.contains("une opération binaire"), "{err}");
    }

    #[test]
    fn test_expected_token_is_described_by_its_text() {
        let err = expr_of("(1").unwrap_err();
        assert!(err.contains("attendu ')'"), "{err}");
        assert!(!err.contains("RParen"), "{err}");
    }

    #[test]
    fn test_split_closing_angle_bracket_points_at_its_own_character() {
        // `>>` (ou `>=`) fermant deux niveaux d'arguments de type : la
        // seconde fermeture, jeton synthétique, pointe sur le second
        // caractère seul — l'en-tête du diagnostic ne doit pas être décalé.
        for src in [">>", ">="] {
            let tokens = crate::lexer::Lexer::new(src).tokenize().unwrap();
            let mut p = Parser::new(tokens);
            let whole = p.peek().span;
            assert!(p.expect_gt("attendu '>'").is_ok(), "{src}");
            let next = p.peek();
            assert_eq!(
                (next.span.start, next.span.end),
                (whole.start + 1, whole.end),
                "{src}"
            );
            assert_eq!(next.col, 2, "{src}");
        }
    }

    #[test]
    fn test_untyped_params_are_numbered_without_duplicates() {
        let tokens =
            crate::lexer::Lexer::new("karyam f(a, b, c, d, e) -> purnanka { pratigaccha 1; }")
                .tokenize()
                .unwrap();
        let prog = Parser::new(tokens).parse_program().unwrap();
        let params = &prog.functions[0].params;
        for (i, param) in params.iter().enumerate() {
            assert_eq!(param.ty, Type::TypeParam(format!("$T{i}")));
        }
    }

    #[test]
    fn test_dollar_cannot_appear_in_source_identifiers() {
        // Invariant dont dépend la numérotation des paramètres polymorphes.
        assert!(crate::lexer::Lexer::new("a $T0").tokenize().is_err());
    }

    #[test]
    fn test_circular_import_detection() {
        let temp_dir = std::env::temp_dir().join("agni_test_circ");
        let _ = std::fs::create_dir_all(&temp_dir);
        let a_path = temp_dir.join("a.ag");
        let b_path = temp_dir.join("b.ag");

        let _ = std::fs::write(
            &a_path,
            format!(
                "आयात {:?} ;\nकार्यम् मुख्यम्() -> पूर्णाङ्कः {{ प्रतिगच्छ ० ; }}\n",
                b_path.to_str().unwrap()
            ),
        );
        let _ = std::fs::write(&b_path, format!("आयात {:?} ;\n", a_path.to_str().unwrap()));

        let code = std::fs::read_to_string(&a_path).unwrap();
        let mut lexer = crate::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::with_base_dir(tokens, temp_dir.clone());
        let res = parser.parse_program();

        assert!(
            res.is_err(),
            "L'import circulaire aurait dû lever une erreur"
        );
        let err = res.err().unwrap();
        assert!(
            err.contains("Import circulaire détecté"),
            "Message d'erreur inattendu : {}",
            err
        );

        let _ = std::fs::remove_file(a_path);
        let _ = std::fs::remove_file(b_path);
        let _ = std::fs::remove_dir(temp_dir);
    }

    #[test]
    fn test_duplicate_import_deduplication() {
        let temp_dir = std::env::temp_dir().join("agni_test_dup");
        let _ = std::fs::create_dir_all(&temp_dir);
        let helper_path = temp_dir.join("helper.ag");
        let main_path = temp_dir.join("main.ag");

        let _ = std::fs::write(&helper_path, "कार्यम् सहाय्य() -> पूर्णाङ्कः { प्रतिगच्छ ४२ ; }\n");
        let helper_str = helper_path.to_str().unwrap();
        let _ = std::fs::write(
            &main_path,
            format!(
                "आयात {:?} ;\nआयात {:?} ;\nकार्यम् मुख्यम्() -> पूर्णाङ्कः {{ प्रतिगच्छ सहाय्य() ; }}\n",
                helper_str, helper_str
            ),
        );

        let code = std::fs::read_to_string(&main_path).unwrap();
        let mut lexer = crate::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::with_base_dir(tokens, temp_dir.clone());
        let prog = parser
            .parse_program()
            .expect("Le double import identique aurait dû être dédupliqué");

        // Vérifier qu'il n'y a qu'une seule fonction सहाय्य
        let helper_count = prog.functions.iter().filter(|f| f.name == "सहाय्य").count();
        assert_eq!(
            helper_count, 1,
            "La fonction 'सहाय्य' doit exister exactement une fois"
        );

        let _ = std::fs::remove_file(helper_path);
        let _ = std::fs::remove_file(main_path);
        let _ = std::fs::remove_dir(temp_dir);
    }

    // ---------------------------------------------------------------------
    // Utilitaires
    // ---------------------------------------------------------------------

    fn parse(code: &str) -> Result<Program, Diag> {
        let tokens = crate::lexer::Lexer::new(code).tokenize()?;
        Parser::new(tokens).parse_program()
    }

    fn parse_ok(code: &str) -> Program {
        parse(code).unwrap_or_else(|e| panic!("échec du parsing de {:?} : {}", code, e))
    }

    fn parse_err(code: &str) -> String {
        match parse(code) {
            Ok(p) => panic!("erreur attendue pour {:?}, obtenu {:?}", code, p),
            Result::Err(e) => e.to_string(),
        }
    }

    /// Corps de `mukhyam` pour un fragment d'instructions.
    fn main_body(stmts: &str) -> Vec<Statement> {
        let prog = parse_ok(&format!("karyam mukhyam() -> purnanka {{ {} }}", stmts));
        prog.functions.into_iter().next().unwrap().body
    }

    /// Littéral flottant parsé : valeur, et texte du source. Le signe d'un
    /// littéral négatif replié (`-1.5`) fait partie du texte.
    fn float(value: f64, text: &str) -> Expr {
        ExprKind::FloatLit {
            value,
            text: text.into(),
        }
        .into()
    }

    /// Expression `e` analysée dans `pratigaccha e;`.
    fn expr(e: &str) -> Expr {
        match main_body(&format!("pratigaccha {};", e)).pop() {
            Some(s) => match s.kind {
                StatementKind::Return(Some(x)) => x,
                other => panic!("retour attendu, obtenu {:?}", other),
            },
            None => panic!("aucune instruction dans {{pratigaccha {e};}}"),
        }
    }

    fn expr_err(e: &str) -> String {
        parse_err(&format!(
            "karyam mukhyam() -> purnanka {{ pratigaccha {}; }}",
            e
        ))
    }

    fn var(n: &str) -> Expr {
        ExprKind::Variable(n.to_string()).into()
    }

    fn bin(op: BinOp, l: impl Into<Expr>, r: impl Into<Expr>) -> Expr {
        ExprKind::Binary {
            op,
            left: Box::new(l.into()),
            right: Box::new(r.into()),
        }
        .into()
    }

    fn un(op: UnOp, e: impl Into<Expr>) -> Expr {
        ExprKind::Unary {
            op,
            expr: Box::new(e.into()),
        }
        .into()
    }

    // --- 1. Danda ---

    #[test]
    fn test_danda_as_statement_terminator() {
        let body = main_body("मान क = १० ॥ मुद्रय(\"%ld\\n\", क)॥ प्रतिगच्छ क ।");
        assert_eq!(body.len(), 3);
        assert_eq!(
            body[0],
            StatementKind::VarDecl {
                name: "क".to_string(),
                ty: None,
                init: ExprKind::Number(10).into(),
                mutable: false,
            }
        );
        assert!(
            matches!(body[1].kind(), StatementKind::Expr(e) if matches!(e.kind(), ExprKind::Call { func, args, .. } if func == "mudraya" && args.len() == 2))
        );
        assert_eq!(body[2], StatementKind::Return(Some(var("क"))));
    }

    // --- 2. Joker '_' ---

    #[test]
    fn test_wildcard_match_arm() {
        let body =
            main_body("pariksha v { E::a => { mudraya(\"a\"); }, _ => { mudraya(\"autre\"); } }");
        let StatementKind::Expr(pariksha) = body[0].kind() else {
            panic!("परीक्ष attendu, obtenu {:?}", body[0].kind());
        };
        let ExprKind::Match { arms, .. } = pariksha.kind() else {
            panic!("परीक्ष attendu, obtenu {:?}", pariksha.kind());
        };
        assert!(matches!(arms[0].pattern, Pattern::Variant { .. }));
        assert!(
            matches!(arms[1].pattern, Pattern::Wildcard),
            "'_' doit être un joker : {:?}",
            arms[1]
        );
        assert!(matches!(
            &arms[0].pattern,
            Pattern::Variant {
                enum_name: Some(_),
                ..
            }
        ));
        // '_x' reste un identifiant ordinaire (nom de variable valide).
        assert_eq!(
            main_body("mana _x = 1;")[0],
            StatementKind::VarDecl {
                name: "_x".to_string(),
                ty: None,
                init: ExprKind::Number(1).into(),
                mutable: false,
            }
        );
    }

    // --- 2 bis. Blocs, यदि et परीक्ष en expression ---

    #[test]
    fn test_blocks_if_and_match_are_expressions() {
        // Un bloc nu rend la valeur de sa dernière expression (sans ';').
        let ExprKind::Block { stmts, has_value } = expr("{ mana m = 6; m * 7 }").kind else {
            panic!("bloc attendu");
        };
        assert!(has_value, "le bloc doit rendre une valeur");
        assert_eq!(stmts.len(), 2);
        assert!(matches!(stmts[0].kind(), StatementKind::VarDecl { .. }));
        assert!(matches!(stmts[1].kind(), StatementKind::Expr(_)));

        // Un ';' après la dernière expression la neutralise.
        let ExprKind::Block { has_value, .. } = expr("{ 1; }").kind else {
            panic!("bloc attendu");
        };
        assert!(!has_value, "un ';' final doit annuler la valeur du bloc");

        // 'yadi' est une expression ; 'anyatha yadi' s'enchaîne.
        let ExprKind::If {
            then_branch,
            else_branch: Some(else_branch),
            ..
        } = expr("yadi (1 < 2) { 10 } anyatha yadi (2 < 3) { 20 } anyatha { 30 }").kind
        else {
            panic!("yadi attendu");
        };
        assert!(matches!(
            then_branch.kind(),
            ExprKind::Block {
                has_value: true,
                ..
            }
        ));
        assert!(matches!(else_branch.kind(), ExprKind::If { .. }));

        // Les bras de 'pariksha' acceptent une expression seule.
        let ExprKind::Match { arms, .. } =
            expr("pariksha v { R::a(n) => n + 1, R::b => { 0 } }").kind
        else {
            panic!("pariksha attendu");
        };
        assert_eq!(arms.len(), 2);
        assert!(matches!(
            arms[0].body.kind(),
            ExprKind::Block {
                has_value: true,
                ..
            }
        ));

        // En position d'instruction, le ';' après un 'yadi' reste facultatif.
        let body = main_body("yadi (1 < 2) { mudraya(\"a\"); } mudraya(\"b\");");
        assert_eq!(body.len(), 2);
        assert!(matches!(body[0].kind(), StatementKind::Expr(_)));
    }

    // --- 3. Exposants ---

    #[test]
    fn test_exponent_literal_in_expression() {
        assert_eq!(expr("1e5"), float(100000.0, "1e5"));
        // Le signe est replié dans la valeur ET dans le texte.
        assert_eq!(expr("-2.5e-1"), float(-0.25, "-2.5e-1"));
        assert!(expr_err("1.0e").contains("exposant sans chiffres"));
    }

    // --- 4. Erreurs lexicales propagées ---

    #[test]
    fn test_lexer_errors_reach_parser_entry() {
        assert!(
            parse_err("karyam mukhyam() -> purnanka { /* pratigaccha 0; }").contains("non fermé")
        );
        assert!(
            parse_err("karyam mukhyam() -> purnanka { mudraya(\"\\q\"); pratigaccha 0; }")
                .contains("échappement inconnue")
        );
    }

    // --- 5. i64::MIN ---

    #[test]
    fn test_i64_min_literal() {
        assert_eq!(expr("-9223372036854775808"), ExprKind::Number(i64::MIN));
        assert_eq!(expr("-9223372036854775807"), ExprKind::Number(-i64::MAX));
        assert_eq!(
            expr("-9223372036854775808 + 1"),
            bin(BinOp::Add, ExprKind::Number(i64::MIN), ExprKind::Number(1))
        );
        // Double négation : pas de pliage (débordement), reste un moins unaire.
        assert_eq!(
            expr("- -9223372036854775808"),
            un(UnOp::Neg, ExprKind::Number(i64::MIN))
        );
        // Seul ou entre parenthèses, 2^63 est une constante `u64`.
        assert_eq!(expr("9223372036854775808"), ExprKind::BigInt(1u64 << 63));
        assert_eq!(expr("(9223372036854775808)"), ExprKind::BigInt(1u64 << 63));
        // Entre parenthèses, le moins unaire ne se plie plus : c'est la négation
        // d'une constante `u64`, que le typechecker refuse.
        assert!(matches!(
            expr("-(9223372036854775808)").kind(),
            ExprKind::Unary { op: UnOp::Neg, .. }
        ));
        assert!(matches!(
            expr("1 - 9223372036854775808").kind(),
            ExprKind::Binary { op: BinOp::Sub, .. }
        ));
    }

    // --- 6. Types des paramètres : obligatoires dans धर्म, polymorphes sinon ---

    #[test]
    fn test_param_type_is_mandatory_in_dharma_and_polymorphic_in_fn() {
        let prog = parse_ok("karyam f(x) -> purnanka { pratigaccha x; }");
        assert_eq!(prog.functions[0].type_params, vec!["$T0"]);
        assert_eq!(
            prog.functions[0].params[0].ty,
            Type::TypeParam("$T0".to_string())
        );
        let prog2 = parse_ok("karyam f(a: purnanka, b) -> purnanka { pratigaccha a; }");
        assert_eq!(prog2.functions[0].type_params, vec!["$T0"]);
        assert_eq!(
            prog2.functions[0].params[1].ty,
            Type::TypeParam("$T0".to_string())
        );
        let prog3 = parse_ok(
            "rupam S { v: purnanka } sadhayati S { karyam m(k) -> purnanka { pratigaccha k; } }",
        );
        assert_eq!(prog3.impls[0].methods[0].type_params, vec!["$T0"]);
        // Signature de धर्म : type toujours obligatoire
        let e = parse_err("dharma D { karyam m(k) -> purnanka; }");
        assert!(e.contains("type obligatoire"), "{}", e);
    }

    #[test]
    fn test_arrow_forbidden_for_params_and_vars() {
        let e = parse_err("karyam f(x -> purnanka) -> purnanka { pratigaccha x; }");
        assert!(e.contains("'->' est réservé au type de retour"), "{}", e);
        let e = parse_err("dharma D { karyam m(k -> purnanka) -> purnanka; }");
        assert!(e.contains("'->' est réservé"), "{}", e);
        let e =
            parse_err("karyam mukhyam() -> purnanka { mana x -> purnanka = 1; pratigaccha x; }");
        assert!(e.contains("'->' est réservé"), "{}", e);
    }

    #[test]
    fn test_typed_params_and_return_type() {
        let prog = parse_ok(
            "karyam f(a: purnanka, b: dashamsha, c: shreni[vakyam], ch: nadi) -> purnanka { pratigaccha a; }
             karyam g(x: purnanka): purnanka { pratigaccha x; }
             dharma D { karyam m(k: purnanka) -> purnanka; }",
        );
        let f = &prog.functions[0];
        let tys: Vec<Type> = f.params.iter().map(|p| p.ty.clone()).collect();
        assert_eq!(
            tys,
            vec![
                Type::Int(IntKind::I64),
                Type::Float(FloatKind::F64),
                Type::Shreni(Box::new(Type::Shreni(Box::new(Type::Int(IntKind::U8))))),
                Type::Nadi
            ]
        );
        assert_eq!(f.return_type, Type::Int(IntKind::I64));
        assert_eq!(prog.functions[1].return_type, Type::Int(IntKind::I64)); // ':' toléré pour le retour
        assert_eq!(
            prog.traits[0].methods[0].params[0].ty,
            Type::Int(IntKind::I64)
        );
    }

    #[test]
    fn test_multiple_returns_and_destructuring() {
        let prog = parse_ok("karyam f() -> purnanka, u8, shreni[vakyam] { pratigaccha 1, 2, x; }");
        assert_eq!(
            prog.functions[0].return_type,
            Type::Tuple(vec![
                Type::Int(IntKind::I64),
                Type::Int(IntKind::U8),
                Type::Shreni(Box::new(Type::Shreni(Box::new(Type::Int(IntKind::U8))))),
            ])
        );

        // Les valeurs d'un retour multiple forment un agrégat.
        let body = main_body("pratigaccha 1, 2;");
        let StatementKind::Return(Some(e)) = &body[0].kind else {
            panic!("retour attendu : {:?}", body[0].kind());
        };
        let ExprKind::TupleLit(items) = e.kind() else {
            panic!("agrégat de retour attendu : {:?}", e.kind());
        };
        let expected: Vec<Expr> = vec![ExprKind::Number(1).into(), ExprKind::Number(2).into()];
        assert_eq!(items, &expected);

        // Déconstruction, avec joker.
        let body = main_body("mana q, r = divmod(17, 5); parivartya _, x = f();");
        let StatementKind::TupleDecl {
            names,
            mutable,
            init,
        } = &body[0].kind
        else {
            panic!("déconstruction attendue : {:?}", body[0].kind());
        };
        assert_eq!(names, &vec![Some("q".to_string()), Some("r".to_string())]);
        assert!(!*mutable);
        assert!(matches!(init.kind(), ExprKind::Call { func, .. } if func == "divmod"));
        let StatementKind::TupleDecl { names, mutable, .. } = &body[1].kind else {
            panic!("déconstruction attendue");
        };
        assert_eq!(names, &vec![None, Some("x".to_string())]);
        assert!(*mutable);

        // Une déconstruction ne s'annote pas ; '_' seul n'est pas un nom.
        assert!(parse_err("karyam f() { mana a, b: purnanka = g(); }").contains("ne s'annote pas"));
        assert!(parse_err("karyam f() { mana _ = g(); }").contains("déconstruction"));
    }

    // --- 7. Précédence ---

    #[test]
    fn test_bitwise_binds_tighter_than_comparison() {
        // Rust : a & b == c  ≡  (a & b) == c
        assert_eq!(
            expr("a & b == c"),
            bin(BinOp::Eq, bin(BinOp::BitAnd, var("a"), var("b")), var("c"))
        );
        assert_eq!(
            expr("a | b != 0"),
            bin(
                BinOp::Ne,
                bin(BinOp::BitOr, var("a"), var("b")),
                ExprKind::Number(0)
            )
        );
        assert_eq!(
            expr("a ^ b < c"),
            bin(BinOp::Lt, bin(BinOp::BitXor, var("a"), var("b")), var("c"))
        );
        // & > ^ > |
        assert_eq!(
            expr("a | b ^ c & d"),
            bin(
                BinOp::BitOr,
                var("a"),
                bin(
                    BinOp::BitXor,
                    var("b"),
                    bin(BinOp::BitAnd, var("c"), var("d"))
                )
            )
        );
        // << >> plus fort que &, moins fort que + -
        assert_eq!(
            expr("a & b << 1 + 2"),
            bin(
                BinOp::BitAnd,
                var("a"),
                bin(
                    BinOp::Shl,
                    var("b"),
                    bin(BinOp::Add, ExprKind::Number(1), ExprKind::Number(2))
                )
            )
        );
        // comparaisons > && > ||
        assert_eq!(
            expr("a < b && c == d || e"),
            bin(
                BinOp::Or,
                bin(
                    BinOp::And,
                    bin(BinOp::Lt, var("a"), var("b")),
                    bin(BinOp::Eq, var("c"), var("d"))
                ),
                var("e")
            )
        );
        // Associativité à gauche des opérateurs arithmétiques
        assert_eq!(
            expr("a - b - c"),
            bin(BinOp::Sub, bin(BinOp::Sub, var("a"), var("b")), var("c"))
        );
    }

    #[test]
    fn test_comparisons_are_non_associative() {
        for e in [
            "a < b < c",
            "a == b == c",
            "a < b == c",
            "a != b > c",
            "a <= b >= c",
            "x && a < b < c",
        ] {
            let err = expr_err(e);
            assert!(err.contains("pas associatifs"), "{} -> {}", e, err);
        }
        // Parenthèses explicites : autorisé
        assert_eq!(
            expr("(a < b) == c"),
            bin(BinOp::Eq, bin(BinOp::Lt, var("a"), var("b")), var("c"))
        );
        assert_eq!(
            expr("a == (b == c)"),
            bin(BinOp::Eq, var("a"), bin(BinOp::Eq, var("b"), var("c")))
        );
        // Deux comparaisons séparées par && : autorisé
        assert!(matches!(
            expr("a < b && b < c").kind(),
            ExprKind::Binary { op: BinOp::And, .. }
        ));
    }

    #[test]
    fn test_unary_binds_tighter_than_multiplication() {
        assert_eq!(
            expr("-a * b"),
            bin(BinOp::Mul, un(UnOp::Neg, var("a")), var("b"))
        );
        assert_eq!(
            expr("~a * b"),
            bin(BinOp::Mul, un(UnOp::BitNot, var("a")), var("b"))
        );
        assert_eq!(
            expr("-a % b"),
            bin(BinOp::Mod, un(UnOp::Neg, var("a")), var("b"))
        );
        assert_eq!(
            expr("a * -b"),
            bin(BinOp::Mul, var("a"), un(UnOp::Neg, var("b")))
        );
        assert_eq!(expr("~-a"), un(UnOp::BitNot, un(UnOp::Neg, var("a"))));
        // Les suffixes lient plus fort que l'unaire : -a.b ≡ -(a.b), -t[0] ≡ -(t[0])
        assert_eq!(
            expr("-a.b"),
            un(
                UnOp::Neg,
                ExprKind::FieldAccess {
                    object: Box::new(var("a")),
                    field: "b".to_string()
                }
            )
        );
        assert_eq!(
            expr("-t[0]"),
            un(
                UnOp::Neg,
                ExprKind::IndexAccess {
                    array: Box::new(var("t")),
                    index: Box::new(ExprKind::Number(0).into())
                }
            )
        );
        // Pliage des littéraux négatifs conservé
        assert_eq!(
            expr("-2 * 3"),
            bin(BinOp::Mul, ExprKind::Number(-2), ExprKind::Number(3))
        );
        assert_eq!(expr("-१०"), ExprKind::Number(-10));
        assert_eq!(expr("-(5)"), ExprKind::Number(-5));
        assert_eq!(expr("-1.5"), float(-1.5, "-1.5"));
        // Une double négation ne laisse pas de « -- » dans le texte.
        assert_eq!(expr("- -1.5"), float(1.5, "1.5"));
        assert_eq!(expr("- -3"), ExprKind::Number(3));
        assert_eq!(
            expr("1 - -3"),
            bin(BinOp::Sub, ExprKind::Number(1), ExprKind::Number(-3))
        );
    }

    // --- 8. Imports ---

    #[test]
    fn test_import_path_resolution_rules() {
        let base = Path::new("/projet/src");
        let std = Path::new("/opt/agni/std");
        assert_eq!(
            resolve_import_path_in("util.ag", Some(base), std),
            PathBuf::from("/projet/src/util.ag")
        );
        assert_eq!(
            resolve_import_path_in("lib/a.ag", Some(base), std),
            PathBuf::from("/projet/src/lib/a.ag")
        );
        assert_eq!(
            resolve_import_path_in("std/mula.ag", Some(base), std),
            PathBuf::from("/opt/agni/std/mula.ag")
        );
        assert_eq!(
            resolve_import_path_in("std/io.ag", None, std),
            PathBuf::from("/opt/agni/std/io.ag")
        );
        assert_eq!(
            resolve_import_path_in("/abs/x.ag", Some(base), std),
            PathBuf::from("/abs/x.ag")
        );
    }

    #[test]
    fn test_versioned_import_resolution() {
        let base = Path::new("/projet/src");
        let std = Path::new("/opt/agni/std");
        assert_eq!(
            resolve_versioned_import_in("verlib@v1", "gfx", Some(base), std).unwrap(),
            PathBuf::from("/projet/src/verlib/gfx.ag")
        );
        assert_eq!(
            resolve_versioned_import_in("verlib@1.2.3", "gfx", Some(base), std).unwrap(),
            PathBuf::from("/projet/src/verlib/gfx.ag")
        );
        assert_eq!(
            resolve_versioned_import_in("pkg/main.ag@v2", "gfx", Some(base), std).unwrap(),
            PathBuf::from("/projet/src/pkg/main.ag")
        );
        for bad in ["verlib", "verlib@vX", "verlib@v1..2", "verlib@", "@v1"] {
            assert!(
                resolve_versioned_import_in(bad, "gfx", Some(base), std).is_err(),
                "{bad} doit être rejeté"
            );
        }
    }

    #[test]
    fn test_std_dir_from_exe_dir_layouts() {
        let base = std::env::temp_dir().join("agni_test_std_dir_layout");
        let _ = std::fs::remove_dir_all(&base);
        let bin = base.join("bin");
        let std = bin.join("std");
        std::fs::create_dir_all(&std).unwrap();
        assert_eq!(
            std_dir_from_exe_dir(Some(&bin)),
            Some(std),
            "distribution : std/ à côté de l'exécutable"
        );

        let nested = base.join("target").join("release");
        assert_eq!(std_dir_from_exe_dir(Some(&nested)), None);
        let _ = std::fs::create_dir_all(base.join("std"));
        assert_eq!(
            std_dir_from_exe_dir(Some(&nested)),
            Some(base.join("std")),
            "dépôt : std/ deux niveaux au-dessus de target/<profil>"
        );

        let empty = base.join("other").join("target").join("release");
        assert_eq!(std_dir_from_exe_dir(Some(&empty)), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_import_std_from_any_directory() {
        // Un fichier hors du dépôt importe "std/mula.ag" (qui importe lui-même
        // "std/io.ag", ...) : tout doit être trouvé sans dépendre du CWD.
        let temp_dir = std::env::temp_dir().join("agni_test_std_import");
        let _ = std::fs::create_dir_all(&temp_dir);
        let code = "आयात \"std/mula.ag\" ;\nकार्यम् मुख्यम्() -> पूर्णाङ्कः { प्रतिगच्छ मूल_कालः() ; }\n";
        let tokens = crate::lexer::Lexer::new(code).tokenize().unwrap();
        let prog = Parser::with_base_dir(tokens, temp_dir.clone())
            .parse_program()
            .expect("std/mula.ag doit être résolu dans le répertoire std");
        for f in ["मूल_कालः", "मूल_सञ्चिका_पठ", "ganita_sqrt", "string_len"]
        {
            assert!(
                prog.functions.iter().any(|x| x.name == f),
                "fonction {} absente",
                f
            );
        }
        let _ = std::fs::remove_dir(temp_dir);
    }

    #[test]
    fn test_import_relative_to_importing_file_without_cwd_fallback() {
        let temp_dir = std::env::temp_dir().join("agni_test_rel_import");
        let sub = temp_dir.join("sub");
        let _ = std::fs::create_dir_all(&sub);
        // sub/a.ag importe "b.ag" : résolu dans sub/, pas dans le répertoire du fichier principal.
        let _ = std::fs::write(
            sub.join("a.ag"),
            "आयात \"b.ag\" ;\nकार्यम् क_a() -> पूर्णाङ्कः { प्रतिगच्छ क_b() ; }\n",
        );
        let _ = std::fs::write(sub.join("b.ag"), "कार्यम् क_b() -> पूर्णाङ्कः { प्रतिगच्छ १ ; }\n");
        let code = "आयात \"sub/a.ag\" ;\nकार्यम् मुख्यम्() -> पूर्णाङ्कः { प्रतिगच्छ क_a() ; }\n";
        let tokens = crate::lexer::Lexer::new(code).tokenize().unwrap();
        let prog = Parser::with_base_dir(tokens, temp_dir.clone())
            .parse_program()
            .expect("import relatif");
        assert_eq!(prog.functions.len(), 3);

        // Pas de repli sur le CWD : 'cargo test' s'exécute à la racine du dépôt
        // où "examples/namaste.ag" existe, mais pas relativement à temp_dir.
        let code = "आयात \"examples/namaste.ag\" ;\n";
        let tokens = crate::lexer::Lexer::new(code).tokenize().unwrap();
        let err = Parser::with_base_dir(tokens, temp_dir.clone())
            .parse_program()
            .unwrap_err();
        assert!(err.contains("Impossible d'importer"), "{}", err);

        let _ = std::fs::remove_file(sub.join("a.ag"));
        let _ = std::fs::remove_file(sub.join("b.ag"));
        let _ = std::fs::remove_dir(&sub);
        let _ = std::fs::remove_dir(&temp_dir);
    }

    // --- 9. Types nadi / pratijna et tâches avec poignée ---

    #[test]
    fn test_nadi_and_pratijna_types() {
        let body = main_body(
            "mana c: nadi = nadi_new(5); mana d: नाडी = c; mana t: pratijna = asamakalika { pratigaccha 1; };",
        );
        assert!(matches!(
            body[0].kind(),
            StatementKind::VarDecl {
                ty: Some(Type::Nadi),
                ..
            }
        ));
        assert!(matches!(
            body[1].kind(),
            StatementKind::VarDecl {
                ty: Some(Type::Nadi),
                ..
            }
        ));
        for src in ["pratijna", "प्रतिज्ञा", "task"] {
            let p = parse_ok(&format!("karyam f(x: {}) {{ }}", src));
            assert_eq!(
                p.functions[0].params[0].ty,
                Type::Pratijna(Box::new(Type::Int(IntKind::I64))),
                "{}",
                src
            );
        }
    }

    #[test]
    fn test_async_with_task_handle() {
        let body = main_body(
            "mana t = asamakalika { mana x = 2; pratigaccha x * 3; };
             mana u: pratijna = asamakalika { pratigaccha; }
             asamakalika { mudraya(\"x\"); }
             मान प = असमकालिक { प्रतिगच्छ ५ ; } ;
             pratigaccha pratikshasva(t);",
        );
        match body[0].kind() {
            StatementKind::Async { task_var, body, .. } => {
                assert_eq!(task_var.as_deref(), Some("t"));
                assert_eq!(body.len(), 2);
                assert!(matches!(body[1].kind(), StatementKind::Return(Some(_))));
            }
            other => panic!("Async attendu, obtenu {:?}", other),
        }
        assert!(
            matches!(body[1].kind(), StatementKind::Async { task_var: Some(n), .. } if n == "u")
        );
        assert!(matches!(
            body[2].kind(),
            StatementKind::Async { task_var: None, .. }
        ));
        assert!(
            matches!(body[3].kind(), StatementKind::Async { task_var: Some(n), .. } if n == "प")
        );
        assert!(
            matches!(body[4].kind(), StatementKind::Return(Some(x)) if matches!(x.kind(), ExprKind::Await(_)))
        );
    }

    #[test]
    fn test_async_handle_type_mismatch_and_loop_control() {
        let e = parse_err(
            "karyam mukhyam() -> purnanka { mana t: purnanka = asamakalika { }; pratigaccha 0; }",
        );
        assert!(e.contains("प्रतिज्ञा"), "{}", e);
        // tyaj interdit dans le corps d'une tâche, même lancée depuis une boucle
        let e = parse_err(
            "karyam mukhyam() -> purnanka { yavat (satyam) { mana t = asamakalika { tyaj; }; } pratigaccha 0; }",
        );
        assert!(e.contains("en dehors d'une boucle"), "{}", e);
    }

    #[test]
    fn test_var_decl_records_mutability() {
        let body = main_body("mana a = 1; parivartya b = 2; परिवर्त्य c = 3;");
        let mutable: Vec<bool> = body
            .iter()
            .map(|s| matches!(s.kind(), StatementKind::VarDecl { mutable: true, .. }))
            .collect();
        assert_eq!(mutable, vec![false, true, true]);
    }

    #[test]
    fn test_sized_numeric_type_names() {
        let prog = parse_ok("karyam f(a: i8, b: u32, c: f32, d: u64) -> i16 { pratigaccha 1 ; }");
        let tys: Vec<Type> = prog.functions[0]
            .params
            .iter()
            .map(|p| p.ty.clone())
            .collect();
        assert_eq!(
            tys,
            vec![
                Type::Int(IntKind::I8),
                Type::Int(IntKind::U32),
                Type::Float(FloatKind::F32),
                Type::Int(IntKind::U64),
            ]
        );
        assert_eq!(prog.functions[0].return_type, Type::Int(IntKind::I16));
        // Tous les noms sont reconnus ; un nom inconnu reste un type personnalisé.
        for k in IntKind::ALL {
            assert_eq!(
                parse_ok(&format!("karyam f(a: {}) -> शून्यम् {{ }}", k.name())).functions[0].params
                    [0]
                .ty,
                Type::Int(k)
            );
        }
        assert_eq!(
            parse_ok("karyam f(a: point) -> shunyam { }").functions[0].params[0].ty,
            Type::Custom("point".to_string())
        );
        // Tableau d'entiers étroits.
        assert_eq!(
            parse_ok("karyam f(a: shreni[u8]) -> shunyam { }").functions[0].params[0].ty,
            Type::Shreni(Box::new(Type::Int(IntKind::U8)))
        );
    }

    #[test]
    fn test_fixed_and_growable_type_syntax() {
        use crate::ty::IntKind;
        let param_ty = |decl: &str| parse_ok(decl).functions[0].params[0].ty.clone();
        // `T[>..]` est l'alias de `श्रेणी[T]` (étape 8).
        assert_eq!(
            param_ty("karyam f(a: i32[>..]) -> shunyam { }"),
            Type::Shreni(Box::new(Type::Int(IntKind::I32)))
        );
        assert_eq!(
            param_ty("karyam f(a: shreni[u8][>..]) -> shunyam { }"),
            Type::Shreni(Box::new(Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
        );
        // `T[k]` : tableau fixe.
        assert_eq!(
            param_ty("karyam f(a: i32[4]) -> shunyam { }"),
            Type::FixedArray(Box::new(Type::Int(IntKind::I32)), 4)
        );
        // Suffixes répétables.
        assert_eq!(
            param_ty("karyam f(a: i32[2][3]) -> shunyam { }"),
            Type::FixedArray(
                Box::new(Type::FixedArray(Box::new(Type::Int(IntKind::I32)), 2)),
                3
            )
        );
    }

    #[test]
    fn test_ref_type_and_expr_syntax() {
        use crate::ty::IntKind;
        let param_ty = |decl: &str| parse_ok(decl).functions[0].params[0].ty.clone();
        assert_eq!(
            param_ty("karyam f(a: i32&) -> shunyam { }"),
            Type::Ref {
                pointee: Box::new(Type::Int(IntKind::I32)),
                is_const: false,
                optional: false,
            }
        );
        assert_eq!(
            param_ty("karyam f(a: const i32&) -> shunyam { }"),
            Type::Ref {
                pointee: Box::new(Type::Int(IntKind::I32)),
                is_const: true,
                optional: false,
            }
        );
        // `const` sans `&` est rejeté.
        assert!(parse("karyam f(a: const i32) -> shunyam { }").is_err());
        // Expression `&x`, réaffectation `.=`, identité `.==`.
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { parivartya x = 1 ; parivartya r = &x ; r .= &x ; pratigaccha r .== &x ; }",
        );
        let body = &prog.functions[0].body;
        assert!(matches!(body[1].kind(), StatementKind::VarDecl { .. }));
        assert!(matches!(body[2].kind(), StatementKind::RefAssign { .. }));
    }

    #[test]
    fn test_slice_syntax() {
        use crate::ty::IntKind;
        let param_ty = |decl: &str| parse_ok(decl).functions[0].params[0].ty.clone();
        assert_eq!(
            param_ty("karyam f(a: i32[:]) -> shunyam { }"),
            Type::Slice(Box::new(Type::Int(IntKind::I32)))
        );
        // Bornes omises : `arr[..b]`, `arr[a..]`, `arr[:]`.
        let idx_of = |src: &str| {
            let prog = parse_ok(&format!(
                "karyam mukhyam() -> purnanka {{ mana a = [1, 2, 3] ; mana s = a{} ; pratigaccha 0 ; }}",
                src
            ));
            let StatementKind::VarDecl { init, .. } = &prog.functions[0].body[1].kind else {
                panic!("VarDecl attendue");
            };
            let ExprKind::IndexAccess { index, .. } = init.kind() else {
                panic!("IndexAccess attendue : {:?}", init.kind());
            };
            match index.kind() {
                ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } => (start.is_some(), end.is_some(), *inclusive),
                other => panic!("Range attendue : {:?}", other),
            }
        };
        assert_eq!(idx_of("[..2]"), (false, true, false));
        assert_eq!(idx_of("[1..]"), (true, false, false));
        assert_eq!(idx_of("[:]"), (false, false, false));
        assert_eq!(idx_of("[1..=2]"), (true, true, true));
    }

    #[test]
    fn test_casts_bind_tighter_than_binary_operators() {
        let cast = |e: &str, ty: Type, checked| -> Expr {
            ExprKind::Cast {
                expr: Box::new(expr(e)),
                ty,
                checked,
            }
            .into()
        };
        assert_eq!(expr("x as u8"), cast("x", Type::Int(IntKind::U8), true));
        assert_eq!(
            expr("a + b as! u8"),
            expr(format!("a + {}", "(b as! u8)").as_str())
        );
        assert_eq!(
            expr("a + b as! u8"),
            ExprKind::Binary {
                op: BinOp::Add,
                left: Box::new(expr("a")),
                right: Box::new(cast("b", Type::Int(IntKind::U8), false)),
            }
        );
        // Plus lâche que les unaires et les suffixes.
        assert_eq!(expr("-x as i16"), cast("-x", Type::Int(IntKind::I16), true));
        assert_eq!(
            expr("t[0] as f32"),
            cast("t[0]", Type::Float(FloatKind::F32), true)
        );
        // Plus serré que `*`.
        assert_eq!(
            expr("a * b as u8"),
            ExprKind::Binary {
                op: BinOp::Mul,
                left: Box::new(expr("a")),
                right: Box::new(cast("b", Type::Int(IntKind::U8), true)),
            }
        );
        // Enchaînement.
        assert_eq!(
            expr("x as u32 as f32"),
            cast("x as u32", Type::Float(FloatKind::F32), true)
        );
        // Cast d'un littéral : le pliage du moins unaire a eu lieu avant.
        assert_eq!(expr("-1 as u8"), cast("-1", Type::Int(IntKind::U8), true));
    }

    #[test]
    fn test_for_loop_and_ranges() {
        // Intervalle exclusif.
        let body = main_body("prati i anu 0..n { mudraya(\"%ld\", i); }");
        let StatementKind::For {
            var: loop_var,
            iter,
            body: inner,
        } = &body[0].kind
        else {
            panic!("boucle प्रति attendue : {:?}", body[0].kind());
        };
        assert_eq!(loop_var, "i");
        assert_eq!(
            iter,
            &ExprKind::Range {
                start: Some(Box::new(ExprKind::Number(0).into())),
                end: Some(Box::new(var("n"))),
                inclusive: false,
            }
        );
        assert_eq!(inner.len(), 1);

        // Intervalle inclusif.
        let body = main_body("prati i anu 0..=5 { }");
        let StatementKind::For { iter, .. } = &body[0].kind else {
            panic!("boucle प्रति attendue");
        };
        assert!(matches!(
            iter.kind(),
            ExprKind::Range {
                inclusive: true,
                ..
            }
        ));

        // Parcours d'une श्रेणी.
        let body = main_body("prati x anu xs { mudraya(\"%ld\", x); }");
        assert_eq!(
            body[0].kind(),
            &StatementKind::For {
                var: "x".to_string(),
                iter: var("xs"),
                body: vec![Statement::new(
                    StatementKind::Expr(Expr::new(
                        ExprKind::Call {
                            func: "mudraya".to_string(),
                            type_args: Vec::new(),
                            args: vec![ExprKind::StringLit("%ld".to_string()).into(), var("x")],
                        },
                        Span::NONE,
                    )),
                    Span::NONE,
                )],
            }
        );

        // Un intervalle ne s'enchaîne pas ; les opérateurs l'englobent.
        assert_eq!(
            expr("1 + 2..n * 3"),
            ExprKind::Range {
                start: Some(Box::new(bin(
                    BinOp::Add,
                    ExprKind::Number(1),
                    ExprKind::Number(2)
                ))),
                end: Some(Box::new(bin(BinOp::Mul, var("n"), ExprKind::Number(3)))),
                inclusive: false,
            }
        );
        assert!(expr_err("1..2..3").contains("attendu ';'"));
    }

    #[test]
    fn test_scalar_and_alternative_patterns() {
        let body =
            main_body("pariksha n { 0 => 0, 1..10 => 1, 10..=99 => 2, 100 | 200 => 3, _ => 4 }");
        let StatementKind::Expr(e) = &body[0].kind else {
            panic!("परीक्ष attendu");
        };
        let ExprKind::Match { arms, .. } = e.kind() else {
            panic!("परीक्ष attendu");
        };
        assert_eq!(arms[0].pattern, Pattern::Int(0));
        assert_eq!(
            arms[1].pattern,
            Pattern::IntRange {
                start: 1,
                end: 10,
                inclusive: false,
            }
        );
        assert_eq!(
            arms[2].pattern,
            Pattern::IntRange {
                start: 10,
                end: 99,
                inclusive: true,
            }
        );
        assert_eq!(
            arms[3].pattern,
            Pattern::Or(vec![Pattern::Int(100), Pattern::Int(200)])
        );
        assert_eq!(arms[4].pattern, Pattern::Wildcard);

        // Variantes, avec et sans `::`, et alternatives.
        assert_eq!(
            expr("pariksha v { r::a(x) => x, b | c => 0, _ => 1 }"),
            ExprKind::Match {
                expr: Box::new(var("v")),
                arms: vec![
                    MatchArm {
                        pattern: Pattern::Variant {
                            enum_name: Some("r".to_string()),
                            type_args: Vec::new(),
                            variant: "a".to_string(),
                            bind_var: Some("x".to_string()),
                        },
                        body: Box::new(Expr::new(
                            ExprKind::Block {
                                stmts: vec![Statement::new(
                                    StatementKind::Expr(var("x")),
                                    Span::NONE,
                                )],
                                has_value: true,
                            },
                            Span::NONE,
                        )),
                    },
                    MatchArm {
                        pattern: Pattern::Or(vec![
                            Pattern::Variant {
                                enum_name: None,
                                type_args: Vec::new(),
                                variant: "b".to_string(),
                                bind_var: None,
                            },
                            Pattern::Variant {
                                enum_name: None,
                                type_args: Vec::new(),
                                variant: "c".to_string(),
                                bind_var: None,
                            },
                        ]),
                        body: Box::new(Expr::new(
                            ExprKind::Block {
                                stmts: vec![Statement::new(
                                    StatementKind::Expr(ExprKind::Number(0).into()),
                                    Span::NONE,
                                )],
                                has_value: true,
                            },
                            Span::NONE,
                        )),
                    },
                    MatchArm {
                        pattern: Pattern::Wildcard,
                        body: Box::new(Expr::new(
                            ExprKind::Block {
                                stmts: vec![Statement::new(
                                    StatementKind::Expr(ExprKind::Number(1).into()),
                                    Span::NONE,
                                )],
                                has_value: true,
                            },
                            Span::NONE,
                        )),
                    },
                ],
            }
        );

        // Le joker reste un joker ; la fin d'intervalle doit être entière.
        assert!(expr_err("pariksha n { 0.. => 1 }").contains("Fin d'intervalle"));
        assert!(expr_err("pariksha n { 0..=x => 1 }").contains("Fin d'intervalle"));
    }

    #[test]
    fn test_big_integer_literals() {
        assert_eq!(expr("18446744073709551615"), ExprKind::BigInt(u64::MAX));
        assert_eq!(expr("9223372036854775808"), ExprKind::BigInt(1u64 << 63));
        assert_eq!(expr("-9223372036854775808"), ExprKind::Number(i64::MIN));
        assert_eq!(expr("9223372036854775807"), ExprKind::Number(i64::MAX));
        // Négatif, un littéral au-delà de i64::MIN n'est pas représentable : le parser
        // le laisse en négation unaire, que le typechecker refusera (u64).
        assert!(matches!(
            expr("-9223372036854775809").kind(),
            ExprKind::Unary {
                op: UnOp::Neg,
                expr: _
            }
        ));
        assert!(
            parse_err("karyam mukhyam() -> purnanka { pratigaccha 18446744073709551616 ; }")
                .contains("hors limites")
        );
    }

    #[test]
    fn test_logical_not_parses_like_other_prefix_operators() {
        let not = |e: &str| {
            Expr::from(ExprKind::Unary {
                op: UnOp::Not,
                expr: Box::new(expr(e)),
            })
        };
        assert_eq!(expr("!a"), not("a"));
        // Plus serré que les binaires, plus lâche que les suffixes.
        assert_eq!(expr("!a && b"), bin(BinOp::And, not("a"), var("b")));
        assert_eq!(expr("!f(x)"), not("f(x)"));
        assert_eq!(expr("!!a"), not("!a"));
    }

    #[test]
    fn test_generics_parsing_and_gt_splitting() {
        let src = r#"
        rupam Box<T> { val: T }
        jati Maybe<T> { Just(T), Nothing }
        sadhayati Box<T> {
            karyam get() -> T { pratigaccha idam.val; }
            karyam pair<U>(u: U) -> purnanka { pratigaccha matra(Box<Option_like<T>>); }
        }
        rupam Option_like<T> { inner: T }
        karyam id<T>(x: T) -> T { pratigaccha x; }
        karyam poly(a, b: purnanka) -> purnanka { pratigaccha b; }
        karyam mukhyam() -> purnanka {
            mana b: Box<Maybe<purnanka>> = Box<Maybe<purnanka>> { val: Maybe<purnanka>::Just(42) };
            mana off = visthapanam(Box<purnanka>, val);
            mana c = id<purnanka>(1);
            mana d = poly((1 < 2) && ((8 >> 1) > 0), off);
            pratigaccha b.get().pair<purnanka>(c) + d;
        }
        "#;
        let tokens = crate::lexer::Lexer::new(src).tokenize().unwrap();
        let prog = Parser::new(tokens).parse_program().unwrap();
        assert_eq!(prog.structs[0].type_params, vec!["T"]);
        assert_eq!(prog.enums[0].type_params, vec!["T"]);
        assert_eq!(prog.impls[0].type_params, vec!["T"]);
        assert_eq!(prog.functions[0].type_params, vec!["T"]);
        // Paramètre non typé synthétisé en $T0, sans écraser les paramètres typés.
        assert_eq!(prog.functions[1].type_params, vec!["$T0"]);
        assert_eq!(
            prog.functions[1].params[0].ty,
            Type::TypeParam("$T0".to_string())
        );
        assert_eq!(prog.functions[1].params[1].ty, Type::Int(IntKind::I64));
        // `>>` découpé dans `Box<Maybe<purnanka>>` sans casser `8 >> 1`.
        assert!(matches!(
            prog.functions[2].body[0].kind,
            StatementKind::VarDecl {
                ty: Some(Type::Generic { .. }),
                ..
            }
        ));
        // `dharma` exige toujours des types explicites sur ses paramètres.
        let dharma_err = parse_err("dharma D { karyam f(x) -> purnanka; }");
        assert!(
            dharma_err.contains("type obligatoire"),
            "dharma_err={dharma_err}"
        );
    }

    #[test]
    fn test_uninitialized_variable_rejected() {
        // Épingle la règle d'initialisation obligatoire (étape 13) : toute
        // variable (`mana` ou `parivartya`) exige `=` lors de sa déclaration.
        let err_mana =
            parse_err("karyam mukhyam() -> purnanka { mana x: purnanka ; pratigaccha 0 ; }");
        assert!(
            err_mana.contains("'='") || err_mana.contains("Equal"),
            "err_mana={err_mana}"
        );
        let err_mut =
            parse_err("karyam mukhyam() -> purnanka { parivartya y: vakyam ; pratigaccha 0 ; }");
        assert!(
            err_mut.contains("'='") || err_mut.contains("Equal"),
            "err_mut={err_mut}"
        );
    }

    #[test]
    fn test_gt_splitting_shr_equal() {
        // `>>=` (ShrEqual) doit être découpé en `>` (consommé) + `>=`
        // (remis en attente) par `expect_gt`.
        let tokens = crate::lexer::Lexer::new(">>=")
            .tokenize()
            .expect("lexer ok pour >>=");
        assert_eq!(tokens[0].kind, TokenKind::ShrEqual);
        let mut p = Parser::new(tokens);
        assert_eq!(p.peek_kind(), &TokenKind::ShrEqual);
        assert!(p.expect_gt("attendu '>'").is_ok());
        assert_eq!(p.peek_kind(), &TokenKind::GreaterEqual);
        // `check_gt` doit aussi reconnaître `ShrEqual`.
        let tokens2 = crate::lexer::Lexer::new(">>=")
            .tokenize()
            .expect("lexer ok pour >>=");
        let p2 = Parser::new(tokens2);
        assert!(p2.check_gt());
    }
    #[test]
    fn test_parse_extern_declarations() {
        // FFI vague 1 : forme isolée et bloc `-l<lib>`, `fn` et `karyam`.
        let prog = parse_ok(
            "extern fn strlen(s: vakyam) -> purnanka; \
             bahyam karyam fmod(x: dashamsha, y: dashamsha) -> dashamsha; \
             extern \"m\" { fn sin(x: dashamsha) -> dashamsha; karyam cos(x: dashamsha) -> dashamsha; } \
             बाह्यम् fn zero() -> shunyam; \
             karyam mukhyam() -> purnanka { pratigaccha 0; }",
        );
        let names: Vec<(&str, Option<&str>)> = prog
            .extern_fns
            .iter()
            .map(|e| (e.name.as_str(), e.lib.as_deref()))
            .collect();
        assert_eq!(
            names,
            [
                ("strlen", None),
                ("fmod", None),
                ("sin", Some("m")),
                ("cos", Some("m")),
                ("zero", None),
            ]
        );
        assert_eq!(prog.extern_fns[0].params.len(), 1);
        assert_eq!(prog.extern_fns[4].return_type, Type::Shunyam);
    }

    #[test]
    fn test_parse_extern_errors() {
        // Corps fourni : erreur dédiée.
        let e = parse_err(
            "extern fn foo() -> purnanka { pratigaccha 1; } karyam mukhyam() -> purnanka { pratigaccha 0; }",
        );
        assert!(e.contains("n'a pas de corps"), "err={e}");
        // En local et en méthode : refus graphemmiques dédiés.
        let e = parse_err(
            "karyam mukhyam() -> purnanka { extern fn foo() -> purnanka; pratigaccha 0; }",
        );
        assert!(e.contains("niveau supérieur"), "err={e}");
        let e = parse_err(
            "rupam Pt { x: purnanka } Pt sadhayati { बाह्यम् fn foo() -> purnanka; } karyam mukhyam() -> purnanka { pratigaccha 0; }",
        );
        assert!(e.contains("साधयति"), "err={e}");
        // Symbole non latin et nom de bibliothèque invalide.
        let e = parse_err(
            "extern fn वर्गमूलम्(x: dashamsha) -> dashamsha; karyam mukhyam() -> purnanka { pratigaccha 0; }",
        );
        assert!(e.contains("nom C"), "err={e}");
        let e = parse_err("extern \"-lm\"; karyam mukhyam() -> purnanka { pratigaccha 0; }");
        assert!(e.contains("bibliothèque invalide"), "err={e}");
        // `extern` reste un nom de variable ordinaire hors déclaration.
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { parivartya extern = 1; extern = extern + 1; pratigaccha extern; }",
        );
        assert!(prog.extern_fns.is_empty());
    }
    #[test]
    fn test_parse_optional_ref_types() {
        // P2 vague 2 : `T?`, `T&?` et `const T?` — même type optionnel.
        let prog = parse_ok(
            "karyam f(a: purnanka?, b: purnanka&?, c: const purnanka?, d: purnanka&) -> purnanka? { pratigaccha a; } \
             karyam mukhyam() -> purnanka { pratigaccha 0; }",
        );
        let f = &prog.functions[0];
        let opt = |is_const: bool| Type::Ref {
            pointee: Box::new(Type::Int(IntKind::I64)),
            is_const,
            optional: true,
        };
        assert_eq!(f.params[0].ty, opt(false));
        assert_eq!(f.params[1].ty, opt(false));
        assert_eq!(f.params[2].ty, opt(true));
        assert_eq!(
            f.params[3].ty,
            Type::Ref {
                pointee: Box::new(Type::Int(IntKind::I64)),
                is_const: false,
                optional: false,
            }
        );
        assert_eq!(f.return_type, opt(false));
    }
    #[test]
    fn test_parse_guard() {
        // P2 vague 3 : formes latine, devanāgarī, else latin, cond nue.
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { guard (satyam) anyatha { pratigaccha 1; } pratigaccha 0; }",
        );
        assert!(matches!(
            prog.functions[0].body[0].kind(),
            StatementKind::Guard { .. }
        ));
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { रक्षा mithya else { pratigaccha 1; } pratigaccha 0; }",
        );
        assert!(matches!(
            prog.functions[0].body[0].kind(),
            StatementKind::Guard { .. }
        ));
        // Sans else : refus de grammaire dédié.
        let e = parse_err(
            "karyam mukhyam() -> purnanka { guard (satyam) { pratigaccha 1; } pratigaccha 0; }",
        );
        assert!(e.contains("attendu 'अन्यथा' (else)"), "err={e}");
    }
    #[test]
    fn test_parse_recursive_and_export_markers() {
        let prog = parse_ok(
            "recursive karyam f(n: purnanka) -> purnanka { pratigaccha n; }\n\
             export karyam g() -> purnanka { pratigaccha 1; }\n\
             prakata recursive karyam h() -> purnanka { pratigaccha 2; }",
        );
        assert!(prog.functions[0].recursive && !prog.functions[0].exported);
        assert!(prog.functions[1].exported && !prog.functions[1].recursive);
        assert!(prog.functions[2].recursive);
    }

    #[test]
    fn test_parse_defer() {
        // P2 vague 4 : enregistrement, loop_depth remis à 0 dans le corps.
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { defer { mudraya(\"x\\n\"); } pratigaccha 0; }",
        );
        assert!(matches!(
            prog.functions[0].body[0].kind(),
            StatementKind::Defer { .. }
        ));
        // Break nu dans le corps : refusé (hors boucle) ; dans une boucle
        // imbriquée au corps : accepté.
        let e = parse_err(
            "karyam mukhyam() -> purnanka { yavat (satyam) { defer { tyaj; } } pratigaccha 0; }",
        );
        assert!(e.contains("en dehors d'une boucle"), "err={e}");
        assert!(
            parse(
                "karyam mukhyam() -> purnanka { defer { yavat (satyam) { tyaj; } } pratigaccha 0; }"
            )
            .is_ok()
        );
    }
    #[test]
    fn test_parse_repeat_lit() {
        // `[val; count]` vs littéral ordinaire `[a, b]` et tableau vide.
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { mana a = [7; 3]; mana b = [1, 2]; mana c: shreni[purnanka] = []; pratigaccha 0; }",
        );
        let body = &prog.functions[0].body;
        assert!(matches!(
            body[0].kind(),
            StatementKind::VarDecl { init, .. } if matches!(init.kind(), ExprKind::RepeatLit { .. })
        ));
        assert!(matches!(
            body[1].kind(),
            StatementKind::VarDecl { init, .. } if matches!(init.kind(), ExprKind::ArrayLit(_))
        ));
        assert!(matches!(
            body[2].kind(),
            StatementKind::VarDecl { init, .. } if matches!(init.kind(), ExprKind::ArrayLit(_))
        ));
    }
    #[test]
    fn test_parse_ref_and_struct_patterns() {
        // `&v`, `const &v`, déconstruction qualifiée et générique.
        let pats = |head: &str| -> Pattern {
            let prog = parse_ok(&format!(
                "karyam mukhyam() -> purnanka {{ pariksha x {{ {head} => {{ pratigaccha 0; }} _ => {{ pratigaccha 1; }} }} }}"
            ));
            match &prog.functions[0].body[0].kind() {
                StatementKind::Expr(e) => match e.kind() {
                    ExprKind::Match { arms, .. } => arms[0].pattern.clone(),
                    other => panic!("match attendu, trouvé {:?}", other),
                },
                other => panic!("instruction match attendue, trouvé {:?}", other),
            }
        };
        assert!(matches!(
            pats("&v"),
            Pattern::Ref {
                is_const: false,
                ..
            }
        ));
        assert!(matches!(
            pats("const &v"),
            Pattern::Ref { is_const: true, .. }
        ));
        assert!(matches!(
            pats("Pt { x: 0, y: v }"),
            Pattern::Struct { ref name, ref fields, .. } if name == "Pt" && fields.len() == 2
        ));
        assert!(matches!(
            pats("geo::Pt { x: _ }"),
            Pattern::Struct { ref name, .. } if name == "geo::Pt"
        ));
        assert!(matches!(
            pats("Boite<T> { v: x }"),
            Pattern::Struct { ref name, ref type_args, .. } if name == "Boite" && type_args.len() == 1
        ));
    }
    #[test]
    fn test_parse_lambda_and_vidhi_type() {
        // Type vidhi[T] -> R, lambda immédiate et stockée, appel indirect.
        let prog = parse_ok(
            "karyam mukhyam() -> purnanka { mana f: vidhi[purnanka] -> purnanka = (x) => x + 1; pratigaccha ((y: purnanka) => y * 2)(3) + f(1); }",
        );
        let body = &prog.functions[0].body;
        assert!(matches!(
            body[0].kind(),
            StatementKind::VarDecl { ty: Some(Type::Vidhi { .. }), init, .. }
                if matches!(init.kind(), ExprKind::Lambda { .. })
        ));
        assert!(matches!(
            body[1].kind(),
            StatementKind::Return(Some(e)) if matches!(e.kind(), ExprKind::Binary { .. })
        ));
        let prog2 = parse_ok(
            "karyam mukhyam() -> purnanka { mana j = ((x: purnanka) => x * 3)(5); pratigaccha j; }",
        );
        assert!(matches!(
            prog2.functions[0].body[0].kind(),
            StatementKind::VarDecl { init, .. } if matches!(init.kind(), ExprKind::CallValue { .. })
        ));
    }

    // --- Revue du 21/12 : virgules finales, séparateur de struct, profondeur lambda ---

    /// Analyse un programme complet sur un thread à grande pile (cf.
    /// `expr_of`).
    fn program_of(code: &str) -> Result<Program, Diag> {
        let code = code.to_string();
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(move || {
                let tokens = crate::lexer::Lexer::new(&code).tokenize()?;
                Parser::new(tokens).parse_program()
            })
            .unwrap()
            .join()
            .unwrap()
    }

    #[test]
    fn test_trailing_commas_accepted_in_calls() {
        // Appel direct, méthode, mudraya, init de struct : la virgule
        // finale est acceptée, cohérente avec les littéraux de tableau.
        for src in [
            "karyam somme(u: purnanka, v: purnanka) -> purnanka { pratigaccha u + v ; }\
             karyam m() -> purnanka { mana a = somme(1, 2,) ; pratigaccha a ; }",
            "karyam m() -> purnanka { mana a = [1] ; a.yojaya(2,) ; pratigaccha 0 ; }",
            "karyam m() -> purnanka { mudraya(\"%d\\n\", 1,) ; pratigaccha 0 ; }",
            "rupam Pt { x: purnanka, y: purnanka }\
             karyam m() -> purnanka { mana p = Pt { x: 1, y: 2, } ; pratigaccha p.x ; }",
        ] {
            let r = program_of(src);
            assert!(
                r.is_ok(),
                "virgule finale refusée : {}\n{:#}",
                src,
                r.unwrap_err()
            );
        }
    }

    #[test]
    fn test_missing_field_separator_is_rejected() {
        // `Pt { x: 1 y: 2 }` était accepté silencieusement : la virgule
        // manquante doit être une erreur (cohérent avec les appels).
        let r = program_of(
            "rupam Pt { x: purnanka, y: purnanka }\
             karyam m() -> purnanka { mana p = Pt { x: 1 y: 2 } ; pratigaccha p.x ; }",
        );
        let err = r.expect_err("champs sans séparateur acceptés");
        assert!(
            err.to_string().contains("entre les champs"),
            "message sans la cause réelle : {}",
            err
        );
    }

    #[test]
    fn test_lambda_backtrack_propagates_nesting_error() {
        // `(x) => <1100 niveaux>` : l'erreur d'imbrication doit être
        // propagée telle quelle, pas remplacée par le diagnostic du reparse
        // en expression parenthésée (« attendu ';' … trouvé => »).
        let deep = "(x) => ".to_string() + &"(".repeat(1100) + "x" + &")".repeat(1100);
        let src = format!("karyam m() -> purnanka {{ parivartya r = {deep} ; pratigaccha 0 ; }}");
        let err = program_of(&src).expect_err("profondeur maximale acceptée");
        assert!(
            err.to_string().contains("imbrication trop profonde"),
            "vraie cause masquée : {}",
            err
        );
    }
}
