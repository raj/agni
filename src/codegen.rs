use crate::ast::*;
use crate::const_eval::{self, ConstTypes, ConstValue};
use crate::diag::{Diag, Err};
use crate::resolve::{explicit_global, fn_key, qname};
use crate::ty::{FloatKind, IntKind};
use crate::typechecker::{flatten_pattern, pattern_label, unwrap_ref_pattern};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct FnSig {
    pub params: Vec<Type>,
    pub return_type: Type,
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub _name: String,
    pub fields: Vec<(String, Type)>,
    /// Alignement déclaré `align(N)` (0 = naturel).
    pub align: u64,
    /// Marqueur `root` (P3) : champs croissants sur piles propres.
    pub root: bool,
    pub field_indices: HashMap<String, usize>,
    /// Valeurs par défaut des champs, parallèles à `fields`.
    pub defaults: Vec<Option<Box<Expr>>>,
    /// Membres du type LLVM, dans l'ordre — bourrages compris — et indice
    /// du membre de chaque champ dans cette liste (parallèle à `fields`).
    /// Fixés par [`CodeGen::layout_struct_types`] une fois toutes les
    /// structures enregistrées.
    pub llvm_members: Vec<String>,
    pub llvm_index: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct MethodInfo {
    pub mangled_name: String,
    pub return_type: Type,
    pub params: Vec<Param>,
}

/// Variables visibles : nom Agni -> (adresse du stockage, type).
///
/// L'adresse est TOUJOURS un pointeur vers le stockage de la variable :
/// - scalaires / pointeurs : un alloca `T*` contenant la valeur ;
/// - रूपम् / जाति : un pointeur `%struct.X*` / `%enum.X*` vers la valeur
///   elle-même (alloca de l'agrégat, `%arg.idam`, ou copie Data Stack
///   capturée par une tâche).
type Locals = HashMap<String, (String, Type)>;

/// Labels d'une boucle 'यावत्' (while) en cours de génération, utilisés par
/// 'त्यज' (tyaj / break) et 'पुनः' (punah / continue).
#[derive(Debug, Clone)]
struct LoopLabels {
    /// Label de ré-évaluation de la condition (cible de 'पुनः').
    cond_label: String,
    /// Label de sortie de boucle (cible de 'त्यज').
    end_label: String,
    /// Profondeur de la pile des क्षेत्र à l'entrée de la boucle : les marques
    /// des क्षेत्र ouverts dans le corps doivent être restaurées avant de sauter.
    entry_scope_depth: usize,
    /// Nombre de variables croissantes (étape 8) à l'entrée de la boucle :
    /// leurs piles propres sont restaurées avant de sauter.
    growable_depth: usize,
    /// Profondeur de la pile des portées `defer` à l'entrée de la boucle :
    /// `त्यज`/`पुनः` exécutent les defer au-dessus de cette profondeur.
    defer_depth: usize,
    /// Sommet de pile commune à l'entrée de la boucle, si la sonde du
    /// typeur a prouvé le corps récupérable par itération
    /// (PLAN_CORR_PILE_PAR_APPEL) : `पुनः` et la fin de corps y rendent
    /// la pile, `end_label` la rend une fois en sortie.
    reclaim_mark: Option<String>,
}

/// Conteneur parcouru par une boucle `प्रति` (étape 8/10).
#[derive(Debug, Clone)]
enum ForContainer {
    /// `श्रेणी[T]` : éléments après l'en-tête de longueur.
    Header,
    /// `T[k]` : tableau fixe en ligne.
    Fixed(Type),
    /// `T[:]` : vue (adresse, longueur) — étape 10.
    Slice,
    /// `u8[varint]` : données à +10, accès via `agni_varint_elem`.
    Varint,
}

/// Nature de la fonction LLVM en cours de génération (détermine la forme du
/// `ret` : `i32` pour main, `i8*` pour un corps de tâche असमकालिक).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FnKind {
    Main,
    Normal,
    Task,
}

/// État propre à UNE fonction LLVM. Sauvegardé / remplacé / restauré autour
/// de la génération d'un corps de tâche (fonction séparée générée au milieu
/// de sa fonction parente) : rien ne doit fuiter de l'une à l'autre.
#[derive(Debug)]
struct FnCtx {
    kind: FnKind,
    /// Type Agni de `pratigaccha` (पूर्णाङ्कः pour un corps de tâche).
    ret_type: Type,
    reg_counter: usize,
    /// Marques (registres) des क्षेत्र actifs, du plus externe au plus interne.
    scope_stack: Vec<String>,
    /// Boucles 'यावत्' en cours de génération (pour 'त्यज' / 'पुनः').
    loop_stack: Vec<LoopLabels>,
    /// Allocas hoistés dans le bloc 'entry' (jamais d'alloca ailleurs : un
    /// alloca dans un corps de boucle épuiserait la pile d'appels).
    pending_allocas: Vec<String>,
    /// Promotion au retour : (sommet de Data Stack, profondeur des marques) à
    /// l'entrée, quand le type de retour vit sur la Data Stack (श्रेणी / वाक्यम्).
    fn_entry: Option<(String, String)>,
    /// Sommet de pile commune à l'entrée, pour `FnKind::Normal`
    /// uniquement (PLAN_CORR_PILE_PAR_APPEL, D5) : réutilisé par
    /// `fn_entry` quand le retour porte du DS, sinon cible de la
    /// récupération d'épilogue des fonctions propres non-DS.
    reclaim_top: Option<String>,
    /// L'épilogue doit-il rendre la pile commune à `reclaim_top` avant
    /// chaque `ret` ? Posé dans `emit_function_in_ctx` sous garde
    /// `FnKind::Normal` + résumé propre + retour non-DS.
    reclaim_epilogue: bool,
    /// Jointure structurée : registre de `agni_task_mark()` à l'entrée, quand
    /// le corps lance au moins une tâche असमकालिक.
    task_mark: Option<String>,
    /// Variables croissantes locales (étape 8) : (identifiant de pile propre,
    /// alloca du sommet sauvegardé à la déclaration), dans l'ordre de
    /// déclaration — restaurées en sens inverse aux sorties de portée/boucle.
    growables: Vec<(i64, String)>,
    /// Slot (alloca `i64*`) → (pile propre, alloca du sommet) pour les
    /// variables croissantes, afin de router push/affectations.
    growable_slots: HashMap<String, (i64, String)>,
    /// Prochain identifiant de pile propre (1 = première variable).
    next_stack_id: i64,
    /// Piles propres des champs croissants de structures racines, par
    /// instance : alloca de l'instance -> champ -> (id de pile, sommet
    /// sauvegardé). Un identifiant par site d'initialisation littérale,
    /// transféré de l'alloca temporaire du littéral vers le slot de la
    /// variable destination à la déclaration/affectation — jamais partagé
    /// entre deux instances vivantes du même type.
    root_instance_stacks: HashMap<String, HashMap<String, (i64, String)>>,
    /// Identifiants libérés à la sortie d'une portée `क्षेत्र` (réutilisation
    /// lexicale façon coloration : les portées sœurs partagent le même id).
    free_stack_ids: Vec<i64>,
    /// Portées `defer` actives (P2 vague 4), de la plus externe à la plus
    /// interne ; chaque portée liste ses corps enregistrés dans l'ordre.
    defer_scopes: Vec<Vec<Vec<Statement>>>,
    /// Base d'émission des `defer` : les `return … from` émis pendant
    /// l'émission d'un corps `defer` ne ré-émettent que les portées créées
    /// depuis (empêche la récursion infinie de génération).
    defer_emit_base: usize,
}

impl FnCtx {
    fn new(kind: FnKind, ret_type: Type) -> Self {
        Self {
            kind,
            ret_type,
            reg_counter: 0,
            scope_stack: Vec::new(),
            loop_stack: Vec::new(),
            pending_allocas: Vec::new(),
            fn_entry: None,
            reclaim_top: None,
            reclaim_epilogue: false,
            task_mark: None,
            growables: Vec::new(),
            growable_slots: HashMap::new(),
            next_stack_id: 1,
            free_stack_ids: Vec::new(),
            root_instance_stacks: HashMap::new(),
            defer_scopes: Vec::new(),
            defer_emit_base: 0,
        }
    }
}

/// Opérande d'une opération binaire, déjà évalué : l'expression du source
/// (pour reconnaître un littéral qui s'adapte au type de l'autre opérande),
/// sa valeur LLVM et son type.
struct Operand<'a> {
    expr: &'a Expr,
    val: String,
    ty: Type,
}

pub struct CodeGen {
    /// Mode debug : émission des contrôles de débordement (+ - * et négation)
    /// sur les पूर्णाङ्कः. La division est TOUJOURS vérifiée.
    debug_checks: bool,
    /// Spans d'indexation prouvés en bornes par le typeur (BCE, P3).
    /// Bornes prouvées par le typeur (BCE), rangées par (fonction concrète, span) :
    /// deux instances d'un même générique partagent leurs spans.
    proven_bounds: std::collections::HashSet<(String, crate::diag::Span)>,
    /// Hints de récupération de Data Stack prouvés par la sonde du typeur
    /// (PLAN_CORR_PILE_PAR_APPEL) : boucles récupérables par itération et
    /// fonctions propres à épilogue récupérant.
    reclaim_hints: crate::typechecker::ReclaimHints,
    /// Départs de lignes des sources (pour les marqueurs de position runtime).
    line_starts: HashMap<usize, Vec<usize>>,
    /// Suppression du prochain contrôle de bornes (posé par les sites
    /// d'indexation prouvés BCE, consommé par `emit_bounds_check`).
    suppress_bounds: bool,
    /// Vrai dès qu'un intrinsic d'arithmétique vérifiée a été émis (pour ne
    /// déclarer les @llvm.s*.with.overflow que s'ils sont réellement utilisés).
    /// Intrinsics `@llvm.s*.with.overflow.iN` réellement émis, pour ne déclarer
    /// que ceux-là (opéré par `("sadd" | "ssub" | "smul", largeur en bits)`).
    overflow_intrinsics: BTreeSet<(&'static str, u32)>,
    strings: Vec<String>,
    string_map: HashMap<String, usize>,
    label_counter: usize,
    task_counter: usize,
    struct_map: HashMap<String, StructInfo>,
    enum_map: HashMap<String, EnumDef>,
    method_map: HashMap<(String, String), MethodInfo>,
    fn_sigs: HashMap<String, FnSig>,
    /// Symboles C des déclarations externes : nom qualifié -> symbole brut
    /// (le nom écrit, latin, sans espace de noms).
    extern_symbols: HashMap<String, String>,
    /// Symboles C des fonctions `export` (P3) : nom qualifié -> symbole C.
    export_symbols: HashMap<String, String>,
    /// Retour longue distance (`return E from fn`, P3) : fonction cible -> id > 0.
    longret_ids: HashMap<String, i64>,
    /// Clé de la fonction en cours de génération (pour intercepter ses retours longue distance).
    current_fn_key: Option<String>,
    /// Fonctions de tâches (corps असमकालिक), émises après les autres.
    aux_functions: String,
    /// Helpers de promotion récursive au retour (`type_key` -> nom `@agni_promote.N`).
    promote_helpers: HashMap<String, String>,
    ctx: FnCtx,
    /// Constantes globales `नित्यम्` / `const` évaluées : nom → (constante LLVM, type).
    const_values: HashMap<String, (String, Type)>,
    /// Valeurs des constantes (conditions `const yadi` au codegen).
    const_val_map: HashMap<String, crate::const_eval::ConstValue>,
    /// Globales par thread : nom qualifié → (id de slot, type annoté).
    globals: HashMap<String, (usize, Option<Type>)>,
    /// Types résolus des globales par id (inférés à l'initialisation).
    global_types: HashMap<usize, Type>,
    /// Espace de noms de la fonction en cours de generation, utilise pour
    /// resoudre les appels de fonctions non qualifies.
    current_namespace: Option<String>,
}

impl CodeGen {
    /// Fournit les spans d'indexation prouvés en bornes (BCE, P3) : les
    /// contrôles correspondants seront omis à la génération.
    pub fn set_proven_bounds(
        &mut self,
        bounds: std::collections::HashSet<(String, crate::diag::Span)>,
    ) {
        self.proven_bounds = bounds;
    }

    /// Fournit les hints de récupération prouvés par la sonde du typeur
    /// (PLAN_CORR_PILE_PAR_APPEL) : boucles à récupérer par itération et
    /// fonctions dont l'épilogue rend la pile commune au sommet d'entrée.
    pub fn set_reclaim_hints(&mut self, hints: crate::typechecker::ReclaimHints) {
        self.reclaim_hints = hints;
    }

    /// Le stmt de boucle au span donné est-il récupérable par itération
    /// dans la fonction concrète en cours de génération ?
    fn loop_reclaimable(&self, span: crate::diag::Span) -> bool {
        match &self.current_fn_key {
            Some(key) => self.reclaim_hints.loops.contains(&(key.clone(), span)),
            None => false,
        }
    }

    /// Le span d'indexation courant a-t-il été prouvé en bornes pour la
    /// fonction concrète en cours de génération ? Deux instances d'un même
    /// générique partagent leurs spans : la clé inclut la fonction.
    fn bound_proven(&self, span: crate::diag::Span) -> bool {
        match &self.current_fn_key {
            Some(key) => self.proven_bounds.contains(&(key.clone(), span)),
            None => false,
        }
    }

    /// Symbole LLVM d'une fonction par son nom qualifié : symbole C brut si
    /// la fonction est `export` (P3), sinon le symbole interne habituel.
    fn fn_symbol(&self, key: &str) -> String {
        match self.export_symbols.get(key) {
            Some(s) => s.clone(),
            None => function_symbol(key),
        }
    }

    /// Résout un offset de référence relative (P3) en pointeur présenté `T&` :
    /// pool nommé -> index d'éléments depuis la base du pool ;
    /// auto-relative (pool vide) -> offset en octets depuis la base hôte.
    ///
    /// `pool` : type et valeur du pool nommé, quand il y en a un. La borne
    /// d'un offset n'est prouvée qu'à sa création (`&pool[i]`) ; le pool a pu
    /// depuis être réassigné ou rétréci, et un offset périmé désignerait
    /// hors de son stockage courant (lecture d'un voisin, écriture chez
    /// lui) : la longueur courante est contrôlée à **chaque**
    /// déréférencement. Les tableaux fixes n'y sont pas soumis : leur taille
    /// ne change pas. Les références auto-relatives non plus : leur offset
    /// est borné à la création par la taille de l'hôte, qu'aucune copie ne
    /// change.
    fn relref_to_ptr(
        &mut self,
        rel_ty: &Type,
        offset: &str,
        base: &str,
        pool_info: Option<(&Type, &str)>,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let Type::RelRef {
            pointee,
            bits,
            signed,
            pool,
            is_const,
        } = rel_ty
        else {
            return Ok((offset.to_string(), rel_ty.clone()));
        };
        let off64 = self.new_reg();
        let op = if *signed { "sext" } else { "zext" };
        out.push_str(&format!(
            "  {} = {} i{} {} to i64\n",
            off64, op, bits, offset
        ));
        let ptr = if pool.is_empty() {
            let bytes = self.new_reg();
            out.push_str(&format!(
                "  {} = bitcast {}* {} to i8*\n",
                bytes,
                self.llvm_type(pointee),
                base
            ));
            let p = self.new_reg();
            out.push_str(&format!(
                "  {} = getelementptr inbounds i8, i8* {}, i64 {}\n",
                p, bytes, off64
            ));
            let typed = self.new_reg();
            let ty_str = self.llvm_type(pointee);
            out.push_str(&format!("  {} = bitcast i8* {} to {}*\n", typed, p, ty_str));
            typed
        } else {
            if let Some((pool_ty, pool_val)) = pool_info
                && matches!(
                    pool_ty,
                    Type::Shreni(_) | Type::FrozenArray(_) | Type::GrowShrinkArray(_)
                )
            {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, pool_val
                ));
                // Toujours émis : la suppression BCE (`suppress_bounds`)
                // ne concerne que l'indexation prouvée du site courant, pas
                // un déréférencement imbriqué dans son indice.
                let saved_suppress = self.suppress_bounds;
                self.suppress_bounds = false;
                self.emit_bounds_check(&off64, &len, out);
                self.suppress_bounds = saved_suppress;
            }
            self.emit_elem_gep(base, &off64, pointee, out)
        };
        Ok((
            ptr,
            Type::Ref {
                pointee: pointee.clone(),
                is_const: *is_const,
                optional: false,
            },
        ))
    }

    /// Émet un contrôle de bornes, sauf si le site courant est prouvé (BCE).
    fn emit_bounds_check(&mut self, idx: &str, len: &str, out: &mut String) {
        if !self.suppress_bounds {
            out.push_str(&format!(
                "  call void @agni_bounds_check(i64 {}, i64 {})\n",
                idx, len
            ));
        }
    }

    /// Vérifie qu'un offset de référence relative tient dans son type de
    /// stockage (`i16`/`u32`/…) avant troncature : sans ce contrôle,
    /// `&pool[65537]` en `u16` désignait silencieusement `pool[1]`.
    fn emit_relref_range_check(
        &mut self,
        off: &str,
        storage: &Type,
        out: &mut String,
    ) -> Result<(), Diag> {
        let Type::Int(kind) = storage else {
            return Err(format!(
                "Erreur interne : stockage de référence relative non entier '{}'",
                storage
            ));
        };
        let (lo, hi): (i128, i128) = if kind.is_signed() {
            (kind.min(), kind.max())
        } else {
            (0, kind.max())
        };
        let below = self.new_reg();
        out.push_str(&format!("  {} = icmp slt i64 {}, {}\n", below, off, lo));
        self.emit_panic_if(
            &below,
            "référence relative : offset hors de la plage du type de stockage",
            out,
        );
        if kind.is_signed() {
            let above = self.new_reg();
            out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", above, off, hi));
            self.emit_panic_if(
                &above,
                "référence relative : offset hors de la plage du type de stockage",
                out,
            );
        } else {
            let above = self.new_reg();
            out.push_str(&format!("  {} = icmp ugt i64 {}, {}\n", above, off, hi));
            self.emit_panic_if(
                &above,
                "référence relative : offset hors de la plage du type de stockage",
                out,
            );
        }
        Ok(())
    }

    /// Base (pointeur du premier élément) du pool d'une référence relative,
    /// résolue depuis les locales — jamais l'adresse de la structure hôte.
    /// Pool nommé par une référence relative : pointeur de son premier
    /// élément (base des offsets), type et valeur du pool. Implémentation
    /// unique, partagée par toutes les formes de déréférencement (variable,
    /// champ lu, champ écrit au travers).
    fn relref_pool(
        &mut self,
        pool: &str,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type, String), Diag> {
        let (pool_slot, pool_ty) = locals
            .get(pool)
            .cloned()
            .ok_or_else(|| format!("Pool '{}' introuvable pour la référence relative", pool))?;
        let pool_val = self.load_value(&pool_ty, &pool_slot, out);
        let base = match &pool_ty {
            Type::Shreni(e) | Type::FrozenArray(e) | Type::GrowShrinkArray(e) => {
                self.emit_array_element_ptr_unchecked(&pool_val, "0", e, out)
            }
            Type::FixedArray(_, _) => self.emit_fixed_gep(&pool_val, &pool_ty, "0", false, out),
            other => {
                return Err(format!(
                    "Pool de référence relative '{}' : type conteneur non supporté '{}'",
                    pool, other
                ));
            }
        };
        Ok((base, pool_ty, pool_val))
    }

    /// Ligne/colonne (1-based) d'un span, via les départs de lignes cachés.
    /// Le source est emprunté sur place (`with_source_at`) : aucun clone du
    /// texte par instruction.
    fn line_col(&mut self, span: crate::diag::Span) -> (usize, usize) {
        let starts = self.line_starts.entry(span.file).or_insert_with(|| {
            crate::diag::with_source_at(span.file, |_name, text| {
                let mut v = vec![0usize];
                for (i, b) in text.bytes().enumerate() {
                    if b == b'\n' {
                        v.push(i + 1);
                    }
                }
                v
            })
            .unwrap_or_else(|| vec![0usize])
        });
        let idx = starts.partition_point(|&s| s <= span.start);
        let line = idx;
        let line_start = starts[idx - 1];
        let col = crate::diag::with_source_at(span.file, |_name, text| {
            text[line_start..span.start.min(text.len())].chars().count() + 1
        })
        .unwrap_or(1);
        (line, col)
    }

    /// Marqueur de position runtime (traces par cadre P3) au début d'une
    /// instruction : met à jour la localisation du cadre courant avec
    /// `fichier:ligne:colonne` (chaîne constante préformatée).
    ///
    /// Émis en mode debug seulement (`--debug` ou `-O 0`) : c'est un appel
    /// externe par instruction, opaque pour l'optimiseur — en mode optimisé,
    /// il ralentissait les benchmarks de 1,4× à 2,9× (jusqu'à 10× sur une
    /// boucle d'appels). Jamais dédupliqué : une même instruction peut être
    /// émise plusieurs fois (corps `defer` recopié à chaque sortie, fonctions
    /// monomorphisées) et chaque copie doit porter sa propre position.
    fn emit_line_marker(&mut self, span: crate::diag::Span, out: &mut String) {
        if !self.debug_checks || span == crate::diag::Span::NONE || span.end <= span.start {
            return;
        }
        let (line, col) = self.line_col(span);
        let file = crate::diag::with_source_at(span.file, |name, _text| name.to_string())
            .unwrap_or_else(|| "?".to_string());
        let loc = format!("{file}:{line}:{col}");
        let idx = self.get_or_create_string(&loc);
        let (_, byte_len) = escape_llvm_string(&loc);
        out.push_str(&format!(
            "  call void @agni_set_loc(i8* getelementptr inbounds ([{} x i8], [{} x i8]* @str.{}, i32 0, i32 0))\n",
            byte_len + 1,
            byte_len + 1,
            idx
        ));
    }

    /// Empile un cadre de trace (nom de fonction extrait de la signature
    /// `define ... @nom(...)`) à l'entrée de la fonction — mode debug
    /// seulement, comme [`Self::emit_line_marker`].
    fn emit_frame_push(&mut self, signature: &str, out: &mut String) {
        if !self.debug_checks {
            return;
        }
        let Some(at) = signature.find('@') else {
            return;
        };
        let rest = &signature[at + 1..];
        let name = match rest.find('(') {
            Some(end) => &rest[..end],
            None => rest.trim(),
        };
        if name.is_empty() {
            return;
        }
        let idx = self.get_or_create_string(name);
        let (_, byte_len) = escape_llvm_string(name);
        out.push_str(&format!(
            "  call void @agni_frame_push(i8* getelementptr inbounds ([{} x i8], [{} x i8]* @str.{}, i32 0, i32 0))\n",
            byte_len + 1,
            byte_len + 1,
            idx
        ));
    }

    /// Dépile le cadre de trace courant (avant chaque `ret`) — mode debug
    /// seulement, comme [`Self::emit_line_marker`].
    fn emit_frame_pop(&mut self, out: &mut String) {
        if !self.debug_checks {
            return;
        }
        out.push_str("  call void @agni_frame_pop()\n");
    }

    pub fn new(debug_checks: bool) -> Self {
        Self {
            debug_checks,
            proven_bounds: std::collections::HashSet::new(),
            reclaim_hints: crate::typechecker::ReclaimHints::default(),
            line_starts: HashMap::new(),
            suppress_bounds: false,
            overflow_intrinsics: BTreeSet::new(),
            strings: Vec::new(),
            string_map: HashMap::new(),
            label_counter: 0,
            task_counter: 0,
            struct_map: HashMap::new(),
            enum_map: HashMap::new(),
            method_map: HashMap::new(),
            fn_sigs: HashMap::new(),
            extern_symbols: HashMap::new(),
            export_symbols: HashMap::new(),
            longret_ids: HashMap::new(),
            current_fn_key: None,
            aux_functions: String::new(),
            promote_helpers: HashMap::new(),
            ctx: FnCtx::new(FnKind::Normal, Type::Shunyam),
            const_values: HashMap::new(),
            const_val_map: HashMap::new(),
            globals: HashMap::new(),
            global_types: HashMap::new(),
            current_namespace: None,
        }
    }

    fn new_reg(&mut self) -> String {
        self.ctx.reg_counter += 1;
        format!("%r{}", self.ctx.reg_counter)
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

    /// Enregistre toutes les structures et enums, puis agence leurs types
    /// LLVM ([`Self::layout_struct_types`]). Les clés sont les noms qualifiés
    /// (`image::Pixel`) : ce sont eux que portent les types de l'AST résolu,
    /// et les noms LLVM en dérivent.
    fn register_types(&mut self, program: &Program) {
        for s in &program.structs {
            let mut fields = Vec::new();
            let mut field_indices = HashMap::new();
            for (idx, f) in s.fields.iter().enumerate() {
                fields.push((f.name.clone(), f.ty.clone()));
                field_indices.insert(f.name.clone(), idx);
            }
            let key = qname(s.namespace.as_deref(), &s.name);
            self.struct_map.insert(
                key.clone(),
                StructInfo {
                    _name: key,
                    fields,
                    align: s.align,
                    root: s.root,
                    field_indices,
                    defaults: s.fields.iter().map(|f| f.default.clone()).collect(),
                    llvm_members: Vec::new(),
                    llvm_index: Vec::new(),
                },
            );
        }
        for e in &program.enums {
            self.enum_map
                .insert(qname(e.namespace.as_deref(), &e.name), e.clone());
        }
        self.layout_struct_types(program);
    }

    /// Alignement que LLVM donne naturellement au type émis pour `ty` — sans
    /// l'alignement déclaré `align(N)`, que l'IR ne peut pas imposer à un
    /// champ. Doit refléter la *data layout* de la cible pour les types
    /// qu'émet [`Self::llvm_type`].
    fn llvm_natural_align(&self, ty: &Type) -> u64 {
        match ty {
            Type::Index { base, .. } => self.llvm_natural_align(base),
            Type::RelRef { bits, .. } => ((bits / 8) as u64).max(1),
            Type::Int(k) => (k.bits() as u64 / 8).max(1),
            Type::Float(_) => 8,
            Type::Satyam => 1,
            Type::FixedArray(elem, _) => self.llvm_natural_align(elem),
            Type::BoundedArray(elem, _) | Type::Slice(elem) => self.llvm_natural_align(elem).max(8),
            Type::Tuple(ts) => ts
                .iter()
                .map(|t| self.llvm_natural_align(t))
                .max()
                .unwrap_or(1),
            Type::Custom(name) => self
                .struct_map
                .get(name)
                .map(|info| {
                    info.fields
                        .iter()
                        .map(|(_, t)| self.llvm_natural_align(t))
                        .max()
                        .unwrap_or(1)
                })
                // Une जाति est `{ i64, payload }` : alignée à 8.
                .unwrap_or(8),
            // Pointeurs et poignées.
            _ => 8,
        }
    }

    /// Agence chaque structure dans son type LLVM comme le modèle de layout
    /// (`crate::ty::layout_struct`) : tout se passe comme si `sizeof` et
    /// `offsetof` étaient calculés par le modèle.
    ///
    /// LLVM place un champ à son alignement *naturel* ; il ignore l'alignement
    /// déclaré d'un champ (`rupam align(16) Inner` est, pour lui, aligné à 8).
    /// Le modèle arrondit en revanche l'offset d'un champ à son alignement
    /// déclaré. Sans interversion, les deux agencements divergeaient dès
    /// qu'une structure `align(N)` est embarquée : `offsetof` était faux, et
    /// une copie dimensionnée par le modèle (48 octets) débordait de l'alloca
    /// LLVM (32 octets) — à chaque `await` d'une tâche qui la capture, par
    /// exemple. D'où un champ de bourrage `[n x i8]` devant tout champ que le
    /// modèle place plus loin que LLVM, et un bourrage final jusqu'à la
    /// taille du modèle.
    fn layout_struct_types(&mut self, program: &Program) {
        let names: Vec<String> = program
            .structs
            .iter()
            .map(|s| qname(s.namespace.as_deref(), &s.name))
            .collect();
        for name in names {
            let Some(info) = self.struct_map.get(&name).cloned() else {
                continue;
            };
            // Offsets et tailles du modèle, champ par champ.
            let mut model: Vec<(u64, u64)> = Vec::with_capacity(info.fields.len());
            let mut offset = 0u64;
            let mut known = true;
            for (_, fty) in &info.fields {
                match self.layout_size_and_align(fty) {
                    Result::Ok((fsize, falign)) => {
                        offset = offset.div_ceil(falign) * falign;
                        model.push((offset, fsize));
                        offset += fsize;
                    }
                    Result::Err(_) => {
                        known = false;
                        break;
                    }
                }
            }
            let declared_size = self
                .layout_size_and_align(&Type::Custom(name.clone()))
                .map(|(size, _)| size)
                .ok();
            let (members, indices) = match (known, declared_size) {
                (true, Some(total)) => {
                    let mut members = Vec::new();
                    let mut indices = Vec::with_capacity(model.len());
                    // Endroit où LLVM en est dans la structure, et
                    // alignement qu'il lui donne (membre le plus aligné).
                    let mut natural = 0u64;
                    let mut natural_align = 1u64;
                    for ((_, fty), (model_off, fsize)) in info.fields.iter().zip(&model) {
                        let member_align = self.llvm_natural_align(fty);
                        natural_align = natural_align.max(member_align);
                        natural = natural.div_ceil(member_align) * member_align;
                        if *model_off > natural {
                            members.push(format!("[{} x i8]", model_off - natural));
                        }
                        indices.push(members.len());
                        members.push(self.llvm_type(fty));
                        natural = model_off + fsize;
                    }
                    // Bourrage final : seulement si la taille du modèle dépasse
                    // celle qu'alloue LLVM (arrondie à son propre alignement) —
                    // le cas d'un `align(N)` déclaré plus fort que l'alignement
                    // naturel.
                    let llvm_end = natural.div_ceil(natural_align) * natural_align;
                    if total > llvm_end {
                        members.push(format!("[{} x i8]", total - natural));
                    }
                    (members, indices)
                }
                // Layout inconnu (type inconnu : le typeur le signale) :
                // champs seuls, sans bourrage.
                _ => (
                    info.fields.iter().map(|(_, t)| self.llvm_type(t)).collect(),
                    (0..info.fields.len()).collect(),
                ),
            };
            if let Some(info) = self.struct_map.get_mut(&name) {
                info.llvm_members = members;
                info.llvm_index = indices;
            }
        }
    }

    pub fn generate(mut self, program: &Program) -> Result<String, Diag> {
        self.register_types(program);

        // 2. Enregistrer toutes les méthodes des blocs d'implémentation
        for impl_block in &program.impls {
            let struct_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
            for method in &impl_block.methods {
                self.method_map.insert(
                    (struct_key.clone(), method.name.clone()),
                    MethodInfo {
                        mangled_name: method_symbol(&struct_key, &method.name),
                        return_type: method.return_type.clone(),
                        params: method.params.clone(),
                    },
                );
            }
        }

        // 3. Collecte des signatures de toutes les fonctions globales
        for function in &program.functions {
            if function.exported {
                self.export_symbols
                    .insert(fn_key(function), export_symbol(function));
            }
            self.fn_sigs.insert(
                fn_key(function),
                FnSig {
                    params: function.params.iter().map(|p| p.ty.clone()).collect(),
                    return_type: function.return_type.clone(),
                },
            );
        }
        // 3a. Collecte des cibles de retour longue distance (`return E from fn`).
        // Parcours exhaustif : toute expression/inspection susceptible de
        // contenir un bloc armant un retour longue distance (`return E from
        // fn`), dans n'importe quelle position d'instruction ou d'expression.
        fn collect_longret_targets(stmts: &[Statement], out: &mut HashMap<String, i64>) {
            for s in stmts {
                collect_longret_stmt(s, out);
            }
        }
        fn collect_longret_stmt(s: &Statement, out: &mut HashMap<String, i64>) {
            match s.kind() {
                StatementKind::ReturnFrom { target, .. } => {
                    let key = explicit_global(target).to_string();
                    if !out.contains_key(&key) {
                        let id = (out.len() as i64) + 1;
                        out.insert(key, id);
                    }
                }
                StatementKind::Return(Some(e)) => collect_longret_expr(e, out),
                StatementKind::Expr(e)
                | StatementKind::VarDecl { init: e, .. }
                | StatementKind::TupleDecl { init: e, .. }
                | StatementKind::Assign { expr: e, .. }
                | StatementKind::RefAssign { expr: e, .. }
                | StatementKind::AssignOp { expr: e, .. } => collect_longret_expr(e, out),
                StatementKind::FieldAssign { object, expr, .. }
                | StatementKind::FieldAssignOp { object, expr, .. } => {
                    collect_longret_expr(object, out);
                    collect_longret_expr(expr, out);
                }
                StatementKind::IndexAssign { array, index, expr } => {
                    collect_longret_expr(array, out);
                    collect_longret_expr(index, out);
                    collect_longret_expr(expr, out);
                }
                StatementKind::IndexAssignOp {
                    array, index, expr, ..
                } => {
                    collect_longret_expr(array, out);
                    collect_longret_expr(index, out);
                    collect_longret_expr(expr, out);
                }
                StatementKind::ChanSend { channel, expr } => {
                    collect_longret_expr(channel, out);
                    collect_longret_expr(expr, out);
                }
                StatementKind::Scope(b)
                | StatementKind::Async { body: b, .. }
                | StatementKind::Defer { body: b } => collect_longret_targets(b, out),
                StatementKind::For { iter, body, .. } => {
                    collect_longret_expr(iter, out);
                    collect_longret_targets(body, out);
                }
                StatementKind::While { cond, body } => {
                    collect_longret_expr(cond, out);
                    collect_longret_targets(body, out);
                }
                StatementKind::Guard { cond, else_body } => {
                    collect_longret_expr(cond, out);
                    collect_longret_targets(else_body, out);
                }
                StatementKind::ConstFor { body, .. } => collect_longret_targets(body, out),
                StatementKind::Assert { cond, .. } => collect_longret_expr(cond, out),
                _ => {}
            }
        }
        fn collect_longret_expr(e: &Expr, out: &mut HashMap<String, i64>) {
            match e.kind() {
                ExprKind::Block { stmts, .. } => collect_longret_targets(stmts, out),
                ExprKind::Cast { expr, .. }
                | ExprKind::Unary { expr, .. }
                | ExprKind::RefOf(expr)
                | ExprKind::Await(expr)
                | ExprKind::ChanRecv(expr)
                | ExprKind::Lambda { body: expr, .. } => collect_longret_expr(expr, out),
                ExprKind::ConstIf {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    collect_longret_expr(cond, out);
                    collect_longret_expr(then_branch, out);
                    if let Some(eb) = else_branch {
                        collect_longret_expr(eb, out);
                    }
                }
                ExprKind::StructInit { fields, .. } => {
                    for (_, f) in fields {
                        collect_longret_expr(f, out);
                    }
                }
                ExprKind::FieldAccess { object, .. } => collect_longret_expr(object, out),
                ExprKind::MethodCall { object, args, .. } => {
                    collect_longret_expr(object, out);
                    for a in args {
                        collect_longret_expr(a, out);
                    }
                }
                ExprKind::ArrayLit(elems) | ExprKind::TupleLit(elems) => {
                    for el in elems {
                        collect_longret_expr(el, out);
                    }
                }
                ExprKind::RepeatLit { value, count } => {
                    collect_longret_expr(value, out);
                    collect_longret_expr(count, out);
                }
                ExprKind::IndexAccess { array, index } => {
                    collect_longret_expr(array, out);
                    collect_longret_expr(index, out);
                }
                ExprKind::Binary { left, right, .. } => {
                    collect_longret_expr(left, out);
                    collect_longret_expr(right, out);
                }
                ExprKind::Call { args, .. } => {
                    for a in args {
                        collect_longret_expr(a, out);
                    }
                }
                ExprKind::CallValue { callee, args } => {
                    collect_longret_expr(callee, out);
                    for a in args {
                        collect_longret_expr(a, out);
                    }
                }
                ExprKind::EnumVariant {
                    payload: Some(p), ..
                } => {
                    collect_longret_expr(p, out);
                }
                ExprKind::EnumVariant { .. } => {}
                ExprKind::If {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    collect_longret_expr(cond, out);
                    collect_longret_expr(then_branch, out);
                    if let Some(eb) = else_branch {
                        collect_longret_expr(eb, out);
                    }
                }
                ExprKind::Match { expr, arms } => {
                    collect_longret_expr(expr, out);
                    for arm in arms {
                        collect_longret_expr(&arm.body, out);
                    }
                }
                ExprKind::Range { start, end, .. } => {
                    if let Some(s) = start {
                        collect_longret_expr(s, out);
                    }
                    if let Some(en) = end {
                        collect_longret_expr(en, out);
                    }
                }
                _ => {}
            }
        }
        for f in &program.functions {
            collect_longret_targets(&f.body, &mut self.longret_ids);
        }
        for imp in &program.impls {
            for m in &imp.methods {
                collect_longret_targets(&m.body, &mut self.longret_ids);
            }
        }

        // 3bis. Déclarations externes `extern fn` : mêmes signatures, mais
        // l'appel émet le symbole C brut (voir `generate_extern_call`).
        for e in &program.extern_fns {
            let key = qname(e.namespace.as_deref(), &e.name);
            self.fn_sigs.insert(
                key.clone(),
                FnSig {
                    params: e.params.iter().map(|p| p.ty.clone()).collect(),
                    return_type: e.return_type.clone(),
                },
            );
            self.extern_symbols.insert(key, e.name.clone());
        }

        let mut fn_output = String::new();

        // Constantes globales `नित्यम्` / `const` : évaluées à la compilation
        // — même évaluation que le typeur — et substituées à l'usage.
        let custom = |name: &str| self.custom_def(name);
        for (key, value) in
            const_eval::eval_program_consts(program, &ConstTypes { custom: &custom })?
        {
            self.const_val_map.insert(key.clone(), value.clone());
            self.const_values
                .insert(key, (Self::const_llvm(&value), value.ty()));
        }

        // 3ter. Globales par thread : fonctions d'initialisation générées
        // (types résolus ici, avant les corps qui les lisent).
        for (id, g) in program.globals.iter().enumerate() {
            self.globals
                .insert(qname(g.namespace.as_deref(), &g.name), (id, g.ty.clone()));
        }
        let global_inits_text = self.generate_global_inits(program)?;
        fn_output.push_str(&global_inits_text);

        // 4. Générer toutes les méthodes
        for impl_block in &program.impls {
            self.current_namespace = impl_block.namespace.clone();
            let struct_key = qname(impl_block.namespace.as_deref(), &impl_block.struct_name);
            for method in &impl_block.methods {
                let text = self.generate_method(&struct_key, method)?;
                fn_output.push_str(&text);
            }
        }

        // 5. Générer toutes les fonctions globales
        for function in &program.functions {
            let text = self.generate_function(function)?;
            fn_output.push_str(&text);
        }

        // Assemblage final du fichier .ll (pas de `target triple` : llc
        // utilise la cible de l'hôte).
        let mut full_ll = String::new();
        full_ll.push_str("; ModuleID = 'agni'\n");
        full_ll.push_str("source_filename = \"agni\"\n\n");

        // Déclarations externes libc (printf, fflush) et runtime Agni (Goose Data Stack)
        full_ll.push_str(RUNTIME_DECLS);
        full_ll.push('\n');

        // Intrinsic LLVM d'arithmétique vérifiée (mode debug uniquement) :
        // chaque appel retourne { résultat, bit de débordement }.
        for (op, bits) in &self.overflow_intrinsics {
            full_ll.push_str(&format!(
                "declare {{ i{bits}, i1 }} @llvm.{op}.with.overflow.i{bits}(i{bits}, i{bits})\n"
            ));
        }
        if !self.overflow_intrinsics.is_empty() {
            full_ll.push('\n');
        }

        // Déclarations des types de structures : les champs रूपम् / जाति sont
        // EMBARQUÉS par valeur (`%struct.Out = type { %struct.In, i64 }`),
        // avec les bourrages qui reproduisent l'agencement du modèle de
        // layout (voir `layout_struct_types`).
        for s in &program.structs {
            let name = qname(s.namespace.as_deref(), &s.name);
            let members = self
                .struct_map
                .get(&name)
                .map(|info| info.llvm_members.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| s.fields.iter().map(|f| self.llvm_type(&f.ty)).collect());
            full_ll.push_str(&format!(
                "{} = type {{ {} }}\n",
                struct_type_name(&name),
                members.join(", ")
            ));
        }
        if !program.structs.is_empty() {
            full_ll.push('\n');
        }

        // Déclarations des types d'énumérations (जाति) : { i64, P } ou { i64 }
        for e in &program.enums {
            let e_key = qname(e.namespace.as_deref(), &e.name);
            let zone_llvm = self.enum_zone_llvm(&e_key)?;
            let body = match zone_llvm {
                Some(z) => format!("type {{ i64, {} }}", z),
                None => "type { i64 }".to_string(),
            };
            full_ll.push_str(&format!("{} = {}\n", enum_type_name(&e_key), body));
        }
        if !program.enums.is_empty() {
            full_ll.push('\n');
        }

        // Déclarations des fonctions externes C (FFI vague 1) : une fois par
        // symbole brut. `वाक्यम्` en paramètre devient `i8*`, `T&` un
        // pointeur vers le désigné, les scalaires passent par valeur.
        {
            let mut seen: HashSet<String> = HashSet::new();
            for e in &program.extern_fns {
                if !seen.insert(e.name.clone()) {
                    continue;
                }
                let ret = if e.return_type == Type::Shunyam {
                    "void".to_string()
                } else {
                    self.extern_llvm_type(&e.return_type)
                };
                let params: Vec<String> = e
                    .params
                    .iter()
                    .map(|p| self.extern_llvm_type(&p.ty))
                    .collect();
                full_ll.push_str(&format!(
                    "declare {} @{}({})\n",
                    ret,
                    e.name,
                    params.join(", ")
                ));
            }
            if !program.extern_fns.is_empty() {
                full_ll.push('\n');
            }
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

        // Bibliothèque partagée (pas de `main`) : un constructeur
        // `llvm.global_ctors` initialise les globales et le runtime à la
        // chargement, comme le prologue de `main` le fait pour un exécutable.
        let has_main = program
            .functions
            .iter()
            .any(|f| crate::resolve::fn_key(f) == "main");
        if !has_main {
            let mut ctor = String::from("define void @agni_ctor() {\nentry:\n");
            if !program.globals.is_empty() {
                ctor.push_str("  call void @agni_register_globals()\n");
            }
            ctor.push_str("  call void @agni_init()\n  ret void\n}\n\n");
            full_ll.push_str(&ctor);
            full_ll.push_str(
                "@llvm.global_ctors = appending global [1 x { i32, void ()*, i8* }] [{ i32, void ()*, i8* } { i32 65535, void ()* @agni_ctor, i8* null }]\n",
            );
        }
        Ok(full_ll)
    }

    // =====================================================================
    // Types LLVM
    // =====================================================================

    fn is_enum(&self, name: &str) -> bool {
        self.enum_map.contains_key(name)
    }

    /// Type LLVM nommé d'une रूपम् (`%struct.X`) ou d'une जाति (`%enum.X`).
    fn custom_ty(&self, name: &str) -> String {
        if self.is_enum(name) {
            enum_type_name(name)
        } else {
            struct_type_name(name)
        }
    }

    /// Type LLVM d'une VALEUR Agni (variables, champs, retours).
    fn llvm_type(&self, ty: &Type) -> String {
        match ty {
            Type::RelRef { bits, .. } => format!("i{}", bits),
            Type::Index { base, .. } => self.llvm_type(base),
            Type::Int(k) => k.llvm().to_string(),
            Type::Float(f) => f.llvm().to_string(),
            Type::Satyam => "i1".to_string(),
            Type::Shunyam => "void".to_string(),
            Type::Custom(name) => self.custom_ty(name),
            Type::Shreni(_)
            | Type::FrozenArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::GrowShrinkArray(_) => "i64*".to_string(),
            Type::Queue(_) => "i8*".to_string(),
            Type::FixedArray(elem, k) => format!("[{} x {}]", k, self.llvm_type(elem)),
            Type::BoundedArray(elem, k) => {
                format!("{{ i64, [{} x {}] }}", k, self.llvm_type(elem))
            }
            // Référence : pointeur vers le stockage du type désigné.
            Type::Ref { pointee, .. } => format!("{}*", self.llvm_type(pointee)),
            // Tranche (étape 10) : vue `{ adresse élémentaire, longueur }`.
            Type::Slice(elem) => format!("{{ {}*, i64 }}", self.llvm_type(elem)),
            Type::Vidhi { .. } => "i8*".to_string(),
            Type::TypeParam(n) => format!("%typeparam.{}", mangle(n)),
            Type::Generic { name, .. } => self.custom_ty(name),
            Type::Nadi | Type::Pratijna(_) => "i8*".to_string(),
            Type::Tuple(types) => format!(
                "{{ {} }}",
                types
                    .iter()
                    .map(|t| self.llvm_type(t))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// Type LLVM d'un PARAMÈTRE : les रूपम् / जाति sont passées par pointeur
    /// (l'appelé copie à l'entrée), le reste par valeur.
    fn llvm_param_type(&self, ty: &Type) -> String {
        match ty {
            // रूपम् / जाति et tableaux fixes : par pointeur (copie à l'entrée)
            Type::Custom(_)
            | Type::FixedArray(_, _)
            | Type::Slice(_)
            | Type::BoundedArray(_, _) => {
                format!("{}*", self.llvm_type(ty))
            }
            // Références : déjà des pointeurs (pointee |x| elle-même).
            Type::Ref { .. } => self.llvm_type(ty),
            _ => self.llvm_type(ty),
        }
    }

    /// Valeur nulle bien typée (retour par défaut d'une fonction non-void).
    fn default_value(&self, ty: &Type) -> &'static str {
        match ty {
            Type::RelRef { .. } => "0",
            Type::Index { base, .. } => self.default_value(base),
            Type::Int(_) | Type::Satyam => "0",
            Type::Float(_) => "0.0",
            Type::Shreni(_)
            | Type::FrozenArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::GrowShrinkArray(_)
            | Type::Queue(_)
            | Type::Nadi
            | Type::Pratijna(_)
            | Type::Ref { .. }
            | Type::Vidhi { .. } => "null",
            Type::Custom(_)
            | Type::Tuple(_)
            | Type::FixedArray(_, _)
            | Type::Slice(_)
            | Type::BoundedArray(_, _) => "zeroinitializer",
            Type::Shunyam => "",
            Type::TypeParam(_) | Type::Generic { .. } => "zeroinitializer",
        }
    }

    /// Vérifie qu'un type ne cite aucun type personnalisé inconnu (le layout
    /// d'une जाति est fixe, celui d'un type inconnu n'existe pas).
    fn check_layout_known(&self, ty: &Type) -> Result<(), Diag> {
        match ty {
            Type::Custom(name) => {
                if self.struct_map.contains_key(name) || self.enum_map.contains_key(name) {
                    Ok(())
                } else {
                    Err(format!("type inconnu '{}' pour 'मात्रा' / 'विस्थापनम्'", name))
                }
            }
            Type::Shreni(e)
            | Type::Slice(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e) => self.check_layout_known(e),
            Type::Ref { pointee, .. } => self.check_layout_known(pointee),
            Type::Tuple(ts) => ts.iter().try_for_each(|t| self.check_layout_known(t)),
            Type::TypeParam(n) => Err(format!(
                "paramètre de type '{}' non spécialisé pour 'मात्रा' / 'विस्थापनम्'",
                n
            )),
            Type::Generic { name, .. } => Err(format!(
                "type générique '{}' non spécialisé pour 'मात्रा' / 'विस्थापनम्'",
                name
            )),
            _ => Ok(()),
        }
    }

    fn custom_def(&self, name: &str) -> Option<crate::ty::CustomDef<'_>> {
        let name = explicit_global(name);
        if let Some(info) = self.struct_map.get(name) {
            Some(crate::ty::CustomDef::Struct(
                info.fields.as_slice(),
                info.align,
            ))
        } else {
            self.enum_map.get(name).map(|e| {
                crate::ty::CustomDef::Enum(
                    e.variants.iter().map(|v| v.payload_ty.clone()).collect(),
                )
            })
        }
    }

    fn enum_zone_llvm(&self, enum_name: &str) -> Result<Option<String>, Diag> {
        let e = self
            .enum_map
            .get(explicit_global(enum_name))
            .ok_or_else(|| format!("जाति inconnue '{}'", enum_name))?;
        let payloads: Vec<Option<Type>> = e.variants.iter().map(|v| v.payload_ty.clone()).collect();
        let resolver = |name: &str| self.custom_def(name);
        let zone = crate::ty::enum_payload_zone(&payloads, &resolver).map_err(Diag::from)?;
        Ok(zone.ty.map(|t| self.llvm_type(&t)))
    }

    /// Retourne le pointeur typé (`<payload_ty>*`) vers la zone de payload
    /// d'une `जाति` à `enum_ptr` (toujours via un `bitcast` depuis le type
    /// de zone du plus grand payload).
    fn emit_enum_payload_ptr(
        &mut self,
        enum_name: &str,
        enum_ty_str: &str,
        enum_ptr: &str,
        payload_ty: &Type,
        out: &mut String,
    ) -> Result<String, Diag> {
        let zone_llvm = self.enum_zone_llvm(enum_name)?.ok_or_else(|| {
            format!(
                "Erreur interne : la जाति '{}' n'a pas de zone de payload",
                enum_name
            )
        })?;
        let zone_ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1\n",
            zone_ptr, enum_ty_str, enum_ty_str, enum_ptr
        ));
        let payload_llvm = self.llvm_type(payload_ty);
        let typed_ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast {}* {} to {}*\n",
            typed_ptr, zone_llvm, zone_ptr, payload_llvm
        ));
        Ok(typed_ptr)
    }

    /// Taille (en octets) et alignement naturel (en octets) d'un type, pour
    /// `मात्रा` (sizeof) et `विस्थापनम्` (offsetof). Même calcul que le
    /// typeur et l'évaluation des constantes : [`crate::ty`].
    fn layout_size_and_align(&self, ty: &Type) -> Result<(u64, u64), Diag> {
        self.check_layout_known(ty)?;
        let resolver = |name: &str| self.custom_def(name);
        crate::ty::layout_size_and_align(ty, &resolver).map_err(Diag::from)
    }

    /// Décalage en octets d'un champ dans une structure.
    fn layout_field_offset(&self, struct_name: &str, field: &str) -> Result<u64, Diag> {
        let info = self
            .struct_map
            .get(struct_name)
            .ok_or_else(|| format!("structure inconnue '{}'", struct_name))?;
        let resolver = |name: &str| self.custom_def(name);
        crate::ty::layout_field_offset(&info.fields, field, &resolver).map_err(Diag::from)
    }

    /// Constante LLVM (texte) d'une valeur de `नित्यम्` / `const`.
    fn const_llvm(value: &ConstValue) -> String {
        match value {
            ConstValue::Int(v, _) => v.to_string(),
            ConstValue::Bool(b) => if *b { "1" } else { "0" }.to_string(),
            ConstValue::Float { value, kind, text } => match kind {
                FloatKind::F64 => format_llvm_float(*value),
                FloatKind::F32 => llvm_float32_constant(*value, text),
            },
        }
    }

    // =====================================================================
    // Briques de génération partagées
    // =====================================================================

    /// Alloca hoisté dans le bloc 'entry' de la fonction courante.
    fn alloca(&mut self, ty: &Type) -> String {
        let reg = self.new_reg();
        let ty_str = self.llvm_type(ty);
        // Alignement du layout (struct `align(N)` incluse), au moins 8 pour
        // rester compatible avec les load/store d'agrégats émis à align 8.
        let align = match ty {
            Type::Custom(_) => self
                .layout_size_and_align(ty)
                .map(|(_, a)| (a as usize).max(8))
                .unwrap_or_else(|_| llvm_align(ty)),
            _ => llvm_align(ty),
        };
        self.ctx
            .pending_allocas
            .push(format!("  {} = alloca {}, align {}\n", reg, ty_str, align));
        reg
    }

    /// Copie d'une valeur रूपम् / जाति (agrégat) de `src` vers `dst` (pointeurs).
    /// Chargement/stockage d'agrégat : alignement ABI implicite (un champ
    /// embarqué peut être moins aligné que l'alloca de 8).
    fn emit_copy(&mut self, ty_str: &str, src: &str, dst: &str, out: &mut String) {
        let v = self.new_reg();
        out.push_str(&format!("  {} = load {}, {}* {}\n", v, ty_str, ty_str, src));
        out.push_str(&format!("  store {} {}, {}* {}\n", ty_str, v, ty_str, dst));
    }

    /// Vérifie l'indice via le runtime puis calcule l'adresse typée d'un élément.
    /// L'en-tête `i64` du tableau précède immédiatement son premier élément.
    /// Longueur courante d'un tableau borné : charge l'en-tête `i64`.
    fn bounded_header_len(&mut self, slot: &str, ty: &Type, out: &mut String) -> String {
        let bc = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast {}* {} to i64*\n",
            bc,
            self.llvm_type(ty),
            slot
        ));
        let r = self.new_reg();
        out.push_str(&format!("  {} = load i64, i64* {}, align 8\n", r, bc));
        r
    }

    /// Écrit la longueur d'un tableau borné dans son en-tête.
    fn bounded_store_header(&mut self, slot: &str, ty: &Type, v: &str, out: &mut String) {
        let bc = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast {}* {} to i64*\n",
            bc,
            self.llvm_type(ty),
            slot
        ));
        out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", v, bc));
    }

    /// Pointeur d'élément borné avec contrôle contre la longueur courante.
    fn bounded_elem_ptr(
        &mut self,
        slot: &str,
        ty: &Type,
        elem_ty: &Type,
        idx: &str,
        out: &mut String,
    ) -> String {
        if self.suppress_bounds {
            return self.emit_array_element_ptr_unchecked(slot, idx, elem_ty, out);
        }
        let len = self.bounded_header_len(slot, ty, out);
        self.emit_bounds_check(idx, &len, out);
        self.emit_array_element_ptr_unchecked(slot, idx, elem_ty, out)
    }

    /// Capacité courante d'un `T[..]` : charge l'en-tête `cap` (slot 1).
    fn dyn_header_cap(&mut self, arr: &str, out: &mut String) -> String {
        let slot = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds i64, i64* {}, i64 1\n",
            slot, arr
        ));
        let r = self.new_reg();
        out.push_str(&format!("  {} = load i64, i64* {}, align 8\n", r, slot));
        r
    }

    /// Pointeur d'élément d'un `T[..]` sans contrôle (décalage 16).
    fn dyn_elem_ptr_unchecked(
        &mut self,
        arr: &str,
        idx: &str,
        elem_ty: &Type,
        out: &mut String,
    ) -> String {
        let elem_ty_str = self.llvm_type(elem_ty);
        let bytes = self.new_reg();
        out.push_str(&format!("  {} = bitcast i64* {} to i8*\n", bytes, arr));
        let first = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds i8, i8* {}, i64 16\n",
            first, bytes
        ));
        let typed = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast i8* {} to {}*\n",
            typed, first, elem_ty_str
        ));
        let ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
            ptr, elem_ty_str, elem_ty_str, typed, idx
        ));
        ptr
    }

    /// Pointeur d'élément d'un `T[..]` contrôlé contre la longueur.
    fn dyn_elem_ptr(&mut self, arr: &str, idx: &str, elem_ty: &Type, out: &mut String) -> String {
        if self.suppress_bounds {
            return self.dyn_elem_ptr_unchecked(arr, idx, elem_ty, out);
        }
        let len = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64 @agni_array_len(i64* {})\n",
            len, arr
        ));
        self.emit_bounds_check(idx, &len, out);
        self.dyn_elem_ptr_unchecked(arr, idx, elem_ty, out)
    }

    /// Écrit la longueur d'un `T[..]` dans son en-tête (slot 0).
    fn dyn_store_len(&mut self, arr: &str, v: &str, out: &mut String) {
        out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", v, arr));
    }

    /// Pointeur d'octet d'un `u8[varint]` (contrôle par le runtime
    /// contre la longueur décodée LEB128).
    fn varint_elem_ptr(
        &mut self,
        arr: &str,
        idx: &str,
        elem_ty: &Type,
        out: &mut String,
    ) -> Result<String, Diag> {
        let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
        let r = self.new_reg();
        if elem_size == 1 {
            out.push_str(&format!(
                "  {} = call i8* @agni_varint_elem(i64* {}, i64 {})\n",
                r, arr, idx
            ));
        } else {
            out.push_str(&format!(
                "  {} = call i8* @agni_varint_elem_sized(i64* {}, i64 {}, i64 {})\n",
                r, arr, idx, elem_size
            ));
        }
        Ok(r)
    }

    /// Données d'un `T[varint]` (offset fixe 16, alignement naturel préservé)
    /// et longueur décodée.
    fn varint_parts(&mut self, arr: &str, out: &mut String) -> (String, String) {
        let len = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64 @agni_varint_len(i64* {})\n",
            len, arr
        ));
        let bytes = self.new_reg();
        out.push_str(&format!("  {} = bitcast i64* {} to i8*\n", bytes, arr));
        let data = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds i8, i8* {}, i64 16\n",
            data, bytes
        ));
        (data, len)
    }

    fn emit_array_element_ptr(
        &mut self,
        arr: &str,
        idx: &str,
        elem_ty: &Type,
        out: &mut String,
    ) -> String {
        if self.suppress_bounds {
            // Site prouvé (BCE) : ni contrôle, ni lecture de longueur morte.
            return self.emit_array_element_ptr_unchecked(arr, idx, elem_ty, out);
        }
        let len = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64 @agni_array_len(i64* {})\n",
            len, arr
        ));
        self.emit_bounds_check(idx, &len, out);
        self.emit_array_element_ptr_unchecked(arr, idx, elem_ty, out)
    }

    /// Adresse typée d'un élément sans vérification de bornes préalable
    /// (indice garanti valide par construction, ex. juste après un push).
    fn emit_array_element_ptr_unchecked(
        &mut self,
        arr: &str,
        idx: &str,
        elem_ty: &Type,
        out: &mut String,
    ) -> String {
        let elem_ty_str = self.llvm_type(elem_ty);
        // Sauter l'en-tête i64 (longueur) : les éléments commencent 8 octets
        // après le pointeur du tableau.
        let bytes = self.new_reg();
        out.push_str(&format!("  {} = bitcast i64* {} to i8*\n", bytes, arr));
        let first = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds i8, i8* {}, i64 8\n",
            first, bytes
        ));
        let typed = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast i8* {} to {}*\n",
            typed, first, elem_ty_str
        ));
        let ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
            ptr, elem_ty_str, elem_ty_str, typed, idx
        ));
        ptr
    }

    /// GEP dans un tableau fixe `[k x T]` en ligne (adresse `arr` = `[k x T]*`).
    /// Avec `checked`, l'indice est vérifié contre la constante `k` via le runtime.
    fn emit_fixed_gep(
        &mut self,
        arr: &str,
        container_ty: &Type,
        idx: &str,
        checked: bool,
        out: &mut String,
    ) -> String {
        if checked {
            let Type::FixedArray(_, k) = container_ty else {
                unreachable!("conteneur fixe vérifié par l'appelant")
            };
            self.emit_bounds_check(idx, &k.to_string(), out);
        }
        let ty_str = self.llvm_type(container_ty);
        let ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i64 0, i64 {}\n",
            ptr, ty_str, ty_str, arr, idx
        ));
        ptr
    }

    /// Parties `(données, longueur)` d'une valeur de la famille `u8`
    /// (`u8[>..]` / `u8[k]` / `const u8[:]`), déjà déréférencée si besoin.
    fn u8_family_parts(&mut self, val: &str, ty: &Type, out: &mut String) -> (String, String) {
        let elem_ty = match ty {
            Type::Shreni(e)
            | Type::Slice(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::GrowShrinkArray(e)
            | Type::VarintArray(e) => (**e).clone(),
            other => {
                let _ = other;
                Type::Int(IntKind::U8)
            }
        };
        match ty {
            Type::Shreni(_) | Type::FrozenArray(_) | Type::GrowShrinkArray(_) => {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, val
                ));
                let data = self.emit_array_element_ptr_unchecked(val, "0", &elem_ty, out);
                (data, len)
            }
            Type::Slice(_) => self.slice_field_ptrs(val, &elem_ty, out),
            Type::FixedArray(_, k) => {
                let data = self.emit_fixed_gep(val, ty, "0", false, out);
                (data, k.to_string())
            }
            Type::BoundedArray(elem, _) => {
                let len = self.bounded_header_len(val, ty, out);
                let data = self.emit_array_element_ptr_unchecked(val, "0", elem, out);
                (data, len)
            }
            Type::DynBoundedArray(elem) => {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, val
                ));
                let data = self.dyn_elem_ptr_unchecked(val, "0", elem, out);
                (data, len)
            }
            Type::VarintArray(_) => self.varint_parts(val, out),
            _ => (val.to_string(), "0".to_string()),
        }
    }

    /// Génère une chaîne C NUL-terminée (pile commune) depuis une expression
    /// de la famille `u8` (pour parsing, fichiers, `printf %s`).
    fn gen_u8_cstr(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<String, Diag> {
        let (val, ty) = self.generate_expr(expr, locals, out)?;
        let (val, ty) = self.deref_if_ref(val, &ty, out);
        let (data, len) = self.u8_family_parts(&val, &ty, out);
        let r = self.new_reg();
        out.push_str(&format!(
            "  {} = call i8* @agni_bytes_to_cstr(i8* {}, i64 {})\n",
            r, data, len
        ));
        Ok(r)
    }

    /// Champs d'une tranche (valeur = pointeur vers l'alloca `{elem*, i64}`) :
    /// charge l'adresse de départ et la longueur.
    fn slice_field_ptrs(
        &mut self,
        slice_val: &str,
        elem_ty: &Type,
        out: &mut String,
    ) -> (String, String) {
        let slice_ty = self.llvm_type(&Type::Slice(Box::new(elem_ty.clone())));
        let elem_ty_str = self.llvm_type(elem_ty);
        let p0 = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
            p0, slice_ty, slice_ty, slice_val
        ));
        let base = self.new_reg();
        out.push_str(&format!(
            "  {} = load {}*, {}** {}, align 8\n",
            base, elem_ty_str, elem_ty_str, p0
        ));
        let p1 = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1\n",
            p1, slice_ty, slice_ty, slice_val
        ));
        let len = self.new_reg();
        out.push_str(&format!("  {} = load i64, i64* {}, align 8\n", len, p1));
        (base, len)
    }

    /// GEP typé depuis une adresse d'élément déjà calculée (`idx` non vérifié).
    fn emit_elem_gep(&mut self, base: &str, idx: &str, elem_ty: &Type, out: &mut String) -> String {
        let elem_ty_str = self.llvm_type(elem_ty);
        let ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
            ptr, elem_ty_str, elem_ty_str, base, idx
        ));
        ptr
    }

    /// Crée une tranche (étape 10) depuis un conteneur déjà évalué :
    /// vérifie les deux bornes contre la longueur et `début ≤ fin`, puis
    /// matérialise `{ adresse+début, fin-début }` dans un alloca.
    #[allow(clippy::too_many_arguments)]
    fn generate_slice_creation(
        &mut self,
        arr_val: String,
        arr_ty: Type,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        // (type d'élément, adresse de l'élément 0, longueur)
        let (elem_ty, data_ptr, len) = match &arr_ty {
            Type::Shreni(elem) | Type::FrozenArray(elem) | Type::GrowShrinkArray(elem) => {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, arr_val
                ));
                let ptr = self.emit_array_element_ptr_unchecked(&arr_val, "0", elem, out);
                ((**elem).clone(), ptr, len)
            }
            Type::FixedArray(elem, k) => {
                let ptr = self.emit_fixed_gep(&arr_val, &arr_ty, "0", false, out);
                ((**elem).clone(), ptr, k.to_string())
            }
            Type::VarintArray(elem) => {
                let (ptr, len) = self.varint_parts(&arr_val, out);
                ((**elem).clone(), ptr, len)
            }
            Type::DynBoundedArray(elem) => {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, arr_val
                ));
                let ptr = self.dyn_elem_ptr_unchecked(&arr_val, "0", elem, out);
                ((**elem).clone(), ptr, len)
            }
            Type::BoundedArray(elem, _) => {
                let len = self.bounded_header_len(&arr_val, &arr_ty, out);
                let ptr = self.emit_array_element_ptr_unchecked(&arr_val, "0", elem, out);
                ((**elem).clone(), ptr, len)
            }
            Type::Slice(elem) => {
                let (base, len) = self.slice_field_ptrs(&arr_val, elem, out);
                ((**elem).clone(), base, len)
            }
            other => {
                return Err(format!("Tranche sur un type non-tableau : '{}'", other));
            }
        };
        let start_val = match start {
            Some(e) => {
                let (v, vt) = self.generate_expr(e, locals, out)?;
                self.emit_convert(&v, &vt, &Type::Int(IntKind::I64), out)?
            }
            None => "0".to_string(),
        };
        let raw_end = match end {
            Some(e) => {
                let (v, vt) = self.generate_expr(e, locals, out)?;
                self.emit_convert(&v, &vt, &Type::Int(IntKind::I64), out)?
            }
            None => len.clone(),
        };
        if inclusive && end.is_some() {
            // Borne inclusive invalide (négative ou >= len) rejetée AVANT
            // le +1 : sinon -1 deviendrait une fin effective 0 valide.
            out.push_str(&format!(
                "  call void @agni_bounds_check(i64 {}, i64 {})\n",
                raw_end, len
            ));
        }
        let eff_end = if inclusive && end.is_some() {
            let r = self.new_reg();
            out.push_str(&format!("  {} = add i64 {}, 1\n", r, raw_end));
            r
        } else {
            raw_end
        };
        // Bornes : 0 <= début, eff_end <= len (via len+1), et début <= eff_end.
        let len_plus1 = self.new_reg();
        out.push_str(&format!("  {} = add i64 {}, 1\n", len_plus1, len));
        out.push_str(&format!(
            "  call void @agni_bounds_check(i64 {}, i64 {})\n",
            start_val, len_plus1
        ));
        out.push_str(&format!(
            "  call void @agni_bounds_check(i64 {}, i64 {})\n",
            eff_end, len_plus1
        ));
        let inverted = self.new_reg();
        out.push_str(&format!(
            "  {} = icmp sgt i64 {}, {}\n",
            inverted, start_val, eff_end
        ));
        self.emit_panic_if(
            &inverted,
            "Tranche invalide : borne de début supérieure à la borne de fin",
            out,
        );
        let slice_len = self.new_reg();
        out.push_str(&format!(
            "  {} = sub i64 {}, {}\n",
            slice_len, eff_end, start_val
        ));
        let elem_ptr = self.emit_elem_gep(&data_ptr, &start_val, &elem_ty, out);
        let slice_ty = Type::Slice(Box::new(elem_ty.clone()));
        let slot = self.alloca(&slice_ty);
        let slice_ty_str = self.llvm_type(&slice_ty);
        let elem_ty_str = self.llvm_type(&elem_ty);
        let p0 = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
            p0, slice_ty_str, slice_ty_str, slot
        ));
        out.push_str(&format!(
            "  store {}* {}, {}** {}, align 8\n",
            elem_ty_str, elem_ptr, elem_ty_str, p0
        ));
        let p1 = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1\n",
            p1, slice_ty_str, slice_ty_str, slot
        ));
        out.push_str(&format!(
            "  store i64 {}, i64* {}, align 8\n",
            slice_len, p1
        ));
        Ok((slot, slice_ty))
    }

    /// Matérialise un littéral `[e0, e1, …]` dans un alloca `[k x T]` et
    /// renvoie son adresse (invariant « valeur fixe = pointeur »).
    fn generate_fixed_literal(
        &mut self,
        elements: &[Expr],
        elem_ty: &Type,
        k: u64,
        locals: &Locals,
        out: &mut String,
    ) -> Result<String, Diag> {
        if elements.len() as u64 != k {
            return Err(format!(
                "Littéral de tableau fixe : {} éléments pour une taille de {}",
                elements.len(),
                k
            ));
        }
        let container_ty = Type::FixedArray(Box::new(elem_ty.clone()), k);
        let slot = self.alloca(&container_ty);
        for (i, elem) in elements.iter().enumerate() {
            let (val, val_ty) = self.generate_expr(elem, locals, out)?;
            let val = match self.try_shreni_convert(val.clone(), &val_ty, elem_ty, out) {
                Some(r) => r?,
                None => self.coerce(val, elem, &val_ty, elem_ty, out)?,
            };
            let ptr = self.emit_fixed_gep(&slot, &container_ty, &i.to_string(), false, out);
            self.store_value(elem_ty, &val, &ptr, out)?;
        }
        Ok(slot)
    }

    /// Conversion tranche/fixe → tableau (même élément) par copie des
    /// octets/éléments dans un nouvel en-tête (pile commune). `None` si le
    /// couple (valeur, cible) n'est pas de cette forme.
    fn try_shreni_convert(
        &mut self,
        val: String,
        val_ty: &Type,
        target: &Type,
        out: &mut String,
    ) -> Option<Result<String, Diag>> {
        // Cible `श्रेणी` (sources non-श्रेणी : identité sinon) ou cible
        // figée `T[]` (toute source de la famille, copie exacte).
        let te = match (target, val_ty) {
            (
                Type::Shreni(te),
                Type::Slice(_)
                | Type::FixedArray(_, _)
                | Type::BoundedArray(_, _)
                | Type::FrozenArray(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_),
            ) => te,
            (
                Type::FrozenArray(te),
                Type::Slice(_)
                | Type::FixedArray(_, _)
                | Type::BoundedArray(_, _)
                | Type::DynBoundedArray(_)
                | Type::Shreni(_)
                | Type::FrozenArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_),
            ) => te,
            (
                Type::GrowShrinkArray(te),
                Type::Slice(_)
                | Type::FixedArray(_, _)
                | Type::BoundedArray(_, _)
                | Type::Shreni(_)
                | Type::FrozenArray(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_),
            ) => te,
            (
                Type::VarintArray(te),
                Type::Slice(_)
                | Type::FixedArray(_, _)
                | Type::BoundedArray(_, _)
                | Type::Shreni(_)
                | Type::FrozenArray(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_),
            ) => te,
            (
                Type::DynBoundedArray(te),
                Type::Slice(_)
                | Type::FixedArray(_, _)
                | Type::BoundedArray(_, _)
                | Type::DynBoundedArray(_)
                | Type::Shreni(_)
                | Type::FrozenArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_),
            ) => te,
            _ => return None,
        };
        let val_elem = match val_ty {
            Type::Slice(e)
            | Type::FixedArray(e, _)
            | Type::BoundedArray(e, _)
            | Type::Shreni(e)
            | Type::FrozenArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::GrowShrinkArray(e) => (**e).clone(),
            _ => return None,
        };
        if **te != val_elem {
            return None;
        }
        let (data, len) = self.u8_family_parts(&val, val_ty, out);
        let elem_size = match self.layout_size_and_align(te) {
            Ok((n, _)) => n,
            std::result::Result::Err(e) => return Some(std::result::Result::Err(e)),
        };
        let r = self.new_reg();
        if matches!(target, Type::VarintArray(_)) {
            if elem_size == 1 {
                out.push_str(&format!(
                    "  {} = call i64* @agni_varint_from_bytes(i8* {}, i64 {})\n",
                    r, data, len
                ));
            } else {
                out.push_str(&format!(
                    "  {} = call i64* @agni_varint_from_elems(i8* {}, i64 {}, i64 {})\n",
                    r, data, len, elem_size
                ));
            }
        } else if matches!(target, Type::DynBoundedArray(_)) {
            // Capacité de la copie : borne k préservée, cap dyn préservée,
            // sinon la longueur source.
            let cap = match val_ty {
                Type::BoundedArray(_, k) => k.to_string(),
                Type::DynBoundedArray(_) => self.dyn_header_cap(&val, out),
                _ => len.clone(),
            };
            out.push_str(&format!(
                "  {} = call i64* @agni_array_from_bytes_dyn(i8* {}, i64 {}, i64 {}, i64 {})\n",
                r, data, len, cap, elem_size
            ));
        } else {
            out.push_str(&format!(
                "  {} = call i64* @agni_array_from_bytes(i8* {}, i64 {}, i64 {})\n",
                r, data, len, elem_size
            ));
        }
        Some(Ok(r))
    }

    /// Génère un littéral de tableau. `expected_elem` est le type d'élément
    /// imposé par le contexte (`mana a: shreni[u8] = [1, 2, 3]`) ; sans lui,
    /// le premier élément donne le type. Tous les éléments sont convertis
    /// vers ce type.
    fn generate_array_literal(
        &mut self,
        elements: &[Expr],
        expected_elem: Option<&Type>,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let u8_ty = Type::Int(IntKind::U8);
        if elements.is_empty() {
            let elem_ty = expected_elem.cloned().unwrap_or(Type::Int(IntKind::I64));
            let (elem_size, _) = self.layout_size_and_align(&elem_ty)?;
            let arr_reg = self.new_reg();
            out.push_str(&format!(
                "  {} = call i64* @agni_array_new(i64 0, i64 {})\n",
                arr_reg, elem_size
            ));
            return Ok((arr_reg, Type::Shreni(Box::new(elem_ty))));
        }
        // Le premier élément donne le type faute de contexte ; il n'est
        // évalué qu'une fois (son expression peut avoir des effets de bord).
        let (first, raw_elem_ty) = match expected_elem {
            Some(t) => (None, t.clone()),
            None => {
                let (v, t) = self.generate_expr(&elements[0], locals, out)?;
                (Some((v, t.clone())), t)
            }
        };
        // Étape 11 : un tableau de littéraux de chaîne est un tableau de
        // chaînes — les tranches sont converties en tableaux.
        let str_elems = raw_elem_ty == Type::Shreni(Box::new(u8_ty.clone()))
            || (expected_elem.is_none() && raw_elem_ty == Type::Slice(Box::new(u8_ty.clone())));
        let stored_ty = if str_elems {
            Type::Shreni(Box::new(u8_ty))
        } else {
            raw_elem_ty.clone()
        };
        let (elem_size, _elem_align) = self.layout_size_and_align(&stored_ty)?;
        let elem_ty_str = self.llvm_type(&stored_ty);
        let elem_align = llvm_align(&stored_ty);

        let arr_reg = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64* @agni_array_new(i64 {}, i64 {})\n",
            arr_reg,
            elements.len(),
            elem_size
        ));
        // Premier élément : après l'en-tête i64 de longueur (8 octets).
        let arr_bytes = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast i64* {} to i8*\n",
            arr_bytes, arr_reg
        ));
        let first_ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds i8, i8* {}, i64 8\n",
            first_ptr, arr_bytes
        ));
        let arr_typed = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast i8* {} to {}*\n",
            arr_typed, first_ptr, elem_ty_str
        ));
        for (i, elem) in elements.iter().enumerate() {
            let (val, val_ty) = match &first {
                Some((v, t)) if i == 0 => (v.clone(), t.clone()),
                _ => self.generate_expr(elem, locals, out)?,
            };
            let val = if str_elems {
                let (v, vt) = self.deref_if_ref(val, &val_ty, out);
                match &vt {
                    Type::Shreni(_) => v,
                    _ => {
                        let (data, len) = self.u8_family_parts(&v, &vt, out);
                        let r = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64* @agni_array_from_bytes(i8* {}, i64 {}, i64 1)\n",
                            r, data, len
                        ));
                        r
                    }
                }
            } else {
                self.coerce(val, elem, &val_ty, &stored_ty, out)?
            };
            let ptr = self.new_reg();
            out.push_str(&format!(
                "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
                ptr, elem_ty_str, elem_ty_str, arr_typed, i
            ));
            if matches!(
                &stored_ty,
                Type::Custom(_)
                    | Type::FixedArray(_, _)
                    | Type::Slice(_)
                    | Type::BoundedArray(_, _)
            ) {
                // Copie de l'agrégat (रूपम् / जाति, tableau fixe ou tranche) :
                // la « valeur » de ces types est un pointeur vers son stockage.
                self.emit_copy(&elem_ty_str, &val, &ptr, out);
            } else {
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align {}\n",
                    elem_ty_str, val, elem_ty_str, ptr, elem_align
                ));
            }
        }
        Ok((arr_reg, Type::Shreni(Box::new(stored_ty))))
    }

    /// Génère une expression pour une cible de type connu : un littéral
    /// tableau destiné à un `T[k]` est matérialisé en ligne ; sinon,
    /// génération habituelle + coercition vers la cible.
    /// `[val; count]` (P2 vague 2) en `श्रेणी` : `val` évalué une fois,
    /// alloué en une fois (`agni_array_new` panique si count < 0), rempli
    /// par une boucle interne.
    fn generate_repeat(
        &mut self,
        value: &Expr,
        count: &Expr,
        expected_elem: Option<&Type>,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (raw_val, raw_ty) = self.generate_expr(value, locals, out)?;
        let elem_ty = match expected_elem {
            Some(t) => t.clone(),
            None => {
                if raw_ty == Type::Slice(Box::new(Type::Int(IntKind::U8))) {
                    Type::Shreni(Box::new(Type::Int(IntKind::U8)))
                } else {
                    raw_ty.clone()
                }
            }
        };
        let val = match self.try_shreni_convert(raw_val.clone(), &raw_ty, &elem_ty, out) {
            Some(r) => r?,
            None => self.coerce(raw_val, value, &raw_ty, &elem_ty, out)?,
        };
        let (cnt_raw, cnt_ty) = self.generate_expr(count, locals, out)?;
        let cnt = self.emit_convert(&cnt_raw, &cnt_ty, &Type::Int(IntKind::I64), out)?;
        let (elem_size, _) = self.layout_size_and_align(&elem_ty)?;
        let arr = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64* @agni_array_new(i64 {}, i64 {})\n",
            arr, cnt, elem_size
        ));
        let idx_slot = self.alloca(&Type::Int(IntKind::I64));
        out.push_str(&format!("  store i64 0, i64* {}, align 8\n", idx_slot));
        let cond_lbl = self.new_label("repeat.cond");
        let body_lbl = self.new_label("repeat.body");
        let end_lbl = self.new_label("repeat.end");
        out.push_str(&format!("  br label %{}\n", cond_lbl));
        out.push_str(&format!("{}:\n", cond_lbl));
        let ld = self.new_reg();
        out.push_str(&format!(
            "  {} = load i64, i64* {}, align 8\n",
            ld, idx_slot
        ));
        let cmp = self.new_reg();
        out.push_str(&format!("  {} = icmp slt i64 {}, {}\n", cmp, ld, cnt));
        out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n",
            cmp, body_lbl, end_lbl
        ));
        out.push_str(&format!("{}:\n", body_lbl));
        let dst = self.emit_array_element_ptr_unchecked(&arr, &ld, &elem_ty, out);
        self.store_value(&elem_ty, &val, &dst, out)?;
        let next = self.new_reg();
        out.push_str(&format!("  {} = add i64 {}, 1\n", next, ld));
        out.push_str(&format!(
            "  store i64 {}, i64* {}, align 8\n",
            next, idx_slot
        ));
        out.push_str(&format!("  br label %{}\n", cond_lbl));
        out.push_str(&format!("{}:\n", end_lbl));
        Ok((arr, Type::Shreni(Box::new(elem_ty))))
    }

    /// Base (adresse entière) de la racine d'un lieu auto-relatif :
    /// pointeur de la variable ou de l'instance de départ, pour calculer
    /// l'offset depuis l'hôte complet et non depuis le champ intermédiaire.
    fn relref_root_base(
        &mut self,
        place: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, String), Diag> {
        match place.kind() {
            ExprKind::Variable(name) => {
                let (slot, ty) = locals
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("Variable non déclarée : '{}'", name))?;
                let sty = self.llvm_type(&ty);
                let bp = self.new_reg();
                out.push_str(&format!("  {} = ptrtoint {}* {} to i64\n", bp, sty, slot));
                Ok((bp, sty))
            }
            ExprKind::Idam => {
                let (slot, ty) = locals
                    .get(IDAM_NAMES[0])
                    .cloned()
                    .ok_or_else(|| "Erreur interne : `idam` sans instance courante".to_string())?;
                let sty = self.llvm_type(&ty);
                let bp = self.new_reg();
                out.push_str(&format!("  {} = ptrtoint {}* {} to i64\n", bp, sty, slot));
                Ok((bp, sty))
            }
            ExprKind::FieldAccess { object, .. } => self.relref_root_base(object, locals, out),
            ExprKind::IndexAccess { array, .. } => self.relref_root_base(array, locals, out),
            _ => Err("Référence auto-relative : racine d'emplacement non reconnue".to_string()),
        }
    }

    fn generate_expr_for_target(
        &mut self,
        expr: &Expr,
        target: &Type,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let target = target.clone();
        // `null` contre une cible référence : le pointeur nul au type visé
        // (le pseudo-type de generate_expr est un `i64*` qui ne convertit
        // pas vers les désignés structurés).
        if matches!(expr.kind(), ExprKind::Null) && matches!(target, Type::Ref { .. }) {
            return Ok(("null".to_string(), target));
        }
        // Références relatives (P3) : création `&pool[i]` et copie de variable
        // produisent directement l'offset (en éléments) au type cible.
        if let Type::RelRef {
            bits, signed, pool, ..
        } = &target
        {
            let storage = match (bits, signed) {
                (16, true) => Type::Int(IntKind::I16),
                (16, false) => Type::Int(IntKind::U16),
                (32, true) => Type::Int(IntKind::I32),
                (32, false) => Type::Int(IntKind::U32),
                (_, true) => Type::Int(IntKind::I64),
                (_, false) => Type::Int(IntKind::U64),
            };
            match expr.kind() {
                ExprKind::Variable(name)
                    if matches!(locals.get(name).map(|(_, t)| t), Some(Type::RelRef { .. })) =>
                {
                    let (slot, _) = locals.get(name).unwrap().clone();
                    let off = self.load_value(&target, &slot, out);
                    return Ok((off, target.clone()));
                }
                ExprKind::RefOf(inner) if pool.is_empty() => match inner.kind() {
                    ExprKind::Variable(_) => {
                        let off =
                            self.emit_convert("0", &Type::Int(IntKind::I64), &storage, out)?;
                        return Ok((off, target.clone()));
                    }
                    ExprKind::FieldAccess { object, field } => {
                        let (obj_ptr, sname) = self.generate_struct_ptr(object, locals, out)?;
                        let (f_ptr, _) = self.field_ptr(&obj_ptr, &sname, field, out)?;
                        let sty = self.llvm_type(&Type::Custom(sname.clone()));
                        let fp = self.new_reg();
                        out.push_str(&format!("  {} = ptrtoint {}* {} to i64\n", fp, sty, f_ptr));
                        let (bp, _) = self.relref_root_base(object, locals, out)?;
                        let diff = self.new_reg();
                        out.push_str(&format!("  {} = sub i64 {}, {}\n", diff, fp, bp));
                        self.emit_relref_range_check(&diff, &storage, out)?;
                        let off =
                            self.emit_convert(&diff, &Type::Int(IntKind::I64), &storage, out)?;
                        return Ok((off, target.clone()));
                    }
                    ExprKind::IndexAccess { array, index } => {
                        if let ExprKind::FieldAccess { object, field } = array.kind() {
                            let (obj_ptr, sname) = self.generate_struct_ptr(object, locals, out)?;
                            let (f_ptr, f_ty2) = self.field_ptr(&obj_ptr, &sname, field, out)?;
                            let elem = match &f_ty2 {
                                Type::FixedArray(e, _) | Type::BoundedArray(e, _) => (**e).clone(),
                                other => {
                                    return Err(format!(
                                        "Référence auto-relative : élément d'un conteneur indirect '{}' refusé (l'offset ne suivrait pas une copie de l'hôte) ; seuls les tableaux en ligne T[k] et T[..k] le sont",
                                        other
                                    ));
                                }
                            };
                            let (iv, it) = self.generate_expr(index, locals, out)?;
                            let iv64 =
                                self.emit_convert(&iv, &it, &Type::Int(IntKind::I64), out)?;
                            // Adresse réelle de l'élément (bornes incluses),
                            // puis offset depuis la base de l'hôte.
                            let elem_ptr = match &f_ty2 {
                                Type::FixedArray(_, _) => {
                                    self.emit_fixed_gep(&f_ptr, &f_ty2, &iv64, true, out)
                                }
                                _ => self.bounded_elem_ptr(&f_ptr, &f_ty2, &elem, &iv64, out),
                            };
                            let ety = self.llvm_type(&elem);
                            let ep = self.new_reg();
                            out.push_str(&format!(
                                "  {} = ptrtoint {}* {} to i64\n",
                                ep, ety, elem_ptr
                            ));
                            let (bp, _) = self.relref_root_base(array, locals, out)?;
                            let diff = self.new_reg();
                            out.push_str(&format!("  {} = sub i64 {}, {}\n", diff, ep, bp));
                            self.emit_relref_range_check(&diff, &storage, out)?;
                            let off =
                                self.emit_convert(&diff, &Type::Int(IntKind::I64), &storage, out)?;
                            return Ok((off, target.clone()));
                        }
                    }
                    _ => {}
                },
                ExprKind::RefOf(inner) if matches!(inner.kind(), ExprKind::IndexAccess { array, .. } if matches!(array.kind(), ExprKind::Variable(n) if n == pool)) =>
                {
                    let ExprKind::IndexAccess { index, .. } = inner.kind() else {
                        unreachable!()
                    };
                    let (iv, it) = self.generate_expr(index, locals, out)?;
                    let iv64 = self.emit_convert(&iv, &it, &Type::Int(IntKind::I64), out)?;
                    // Bornes du pool et plage du type de stockage, avant
                    // troncature : ni `pool[65537]` en u16, ni `pool[-1]`.
                    if let Some((pool_slot, pool_ty)) = locals.get(pool).cloned() {
                        let saved_suppress = self.suppress_bounds;
                        self.suppress_bounds = false;
                        match &pool_ty {
                            Type::Shreni(_) | Type::FrozenArray(_) | Type::GrowShrinkArray(_) => {
                                let pool_val = self.load_value(&pool_ty, &pool_slot, out);
                                let len = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = call i64 @agni_array_len(i64* {})\n",
                                    len, pool_val
                                ));
                                self.emit_bounds_check(&iv64, &len, out);
                            }
                            Type::FixedArray(_, k) => {
                                self.emit_bounds_check(&iv64, &k.to_string(), out);
                            }
                            _ => {}
                        }
                        self.suppress_bounds = saved_suppress;
                    }
                    self.emit_relref_range_check(&iv64, &storage, out)?;
                    let off = self.emit_convert(&iv64, &Type::Int(IntKind::I64), &storage, out)?;
                    return Ok((off, target.clone()));
                }
                _ => {}
            }
        }
        if let ExprKind::RepeatLit { value, count } = expr.kind() {
            match &target {
                Type::BoundedArray(elem_ty, k) => {
                    let (raw_val, raw_ty) = self.generate_expr(value, locals, out)?;
                    let val = match self.try_shreni_convert(raw_val.clone(), &raw_ty, elem_ty, out)
                    {
                        Some(r) => r?,
                        None => self.coerce(raw_val, value, &raw_ty, elem_ty, out)?,
                    };
                    let (cnt_raw, cnt_ty) = self.generate_expr(count, locals, out)?;
                    let cnt =
                        self.emit_convert(&cnt_raw, &cnt_ty, &Type::Int(IntKind::I64), out)?;
                    let over = self.new_reg();
                    out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", over, cnt, k));
                    self.emit_panic_if(
                        &over,
                        "[val; count] : compte au-delà de la capacité du tableau borné",
                        out,
                    );
                    let slot = self.alloca(&target);
                    let bc = self.new_reg();
                    out.push_str(&format!(
                        "  {} = bitcast {}* {} to i64*\n",
                        bc,
                        self.llvm_type(&target),
                        slot
                    ));
                    out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", cnt, bc));
                    let elem_c = (**elem_ty).clone();
                    let slot_c = slot.clone();
                    self.emit_counted_loop(&cnt, out, &mut |cg, idx, out| {
                        let dst = cg.emit_array_element_ptr_unchecked(&slot_c, idx, &elem_c, out);
                        cg.store_value(&elem_c, &val, &dst, out)?;
                        Ok(())
                    })?;
                    return Ok((slot, target));
                }
                Type::FixedArray(elem_ty, _) => {
                    let (raw_val, raw_ty) = self.generate_expr(value, locals, out)?;
                    let val = match self.try_shreni_convert(raw_val.clone(), &raw_ty, elem_ty, out)
                    {
                        Some(r) => r?,
                        None => self.coerce(raw_val, value, &raw_ty, elem_ty, out)?,
                    };
                    let (cnt_raw, cnt_ty) = self.generate_expr(count, locals, out)?;
                    let cnt =
                        self.emit_convert(&cnt_raw, &cnt_ty, &Type::Int(IntKind::I64), out)?;
                    let slot = self.alloca(&target);
                    let idx_slot = self.alloca(&Type::Int(IntKind::I64));
                    out.push_str(&format!("  store i64 0, i64* {}, align 8\n", idx_slot));
                    let cond_lbl = self.new_label("repeatfix.cond");
                    let body_lbl = self.new_label("repeatfix.body");
                    let end_lbl = self.new_label("repeatfix.end");
                    out.push_str(&format!("  br label %{}\n", cond_lbl));
                    out.push_str(&format!("{}:\n", cond_lbl));
                    let ld = self.new_reg();
                    out.push_str(&format!(
                        "  {} = load i64, i64* {}, align 8\n",
                        ld, idx_slot
                    ));
                    let cmp = self.new_reg();
                    out.push_str(&format!("  {} = icmp slt i64 {}, {}\n", cmp, ld, cnt));
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cmp, body_lbl, end_lbl
                    ));
                    out.push_str(&format!("{}:\n", body_lbl));
                    let dst = self.emit_fixed_gep(&slot, &target, &ld, false, out);
                    self.store_value(elem_ty, &val, &dst, out)?;
                    let next = self.new_reg();
                    out.push_str(&format!("  {} = add i64 {}, 1\n", next, ld));
                    out.push_str(&format!(
                        "  store i64 {}, i64* {}, align 8\n",
                        next, idx_slot
                    ));
                    out.push_str(&format!("  br label %{}\n", cond_lbl));
                    out.push_str(&format!("{}:\n", end_lbl));
                    return Ok((slot, target));
                }
                Type::Shreni(elem_ty)
                | Type::FrozenArray(elem_ty)
                | Type::GrowShrinkArray(elem_ty) => {
                    let (val, _) =
                        self.generate_repeat(value, count, Some(elem_ty), locals, out)?;
                    return Ok((val, target));
                }
                Type::VarintArray(elem_ty) => {
                    let (val, ty) =
                        self.generate_repeat(value, count, Some(elem_ty), locals, out)?;
                    let converted = self.try_shreni_convert(val, &ty, &target, out).ok_or_else(
                        || {
                            "Erreur interne : conversion de répétition vers u8[varint] impossible"
                                .to_string()
                        },
                    )?;
                    return Ok((converted?, target));
                }
                Type::DynBoundedArray(elem_ty) => {
                    let (val, ty) =
                        self.generate_repeat(value, count, Some(elem_ty), locals, out)?;
                    let converted =
                        self.try_shreni_convert(val, &ty, &target, out)
                            .ok_or_else(|| {
                                "Erreur interne : conversion de répétition vers T[..] impossible"
                                    .to_string()
                            })?;
                    return Ok((converted?, target));
                }
                Type::Slice(elem_ty) => {
                    let (val, ty) =
                        self.generate_repeat(value, count, Some(elem_ty), locals, out)?;
                    return self.generate_slice_creation(val, ty, None, None, false, locals, out);
                }
                _ => {}
            }
        }
        if let ExprKind::ArrayLit(elements) = expr.kind() {
            match &target {
                Type::BoundedArray(elem_ty, _) => {
                    let slot = self.alloca(&target);
                    let bc = self.new_reg();
                    out.push_str(&format!(
                        "  {} = bitcast {}* {} to i64*\n",
                        bc,
                        self.llvm_type(&target),
                        slot
                    ));
                    out.push_str(&format!(
                        "  store i64 {}, i64* {}, align 8\n",
                        elements.len(),
                        bc
                    ));
                    for (i, elem) in elements.iter().enumerate() {
                        let (v, vt) = self.generate_expr(elem, locals, out)?;
                        let v = match self.try_shreni_convert(v.clone(), &vt, elem_ty, out) {
                            Some(r) => r?,
                            None => self.coerce(v, elem, &vt, elem_ty, out)?,
                        };
                        let dst = self.emit_array_element_ptr_unchecked(
                            &slot,
                            &i.to_string(),
                            elem_ty,
                            out,
                        );
                        self.store_value(elem_ty, &v, &dst, out)?;
                    }
                    return Ok((slot, target));
                }
                Type::FixedArray(elem_ty, k) => {
                    let ptr = self.generate_fixed_literal(elements, elem_ty, *k, locals, out)?;
                    return Ok((ptr, target));
                }
                // `shreni[u8] = [1, 2, 3]` : les éléments prennent le type
                // attendu au lieu de celui, plus large, du premier littéral.
                Type::Shreni(elem_ty)
                | Type::FrozenArray(elem_ty)
                | Type::GrowShrinkArray(elem_ty) => {
                    let (val, _) =
                        self.generate_array_literal(elements, Some(elem_ty), locals, out)?;
                    return Ok((val, target));
                }
                Type::VarintArray(elem_ty) => {
                    let (val, ty) =
                        self.generate_array_literal(elements, Some(elem_ty), locals, out)?;
                    let converted =
                        self.try_shreni_convert(val, &ty, &target, out)
                            .ok_or_else(|| {
                                "Erreur interne : conversion de littéral vers u8[varint] impossible"
                                    .to_string()
                            })?;
                    return Ok((converted?, target));
                }
                Type::DynBoundedArray(elem_ty) => {
                    let (val, ty) =
                        self.generate_array_literal(elements, Some(elem_ty), locals, out)?;
                    let converted =
                        self.try_shreni_convert(val, &ty, &target, out)
                            .ok_or_else(|| {
                                "Erreur interne : conversion de littéral vers T[..] impossible"
                                    .to_string()
                            })?;
                    return Ok((converted?, target));
                }
                Type::Slice(elem_ty) => {
                    let (val, ty) =
                        self.generate_array_literal(elements, Some(elem_ty), locals, out)?;
                    return self.generate_slice_creation(val, ty, None, None, false, locals, out);
                }
                _ => {}
            }
        }
        let (val, val_ty) = self.generate_expr(expr, locals, out)?;
        // Accès transparent (étape 9) : sauf cible référence, déréférencer.
        let (val, val_ty) = if matches!(target, Type::Ref { .. }) {
            (val, val_ty)
        } else {
            self.deref_if_ref(val, &val_ty, out)
        };
        // Conversions tranche ↔ tableau (étapes 10-11), même type d'élément.
        let fam_elem = |t: &Type| -> Option<Type> {
            match t {
                Type::Shreni(e)
                | Type::Slice(e)
                | Type::FixedArray(e, _)
                | Type::BoundedArray(e, _)
                | Type::FrozenArray(e)
                | Type::DynBoundedArray(e)
                | Type::VarintArray(e)
                | Type::GrowShrinkArray(e) => Some((**e).clone()),
                _ => None,
            }
        };
        if let Type::Slice(te) = &target
            && matches!(
                val_ty,
                Type::Shreni(_)
                    | Type::FixedArray(_, _)
                    | Type::BoundedArray(_, _)
                    | Type::FrozenArray(_)
                    | Type::DynBoundedArray(_)
                    | Type::VarintArray(_)
                    | Type::GrowShrinkArray(_)
            )
            && fam_elem(&val_ty).as_ref() == Some(te)
        {
            return self.generate_slice_creation(val, val_ty, None, None, false, locals, out);
        }
        let converted = if matches!(
            target,
            Type::Shreni(_)
                | Type::FrozenArray(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_)
        ) && matches!(
            val_ty,
            Type::Slice(_)
                | Type::FixedArray(_, _)
                | Type::BoundedArray(_, _)
                | Type::FrozenArray(_)
                | Type::Shreni(_)
                | Type::DynBoundedArray(_)
                | Type::VarintArray(_)
                | Type::GrowShrinkArray(_)
        ) && val_ty != target
            && fam_elem(&val_ty).is_some()
        {
            self.try_shreni_convert(val.clone(), &val_ty, &target, out)
        } else {
            None
        };
        if let Some(r) = converted {
            return Ok((r?, target));
        }
        // Conversion famille de tableaux → cible bornée (P2 vague 9) :
        // copie bornée par la capacité, en-tête = longueur source.
        if let Type::BoundedArray(elem_ty, cap) = &target
            && fam_elem(&val_ty).as_ref() == Some(elem_ty)
        {
            let elem_ty = (**elem_ty).clone();
            let cap = *cap;
            let (src_base, src_len) = match &val_ty {
                Type::VarintArray(e) => {
                    let (base, len) = self.varint_parts(&val, out);
                    let _ = e;
                    (base, len)
                }
                Type::DynBoundedArray(e) => {
                    let len = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call i64 @agni_array_len(i64* {})\n",
                        len, val
                    ));
                    let base = self.dyn_elem_ptr_unchecked(&val, "0", e, out);
                    (base, len)
                }
                Type::Shreni(e) | Type::FrozenArray(e) | Type::GrowShrinkArray(e) => {
                    let len = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call i64 @agni_array_len(i64* {})\n",
                        len, val
                    ));
                    let base = self.emit_array_element_ptr_unchecked(&val, "0", e, out);
                    (base, len)
                }
                Type::Slice(e) => self.slice_field_ptrs(&val, e, out),
                Type::FixedArray(_, _) => {
                    let base = self.emit_fixed_gep(&val, &val_ty, "0", false, out);
                    (
                        base,
                        match &val_ty {
                            Type::FixedArray(_, k) => k.to_string(),
                            _ => unreachable!(),
                        },
                    )
                }
                Type::BoundedArray(e, _) => {
                    let len = self.bounded_header_len(&val, &val_ty, out);
                    let base = self.emit_array_element_ptr_unchecked(&val, "0", e, out);
                    (base, len)
                }
                _ => unreachable!("fam_elem vérifié ci-dessus"),
            };
            let over = self.new_reg();
            out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", over, src_len, cap));
            self.emit_panic_if(
                &over,
                "copie vers un tableau borné : longueur au-delà de la capacité",
                out,
            );
            let slot = self.alloca(&target);
            let bc = self.new_reg();
            out.push_str(&format!(
                "  {} = bitcast {}* {} to i64*\n",
                bc,
                self.llvm_type(&target),
                slot
            ));
            out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", src_len, bc));
            let elem_c = elem_ty.clone();
            let src_base_c = src_base.clone();
            let slot_c = slot.clone();
            self.emit_counted_loop(&src_len, out, &mut |cg, idx, out| {
                let sptr = cg.elem_ptr_at(&src_base_c, &elem_c, idx, out);
                let sval = cg.load_value(&elem_c, &sptr, out);
                let dptr = cg.emit_array_element_ptr_unchecked(&slot_c, idx, &elem_c, out);
                cg.store_value(&elem_c, &sval, &dptr, out)?;
                Ok(())
            })?;
            return Ok((slot, target));
        }
        let val = self.coerce(val, expr, &val_ty, &target, out)?;
        Ok((val, target))
    }

    /// Réserve un identifiant de pile propre pour une variable croissante et
    /// sauvegarde le sommet courant (restauration en sortie de portée).
    fn declare_growable_slot(&mut self, _out: &mut String) -> (i64, String) {
        let id = match self.ctx.free_stack_ids.pop() {
            Some(id) => id,
            None => {
                let id = self.ctx.next_stack_id;
                self.ctx.next_stack_id += 1;
                id
            }
        };
        let saved_slot = self.alloca(&Type::Int(IntKind::I64));
        // Initialisation hissée en bloc d'entrée (avec l'alloca) : une
        // variable croissante déclarée dans une branche non exécutée
        // garde un sommet sauvegardé valide (celui de l'entrée, que
        // rien n'a fait avancer sur cette pile) pour les restaurations
        // inconditionnelles de sortie de fonction/boucle.
        let top = self.new_reg();
        self.ctx.pending_allocas.push(format!(
            "  {} = call i64 @agni_stack_top_id(i64 {})\n",
            top, id
        ));
        self.ctx.pending_allocas.push(format!(
            "  store i64 {}, i64* {}, align 8\n",
            top, saved_slot
        ));
        (id, saved_slot)
    }

    /// Pile propre d'un champ croissant d'une instance précise de structure
    /// racine (P3) : un identifiant par site d'initialisation littérale,
    /// enregistré sous l'alloca de l'instance (le temporaire du littéral,
    /// transféré ensuite vers le slot destination).
    ///
    /// Ces piles ne sont JAMAIS restaurées ni libérées au fil du corps : une
    /// restauration à la sortie d'une itération tronquerait le tableau d'un
    /// littéral transféré à une variable extérieure (régression 1.4.1 de la
    /// revue du 12/12). Chaque exécution repart du sommet d'entrée
    /// (`agni_array_reset_to_stack`) : pas de croissance, et l'identifiant
    /// reste attribué à son site d'émission (jamais remis dans le vivier).
    fn root_instance_stack(
        &mut self,
        instance: &str,
        field: &str,
        out: &mut String,
    ) -> (i64, String) {
        let (id, saved) = self.declare_growable_slot(out);
        self.ctx
            .root_instance_stacks
            .entry(instance.to_string())
            .or_default()
            .insert(field.to_string(), (id, saved.clone()));
        (id, saved)
    }

    /// Transfère les piles racines enregistrées pour un temporaire de
    /// littéral vers le slot de la variable qui reçoit la structure.
    fn transfer_root_instance(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        if let Some(fields) = self.ctx.root_instance_stacks.remove(from) {
            self.ctx.root_instance_stacks.insert(to.to_string(), fields);
        }
    }

    /// Oublie la pile racine d'un champ réaffecté : sa valeur vient alors
    /// d'un autre stockage (pile commune ou autre instance) et le push
    /// doit retomber sur le chemin générique par champ.
    fn forget_root_instance_field(&mut self, instance: &str, field: &str) {
        if let Some(fields) = self.ctx.root_instance_stacks.get_mut(instance) {
            fields.remove(field);
        }
    }

    /// Oublie toutes les piles racines d'un slot réaffecté depuis une
    /// valeur non littérale : la copie superficielle fait pointer les
    /// en-têtes du slot vers le stockage de la source, ses piles propres
    /// ne décrivent plus rien ; les push retombent sur le chemin générique.
    fn forget_root_instance_slot(&mut self, instance: &str) {
        self.ctx.root_instance_stacks.remove(instance);
    }

    /// Oublie les piles racines d'un nom de champ dans toutes les instances :
    /// un push écrit par un chemin non enregistré (référence, imbrication)
    /// peut déplacer le stockage du champ. Conservatif : les push suivants
    /// passent par le chemin générique, toujours cohérent.
    fn forget_root_instance_field_anywhere(&mut self, field: &str) {
        for fields in self.ctx.root_instance_stacks.values_mut() {
            fields.remove(field);
        }
    }

    /// Libère les identifiants des piles propres déclarées depuis `from`
    /// (une seule fois chacun, et jamais s'ils restent vivants avant `from`) :
    /// réutilisation lexicale entre portées `क्षेत्र` sœurs.
    fn release_growable_ids_from(&mut self, from: usize) {
        let freed: Vec<i64> = self.ctx.growables[from..]
            .iter()
            .map(|(id, _)| *id)
            .collect();
        for id in &freed {
            let still_live = self.ctx.growables[..from].iter().any(|(x, _)| x == id);
            if !still_live && !self.ctx.free_stack_ids.contains(id) {
                self.ctx.free_stack_ids.push(*id);
            }
        }
        // Les piles racines de ces identifiants ne sont plus adressables :
        // purger leurs enregistrements pour qu'aucun push ultérieur ne les
        // réutilise par un slot d'instance survivant.
        if !freed.is_empty() {
            self.ctx.root_instance_stacks.retain(|_, fields| {
                fields.retain(|_, (id, _)| !freed.contains(id));
                !fields.is_empty()
            });
        }
    }

    /// Ramène les piles propres des variables déclarées depuis l'indice
    /// `from` à leur sommet sauvegardé (ordre inverse de déclaration).
    fn emit_growable_restores(&mut self, from: usize, out: &mut String) {
        let entries: Vec<(i64, String)> = self.ctx.growables[from..].to_vec();
        for (id, saved_slot) in entries.into_iter().rev() {
            let saved = self.new_reg();
            out.push_str(&format!(
                "  {} = load i64, i64* {}, align 8\n",
                saved, saved_slot
            ));
            out.push_str(&format!(
                "  call void @agni_stack_set_top_id(i64 {}, i64 {})\n",
                id, saved
            ));
        }
    }

    /// Lit le sommet sauvegardé d'une variable croissante.
    fn load_growable_saved(&mut self, saved_slot: &str, out: &mut String) -> String {
        let saved = self.new_reg();
        out.push_str(&format!(
            "  {} = load i64, i64* {}, align 8\n",
            saved, saved_slot
        ));
        saved
    }

    /// Copie un tableau (représentation commune, `src`) sur la pile propre
    /// d'une variable, après retour au sommet sauvegardé.
    fn growable_copy_to_own(
        &mut self,
        src: &str,
        elem_ty: &Type,
        stack_id: i64,
        saved_slot: &str,
        out: &mut String,
    ) -> Result<String, Diag> {
        let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
        let saved = self.load_growable_saved(saved_slot, out);
        let arr = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64* @agni_array_reset_to_stack(i64 {}, i64 {}, i64* {}, i64 {})\n",
            arr, stack_id, saved, src, elem_size
        ));
        Ok(arr)
    }

    /// Construit un littéral croissant directement sur la pile propre d'une
    /// variable (après retour au sommet sauvegardé) : en-tête `i64` puis
    /// éléments à leur taille réelle. Renvoie (en-tête, type श्रेणी).
    fn generate_growable_literal(
        &mut self,
        elements: &[Expr],
        known_elem_ty: Option<Type>,
        stack_id: i64,
        saved_slot: &str,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (first_val, elem_ty) = if elements.is_empty() {
            (None, known_elem_ty.unwrap_or(Type::Int(IntKind::I64)))
        } else if let Some(et) = &known_elem_ty {
            let (v, vt) = self.generate_expr(&elements[0], locals, out)?;
            let v = match self.try_shreni_convert(v.clone(), &vt, et, out) {
                Some(r) => r?,
                None => self.coerce(v, &elements[0], &vt, et, out)?,
            };
            (Some(v), et.clone())
        } else {
            let (v, vt) = self.generate_expr(&elements[0], locals, out)?;
            (Some(v), vt)
        };
        let (elem_size, _) = self.layout_size_and_align(&elem_ty)?;
        let saved = self.load_growable_saved(saved_slot, out);
        out.push_str(&format!(
            "  call void @agni_stack_set_top_id(i64 {}, i64 {})\n",
            stack_id, saved
        ));
        let bytes = 8 + elements.len() as u64 * elem_size;
        let raw = self.new_reg();
        out.push_str(&format!(
            "  {} = call i8* @agni_stack_alloc_id(i64 {}, i64 {})\n",
            raw, stack_id, bytes
        ));
        let arr = self.new_reg();
        out.push_str(&format!("  {} = bitcast i8* {} to i64*\n", arr, raw));
        out.push_str(&format!(
            "  store i64 {}, i64* {}, align 8\n",
            elements.len(),
            arr
        ));
        for (i, elem) in elements.iter().enumerate() {
            let val = if i == 0 {
                first_val.clone().unwrap()
            } else {
                let (v, vt) = self.generate_expr(elem, locals, out)?;
                match self.try_shreni_convert(v.clone(), &vt, &elem_ty, out) {
                    Some(r) => r?,
                    None => self.coerce(v, elem, &vt, &elem_ty, out)?,
                }
            };
            let ptr = self.emit_array_element_ptr_unchecked(&arr, &i.to_string(), &elem_ty, out);
            self.store_value(&elem_ty, &val, &ptr, out)?;
        }
        Ok((arr, Type::Shreni(Box::new(elem_ty))))
    }

    /// Stocke une valeur Agni à l'adresse `dst`. Pour une रूपम् / जाति, `val`
    /// est un pointeur et la valeur est COPIÉE (sémantique par valeur).
    fn store_value(
        &mut self,
        ty: &Type,
        val: &str,
        dst: &str,
        out: &mut String,
    ) -> Result<(), Diag> {
        match ty {
            Type::Custom(_)
            | Type::FixedArray(_, _)
            | Type::Slice(_)
            | Type::BoundedArray(_, _) => {
                let ty_str = self.llvm_type(ty);
                self.emit_copy(&ty_str, val, dst, out);
            }
            Type::Shunyam => {
                return Err("Impossible de stocker une valeur 'शून्यम्' (shunyam / vide)".to_string());
            }
            Type::Tuple(_) | Type::TypeParam(_) | Type::Generic { .. } => {
                return Err(
                    "Un agrégat de retours multiples ne peut pas être stocké dans une variable ; déstructurez-le avec `mana a, b = ...`"
                        .to_string(),
                );
            }
            _ => {
                let ty_str = self.llvm_type(ty);
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align {}\n",
                    ty_str,
                    val,
                    ty_str,
                    dst,
                    llvm_align(ty)
                ));
            }
        }
        Ok(())
    }

    /// Lit la valeur d'une variable. Pour une रूपम् / जाति (et un tableau
    /// fixe), la « valeur » est le pointeur vers son stockage (aucune copie).
    fn load_value(&mut self, ty: &Type, addr: &str, out: &mut String) -> String {
        match ty {
            Type::Custom(_)
            | Type::FixedArray(_, _)
            | Type::Slice(_)
            | Type::BoundedArray(_, _) => addr.to_string(),
            Type::Tuple(_) | Type::TypeParam(_) | Type::Generic { .. } => {
                unreachable!(
                    "un agrégat de retours multiples n'est jamais chargé depuis une variable"
                )
            }
            _ => {
                let ty_str = self.llvm_type(ty);
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = load {}, {}* {}, align {}\n",
                    r,
                    ty_str,
                    ty_str,
                    addr,
                    llvm_align(ty)
                ));
                r
            }
        }
    }

    /// Conversion d'une condition (यदि / यावत्) en i1 : tout nombre non nul
    /// est vrai (NaN est faux pour un flottant).
    /// Accès transparent (étape 9) : si `ty` est une référence, charge le
    /// désigné depuis le pointeur `val` (sauf रूपम् / tableau fixe, dont la
    /// « valeur » est déjà le pointeur vers le stockage). Sinon, inchangé.
    fn deref_if_ref(&mut self, val: String, ty: &Type, out: &mut String) -> (String, Type) {
        match ty {
            Type::Ref { pointee, .. } => {
                let pointee = (**pointee).clone();
                match &pointee {
                    Type::Custom(_) | Type::FixedArray(_, _) | Type::BoundedArray(_, _) => {
                        (val, pointee)
                    }
                    _ => {
                        let ty_str = self.llvm_type(&pointee);
                        let r = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load {}, {}* {}, align {}\n",
                            r,
                            ty_str,
                            ty_str,
                            val,
                            llvm_align(&pointee)
                        ));
                        (r, pointee)
                    }
                }
            }
            _ => (val, ty.clone()),
        }
    }

    /// Adresse de stockage d'un emplacement (`&x`, `&x.f`, `&a[i]`) et son
    /// type désigné. Base de `generate_expr` pour `ExprKind::RefOf`.
    fn generate_place_ptr(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (ptr, ty) = self.generate_place_ptr_raw(expr, locals, out)?;
        // `&b.r` avec `r : T&` : auto-déréférencement — la référence du lieu
        // elle-même (sa valeur est le pointeur), pas une référence de référence.
        if matches!(ty, Type::Ref { .. }) {
            let val = self.load_value(&ty, &ptr, out);
            return Ok((val, ty));
        }
        Ok((ptr, ty))
    }

    fn generate_place_ptr_raw(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        match expr.kind() {
            ExprKind::Variable(name) => match locals.get(name) {
                Some((slot, ty)) => Ok((slot.clone(), ty.clone())),
                // Globale : l'adresse est l'emplacement statique du module
                // (`@G`), qui vit pendant tout le programme. Sans ce repli,
                // `&globale` passait le typage puis échouait au codegen.
                None => match self.global_slot_addr(name, out)? {
                    Some((slot, ty)) => Ok((slot, ty)),
                    None => Err(Diag::error(format!("Variable non déclarée : '{}'", name))),
                },
            },
            ExprKind::Idam => match locals.get(IDAM_NAMES[0]) {
                Some((slot, ty)) => Ok((slot.clone(), ty.clone())),
                None => Err(Diag::error(
                    "Erreur interne : `idam` sans instance courante",
                )),
            },
            ExprKind::FieldAccess { object, field } => {
                let (obj_ptr, struct_name) = self.generate_struct_ptr(object, locals, out)?;
                self.field_ptr(&obj_ptr, &struct_name, field, out)
            }
            ExprKind::IndexAccess { array, index } => {
                let (arr_val, arr_ty) = self.generate_expr(array, locals, out)?;
                let (arr_val, arr_ty) = self.deref_if_ref(arr_val, &arr_ty, out);
                let (idx_val, idx_ty) = self.generate_expr(index, locals, out)?;
                let idx_val =
                    self.emit_convert(&idx_val, &idx_ty, &Type::Int(IntKind::I64), out)?;
                // Motif save/restore : cf. `relref_to_ptr` (un `?` du match
                // ne doit pas laisser la suppression BCE armée).
                let saved_suppress = self.suppress_bounds;
                self.suppress_bounds = self.bound_proven(expr.span);
                let result = match &arr_ty {
                    Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty) => {
                        let ptr = self.emit_array_element_ptr(&arr_val, &idx_val, elem_ty, out);
                        Ok((ptr, (**elem_ty).clone()))
                    }
                    Type::FixedArray(elem_ty, _) => {
                        let ptr = self.emit_fixed_gep(&arr_val, &arr_ty, &idx_val, true, out);
                        Ok((ptr, (**elem_ty).clone()))
                    }
                    Type::Slice(elem_ty) => {
                        let (base, len) = self.slice_field_ptrs(&arr_val, elem_ty, out);
                        self.emit_bounds_check(&idx_val, &len, out);
                        let ptr = self.emit_elem_gep(&base, &idx_val, elem_ty, out);
                        Ok((ptr, (**elem_ty).clone()))
                    }
                    Type::BoundedArray(elem_ty, _) => {
                        let ptr = self.bounded_elem_ptr(&arr_val, &arr_ty, elem_ty, &idx_val, out);
                        Ok((ptr, (**elem_ty).clone()))
                    }
                    Type::DynBoundedArray(elem_ty) => {
                        let ptr = self.dyn_elem_ptr(&arr_val, &idx_val, elem_ty, out);
                        Ok((ptr, (**elem_ty).clone()))
                    }
                    Type::VarintArray(elem_ty) => {
                        let ptr = self.varint_elem_ptr(&arr_val, &idx_val, elem_ty, out)?;
                        Ok((ptr, (**elem_ty).clone()))
                    }
                    other => Err(format!(
                        "Référence (`&`) sur un élément : conteneur non-tableau, trouvé {}",
                        other
                    )),
                };
                self.suppress_bounds = saved_suppress;
                result
            }
            other => Err(format!(
                "`&` (référence) exige un emplacement (variable, champ ou élément), pas {:?}",
                other
            )),
        }
    }

    fn emit_condition(&mut self, val: String, ty: &Type, out: &mut String) -> Result<String, Diag> {
        // Accès transparent (étape 9) : une référence est déréférencée.
        let (val, ty_owned) = self.deref_if_ref(val, ty, out);
        let ty = &ty_owned;
        let r = self.new_reg();
        match ty {
            Type::Satyam => Ok(val),
            Type::Float(f) => {
                out.push_str(&format!("  {} = fcmp one {} {}, 0.0\n", r, f.llvm(), val));
                Ok(r)
            }
            Type::Int(k) => {
                out.push_str(&format!("  {} = icmp ne {} {}, 0\n", r, k.llvm(), val));
                Ok(r)
            }
            // Inatteignable pour un programme bien typé (le typeur refuse
            // toute condition qui n'est pas scalaire) : ne surtout pas émettre
            // un `icmp ne i64` générique — sur un type dont la représentation
            // LLVM n'est pas un scalaire i64 (poignée de tableau, vidhi…),
            // ce serait un IR mal typé et un crash `llc` illisible.
            other => Err(Diag::error(format!(
                "Erreur interne : condition de type '{}' non scalaire (le typeur aurait dû la refuser)",
                other
            ))),
        }
    }

    /// Adresse du champ `field` d'une रूपम् pointée par `obj_ptr`.
    fn field_ptr(
        &mut self,
        obj_ptr: &str,
        struct_name: &str,
        field: &str,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let info = self
            .struct_map
            .get(struct_name)
            .ok_or_else(|| format!("Structure inconnue '{}'", struct_name))?;
        let idx = *info
            .field_indices
            .get(field)
            .ok_or_else(|| format!("Champ inconnu '{}' sur structure '{}'", field, struct_name))?;
        let f_ty = info.fields[idx].1.clone();
        // Indice dans le type LLVM : les bourrages intermédiaires comptent.
        let llvm_idx = info.llvm_index.get(idx).copied().unwrap_or(idx);
        let st = struct_type_name(struct_name);
        let r = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
            r, st, st, obj_ptr, llvm_idx
        ));
        Ok((r, f_ty))
    }

    /// Évalue une expression de type रूपम् et renvoie (pointeur, nom).
    fn generate_struct_ptr(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, String), Diag> {
        let (p, ty) = self.generate_expr(expr, locals, out)?;
        match ty {
            Type::Custom(name) if self.struct_map.contains_key(&name) => Ok((p, name)),
            // Référence vers une रूपम् : le pointeur de référence EST le
            // pointeur de structure (accès transparent, étape 9).
            Type::Ref { pointee, .. } => match *pointee {
                Type::Custom(name) if self.struct_map.contains_key(&name) => Ok((p, name)),
                other => Err(format!(
                    "L'expression n'est pas une रूपम् (structure) : {}",
                    other
                )),
            },
            other => Err(format!(
                "L'expression n'est pas une रूपम् (structure) : {}",
                other
            )),
        }
    }

    /// Type pointeur-fonction LLVM d'une signature `vidhi` (pour les
    /// bitcasts entre `i8*` et le type exact de la fonction).
    fn fn_pointer_type(&self, params: &[Type], ret: &Type) -> String {
        format!(
            "{} ({})",
            self.llvm_type(ret),
            params
                .iter()
                .map(|p| self.llvm_param_type(p))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }

    /// Appel indirect par une valeur `vidhi` (P2 vague 6) : bitcast du
    /// pointeur `i8*` vers le type exact de la fonction, puis appel.
    fn generate_indirect_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (callee_val, callee_ty) = self.generate_expr(callee, locals, out)?;
        let (params, ret) = match &callee_ty {
            Type::Vidhi { params, ret } => (params.clone(), (**ret).clone()),
            Type::Ref { pointee, .. } => match &**pointee {
                Type::Vidhi { params, ret } => (params.clone(), (**ret).clone()),
                other => {
                    return Err(format!(
                        "Erreur interne : appel indirect d'un '{}' qui n'est pas un vidhi",
                        other
                    ));
                }
            },
            other => {
                return Err(format!(
                    "Erreur interne : appel indirect d'un '{}' qui n'est pas un vidhi",
                    other
                ));
            }
        };
        let fnty = self.fn_pointer_type(&params, &ret);
        let fpreg = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast i8* {} to {}*\n",
            fpreg, callee_val, fnty
        ));
        let arg_parts = self.generate_args(args, &params, locals, out)?;
        let result = self.emit_call(&fpreg, &ret, &arg_parts, out);
        self.emit_longret_check(locals, out)?;
        Ok(result)
    }

    /// Émet un appel de fonction / méthode Agni. Un résultat रूपम् / जाति
    /// (agrégat LLVM) est stocké dans un alloca temporaire hoisté, dont le
    /// pointeur est renvoyé.
    fn emit_call(
        &mut self,
        callee: &str,
        ret_ty: &Type,
        args: &[String],
        out: &mut String,
    ) -> (String, Type) {
        match ret_ty {
            Type::Shunyam => {
                out.push_str(&format!("  call void {}({})\n", callee, args.join(", ")));
                ("0".to_string(), Type::Shunyam)
            }
            Type::Custom(name) => {
                let ty_str = self.custom_ty(name);
                let v = self.new_reg();
                out.push_str(&format!(
                    "  {} = call {} {}({})\n",
                    v,
                    ty_str,
                    callee,
                    args.join(", ")
                ));
                let tmp = self.alloca(ret_ty);
                out.push_str(&format!("  store {} {}, {}* {}\n", ty_str, v, ty_str, tmp));
                (tmp, ret_ty.clone())
            }
            Type::FixedArray(_, _) | Type::Slice(_) | Type::BoundedArray(_, _) => {
                let ty_str = self.llvm_type(ret_ty);
                let v = self.new_reg();
                out.push_str(&format!(
                    "  {} = call {} {}({})\n",
                    v,
                    ty_str,
                    callee,
                    args.join(", ")
                ));
                let tmp = self.alloca(ret_ty);
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align {}\n",
                    ty_str,
                    v,
                    ty_str,
                    tmp,
                    llvm_align(ret_ty)
                ));
                (tmp, ret_ty.clone())
            }
            _ => {
                let ty_str = self.llvm_type(ret_ty);
                let v = self.new_reg();
                out.push_str(&format!(
                    "  {} = call {} {}({})\n",
                    v,
                    ty_str,
                    callee,
                    args.join(", ")
                ));
                (v, ret_ty.clone())
            }
        }
    }

    /// Évalue les arguments d'un appel selon les types de paramètres déclarés.
    fn generate_args(
        &mut self,
        args: &[Expr],
        param_tys: &[Type],
        locals: &Locals,
        out: &mut String,
    ) -> Result<Vec<String>, Diag> {
        let mut parts = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let (val, ty) = match param_tys.get(i) {
                Some(declared) => self.generate_expr_for_target(a, declared, locals, out)?,
                None => self.generate_expr(a, locals, out)?,
            };
            parts.push(format!("{} {}", self.llvm_param_type(&ty), val));
        }
        Ok(parts)
    }

    fn generate_block(
        &mut self,
        stmts: &[Statement],
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<bool, Diag> {
        // Portée lexicale `defer` (P2 vague 4) : les corps enregistrés dans
        // ce bloc s'exécutent à sa sortie. En fin normale, ce bloc les émet
        // et dépile sa portée ; aux sorties abruptes, les émetteurs de
        // `ret`/sauts émettent sans dépiler (l'état de génération reste
        // lexical pour les chemins qui tombent), et ce bloc dépile alors
        // silencieusement la sienne.
        let my_depth = self.ctx.defer_scopes.len();
        self.ctx.defer_scopes.push(Vec::new());
        let mut terminated = false;
        for s in stmts {
            if self.generate_statement(s, locals, out)? {
                terminated = true;
                break;
            }
        }
        if terminated {
            self.ctx.defer_scopes.truncate(my_depth);
        } else {
            let scope = self.ctx.defer_scopes.pop().expect("portée defer du bloc");
            for body in scope.iter().rev() {
                self.generate_block(body, locals, out)?;
            }
        }
        Ok(terminated)
    }

    /// Émet les corps `defer` des portées à partir de `from_depth` — de la
    /// plus interne vers l'externe, LIFO dans chaque portée — SANS les
    /// dépiler : l'état de génération reste lexical pour les autres chemins
    /// (une branche qui retourne ne doit pas priver la chute libre de ses
    /// defer). Appelé aux sorties abruptes : `त्यज`/`पुनः` (profondeur de la
    /// boucle) et `ret` (0). Les corps sont clonés pour ne pas emprunter la
    /// pile pendant leur génération (qui pousse/dépile ses propres portées).
    fn emit_defers_from(
        &mut self,
        locals: &mut Locals,
        out: &mut String,
        from_depth: usize,
    ) -> Result<(), Diag> {
        let from_depth = from_depth.max(self.ctx.defer_emit_base);
        if from_depth >= self.ctx.defer_scopes.len() {
            return Ok(());
        }
        let saved_base = self.ctx.defer_emit_base;
        self.ctx.defer_emit_base = self.ctx.defer_scopes.len();
        let scopes: Vec<Vec<Vec<Statement>>> = self.ctx.defer_scopes[from_depth..]
            .iter()
            .rev()
            .cloned()
            .collect();
        let mut result = Ok(());
        'outer: for scope in &scopes {
            for body in scope.iter().rev() {
                if let Result::Err(e) = self.generate_block(body, locals, out) {
                    result = Err(e);
                    break 'outer;
                }
            }
        }
        self.ctx.defer_emit_base = saved_base;
        result
    }

    fn emit_stack_restores(&self, from_depth: usize, out: &mut String) {
        for mark in self.ctx.scope_stack[from_depth..].iter().rev() {
            out.push_str(&format!("  call void @agni_stack_restore(i64 {})\n", mark));
        }
    }

    // =====================================================================
    // Fonctions, méthodes, prologues et épilogues
    // =====================================================================

    /// Génère le texte complet d'une fonction LLVM. Le contexte de fonction
    /// est isolé (sauvegardé puis restauré), ce qui permet de générer un corps
    /// de tâche au milieu de sa fonction parente. `prologue` lie les
    /// paramètres (ou l'environnement capturé) dans `locals`.
    fn emit_function<F>(
        &mut self,
        signature: String,
        kind: FnKind,
        ret_type: &Type,
        body: &[Statement],
        prologue: F,
    ) -> Result<String, Diag>
    where
        F: FnOnce(&mut Self, &mut Locals, &mut String) -> Result<(), Diag>,
    {
        let saved = std::mem::replace(&mut self.ctx, FnCtx::new(kind, ret_type.clone()));
        let result = self.emit_function_in_ctx(signature, body, prologue);
        self.ctx = saved;
        result
    }

    /// Adresse typée du slot d'une globale par thread (P2 vague 7) :
    /// appel runtime `agni_global_slot(id, taille)` + bitcast. `None` si
    /// le nom ne désigne aucune globale.
    fn global_slot_addr(
        &mut self,
        name: &str,
        out: &mut String,
    ) -> Result<Option<(String, Type)>, Diag> {
        let global = explicit_global(name);
        let qualified = if name.starts_with("::") || global.contains("::") {
            None
        } else {
            Some(qname(self.current_namespace.as_deref(), global))
        };
        let found = qualified
            .as_deref()
            .and_then(|k| self.globals.get(k))
            .or_else(|| self.globals.get(global));
        let Some((id, declared_ty)) = found.cloned() else {
            return Ok(None);
        };
        let ty = self
            .global_types
            .get(&id)
            .cloned()
            .or(declared_ty)
            .ok_or_else(|| format!("Erreur interne : globale '{}' sans type résolu", name))?;
        let (size, _) = self.layout_size_and_align(&ty)?;
        let raw = self.new_reg();
        out.push_str(&format!(
            "  {} = call i8* @agni_global_slot(i64 {}, i64 {})\n",
            raw, id, size
        ));
        let addr = self.new_reg();
        out.push_str(&format!(
            "  {} = bitcast i8* {} to {}*\n",
            addr,
            raw,
            self.llvm_type(&ty)
        ));
        Ok(Some((addr, ty)))
    }

    /// Fonctions d'initialisation des globales par thread (P2 vague 7) et
    /// leur enregistrement, à appeler avant les corps. Le type d'une
    /// globale non annotée est celui de son initialisateur généré.
    fn generate_global_inits(&mut self, program: &Program) -> Result<String, Diag> {
        if program.globals.is_empty() {
            return Ok(String::new());
        }
        // Une globale = un slot et un initialiseur dans le runtime, en nombre
        // borné (`AGNI_GLOBAL_SLOTS`) : le refuser ici, pas laisser le
        // programme paniquer à son démarrage.
        if program.globals.len() > MAX_GLOBALS {
            return Err(Diag::error(format!(
                "Erreur de typage : {} globales déclarées, {} au maximum (un slot et un initialiseur par globale, en nombre borné dans le runtime)",
                program.globals.len(),
                MAX_GLOBALS
            ))
            .with_label(
                program.globals[MAX_GLOBALS].init.span,
                format!("la {}ᵉ globale", MAX_GLOBALS + 1),
            ));
        }
        let mut out = String::new();
        let mut reg = String::from("define void @agni_register_globals() {\nentry:\n");
        let saved = std::mem::replace(&mut self.ctx, FnCtx::new(FnKind::Normal, Type::Shunyam));
        for (id, g) in program.globals.iter().enumerate() {
            let init_name = format!("agni_global_init_{}", id);
            reg.push_str(&format!(
                "  call void @agni_register_global_init(i8* bitcast (void ()* @{} to i8*))\n",
                init_name
            ));
            let mut body = String::new();
            let (val, ty) = match &g.ty {
                Some(t) => {
                    let r = self.generate_expr_for_target(&g.init, t, &Locals::new(), &mut body)?;
                    (r.0, t.clone())
                }
                None => self.generate_expr(&g.init, &Locals::new(), &mut body)?,
            };
            self.global_types.insert(id, ty.clone());
            let (size, _) = self.layout_size_and_align(&ty)?;
            let raw = self.new_reg();
            body.push_str(&format!(
                "  {} = call i8* @agni_global_slot(i64 {}, i64 {})\n",
                raw, id, size
            ));
            let addr = self.new_reg();
            body.push_str(&format!(
                "  {} = bitcast i8* {} to {}*\n",
                addr,
                raw,
                self.llvm_type(&ty)
            ));
            self.store_value(&ty, &val, &addr, &mut body)?;
            body.push_str("  ret void\n");
            let allocas: String = self.ctx.pending_allocas.drain(..).collect();
            out.push_str(&format!(
                "define void @{}() {{\nentry:\n{}{}}}\n\n",
                init_name, allocas, body
            ));
        }
        reg.push_str("  ret void\n}\n\n");
        self.ctx = saved;
        out.push_str(&reg);
        Ok(out)
    }

    fn emit_function_in_ctx<F>(
        &mut self,
        signature: String,
        body: &[Statement],
        prologue: F,
    ) -> Result<String, Diag>
    where
        F: FnOnce(&mut Self, &mut Locals, &mut String) -> Result<(), Diag>,
    {
        let mut out = String::new();
        let mut locals = Locals::new();

        if self.ctx.kind == FnKind::Main {
            if !self.globals.is_empty() {
                out.push_str("  call void @agni_register_globals()\n");
            }
            out.push_str("  call void @agni_init()\n");
            out.push_str("  call void @agni_set_args(i32 %argc, i8** %argv)\n");
        }

        // Concurrence structurée : toute tâche lancée par ce corps est jointe
        // avant chaque `ret` (agni_task_join_from).
        if contains_async(body) {
            let tm = self.new_reg();
            out.push_str(&format!("  {} = call i64 @agni_task_mark()\n", tm));
            self.ctx.task_mark = Some(tm);
        }

        // Trace par cadre : empilé avant le corps, dépilé avant chaque ret.
        self.emit_frame_push(&signature, &mut out);

        prologue(self, &mut locals, &mut out)?;

        // Sommet d'entrée, pour les seules fonctions normales
        // (PLAN_CORR_PILE_PAR_APPEL, D5) : jamais pour `main` (le
        // processus sort) ni pour un corps de tâche — celui-ci est
        // généré au milieu de sa fonction parente, qui lui lègue son
        // `current_fn_key` ; un lookup de hint y matcherait à tort.
        // Lu APRÈS le prologue : une fonction `export` appelée depuis un
        // thread de l'hôte neuf y lance `agni_init()`, donc les
        // initialiseurs de globales du thread — leurs allocations doivent
        // rester sous le sommet d'entrée, sinon l'épilogue les libérerait.
        // Le prologue n'alloue par ailleurs rien sur la pile commune
        // (allocas et recopies de paramètres seulement).
        if self.ctx.kind == FnKind::Normal {
            let ds_ret = self.ty_holds_ds(&self.ctx.ret_type);
            self.ctx.reclaim_epilogue = !ds_ret
                && self
                    .current_fn_key
                    .as_deref()
                    .is_some_and(|k| self.reclaim_hints.functions.contains(k));
            // Le sommet d'entrée n'est lu que si la promotion au retour
            // (retour DS) ou l'épilogue de récupération en a besoin :
            // une fonction scalaire pure ne paie aucun appel par
            // invocation.
            if ds_ret || self.ctx.reclaim_epilogue {
                let entry_top = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_stack_used()\n", entry_top));
                self.ctx.reclaim_top = Some(entry_top.clone());
                // Promotion au retour : mémoriser aussi la profondeur des
                // marques quand la fonction retourne une valeur vivant
                // sur la Data Stack (श्रेणी, रूपम्, जाति…), sur le même sommet.
                if ds_ret {
                    let marks0 = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_mark_depth()\n", marks0));
                    self.ctx.fn_entry = Some((entry_top, marks0));
                }
            }
        }

        if !self.generate_block(body, &mut locals, &mut out)? {
            self.emit_return(None, &mut locals, &mut out)?;
        }

        let allocas: String = self.ctx.pending_allocas.concat();
        Ok(format!(
            "{} {{\nentry:\n{}{}}}\n\n",
            signature, allocas, out
        ))
    }

    /// Lie les paramètres `%arg.<i>` à des variables locales. Une रूपम् /
    /// जाति reçue par pointeur est COPIÉE dans un alloca local (par valeur).
    fn bind_params(
        &mut self,
        params: &[Param],
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<(), Diag> {
        for (i, p) in params.iter().enumerate() {
            let slot = self.alloca(&p.ty);
            self.store_value(&p.ty, &format!("%arg.{}", i), &slot, out)?;
            locals.insert(p.name.clone(), (slot, p.ty.clone()));
        }
        Ok(())
    }

    fn param_list(&self, params: &[Param]) -> Vec<String> {
        params
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{} %arg.{}", self.llvm_param_type(&p.ty), i))
            .collect()
    }

    /// Méthode d'une रूपम् désignée par son nom qualifié `struct_key`.
    fn generate_method(&mut self, struct_key: &str, f: &Function) -> Result<String, Diag> {
        // Clé des bornes prouvées (BCE) : même forme qu'au typage.
        self.current_fn_key = Some(format!("{struct_key}::{}", f.name));
        // Premier paramètre : pointeur sur l'instance de l'appelant (इदम् / idam),
        // NON copié (mutations visibles, comme `&mut self`).
        let self_ty = self.custom_ty(struct_key);
        let mut params = vec![format!("{}* %arg.idam", self_ty)];
        params.extend(self.param_list(&f.params));
        let signature = format!(
            "define {} @{}({})",
            self.llvm_type(&f.return_type),
            method_symbol(struct_key, &f.name),
            params.join(", ")
        );
        let self_type = Type::Custom(struct_key.to_string());
        self.emit_function(
            signature,
            FnKind::Normal,
            &f.return_type,
            &f.body,
            |cg, locals, out| {
                for name in IDAM_NAMES {
                    locals.insert(
                        name.to_string(),
                        ("%arg.idam".to_string(), self_type.clone()),
                    );
                }
                cg.bind_params(&f.params, locals, out)
            },
        )
    }

    fn generate_function(&mut self, f: &Function) -> Result<String, Diag> {
        self.current_namespace = f.namespace.clone();
        self.current_fn_key = Some(fn_key(f));
        let (signature, kind) = if f.name == "main" {
            (
                "define i32 @main(i32 %argc, i8** %argv)".to_string(),
                FnKind::Main,
            )
        } else if f.exported {
            // ABI C (P3) : symbole brut, booléens `zeroext i1` (SysV _Bool).
            let ret = if f.return_type == Type::Satyam {
                "zeroext i1".to_string()
            } else {
                self.llvm_type(&f.return_type)
            };
            let params: Vec<String> = self
                .param_list(&f.params)
                .into_iter()
                .zip(&f.params)
                .map(|(p, param)| {
                    if param.ty == Type::Satyam {
                        // Attribut APRÈS le type : `i1 zeroext %arg.0`.
                        p.replacen("i1 ", "i1 zeroext ", 1)
                    } else {
                        p
                    }
                })
                .collect();
            (
                format!(
                    "define {} @{}({})",
                    ret,
                    self.fn_symbol(&fn_key(f)),
                    params.join(", ")
                ),
                FnKind::Normal,
            )
        } else {
            (
                format!(
                    "define {} @{}({})",
                    self.llvm_type(&f.return_type),
                    function_symbol(&fn_key(f)),
                    self.param_list(&f.params).join(", ")
                ),
                FnKind::Normal,
            )
        };
        let exported = f.exported;
        self.emit_function(
            signature,
            kind,
            &f.return_type,
            &f.body,
            |cg, locals, out| {
                if kind == FnKind::Main {
                    return Ok(());
                }
                if exported {
                    // Fonction publiable en C (`export`, `--shared`) : elle
                    // peut être appelée depuis un thread de l'hôte qui n'a
                    // jamais vu le runtime. `agni_init` est idempotente par
                    // thread : elle y crée la pile de données et y lance les
                    // initialiseurs des globales — sans cela, un thread C
                    // étranger lisait des globales à zéro.
                    out.push_str("  call void @agni_init()\n");
                }
                cg.bind_params(&f.params, locals, out)
            },
        )
    }

    /// Épilogue unique de toutes les fonctions (main, fonctions, méthodes,
    /// tâches) : calcul de la valeur, jointure des tâches, promotion ou
    /// restauration des क्षेत्र, `ret`. `val = None` : `pratigaccha ;` ou
    /// retour par défaut en fin de corps.
    /// Après un appel utilisateur, vérifie le discriminant de retour longue
    /// distance (`return E from fn`, P3) : intercepte si la fonction courante
    /// est la cible, sinon déroule le cadre (avec `defer` et restauration).
    fn emit_longret_check(&mut self, locals: &Locals, out: &mut String) -> Result<(), Diag> {
        if self.longret_ids.is_empty() || self.ctx.kind == FnKind::Task {
            return Ok(());
        }
        let lr = self.new_reg();
        out.push_str(&format!("  {} = call i64 @agni_longret_active()\n", lr));
        let active = self.new_reg();
        out.push_str(&format!("  {} = icmp ne i64 {}, 0\n", active, lr));
        let handle_lbl = self.new_label("longret.handle");
        let cont_lbl = self.new_label("longret.cont");
        out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n{}:\n",
            active, handle_lbl, cont_lbl, handle_lbl
        ));
        let my_id = self
            .current_fn_key
            .as_deref()
            .and_then(|k| self.longret_ids.get(k).copied());
        let mut locals_copy = locals.clone();
        if let Some(id) = my_id {
            let is_me = self.new_reg();
            out.push_str(&format!("  {} = icmp eq i64 {}, {}\n", is_me, lr, id));
            let catch_lbl = self.new_label("longret.catch");
            let unwind_lbl = self.new_label("longret.unwind");
            out.push_str(&format!(
                "  br i1 {}, label %{}, label %{}\n{}:\n",
                is_me, catch_lbl, unwind_lbl, catch_lbl
            ));
            let ret_ty = self.ctx.ret_type.clone();
            if ret_ty == Type::Shunyam {
                out.push_str("  call void @agni_longret_take(i8* null, i64 0)\n");
                self.emit_return(None, &mut locals_copy, out)?;
            } else {
                let size = self.layout_size_and_align(&ret_ty)?.0;
                if size == 0 {
                    out.push_str("  call void @agni_longret_take(i8* null, i64 0)\n");
                    self.emit_return(None, &mut locals_copy, out)?;
                } else {
                    let slot = self.alloca(&ret_ty);
                    let bc = self.new_reg();
                    let ty_str = self.llvm_type(&ret_ty);
                    out.push_str(&format!("  {} = bitcast {}* {} to i8*\n", bc, ty_str, slot));
                    out.push_str(&format!(
                        "  call void @agni_longret_take(i8* {}, i64 {})\n",
                        bc, size
                    ));
                    let val = self.load_value(&ret_ty, &slot, out);
                    self.emit_return(Some((val, ret_ty)), &mut locals_copy, out)?;
                }
            }
            out.push_str(&format!("{}:\n", unwind_lbl));
        }
        self.emit_return(None, &mut locals_copy, out)?;
        out.push_str(&format!("{}:\n", cont_lbl));
        Ok(())
    }

    fn emit_return(
        &mut self,
        val: Option<(String, Type)>,
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<(), Diag> {
        let ret_type = self.ctx.ret_type.clone();
        let has_val = val.is_some();

        // 1. Valeur de retour (chargée AVANT toute restauration : elle peut
        //    vivre dans la zone de Data Stack libérée par le rollback).
        let (ret_llvm, ret_val): (String, Option<String>) = match self.ctx.kind {
            FnKind::Main => {
                let v = match val {
                    Some((v, Type::Int(IntKind::I64))) => {
                        let r = self.new_reg();
                        out.push_str(&format!("  {} = trunc i64 {} to i32\n", r, v));
                        r
                    }
                    _ => "0".to_string(),
                };
                ("i32".to_string(), Some(v))
            }
            FnKind::Task => {
                // Résultat de la tâche : copie tas de la valeur plate rendue
                // (types `pratijna<T>`), transportée en `i8*` ; le worker la
                // recopie dans le tampon de la tâche avant de libérer ses piles.
                let raw_size = self.layout_size_and_align(&ret_type)?.0;
                let size = raw_size.max(1);
                let buf = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @agni_env_alloc(i64 {})\n",
                    buf, size
                ));
                if raw_size > 0 {
                    let ptr = self.new_reg();
                    let ty_str = self.llvm_type(&ret_type);
                    out.push_str(&format!("  {} = bitcast i8* {} to {}*\n", ptr, buf, ty_str));
                    match val {
                        Some((v, _)) => self.store_value(&ret_type, &v, &ptr, out)?,
                        None => out.push_str(&format!(
                            "  store {} zeroinitializer, {}* {}, align {}\n",
                            ty_str,
                            ty_str,
                            ptr,
                            llvm_align(&ret_type)
                        )),
                    }
                }
                ("i8*".to_string(), Some(buf))
            }
            FnKind::Normal => match &ret_type {
                Type::Shunyam => ("void".to_string(), None),
                Type::Custom(_)
                | Type::FixedArray(_, _)
                | Type::Slice(_)
                | Type::BoundedArray(_, _) => {
                    let ty_str = self.llvm_type(&ret_type);
                    let v = match val {
                        Some((p, _)) => {
                            let r = self.new_reg();
                            out.push_str(&format!(
                                "  {} = load {}, {}* {}\n",
                                r, ty_str, ty_str, p
                            ));
                            r
                        }
                        None => "zeroinitializer".to_string(),
                    };
                    (ty_str, Some(v))
                }
                other => {
                    let v = val
                        .map(|(v, _)| v)
                        .unwrap_or_else(|| self.default_value(other).to_string());
                    (self.llvm_type(other), Some(v))
                }
            },
        };

        // 1bis. Corps `defer` de toutes les portées (P2 vague 4) : la valeur
        // de retour est déjà chargée ci-dessus ; ils tournent avant la
        // jointure des tâches et toute restauration de pile.
        self.emit_defers_from(locals, out, 0)?;

        // 2. Jointure des tâches lancées par ce corps (avant toute promotion
        //    ou libération de Data Stack qu'elles pourraient encore lire).
        if let Some(tm) = &self.ctx.task_mark {
            out.push_str(&format!("  call void @agni_task_join_from(i64 {})\n", tm));
        }

        // 3. Promotion au retour : si des क्षेत्र sont encore actifs ou si la
        //    valeur peut référencer une pile locale de variable, copier au
        //    niveau d'entrée (fast path pour श्रेणी scalaire, promotion
        //    récursive en 2 phases pour रूपम् / जाति / composites DS).
        let fast_scalar_shreni = match &ret_type {
            Type::Shreni(elem_ty) | Type::FrozenArray(elem_ty) | Type::GrowShrinkArray(elem_ty)
                if !self.ty_holds_ds(elem_ty) =>
            {
                let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
                Some(elem_size)
            }
            _ => None,
        };
        let needs_promote = self.ty_holds_ds(&ret_type);
        if self.ctx.kind == FnKind::Normal
            && has_val
            && needs_promote
            && let (Some((entry_top, marks0)), Some(v)) =
                (self.ctx.fn_entry.clone(), ret_val.as_ref())
        {
            if let Some(elem_size) = fast_scalar_shreni {
                let p = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_array_promote(i64* {}, i64 {}, i64 {}, i64 {})\n",
                    p, v, elem_size, entry_top, marks0
                ));
                self.emit_growable_restores(0, out);
                self.emit_frame_pop(out);
                out.push_str(&format!("  ret i64* {}\n", p));
                return Ok(());
            }

            let ret_slot = self.alloca(&ret_type);
            out.push_str(&format!(
                "  store {} {}, {}* {}, align {}\n",
                ret_llvm,
                v,
                ret_llvm,
                ret_slot,
                llvm_align(&ret_type)
            ));
            let stage_base = self.new_reg();
            out.push_str(&format!(
                "  {} = call i64 @agni_promote_begin(i64 {}, i64 {})\n",
                stage_base, entry_top, marks0
            ));
            let e_plus_7 = self.new_reg();
            out.push_str(&format!("  {} = add i64 {}, 7\n", e_plus_7, entry_top));
            let dest_top = self.new_reg();
            out.push_str(&format!("  {} = and i64 {}, -8\n", dest_top, e_plus_7));
            let delta = self.new_reg();
            out.push_str(&format!(
                "  {} = sub i64 {}, {}\n",
                delta, stage_base, dest_top
            ));

            let helper = self.ensure_promote_helper(&ret_type)?;
            out.push_str(&format!(
                "  call void {}({}* {}, i64 {}, i64 {})\n",
                helper, ret_llvm, ret_slot, entry_top, delta
            ));
            out.push_str(&format!(
                "  call void @agni_promote_finish(i64 {}, i64 {})\n",
                entry_top, stage_base
            ));
            self.emit_growable_restores(0, out);
            let final_v = self.new_reg();
            out.push_str(&format!(
                "  {} = load {}, {}* {}, align {}\n",
                final_v,
                ret_llvm,
                ret_llvm,
                ret_slot,
                llvm_align(&ret_type)
            ));
            self.emit_frame_pop(out);
            out.push_str(&format!("  ret {} {}\n", ret_llvm, final_v));
            return Ok(());
        }

        // 4. Rollback des क्षेत्र actifs puis retour
        self.emit_stack_restores(0, out);
        self.emit_growable_restores(0, out);
        self.emit_frame_pop(out);
        // Épilogue de récupération (PLAN_CORR_PILE_PAR_APPEL, D5) :
        // fonction propre non-DS seulement — jamais dans les chemins de
        // promotion ci-dessus, qui ont déjà ramené le résultat vivant
        // au sommet d'entrée. La valeur de retour est déjà chargée.
        if self.ctx.reclaim_epilogue
            && let Some(entry_top) = &self.ctx.reclaim_top
        {
            out.push_str(&format!(
                "  call void @agni_stack_reclaim(i64 {})\n",
                entry_top
            ));
        }
        match ret_val {
            Some(v) => out.push_str(&format!("  ret {} {}\n", ret_llvm, v)),
            None => out.push_str("  ret void\n"),
        }
        Ok(())
    }

    /// Indique si le type porte des allocations sur une Data Stack (en-têtes
    /// `श्रेणी`, champs composites ou payloads d'énumération rangés par pointeur).
    fn ty_holds_ds(&self, ty: &Type) -> bool {
        self.ty_holds_ds_rec(ty, &mut HashSet::new())
    }

    fn ty_holds_ds_rec(&self, ty: &Type, visiting: &mut HashSet<String>) -> bool {
        match ty {
            Type::Shreni(_)
            | Type::FrozenArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::Pratijna(_)
            | Type::GrowShrinkArray(_) => true,
            // Une tranche en elle-même n'exige rien : sa valeur se recopie
            // telle quelle, et le typeur refuse qu'elle vise un stockage
            // local. Seul un payload de जाति en demande la promotion.
            Type::FixedArray(e, k) | Type::BoundedArray(e, k) => {
                *k > 0 && self.ty_holds_ds_rec(e, visiting)
            }
            Type::Tuple(ts) => ts.iter().any(|t| self.ty_holds_ds_rec(t, visiting)),
            Type::Custom(name) => {
                if let Some(e) = self.enum_map.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = e.variants.iter().any(|v| {
                        v.payload_ty
                            .as_ref()
                            .is_some_and(|t| self.ty_holds_ds_rec(t, visiting))
                    });
                    visiting.remove(name);
                    return res;
                }
                if let Some(s) = self.struct_map.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = s
                        .fields
                        .iter()
                        .any(|(_, f)| self.ty_holds_ds_rec(f, visiting));
                    visiting.remove(name);
                    return res;
                }
                false
            }
            _ => false,
        }
    }

    /// Émet (si absent) le helper interne `@agni_promote.N(<ty>* %ptr, i64 %entry_top, i64 %delta)`
    /// chargé de copier récursivement vers la zone de transit tout en corrigeant
    /// chaque pointeur fils de `- %delta`.
    fn ensure_promote_helper(&mut self, ty: &Type) -> Result<String, Diag> {
        let key = crate::monomorph::type_key(ty);
        if let Some(name) = self.promote_helpers.get(&key) {
            return Ok(name.clone());
        }
        let fn_name = format!("@agni_promote.{}", self.promote_helpers.len());
        self.promote_helpers.insert(key, fn_name.clone());

        let ty_llvm = self.llvm_type(ty);
        // Motif save/restore : le FnCtx neuf n'est pas laissé en place si
        // l'émission du corps échoue (les erreurs de layout sont fatales
        // aujourd'hui, mais le motif reste correct si elles deviennent
        // récupérables).
        let saved_ctx = std::mem::replace(&mut self.ctx, FnCtx::new(FnKind::Normal, Type::Shunyam));
        let mut body = String::new();
        let emitted = (|| -> Result<(), Diag> {
            match ty {
                Type::Shreni(elem_ty)
                | Type::FrozenArray(elem_ty)
                | Type::GrowShrinkArray(elem_ty) => {
                    self.emit_promote_shreni_body(elem_ty, &mut body)?
                }
                Type::DynBoundedArray(elem_ty) => self.emit_promote_dyn_body(elem_ty, &mut body)?,
                Type::VarintArray(elem) => self.emit_promote_varint_body(elem, &mut body)?,
                Type::FixedArray(elem_ty, k) => {
                    self.emit_promote_fixed_body(&ty_llvm, elem_ty, *k, &mut body)?
                }
                Type::BoundedArray(elem_ty, k) => {
                    self.emit_promote_bounded_body(&ty_llvm, elem_ty, *k, &mut body)?
                }
                Type::Tuple(ts) => {
                    for (i, t) in ts.clone().iter().enumerate() {
                        self.emit_promote_member(&ty_llvm, "%arg.ptr", i, t, &mut body)?;
                    }
                    body.push_str("  ret void\n");
                }
                Type::Custom(name) => {
                    if let Some(s) = self.struct_map.get(name).cloned() {
                        for (i, (_, f_ty)) in s.fields.iter().enumerate() {
                            let llvm_idx = s.llvm_index.get(i).copied().unwrap_or(i);
                            self.emit_promote_member(
                                &ty_llvm, "%arg.ptr", llvm_idx, f_ty, &mut body,
                            )?;
                        }
                        body.push_str("  ret void\n");
                    } else if let Some(e) = self.enum_map.get(name).cloned() {
                        self.emit_promote_enum_body(name, &ty_llvm, &e, &mut body)?;
                    } else {
                        body.push_str("  ret void\n");
                    }
                }
                _ => body.push_str("  ret void\n"),
            }
            Ok(())
        })();

        let allocas: String = self.ctx.pending_allocas.concat();
        self.ctx = saved_ctx;
        emitted?;
        self.aux_functions.push_str(&format!(
            "define internal void {}({}* %arg.ptr, i64 %arg.entry_top, i64 %arg.delta) {{\nentry:\n{}{}}}\n\n",
            fn_name, ty_llvm, allocas, body
        ));
        Ok(fn_name)
    }

    fn emit_promote_member(
        &mut self,
        parent_llvm: &str,
        parent_ptr: &str,
        idx: usize,
        member_ty: &Type,
        body: &mut String,
    ) -> Result<(), Diag> {
        if !self.ty_holds_ds(member_ty) {
            return Ok(());
        }
        let m_llvm = self.llvm_type(member_ty);
        let m_helper = self.ensure_promote_helper(member_ty)?;
        let m_ptr = self.new_reg();
        body.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
            m_ptr, parent_llvm, parent_llvm, parent_ptr, idx
        ));
        body.push_str(&format!(
            "  call void {}({}* {}, i64 %arg.entry_top, i64 %arg.delta)\n",
            m_helper, m_llvm, m_ptr
        ));
        Ok(())
    }

    /// Promotion d'un `T[..]` : clone runtime préservant len+cap
    /// (`agni_promote_clone_dyn`), puis promotion récursive des éléments
    /// à décalage 16.
    /// Promotion d'un `T[varint]` : clone runtime (`AGNI_VARINT_HDR + len`,
    /// longueur LEB128 décodée), puis promotion récursive des éléments
    /// composites à décalage 16 (les éléments sont plats au sens référence,
    /// mais peuvent porter des poignées de tableau).
    fn emit_promote_varint_body(&mut self, elem_ty: &Type, body: &mut String) -> Result<(), Diag> {
        let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
        let arr = self.new_reg();
        body.push_str(&format!("  {} = load i64*, i64** %arg.ptr, align 8\n", arr));
        let cloned = self.new_reg();
        if elem_size == 1 {
            body.push_str(&format!(
                "  {} = call i64* @agni_promote_clone_varint(i64* {}, i64 %arg.entry_top)\n",
                cloned, arr
            ));
        } else {
            body.push_str(&format!(
                "  {} = call i64* @agni_promote_clone_varint_sized(i64* {}, i64 %arg.entry_top, i64 {})\n",
                cloned, arr, elem_size
            ));
        }
        // Garde `cloned != arr` comme les autres promotions : si la valeur
        // vivait déjà sous `entry_top` (paramètre retourné tel quel), elle
        // n'a pas été clonée et son adresse ne doit pas être décalée.
        let changed = self.new_reg();
        body.push_str(&format!(
            "  {} = icmp ne i64* {}, {}\n",
            changed, cloned, arr
        ));
        let lbl_clone = self.new_label("prom.varint");
        let lbl_done = self.new_label("prom.varintdone");
        body.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n{}:\n",
            changed, lbl_clone, lbl_done, lbl_clone
        ));
        if self.ty_holds_ds(elem_ty) {
            // Éléments composites : promotion récursive de chacun (données à
            // +16 octets, après l'en-tête LEB128 réservé).
            let elem_llvm = self.llvm_type(elem_ty);
            let elem_helper = self.ensure_promote_helper(elem_ty)?;
            let len = self.new_reg();
            body.push_str(&format!(
                "  {} = call i64 @agni_varint_len(i64* {})\n",
                len, cloned
            ));
            let data_i8 = self.new_reg();
            body.push_str(&format!("  {} = bitcast i64* {} to i8*\n", data_i8, cloned));
            let data_elem = self.new_reg();
            body.push_str(&format!(
                "  {} = getelementptr inbounds i8, i8* {}, i64 16\n",
                data_elem, data_i8
            ));
            let data_typed = self.new_reg();
            body.push_str(&format!(
                "  {} = bitcast i8* {} to {}*\n",
                data_typed, data_elem, elem_llvm
            ));
            self.emit_promote_index_loop(&len, &elem_llvm, &data_typed, &elem_helper, false, body);
        }
        let c_int = self.new_reg();
        body.push_str(&format!("  {} = ptrtoint i64* {} to i64\n", c_int, cloned));
        let f_int = self.new_reg();
        body.push_str(&format!("  {} = sub i64 {}, %arg.delta\n", f_int, c_int));
        let f_ptr = self.new_reg();
        body.push_str(&format!("  {} = inttoptr i64 {} to i64*\n", f_ptr, f_int));
        body.push_str(&format!(
            "  store i64* {}, i64** %arg.ptr, align 8\n",
            f_ptr
        ));
        body.push_str(&format!(
            "  br label %{}\n{}:\n  ret void\n",
            lbl_done, lbl_done
        ));
        Ok(())
    }

    fn emit_promote_dyn_body(&mut self, elem_ty: &Type, body: &mut String) -> Result<(), Diag> {
        let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
        let arr = self.new_reg();
        body.push_str(&format!("  {} = load i64*, i64** %arg.ptr, align 8\n", arr));
        let cloned = self.new_reg();
        body.push_str(&format!(
            "  {} = call i64* @agni_promote_clone_dyn(i64* {}, i64 {}, i64 %arg.entry_top)\n",
            cloned, arr, elem_size
        ));
        let changed = self.new_reg();
        body.push_str(&format!(
            "  {} = icmp ne i64* {}, {}\n",
            changed, cloned, arr
        ));
        let lbl_clone = self.new_label("prom.dyn");
        let lbl_done = self.new_label("prom.dyndone");
        body.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n{}:\n",
            changed, lbl_clone, lbl_done, lbl_clone
        ));
        if self.ty_holds_ds(elem_ty) {
            let elem_llvm = self.llvm_type(elem_ty);
            let elem_helper = self.ensure_promote_helper(elem_ty)?;
            let len = self.new_reg();
            body.push_str(&format!("  {} = load i64, i64* {}, align 8\n", len, cloned));
            let data_i64 = self.new_reg();
            body.push_str(&format!(
                "  {} = getelementptr inbounds i64, i64* {}, i64 2\n",
                data_i64, cloned
            ));
            let data_typed = self.new_reg();
            body.push_str(&format!(
                "  {} = bitcast i64* {} to {}*\n",
                data_typed, data_i64, elem_llvm
            ));
            self.emit_promote_index_loop(&len, &elem_llvm, &data_typed, &elem_helper, false, body);
        }
        let c_int = self.new_reg();
        body.push_str(&format!("  {} = ptrtoint i64* {} to i64\n", c_int, cloned));
        let f_int = self.new_reg();
        body.push_str(&format!("  {} = sub i64 {}, %arg.delta\n", f_int, c_int));
        let f_ptr = self.new_reg();
        body.push_str(&format!("  {} = inttoptr i64 {} to i64*\n", f_ptr, f_int));
        body.push_str(&format!(
            "  store i64* {}, i64** %arg.ptr, align 8\n",
            f_ptr
        ));
        body.push_str(&format!(
            "  br label %{}\n{}:\n  ret void\n",
            lbl_done, lbl_done
        ));
        Ok(())
    }

    fn emit_promote_shreni_body(&mut self, elem_ty: &Type, body: &mut String) -> Result<(), Diag> {
        let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
        let arr = self.new_reg();
        body.push_str(&format!("  {} = load i64*, i64** %arg.ptr, align 8\n", arr));
        let cloned = self.new_reg();
        body.push_str(&format!(
            "  {} = call i64* @agni_promote_clone_array(i64* {}, i64 {}, i64 %arg.entry_top)\n",
            cloned, arr, elem_size
        ));
        let changed = self.new_reg();
        body.push_str(&format!(
            "  {} = icmp ne i64* {}, {}\n",
            changed, cloned, arr
        ));
        let lbl_clone = self.new_label("prom.arr");
        let lbl_done = self.new_label("prom.done");
        body.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n{}:\n",
            changed, lbl_clone, lbl_done, lbl_clone
        ));
        if self.ty_holds_ds(elem_ty) {
            let elem_llvm = self.llvm_type(elem_ty);
            let elem_helper = self.ensure_promote_helper(elem_ty)?;
            let len = self.new_reg();
            body.push_str(&format!("  {} = load i64, i64* {}, align 8\n", len, cloned));
            let data_i64 = self.new_reg();
            body.push_str(&format!(
                "  {} = getelementptr inbounds i64, i64* {}, i64 1\n",
                data_i64, cloned
            ));
            let data_typed = self.new_reg();
            body.push_str(&format!(
                "  {} = bitcast i64* {} to {}*\n",
                data_typed, data_i64, elem_llvm
            ));
            self.emit_promote_index_loop(&len, &elem_llvm, &data_typed, &elem_helper, false, body);
        }
        let c_int = self.new_reg();
        body.push_str(&format!("  {} = ptrtoint i64* {} to i64\n", c_int, cloned));
        let f_int = self.new_reg();
        body.push_str(&format!("  {} = sub i64 {}, %arg.delta\n", f_int, c_int));
        let f_ptr = self.new_reg();
        body.push_str(&format!("  {} = inttoptr i64 {} to i64*\n", f_ptr, f_int));
        body.push_str(&format!(
            "  store i64* {}, i64** %arg.ptr, align 8\n",
            f_ptr
        ));
        body.push_str(&format!(
            "  br label %{}\n{}:\n  ret void\n",
            lbl_done, lbl_done
        ));
        Ok(())
    }

    fn emit_promote_fixed_body(
        &mut self,
        arr_llvm: &str,
        elem_ty: &Type,
        k: u64,
        body: &mut String,
    ) -> Result<(), Diag> {
        if k > 0 && self.ty_holds_ds(elem_ty) {
            let elem_llvm = self.llvm_type(elem_ty);
            let elem_helper = self.ensure_promote_helper(elem_ty)?;
            let count = k.to_string();
            self.emit_promote_index_loop(&count, &elem_llvm, arr_llvm, &elem_helper, true, body);
        }
        body.push_str("  ret void\n");
        Ok(())
    }

    /// Promotion d'un tableau borné : la promotion est en place sur les
    /// éléments (l'agrégat est copié au niveau d'entrée par l'appelant,
    /// comme les tableaux fixes) ; les éléments sont à décalage +8.
    fn emit_promote_bounded_body(
        &mut self,
        arr_llvm: &str,
        elem_ty: &Type,
        k: u64,
        body: &mut String,
    ) -> Result<(), Diag> {
        if k > 0 && self.ty_holds_ds(elem_ty) {
            let elem_llvm = self.llvm_type(elem_ty);
            let elem_helper = self.ensure_promote_helper(elem_ty)?;
            let data = self.new_reg();
            body.push_str(&format!(
                "  {} = getelementptr inbounds {}, {}* %arg.ptr, i32 0, i32 1\n",
                data, arr_llvm, arr_llvm
            ));
            // Longueur EFFECTIVE en champ 0, pas la capacité statique k :
            // les cases au-delà de len ne sont pas initialisées.
            let len_ptr = self.new_reg();
            body.push_str(&format!(
                "  {} = getelementptr inbounds {}, {}* %arg.ptr, i32 0, i32 0\n",
                len_ptr, arr_llvm, arr_llvm
            ));
            let len = self.new_reg();
            body.push_str(&format!(
                "  {} = load i64, i64* {}, align 8\n",
                len, len_ptr
            ));
            self.emit_promote_index_loop(&len, &elem_llvm, &data, &elem_helper, false, body);
        }
        body.push_str("  ret void\n");
        Ok(())
    }

    fn emit_promote_index_loop(
        &mut self,
        count: &str,
        elem_llvm: &str,
        base_or_ty: &str,
        elem_helper: &str,
        is_fixed_array: bool,
        body: &mut String,
    ) {
        let idx_slot = self.alloca(&Type::Int(IntKind::I64));
        body.push_str(&format!("  store i64 0, i64* {}, align 8\n", idx_slot));
        let lbl_cond = self.new_label("prom.cond");
        let lbl_body = self.new_label("prom.body");
        let lbl_end = self.new_label("prom.end");
        body.push_str(&format!("  br label %{}\n{}:\n", lbl_cond, lbl_cond));
        let idx = self.new_reg();
        body.push_str(&format!(
            "  {} = load i64, i64* {}, align 8\n",
            idx, idx_slot
        ));
        let cmp = self.new_reg();
        body.push_str(&format!("  {} = icmp slt i64 {}, {}\n", cmp, idx, count));
        body.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n{}:\n",
            cmp, lbl_body, lbl_end, lbl_body
        ));
        let elem_ptr = self.new_reg();
        if is_fixed_array {
            body.push_str(&format!(
                "  {} = getelementptr inbounds {}, {}* %arg.ptr, i32 0, i64 {}\n",
                elem_ptr, base_or_ty, base_or_ty, idx
            ));
        } else {
            body.push_str(&format!(
                "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
                elem_ptr, elem_llvm, elem_llvm, base_or_ty, idx
            ));
        }
        body.push_str(&format!(
            "  call void {}({}* {}, i64 %arg.entry_top, i64 %arg.delta)\n",
            elem_helper, elem_llvm, elem_ptr
        ));
        let next_idx = self.new_reg();
        body.push_str(&format!("  {} = add i64 {}, 1\n", next_idx, idx));
        body.push_str(&format!(
            "  store i64 {}, i64* {}, align 8\n",
            next_idx, idx_slot
        ));
        body.push_str(&format!("  br label %{}\n{}:\n", lbl_cond, lbl_end));
    }

    fn emit_promote_enum_body(
        &mut self,
        enum_name: &str,
        ty_llvm: &str,
        e: &EnumDef,
        body: &mut String,
    ) -> Result<(), Diag> {
        let tag_ptr = self.new_reg();
        body.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* %arg.ptr, i32 0, i32 0\n",
            tag_ptr, ty_llvm, ty_llvm
        ));
        let tag = self.new_reg();
        body.push_str(&format!(
            "  {} = load i64, i64* {}, align 8\n",
            tag, tag_ptr
        ));
        let lbl_done = self.new_label("prom.edone");
        let mut arms: Vec<(usize, Type, String)> = Vec::new();
        for (v_idx, v) in e.variants.iter().enumerate() {
            if let Some(p_ty) = &v.payload_ty
                && self.ty_holds_ds(p_ty)
            {
                arms.push((v_idx, p_ty.clone(), self.new_label("prom.earm")));
            }
        }
        if arms.is_empty() {
            body.push_str(&format!("  br label %{}\n", lbl_done));
        } else {
            let cases: Vec<String> = arms
                .iter()
                .map(|(v_idx, _, lbl)| format!("i64 {}, label %{}", v_idx, lbl))
                .collect();
            body.push_str(&format!(
                "  switch i64 {}, label %{} [ {} ]\n",
                tag,
                lbl_done,
                cases.join(" ")
            ));
        }
        for (_, p_ty, arm_lbl) in arms {
            body.push_str(&format!("{}:\n", arm_lbl));
            let p_ptr = self.emit_enum_payload_ptr(enum_name, ty_llvm, "%arg.ptr", &p_ty, body)?;
            let p_llvm = self.llvm_type(&p_ty);
            let p_helper = self.ensure_promote_helper(&p_ty)?;
            body.push_str(&format!(
                "  call void {}({}* {}, i64 %arg.entry_top, i64 %arg.delta)\n",
                p_helper, p_llvm, p_ptr
            ));
            body.push_str(&format!("  br label %{}\n", lbl_done));
        }
        body.push_str(&format!("{}:\n  ret void\n", lbl_done));
        Ok(())
    }

    // =====================================================================
    // Instructions
    // =====================================================================

    fn generate_statement(
        &mut self,
        stmt: &Statement,
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<bool, Diag> {
        // Une erreur interne désigne l'instruction qui la provoque.
        let _span = crate::diag::enter(stmt.span);
        self.emit_line_marker(stmt.span, out);
        match stmt.kind() {
            StatementKind::VarDecl {
                name,
                ty,
                init,
                mutable: _,
            } => {
                // Variable croissante annotée (étape 8) : pile propre dédiée.
                if let Some(declared) = ty.as_ref()
                    && let Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty) = &declared
                {
                    let elem_ty = (**elem_ty).clone();
                    let (stack_id, saved_slot) = self.declare_growable_slot(out);
                    let arr = if let ExprKind::ArrayLit(elements) = init.kind() {
                        self.generate_growable_literal(
                            elements,
                            Some(elem_ty.clone()),
                            stack_id,
                            &saved_slot,
                            locals,
                            out,
                        )?
                        .0
                    } else {
                        let (src, _) =
                            self.generate_expr_for_target(init, declared, locals, out)?;
                        self.growable_copy_to_own(&src, &elem_ty, stack_id, &saved_slot, out)?
                    };
                    let slot = self.alloca(declared);
                    out.push_str(&format!("  store i64* {}, i64** {}, align 8\n", arr, slot));
                    self.ctx.growables.push((stack_id, saved_slot.clone()));
                    self.ctx
                        .growable_slots
                        .insert(slot.clone(), (stack_id, saved_slot));
                    locals.insert(name.clone(), (slot, declared.clone()));
                    return Ok(false);
                }
                let (val, init_ty) = match ty {
                    Some(declared) => {
                        let declared = declared.clone();
                        self.generate_expr_for_target(init, &declared, locals, out)?
                    }
                    None => self.generate_expr(init, locals, out)?,
                };
                let var_ty = ty.clone().unwrap_or_else(|| init_ty.clone());
                if var_ty == Type::Shunyam {
                    return Err(format!(
                        "La variable '{}' ne peut pas recevoir une valeur 'शून्यम्' (shunyam / vide)",
                        name
                    ));
                }
                let val = self.coerce(val, init, &init_ty, &var_ty, out)?;
                // Variable croissante inférée (étape 8) : copie sur pile propre.
                if let Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty) = &var_ty {
                    let elem_ty = (**elem_ty).clone();
                    let (stack_id, saved_slot) = self.declare_growable_slot(out);
                    let arr =
                        self.growable_copy_to_own(&val, &elem_ty, stack_id, &saved_slot, out)?;
                    let slot = self.alloca(&var_ty);
                    out.push_str(&format!("  store i64* {}, i64** {}, align 8\n", arr, slot));
                    self.ctx.growables.push((stack_id, saved_slot.clone()));
                    self.ctx
                        .growable_slots
                        .insert(slot.clone(), (stack_id, saved_slot));
                    locals.insert(name.clone(), (slot, var_ty));
                    return Ok(false);
                }
                let slot = self.alloca(&var_ty);
                self.store_value(&var_ty, &val, &slot, out)?;
                // Instance racine déclarée par un littéral : ses piles
                // propres passent du temporaire au slot de la variable.
                if matches!(init.kind(), ExprKind::StructInit { .. }) {
                    self.transfer_root_instance(&val, &slot);
                }
                locals.insert(name.clone(), (slot, var_ty));
                Ok(false)
            }
            StatementKind::TupleDecl {
                names,
                init,
                mutable: _,
            } => {
                let (val, init_ty) = self.generate_expr(init, locals, out)?;
                let Type::Tuple(elem_tys) = &init_ty else {
                    return Err(
                        "La déconstruction attend un appel à retours multiples, mais l'expression n'en produit pas"
                            .to_string(),
                    );
                };
                if names.len() != elem_tys.len() {
                    return Err(format!(
                        "Nombre de noms incorrect dans la déconstruction : attendu {}, trouvé {}",
                        elem_tys.len(),
                        names.len()
                    ));
                }
                let agg_ty = self.llvm_type(&init_ty);
                for (i, (name, ty)) in names.iter().zip(elem_tys).enumerate() {
                    let Some(name) = name else {
                        continue;
                    };
                    let extracted = self.new_reg();
                    out.push_str(&format!(
                        "  {} = extractvalue {} {}, {}\n",
                        extracted, agg_ty, val, i
                    ));
                    let slot = self.alloca(ty);
                    let ty_str = self.llvm_type(ty);
                    if matches!(ty, Type::Custom(_)) {
                        out.push_str(&format!(
                            "  store {} {}, {}* {}\n",
                            ty_str, extracted, ty_str, slot
                        ));
                    } else {
                        out.push_str(&format!(
                            "  store {} {}, {}* {}, align {}\n",
                            ty_str,
                            extracted,
                            ty_str,
                            slot,
                            llvm_align(ty)
                        ));
                    }
                    locals.insert(name.clone(), (slot, ty.clone()));
                }
                Ok(false)
            }
            StatementKind::Assign { name, expr } => {
                let (slot, var_ty) = match locals.get(name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                // Réaffectation d'une variable croissante : retour au sommet
                // sauvegardé puis réécriture sur sa pile propre (vider si []).
                if let Some((stack_id, saved_slot)) = self.ctx.growable_slots.get(&slot).cloned()
                    && let Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty) = &var_ty
                {
                    let elem_ty = (**elem_ty).clone();
                    let arr = if let ExprKind::ArrayLit(elements) = expr.kind() {
                        self.generate_growable_literal(
                            elements,
                            Some(elem_ty.clone()),
                            stack_id,
                            &saved_slot,
                            locals,
                            out,
                        )?
                        .0
                    } else {
                        let (src, _) = self.generate_expr_for_target(expr, &var_ty, locals, out)?;
                        self.growable_copy_to_own(&src, &elem_ty, stack_id, &saved_slot, out)?
                    };
                    out.push_str(&format!("  store i64* {}, i64** {}, align 8\n", arr, slot));
                    return Ok(false);
                }
                // Référence relative : `r = v` écrit dans le pool au travers.
                if let Type::RelRef {
                    pointee, is_const, ..
                } = &var_ty
                {
                    if *is_const {
                        return Err(format!(
                            "Écriture au travers de la référence relative constante '{}' interdite",
                            name
                        ));
                    }
                    let pointee_ty = (**pointee).clone();
                    let (val, _) = self.generate_expr_for_target(expr, &pointee_ty, locals, out)?;
                    let var_expr =
                        Expr::new(ExprKind::Variable(name.clone()), expr.span);
                    let (ref_ptr, _) = self.generate_expr(&var_expr, locals, out)?;
                    self.store_value(&pointee_ty, &val, &ref_ptr, out)?;
                    return Ok(false);
                }
                // Étape 9 : `r = v` sur une référence écrit AU TRAVERS.
                if let Type::Ref {
                    pointee, is_const, ..
                } = &var_ty
                {
                    if *is_const {
                        return Err(format!(
                            "Écriture au travers de la référence constante '{}' interdite",
                            name
                        ));
                    }
                    let pointee_ty = (**pointee).clone();
                    let (val, _) = self.generate_expr_for_target(expr, &pointee_ty, locals, out)?;
                    let ref_ptr = self.load_value(&var_ty, &slot, out);
                    self.store_value(&pointee_ty, &val, &ref_ptr, out)?;
                    return Ok(false);
                }
                let (val, _) = self.generate_expr_for_target(expr, &var_ty, locals, out)?;
                self.store_value(&var_ty, &val, &slot, out)?;
                if matches!(expr.kind(), ExprKind::StructInit { .. }) {
                    // Réaffectation par un littéral racine : les piles
                    // propres sont celles du nouveau littéral, pas de
                    // l'ancienne valeur.
                    self.transfer_root_instance(&val, &slot);
                } else {
                    // Copie superficielle depuis une autre valeur : les
                    // en-têtes du slot pointent désormais vers le stockage
                    // de la source ; ses piles propres ne décrivent plus
                    // rien (régression 1.4.2 de la revue du 12/12).
                    self.forget_root_instance_slot(&slot);
                }
                Ok(false)
            }
            StatementKind::RefAssign { place, expr } => {
                // `r .= &x` (étape 9) : réaffectation de la référence elle-même.
                match place.kind() {
                    ExprKind::FieldAccess { object, field } => {
                        let (obj_ptr, struct_name) =
                            self.generate_struct_ptr(object, locals, out)?;
                        let (f_ptr, f_ty) = self.field_ptr(&obj_ptr, &struct_name, field, out)?;
                        if !matches!(f_ty, Type::Ref { .. } | Type::RelRef { .. }) {
                            return Err(format!(
                                "`.=` (réaffectation de référence) exige un champ de type référence, '{field}' est de type '{f_ty}'"
                            ));
                        }
                        let (val, _) = self.generate_expr_for_target(expr, &f_ty, locals, out)?;
                        self.store_value(&f_ty, &val, &f_ptr, out)?;
                        if self.ctx.root_instance_stacks.contains_key(&obj_ptr) {
                            self.forget_root_instance_field(&obj_ptr, field);
                        } else {
                            self.forget_root_instance_field_anywhere(field);
                        }
                        return Ok(false);
                    }
                    ExprKind::IndexAccess { array, index } => {
                        let (arr_val, arr_ty) = self.generate_expr(array, locals, out)?;
                        let (arr_val, arr_ty) = self.deref_if_ref(arr_val, &arr_ty, out);
                        let (elem_ty, fixed_container) = match &arr_ty {
                            Type::Shreni(e)
                            | Type::FrozenArray(e)
                            | Type::GrowShrinkArray(e) => ((**e).clone(), None),
                            Type::FixedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                            Type::BoundedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                            Type::DynBoundedArray(e) => {
                                ((**e).clone(), Some(arr_ty.clone()))
                            }
                            Type::VarintArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                            Type::Slice(e) => ((**e).clone(), Some(arr_ty.clone())),
                            other => {
                                return Err(format!(
                                    "L'indexation attend une श्रेणी (tableau), trouvé {}",
                                    other
                                ));
                            }
                        };
                        if !matches!(elem_ty, Type::Ref { .. } | Type::RelRef { .. }) {
                            return Err(format!(
                                "`.=` (réaffectation de référence) exige un élément de type référence, trouvé '{}'",
                                elem_ty
                            ));
                        }
                        let (idx_val, idx_ty) = self.generate_expr(index, locals, out)?;
                        let idx_val = self
                            .emit_convert(&idx_val, &idx_ty, &Type::Int(IntKind::I64), out)?;
                        let (val, _) =
                            self.generate_expr_for_target(expr, &elem_ty, locals, out)?;
                        // Motif save/restore : un `?` dans le match (erreur
                        // de layout) ne doit pas laisser la suppression BCE
                        // armée (cf. `relref_to_ptr`).
                        let saved_suppress = self.suppress_bounds;
                        self.suppress_bounds = self.bound_proven(index.span);
                        let ptr = match &fixed_container {
                            Some(ct) => match ct {
                                Type::Slice(elem_ty) => {
                                    let (base, len) =
                                        self.slice_field_ptrs(&arr_val, elem_ty, out);
                                    self.emit_bounds_check(&idx_val, &len, out);
                                    self.emit_elem_gep(&base, &idx_val, elem_ty, out)
                                }
                                Type::BoundedArray(elem_ty, _) => {
                                    self.bounded_elem_ptr(&arr_val, ct, elem_ty, &idx_val, out)
                                }
                                Type::DynBoundedArray(elem_ty) => {
                                    self.dyn_elem_ptr(&arr_val, &idx_val, elem_ty, out)
                                }
                                Type::VarintArray(_) => {
                                    self.varint_elem_ptr(&arr_val, &idx_val, &elem_ty, out)?
                                }
                                _ => self.emit_fixed_gep(&arr_val, ct, &idx_val, true, out),
                            },
                            None => {
                                self.emit_array_element_ptr(&arr_val, &idx_val, &elem_ty, out)
                            }
                        };
                        self.suppress_bounds = saved_suppress;
                        self.store_value(&elem_ty, &val, &ptr, out)?;
                        return Ok(false);
                    }
                    _ => {}
                }
                let name = match place.kind() {
                    ExprKind::Variable(name) => name.clone(),
                    _ => {
                        return Err(
                            "Cible de réaffectation de référence invalide".to_string()
                        )
                    }
                };
                let (slot, var_ty) = match locals.get(&name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(&name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                if !matches!(var_ty, Type::Ref { .. } | Type::RelRef { .. }) {
                    return Err(format!(
                        "`.=` (réaffectation de référence) exige une variable référence, '{}' est de type '{}'",
                        name, var_ty
                    ));
                }
                let (val, _) = self.generate_expr_for_target(expr, &var_ty, locals, out)?;
                self.store_value(&var_ty, &val, &slot, out)?;
                Ok(false)
            }
            StatementKind::FieldAssign {
                object,
                field,
                expr,
            } => {
                let (obj_ptr, struct_name) = self.generate_struct_ptr(object, locals, out)?;
                let (f_ptr, f_ty) = self.field_ptr(&obj_ptr, &struct_name, field, out)?;
                // Champ de type référence : `b.r = v` écrit AU TRAVERS (dans
                // le stockage désigné par la référence).
                let (dst, dst_ty) = match &f_ty {
                    Type::RelRef {
                        pointee, pool, ..
                    } => {
                        if matches!(expr.kind(), ExprKind::RefOf(_)) {
                            // Réaffectation du champ : l'offset est stocké dans le champ.
                            (f_ptr.clone(), f_ty.clone())
                        } else {
                            let off = self.load_value(&f_ty, &f_ptr, out);
                            // Base : le pool désigné, jamais l'hôte (écrire au
                            // travers d'un champ de pool visait sinon le champ
                            // voisin de la structure).
                            let (base, pool_info) = if pool.is_empty() {
                                (obj_ptr.clone(), None)
                            } else {
                                let (base, pool_ty, pool_val) = self.relref_pool(pool, locals, out)?;
                                (base, Some((pool_ty, pool_val)))
                            };
                            let (ptr, _) =
                                self.relref_to_ptr(&f_ty, &off, &base, pool_info.as_ref().map(|(t, v)| (t, v.as_str())), out)?;
                            (ptr, (**pointee).clone())
                        }
                    }
                    Type::Ref { pointee, .. } => {
                        let r = self.load_value(&f_ty, &f_ptr, out);
                        (r, (**pointee).clone())
                    }
                    _ => (f_ptr.clone(), f_ty.clone()),
                };
                let (val, _) = self.generate_expr_for_target(expr, &dst_ty, locals, out)?;
                self.store_value(&dst_ty, &val, &dst, out)?;
                // Le champ vient d'être réaffecté depuis un autre stockage :
                // sa pile racine éventuelle n'est plus la sienne.
                if dst == f_ptr {
                    if self.ctx.root_instance_stacks.contains_key(&obj_ptr) {
                        self.forget_root_instance_field(&obj_ptr, field);
                    } else {
                        self.forget_root_instance_field_anywhere(field);
                    }
                }
                Ok(false)
            }
            StatementKind::Defer { body } => {
                // Enregistrement seul (P2 vague 4) : le corps sera émis aux
                // points de sortie de la portée (voir generate_block).
                if self.ctx.defer_scopes.is_empty() {
                    self.ctx.defer_scopes.push(Vec::new());
                }
                self.ctx
                    .defer_scopes
                    .last_mut()
                    .expect("portée defer")
                    .push(body.clone());
                Ok(false)
            }
            StatementKind::ConstFor { .. } => Err(
                "Erreur interne : const prati non expansé (la monomorphisation aurait dû le dérouler)"
                    .to_string(),
            ),
            StatementKind::Guard { cond, else_body } => {
                // Condition vraie : on saute le bloc else ; fausse : on l'exécute
                // (il sort toujours, vérifié par le typeur).
                let (cond_val, cond_ty) = self.generate_expr(cond, locals, out)?;
                let cond_bool = self.emit_condition(cond_val, &cond_ty, out)?;
                let else_lbl = self.new_label("guard.else");
                let end_lbl = self.new_label("guard.end");
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cond_bool, end_lbl, else_lbl
                ));
                out.push_str(&format!("{}:\n", else_lbl));
                let else_term = self.generate_block(else_body, locals, out)?;
                if !else_term {
                    out.push_str(&format!("  br label %{}\n", end_lbl));
                }
                out.push_str(&format!("{}:\n", end_lbl));
                Ok(false)
            }
            StatementKind::While { cond, body } => {
                let cond_lbl = self.new_label("while.cond");
                let body_lbl = self.new_label("while.body");
                let end_lbl = self.new_label("while.end");

                // Récupération par itération (PLAN_CORR_PILE_PAR_APPEL) :
                // marque prise avant la première condition pour couvrir
                // aussi ses allocations ; le registre est versé dans
                // `LoopLabels` au push, à l'entrée du corps.
                let reclaim_mark = if self.loop_reclaimable(stmt.span) {
                    let mark = self.new_reg();
                    out.push_str(&format!("  {} = call i64 @agni_stack_used()\n", mark));
                    Some(mark)
                } else {
                    None
                };

                out.push_str(&format!("  br label %{}\n", cond_lbl));
                out.push_str(&format!("{}:\n", cond_lbl));
                let (cond_val, cond_ty) = self.generate_expr(cond, locals, out)?;
                let cond_bool = self.emit_condition(cond_val, &cond_ty, out)?;
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cond_bool, body_lbl, end_lbl
                ));

                out.push_str(&format!("{}:\n", body_lbl));
                // Labels de cette boucle pour 'त्यज' / 'पुनः' (entry_scope_depth
                // capture les क्षेत्र déjà ouverts, à ne PAS restaurer au saut).
                let growable0 = self.ctx.growables.len();
                self.ctx.loop_stack.push(LoopLabels {
                    cond_label: cond_lbl.clone(),
                    end_label: end_lbl.clone(),
                    entry_scope_depth: self.ctx.scope_stack.len(),
                    growable_depth: growable0,
                    defer_depth: self.ctx.defer_scopes.len(),
                    reclaim_mark: reclaim_mark.clone(),
                });
                let body_term = self.generate_block(body, locals, out);
                self.ctx.loop_stack.pop();
                let body_term = body_term?;
                if !body_term {
                    self.emit_growable_restores(growable0, out);
                    if let Some(mark) = &reclaim_mark {
                        out.push_str(&format!(
                            "  call void @agni_stack_reclaim(i64 {})\n",
                            mark
                        ));
                    }
                    out.push_str(&format!("  br label %{}\n", cond_lbl));
                }
                // Pas de libération d'identifiants ici : une tranche, une
                // référence ou un champ rangé dans une variable extérieure
                // depuis le corps peut encore viser ces piles. Leurs entrées
                // restent dans `growables` jusqu'au retour de fonction
                // (restaurations de sortie), seuls les sommets sont ramenés
                // à chaque itération ci-dessus.

                out.push_str(&format!("{}:\n", end_lbl));
                if let Some(mark) = &reclaim_mark {
                    // Sortie (condition fausse ou `त्यज`) : une seule
                    // récupération ici couvre tous les chemins.
                    out.push_str(&format!(
                        "  call void @agni_stack_reclaim(i64 {})\n",
                        mark
                    ));
                }
                Ok(false)
            }
            StatementKind::For { var, iter, body } => {
                self.generate_for(var, iter, body, stmt.span, locals, out)
            }
            StatementKind::Assert { cond, line, col } => {
                let (val, ty) = self.generate_expr(cond, locals, out)?;
                let cond_bool = self.emit_condition(val, &ty, out)?;
                let panic_lbl = self.new_label("assert.panic");
                let cont_lbl = self.new_label("assert.cont");
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cond_bool, cont_lbl, panic_lbl
                ));
                out.push_str(&format!("{}:\n", panic_lbl));
                let msg = format!("échec de l'assertion (निश्चयम् / assert) à {}:{}", line, col);
                self.emit_panic(&msg, out);
                out.push_str(&format!("{}:\n", cont_lbl));
                Ok(false)
            }
            StatementKind::Break | StatementKind::Continue => {
                let is_break = matches!(stmt.kind(), StatementKind::Break);
                let loop_info = self.ctx.loop_stack.last().cloned().ok_or_else(|| {
                    format!(
                        "Erreur interne : '{}' rencontré en dehors de toute boucle 'यावत्' (while)",
                        if is_break {
                            "त्यज (tyaj / break)"
                        } else {
                            "पुनः (punah / continue)"
                        }
                    )
                })?;
                // Corps `defer` des portées internes à la boucle d'abord
                // (P2 vague 4), puis rollback des क्षेत्र ouverts dans le
                // corps (du plus profond au plus externe) avant de sauter.
                self.emit_defers_from(locals, out, loop_info.defer_depth)?;
                self.emit_stack_restores(loop_info.entry_scope_depth, out);
                self.emit_growable_restores(loop_info.growable_depth, out);
                // `पुनः` rend la pile à la marque de boucle avant de
                // repartir ; `त्यज` n'y touche pas : le bloc de sortie
                // récupère une fois pour tous les chemins.
                if !is_break && let Some(mark) = &loop_info.reclaim_mark {
                    out.push_str(&format!(
                        "  call void @agni_stack_reclaim(i64 {})\n",
                        mark
                    ));
                }
                let target = if is_break {
                    loop_info.end_label
                } else {
                    loop_info.cond_label
                };
                out.push_str(&format!("  br label %{}\n", target));
                Ok(true)
            }
            StatementKind::Return(expr_opt) => {
                let ret_type = self.ctx.ret_type.clone();
                if let Type::Tuple(elem_tys) = &ret_type {
                    let Some(e) = expr_opt else {
                        return Err(format!(
                            "La fonction rend {} valeurs ; 'प्रतिगच्छ' doit en fournir {}",
                            elem_tys.len(),
                            elem_tys.len()
                        ));
                    };
                    let ExprKind::TupleLit(items) = e.kind() else {
                        return Err(format!(
                            "La fonction rend {} valeurs : 'प्रतिगच्छ' doit les séparer par des virgules",
                            elem_tys.len()
                        ));
                    };
                    if items.len() != elem_tys.len() {
                        return Err(format!(
                            "Nombre de valeurs de retour incorrect : attendu {}, trouvé {}",
                            elem_tys.len(),
                            items.len()
                        ));
                    }
                    let agg_ty = self.llvm_type(&ret_type);
                    let mut agg = "undef".to_string();
                    for (i, (item, ty)) in items.iter().zip(elem_tys).enumerate() {
                        let (val, val_ty) = self.generate_expr(item, locals, out)?;
                        let val = self.coerce(val, item, &val_ty, ty, out)?;
                        // Une रूपम् / जाति est représentée par un pointeur ;
                        // l'agrégat, lui, embarque la valeur elle-même.
                        let val = match ty {
                            Type::Custom(_) => {
                                let ty_str = self.llvm_type(ty);
                                let loaded = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = load {}, {}* {}\n",
                                    loaded, ty_str, ty_str, val
                                ));
                                loaded
                            }
                            _ => val,
                        };
                        let next = self.new_reg();
                        out.push_str(&format!(
                            "  {} = insertvalue {} {}, {} {}, {}\n",
                            next,
                            agg_ty,
                            agg,
                            self.llvm_type(ty),
                            val,
                            i
                        ));
                        agg = next;
                    }
                    self.emit_return(Some((agg, ret_type)), locals, out)?;
                    return Ok(true);
                }
                let val = match expr_opt {
                    Some(e) => {
                        let (val, _) = self.generate_expr_for_target(e, &ret_type, locals, out)?;
                        Some((val, ret_type.clone()))
                    }
                    None => None,
                };
                self.emit_return(val, locals, out)?;
                Ok(true)
            }
            StatementKind::ReturnFrom { expr, target } => {
                let tkey = explicit_global(target).to_string();
                if self.current_fn_key.as_deref() == Some(tkey.as_str()) {
                    let ret_type = self.ctx.ret_type.clone();
                    let val = match expr {
                        Some(e) => Some(self.generate_expr_for_target(e, &ret_type, locals, out)?),
                        None => None,
                    };
                    self.emit_return(val, locals, out)?;
                    return Ok(true);
                }
                let target_id = *self.longret_ids.get(&tkey).ok_or_else(|| {
                    format!("Erreur interne : cible de retour longue distance '{}' inconnue", target)
                })?;
                let target_ret_ty = self
                    .fn_sigs
                    .get(&tkey)
                    .map(|s| s.return_type.clone())
                    .ok_or_else(|| format!("Fonction cible '{}' inconnue", target))?;
                if let Some(e) = expr {
                    let (val, _) = self.generate_expr_for_target(e, &target_ret_ty, locals, out)?;
                    let size = self.layout_size_and_align(&target_ret_ty)?.0;
                    if size == 0 {
                        out.push_str(&format!(
                            "  call void @agni_longret_set(i64 {}, i8* null, i64 0)\n",
                            target_id
                        ));
                    } else {
                        let slot = self.alloca(&target_ret_ty);
                        self.store_value(&target_ret_ty, &val, &slot, out)?;
                        let bc = self.new_reg();
                        let ty_str = self.llvm_type(&target_ret_ty);
                        out.push_str(&format!(
                            "  {} = bitcast {}* {} to i8*\n",
                            bc, ty_str, slot
                        ));
                        out.push_str(&format!(
                            "  call void @agni_longret_set(i64 {}, i8* {}, i64 {})\n",
                            target_id, bc, size
                        ));
                    }
                } else {
                    out.push_str(&format!(
                        "  call void @agni_longret_set(i64 {}, i8* null, i64 0)\n",
                        target_id
                    ));
                }
                self.emit_return(None, locals, out)?;
                Ok(true)
            }
            StatementKind::Scope(stmts) => {
                let mark_reg = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_stack_save()\n", mark_reg));
                self.ctx.scope_stack.push(mark_reg.clone());

                let growable0 = self.ctx.growables.len();
                let mut scope_locals = locals.clone();
                let terminated = self.generate_block(stmts, &mut scope_locals, out);
                self.ctx.scope_stack.pop();
                let terminated = terminated?;
                if !terminated {
                    out.push_str(&format!(
                        "  call void @agni_stack_restore(i64 {})\n",
                        mark_reg
                    ));
                    // Piles propres des variables déclarées dans le क्षेत्र,
                    // après jointure des tâches (le rollback commun joint).
                    self.emit_growable_restores(growable0, out);
                }
                self.release_growable_ids_from(growable0);
                self.ctx.growables.truncate(growable0);
                Ok(terminated)
            }
            StatementKind::IndexAssign { array, index, expr } => {
                let (arr_val, arr_ty) = self.generate_expr(array, locals, out)?;
                let (arr_val, arr_ty) = self.deref_if_ref(arr_val, &arr_ty, out);
                let (elem_ty, fixed_container) = match &arr_ty {
                    Type::Shreni(e)
                    | Type::FrozenArray(e)
                    | Type::GrowShrinkArray(e) => ((**e).clone(), None),
                    Type::FixedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::BoundedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::DynBoundedArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::VarintArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::Slice(e) => ((**e).clone(), Some(arr_ty.clone())),
                    other => {
                        return Err(format!(
                            "L'indexation attend une श्रेणी (tableau), trouvé {}",
                            other
                        ));
                    }
                };
                let (idx_val, idx_ty) = self.generate_expr(index, locals, out)?;
                let idx_val =
                    self.emit_convert(&idx_val, &idx_ty, &Type::Int(IntKind::I64), out)?;
                // Élément de type référence : `a[i] = v` écrit AU TRAVERS.
                let through_ref = matches!(elem_ty, Type::Ref { .. });
                let store_ty = match &elem_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                let (val, _) = self.generate_expr_for_target(expr, &store_ty, locals, out)?;
                // Motif save/restore : cf. le site RefAssign ci-dessus.
                let saved_suppress = self.suppress_bounds;
                self.suppress_bounds = self.bound_proven(index.span);
                let ptr = match &fixed_container {
                    Some(ct) => match ct {
                        Type::Slice(elem_ty) => {
                            let (base, len) = self.slice_field_ptrs(&arr_val, elem_ty, out);
                            self.emit_bounds_check(&idx_val, &len, out);
                            self.emit_elem_gep(&base, &idx_val, elem_ty, out)
                        }
                        Type::BoundedArray(elem_ty, _) => {
                            self.bounded_elem_ptr(&arr_val, ct, elem_ty, &idx_val, out)
                        }
                        Type::DynBoundedArray(elem_ty) => {
                            self.dyn_elem_ptr(&arr_val, &idx_val, elem_ty, out)
                        }
                        Type::VarintArray(_) => self.varint_elem_ptr(&arr_val, &idx_val, &elem_ty, out)?,
                        _ => self.emit_fixed_gep(&arr_val, ct, &idx_val, true, out),
                    },
                    None => self.emit_array_element_ptr(&arr_val, &idx_val, &elem_ty, out),
                };
                self.suppress_bounds = saved_suppress;
                let dst = if through_ref {
                    self.load_value(&elem_ty, &ptr, out)
                } else {
                    ptr
                };
                self.store_value(&store_ty, &val, &dst, out)?;
                Ok(false)
            }
            StatementKind::AssignOp { name, op, expr } => {
                let (slot, var_ty) = match locals.get(name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                // Étape 9 : `r op= e` sur une référence opère sur le désigné.
                if let Type::Ref {
                    pointee, is_const, ..
                } = &var_ty
                {
                    if *is_const {
                        return Err(format!(
                            "Assignation composée au travers de la référence constante '{}' interdite",
                            name
                        ));
                    }
                    let pointee_ty = (**pointee).clone();
                    let ref_ptr = self.load_value(&var_ty, &slot, out);
                    let (cur, _) = self.deref_if_ref(ref_ptr.clone(), &var_ty, out);
                    self.assign_op_store(&ref_ptr, &pointee_ty, *op, &cur, expr, locals, out)?;
                    return Ok(false);
                }
                let cur = self.load_value(&var_ty, &slot, out);
                self.assign_op_store(&slot, &var_ty, *op, &cur, expr, locals, out)?;
                Ok(false)
            }
            StatementKind::FieldAssignOp {
                object,
                field,
                op,
                expr,
            } => {
                let (obj_ptr, struct_name) = self.generate_struct_ptr(object, locals, out)?;
                let (f_ptr, f_ty) = self.field_ptr(&obj_ptr, &struct_name, field, out)?;
                // Champ de type référence : l'opération porte sur le référé.
                let (slot, ty) = match &f_ty {
                    Type::Ref { pointee, .. } => {
                        let r = self.load_value(&f_ty, &f_ptr, out);
                        (r, (**pointee).clone())
                    }
                    _ => (f_ptr.clone(), f_ty.clone()),
                };
                let cur = self.load_value(&ty, &slot, out);
                self.assign_op_store(&slot, &ty, *op, &cur, expr, locals, out)?;
                Ok(false)
            }
            StatementKind::IndexAssignOp {
                array,
                index,
                op,
                expr,
            } => {
                let (arr_val, arr_ty) = self.generate_expr(array, locals, out)?;
                let (arr_val, arr_ty) = self.deref_if_ref(arr_val, &arr_ty, out);
                let (elem_ty, fixed_container) = match &arr_ty {
                    Type::Shreni(e)
                    | Type::FrozenArray(e)
                    | Type::GrowShrinkArray(e) => ((**e).clone(), None),
                    Type::FixedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::BoundedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::DynBoundedArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::VarintArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::Slice(e) => ((**e).clone(), Some(arr_ty.clone())),
                    other => {
                        return Err(format!(
                            "L'indexation attend une श्रेणी (tableau), trouvé {}",
                            other
                        ));
                    }
                };
                let (idx_val, idx_ty) = self.generate_expr(index, locals, out)?;
                let idx_val =
                    self.emit_convert(&idx_val, &idx_ty, &Type::Int(IntKind::I64), out)?;
                // Élément de type référence : l'opération porte sur le référé.
                let ref_ptr_ty = match &elem_ty {
                    Type::Ref { .. } => Some(self.llvm_type(&elem_ty)),
                    _ => None,
                };
                let op_ty = match &elem_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                let elem_ty_str = self.llvm_type(&op_ty);
                let elem_align = llvm_align(&op_ty);
                let ptr = match &fixed_container {
                    Some(ct) => match ct {
                        Type::Slice(elem_ty) => {
                            let (base, len) = self.slice_field_ptrs(&arr_val, elem_ty, out);
                            self.emit_bounds_check(&idx_val, &len, out);
                            self.emit_elem_gep(&base, &idx_val, elem_ty, out)
                        }
                        Type::BoundedArray(elem_ty, _) => {
                            self.bounded_elem_ptr(&arr_val, ct, elem_ty, &idx_val, out)
                        }
                        Type::DynBoundedArray(elem_ty) => {
                            self.dyn_elem_ptr(&arr_val, &idx_val, elem_ty, out)
                        }
                        Type::VarintArray(_) => self.varint_elem_ptr(&arr_val, &idx_val, &elem_ty, out)?,
                        _ => self.emit_fixed_gep(&arr_val, ct, &idx_val, true, out),
                    },
                    None => self.emit_array_element_ptr(&arr_val, &idx_val, &elem_ty, out),
                };
                // Référence : charger le pointeur désigné, sinon l'élément lui-même.
                let slot = match &ref_ptr_ty {
                    Some(pt) => {
                        let r = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load {}, {}* {}, align {}\n",
                            r,
                            pt,
                            pt,
                            ptr,
                            llvm_align(&elem_ty)
                        ));
                        r
                    }
                    None => ptr.clone(),
                };
                let cur = self.new_reg();
                out.push_str(&format!(
                    "  {} = load {}, {}* {}, align {}\n",
                    cur, elem_ty_str, elem_ty_str, slot, elem_align
                ));
                let (rhs_val, rhs_ty) = self.generate_expr(expr, locals, out)?;
                let rhs_val = self.coerce(rhs_val, expr, &rhs_ty, &op_ty, out)?;
                let gauche = ExprKind::Variable("__gauche_op__".to_string()).into();
                let (result, _result_ty) = self.generate_binary(
                    op,
                    Operand {
                        expr: &gauche,
                        val: cur.clone(),
                        ty: op_ty.clone(),
                    },
                    Operand {
                        expr,
                        val: rhs_val,
                        ty: op_ty.clone(),
                    },
                    out,
                )?;
                out.push_str(&format!(
                    "  store {} {}, {}* {}, align {}\n",
                    elem_ty_str, result, elem_ty_str, slot, elem_align
                ));
                Ok(false)
            }
            StatementKind::Async {
                task_var,
                result_ty,
                body,
            } => {
                self.generate_async(task_var.as_deref(), result_ty.clone(), body, locals, out)?;
                Ok(false)
            }
            StatementKind::ChanSend { channel, expr } => {
                let ch = self.generate_channel(channel, locals, out)?;
                let (val, val_ty) = self.generate_expr(expr, locals, out)?;
                let (val, val_ty) = self.deref_if_ref(val, &val_ty, out);
                let val = self.emit_convert(&val, &val_ty, &Type::Int(IntKind::I64), out)?;
                out.push_str(&format!(
                    "  call void @agni_nadi_send(i8* {}, i64 {})\n",
                    ch, val
                ));
                Ok(false)
            }
            StatementKind::Expr(e) => {
                // Une méthode de structure nommée `push` prime sur le push de
                // tableau (même garde que dans l'expression de méthode).
                let push_on_struct = match e.kind() {
                    ExprKind::MethodCall { object, .. } => {
                        match self.static_object_ty(object, locals) {
                            Some(Type::Ref { pointee, .. }) => {
                                matches!(*pointee, Type::Custom(_))
                            }
                            Some(Type::Custom(_)) => true,
                            _ => false,
                        }
                    }
                    _ => false,
                };
                if let ExprKind::MethodCall {
                    object,
                    method,
                    args,
                    ..
                } = e.kind()
                    && is_push_method(method)
                    && !push_on_struct
                {
                    self.generate_push_statement(object, args, locals, out)?;
                    return Ok(false);
                }
                self.generate_expr(e, locals, out)?;
                Ok(false)
            }
        }
    }

    /// Push dynamique (योजय) en position d'instruction : la cible est une
    /// variable `श्रेणी` croissante (pile propre) ou un champ de `रूपम्`.
    fn generate_push_statement(
        &mut self,
        object: &Expr,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(), Diag> {
        let (new_ptr, _) = self.generate_shreni_push(object, args, locals, out)?;
        match object.kind() {
            // Variable locale croissante : mise à jour de l'alloca (l'adresse
            // reste identique sur sa pile propre).
            ExprKind::Variable(name) => {
                let (slot, var_ty) = match locals.get(name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                if !matches!(
                    var_ty,
                    Type::Shreni(_)
                        | Type::BoundedArray(_, _)
                        | Type::DynBoundedArray(_)
                        | Type::GrowShrinkArray(_)
                ) {
                    return Err(format!(
                        "La méthode 'योजय' (push) cible une variable non-tableau : '{}'",
                        name
                    ));
                }
                // Borné : le slot EST le stockage (en-tête en tête) — aucun
                // store-back, qui écraserait la longueur.
                if matches!(var_ty, Type::Shreni(_)) {
                    out.push_str(&format!(
                        "  store i64* {}, i64** {}, align 8\n",
                        new_ptr, slot
                    ));
                }
            }
            // Champ de structure : l'emplacement du champ est déjà mis à jour par
            // `generate_shreni_push` (y compris en position d'expression).
            ExprKind::FieldAccess { .. } => {}
            other => {
                return Err(format!(
                    "Le push ('योजय') doit cibler une variable croissante ou un champ de रूपम् ; cible non supportée : {:?}",
                    other
                ));
            }
        }
        Ok(())
    }

    /// परीक्ष (pariksha / match) : switch sur l'étiquette. Le premier bras
    /// joker (`_` / अन्यथा) reçoit tous les cas non traités par les bras qui
    /// le précèdent ; les bras suivants sont inatteignables et ignorés.
    fn generate_match(
        &mut self,
        expr: &Expr,
        arms: &[MatchArm],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (scrut_val, scrut_ty) = self.generate_expr(expr, locals, out)?;
        // Type d'index (`u32 in a`, P3) : la valeur filtrée est sa base
        // entière, comme au typage (`TypeChecker::check_match`).
        let scrut_ty = match scrut_ty {
            Type::Index { base, .. } => *base,
            t => t,
        };
        let merge_lbl = self.new_label("match.merge");
        let mut result: Option<(String, Type)> = None;

        // Normalisation (P2 vague 3) : la dispatche se fait sur le type
        // désigné ; `scrut_val` reste le pointeur du scrutinee (sa
        // représentation de valeur comme de référence est un pointeur
        // vers le stockage). Le cas null d'une optionnelle est testé
        // avant tout déréférencement, vers le joker.
        let (base_ty, ref_optional) = {
            let mut cur = scrut_ty.clone();
            let mut opt = false;
            let mut first = true;
            while let Type::Ref {
                pointee, optional, ..
            } = &cur
            {
                if first {
                    opt = *optional;
                    first = false;
                }
                cur = (**pointee).clone();
            }
            (cur, opt)
        };

        match base_ty.clone() {
            Type::Custom(enum_name) if self.is_enum(&enum_name) => {
                let enum_def = self.enum_map[&enum_name].clone();
                let enum_ty_str = enum_type_name(&enum_name);

                let labels: Vec<String> =
                    arms.iter().map(|_| self.new_label("match.arm")).collect();
                let mut default_lbl: Option<String> = None;
                let mut cases: Vec<(usize, usize)> = Vec::new();
                for (i, arm) in arms.iter().enumerate() {
                    match &arm.pattern {
                        Pattern::Wildcard => default_lbl = Some(labels[i].clone()),
                        pattern => {
                            let mut atoms = Vec::new();
                            flatten_pattern(pattern, &mut atoms)?;
                            for atom in atoms {
                                let (core, _layers) = unwrap_ref_pattern(atom);
                                let Pattern::Variant { variant, .. } = core else {
                                    return Err(format!(
                                        "परीक्ष sur une जाति : motif inattendu '{}'",
                                        pattern_label(atom)
                                    ));
                                };
                                let v_idx = enum_def
                                    .variants
                                    .iter()
                                    .position(|v| &v.name == variant)
                                    .ok_or_else(|| {
                                        format!(
                                            "Variante inconnue '{}' pour la जाति '{}'",
                                            variant, enum_name
                                        )
                                    })?;
                                cases.push((v_idx, i));
                            }
                        }
                    }
                }
                let default_target = default_lbl.clone().unwrap_or_else(|| merge_lbl.clone());
                if ref_optional {
                    let is_null = self.new_reg();
                    out.push_str(&format!(
                        "  {} = icmp eq {} {}, null\n",
                        is_null,
                        self.llvm_type(&scrut_ty),
                        scrut_val
                    ));
                    let tag_lbl = self.new_label("match.tag");
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        is_null, default_target, tag_lbl
                    ));
                    out.push_str(&format!("{}:\n", tag_lbl));
                }
                let tag_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    tag_ptr, enum_ty_str, enum_ty_str, scrut_val
                ));
                let tag_val = self.new_reg();
                out.push_str(&format!(
                    "  {} = load i64, i64* {}, align 8\n",
                    tag_val, tag_ptr
                ));
                let case_list: Vec<String> = cases
                    .iter()
                    .map(|(tag, arm_i)| format!("i64 {}, label %{}", tag, labels[*arm_i]))
                    .collect();
                out.push_str(&format!(
                    "  switch i64 {}, label %{} [ {} ]\n",
                    tag_val,
                    default_target,
                    case_list.join(" ")
                ));

                for (i, arm) in arms.iter().enumerate() {
                    out.push_str(&format!("{}:\n", labels[i]));
                    let mut arm_locals = locals.clone();
                    let (core_pat, _layers) = unwrap_ref_pattern(&arm.pattern);
                    if let Pattern::Variant {
                        variant,
                        bind_var: Some(var_name),
                        ..
                    } = core_pat
                    {
                        let variant_def = enum_def
                            .variants
                            .iter()
                            .find(|v| &v.name == variant)
                            .ok_or_else(|| {
                                format!(
                                    "Variante inconnue '{}' pour la जाति '{}'",
                                    variant, enum_name
                                )
                            })?;
                        let payload_ty = variant_def.payload_ty.as_ref().ok_or_else(|| {
                            format!(
                                "La variante '{}' ne transporte aucune valeur à lier à '{}'",
                                variant, var_name
                            )
                        })?;
                        if var_name != "_" {
                            let slot = self.alloca(payload_ty);
                            let (p_size, _) = self.layout_size_and_align(payload_ty)?;
                            if p_size > 0 {
                                let payload_ptr = self.emit_enum_payload_ptr(
                                    &enum_name,
                                    &enum_ty_str,
                                    &scrut_val,
                                    payload_ty,
                                    out,
                                )?;
                                let val = self.load_value(payload_ty, &payload_ptr, out);
                                self.store_value(payload_ty, &val, &slot, out)?;
                            }
                            arm_locals.insert(var_name.clone(), (slot, payload_ty.clone()));
                        }
                    }
                    self.generate_branch(&arm.body, &mut arm_locals, &mut result, &merge_lbl, out)?;
                }
            }
            Type::Custom(s_name) if self.struct_map.contains_key(&s_name) => {
                // Déconstruction de structure (P2 vague 3) : chaîne de tests
                // séquentielle comme les entiers, liaisons par copie.
                let labels: Vec<String> =
                    arms.iter().map(|_| self.new_label("match.arm")).collect();
                let mut wildcard_i: Option<usize> = None;
                let mut non_wild: Vec<usize> = Vec::new();
                for (i, arm) in arms.iter().enumerate() {
                    if matches!(arm.pattern, Pattern::Wildcard) {
                        wildcard_i = Some(i);
                    } else {
                        non_wild.push(i);
                    }
                }
                let test_labels: Vec<String> = non_wild
                    .iter()
                    .map(|_| self.new_label("match.test"))
                    .collect();
                let default_lbl = self.new_label("match.default");
                if test_labels.is_empty() {
                    // Un seul bras joker.
                    match wildcard_i {
                        Some(i) => out.push_str(&format!("  br label %{}\n", labels[i])),
                        None => out.push_str(&format!("  br label %{}\n", merge_lbl)),
                    }
                } else {
                    out.push_str(&format!("  br label %{}\n", test_labels[0]));
                }
                for (n, i) in non_wild.iter().enumerate() {
                    out.push_str(&format!("{}:\n", test_labels[n]));
                    let next_lbl = if n + 1 < non_wild.len() {
                        test_labels[n + 1].clone()
                    } else {
                        default_lbl.clone()
                    };
                    if ref_optional {
                        let is_null = self.new_reg();
                        out.push_str(&format!(
                            "  {} = icmp eq {} {}, null\n",
                            is_null,
                            self.llvm_type(&scrut_ty),
                            scrut_val
                        ));
                        let cond_lbl = self.new_label("match.scond");
                        out.push_str(&format!(
                            "  br i1 {}, label %{}, label %{}\n",
                            is_null, next_lbl, cond_lbl
                        ));
                        out.push_str(&format!("{}:\n", cond_lbl));
                    }
                    let cond = self.generate_struct_pattern_condition(
                        &scrut_val,
                        &base_ty,
                        &arms[*i].pattern,
                        out,
                    )?;
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cond, labels[*i], next_lbl
                    ));
                }
                out.push_str(&format!("{}:\n", default_lbl));
                match wildcard_i {
                    Some(i) => out.push_str(&format!("  br label %{}\n", labels[i])),
                    None => out.push_str(&format!("  br label %{}\n", merge_lbl)),
                }

                for (i, arm) in arms.iter().enumerate() {
                    out.push_str(&format!("{}:\n", labels[i]));
                    let mut arm_locals = locals.clone();
                    self.bind_pattern_vars(
                        &arm.pattern,
                        &base_ty,
                        &scrut_val,
                        &mut arm_locals,
                        out,
                    )?;
                    self.generate_branch(&arm.body, &mut arm_locals, &mut result, &merge_lbl, out)?;
                }
            }
            Type::Int(_) => {
                let labels: Vec<String> =
                    arms.iter().map(|_| self.new_label("match.arm")).collect();
                let mut wildcard_i: Option<usize> = None;
                let mut non_wild: Vec<usize> = Vec::new();
                for (i, arm) in arms.iter().enumerate() {
                    if matches!(arm.pattern, Pattern::Wildcard) {
                        wildcard_i = Some(i);
                    } else {
                        non_wild.push(i);
                    }
                }

                // Scrutinee par référence : test null d'abord (optionnelle),
                // puis chargement du désigné pour les conditions.
                let (scrut_val, scrut_ty) = if matches!(scrut_ty, Type::Ref { .. }) {
                    if ref_optional {
                        let is_null = self.new_reg();
                        out.push_str(&format!(
                            "  {} = icmp eq {} {}, null\n",
                            is_null,
                            self.llvm_type(&scrut_ty),
                            scrut_val
                        ));
                        let null_lbl = match wildcard_i {
                            Some(i) => labels[i].clone(),
                            None => merge_lbl.clone(),
                        };
                        let not_null_lbl = self.new_label("match.notnull");
                        out.push_str(&format!(
                            "  br i1 {}, label %{}, label %{}\n",
                            is_null, null_lbl, not_null_lbl
                        ));
                        out.push_str(&format!("{}:\n", not_null_lbl));
                    }
                    self.deref_if_ref(scrut_val, &scrut_ty, out)
                } else {
                    (scrut_val, scrut_ty)
                };

                // Chaîne de tests : test.0 -> test.1 -> … -> défaut. Le corps
                // des bras est émis après tous les tests, chaque test sautant
                // à son label de bras ou au test suivant.
                let mut test_lbl = self.new_label("match.test");
                out.push_str(&format!("  br label %{}\n", test_lbl));
                for (n, i) in non_wild.iter().enumerate() {
                    out.push_str(&format!("{}:\n", test_lbl));
                    let cond = self.generate_pattern_condition(
                        &scrut_val,
                        &scrut_ty,
                        &arms[*i].pattern,
                        out,
                    )?;
                    let next = if n + 1 < non_wild.len() {
                        self.new_label("match.test")
                    } else {
                        self.new_label("match.default")
                    };
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cond, labels[*i], next
                    ));
                    test_lbl = next;
                }
                out.push_str(&format!("{}:\n", test_lbl));
                match wildcard_i {
                    Some(i) => out.push_str(&format!("  br label %{}\n", labels[i])),
                    None => out.push_str(&format!("  br label %{}\n", merge_lbl)),
                }

                for (i, arm) in arms.iter().enumerate() {
                    out.push_str(&format!("{}:\n", labels[i]));
                    let mut arm_locals = locals.clone();
                    self.generate_branch(&arm.body, &mut arm_locals, &mut result, &merge_lbl, out)?;
                }
            }
            other => {
                return Err(format!(
                    "परीक्ष (match) attend une जाति (enum) ou un entier, trouvé {}",
                    other
                ));
            }
        }

        // La jonction existe toujours : si tous les bras terminent, elle est
        // inatteignable, mais la suite du code a besoin d'un bloc ouvert.
        out.push_str(&format!("{}:\n", merge_lbl));
        Ok(match result {
            Some((slot, ty)) => self.load_merge_result(slot, ty, out),
            None => ("0".to_string(), Type::Shunyam),
        })
    }

    /// Condition `i1` d'un motif entier (littéral, intervalle, alternative).
    fn generate_pattern_condition(
        &mut self,
        val: &str,
        ty: &Type,
        pattern: &Pattern,
        out: &mut String,
    ) -> Result<String, Diag> {
        let k = match ty {
            Type::Int(k) => *k,
            other => {
                return Err(format!(
                    "Erreur interne : motif entier sur le type '{}'",
                    other
                ));
            }
        };
        let ty_str = k.llvm();
        let signed = k.is_signed();
        match pattern {
            Pattern::Int(n) => {
                let r = self.new_reg();
                out.push_str(&format!("  {} = icmp eq {} {}, {}\n", r, ty_str, val, n));
                Ok(r)
            }
            Pattern::IntRange {
                start,
                end,
                inclusive,
            } => {
                let lo = self.new_reg();
                out.push_str(&format!(
                    "  {} = icmp {} {} {}, {}\n",
                    lo,
                    if signed { "sge" } else { "uge" },
                    ty_str,
                    val,
                    start
                ));
                let hi = self.new_reg();
                let hi_pred = match (inclusive, signed) {
                    (true, true) => "sle",
                    (true, false) => "ule",
                    (false, true) => "slt",
                    (false, false) => "ult",
                };
                out.push_str(&format!(
                    "  {} = icmp {} {} {}, {}\n",
                    hi, hi_pred, ty_str, val, end
                ));
                let r = self.new_reg();
                out.push_str(&format!("  {} = and i1 {}, {}\n", r, lo, hi));
                Ok(r)
            }
            Pattern::Or(items) => {
                if items.is_empty() {
                    return Err("Erreur interne : alternative de motifs vide".to_string());
                }
                let first = self.generate_pattern_condition(val, ty, &items[0], out)?;
                let mut acc = first;
                for item in &items[1..] {
                    let c = self.generate_pattern_condition(val, ty, item, out)?;
                    let r = self.new_reg();
                    out.push_str(&format!("  {} = or i1 {}, {}\n", r, acc, c));
                    acc = r;
                }
                Ok(acc)
            }
            Pattern::Ref { inner, .. } => {
                let inner_ty = match ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                self.generate_pattern_condition(val, &inner_ty, inner, out)
            }
            Pattern::Struct { .. } | Pattern::Wildcard | Pattern::Variant { .. } => {
                Err("Erreur interne : motif non entier dans un परीक्ष entier".to_string())
            }
        }
    }

    /// Condition d'un motif de structure (P2 vague 3) : conjunction des
    /// conditions de champs, `val` étant le pointeur du scrutinee (ou du
    /// champ parent). Les chargements sont sûrs : un test `null` précède
    /// la chaîne pour les scrutinees optionnels.
    fn generate_struct_pattern_condition(
        &mut self,
        val: &str,
        ty: &Type,
        pattern: &Pattern,
        out: &mut String,
    ) -> Result<String, Diag> {
        let deref_ty = |t: &Type| match t {
            Type::Ref { pointee, .. } => (**pointee).clone(),
            t => t.clone(),
        };
        match pattern {
            Pattern::Wildcard => Ok("true".to_string()),
            Pattern::Ref { inner, .. } => {
                let ity = deref_ty(ty);
                self.generate_struct_pattern_condition(val, &ity, inner, out)
            }
            Pattern::Struct { fields, .. } => {
                let base = deref_ty(ty);
                let Type::Custom(sn) = &base else {
                    return Err(format!(
                        "Erreur interne : déconstruction sur le type '{}'",
                        ty
                    ));
                };
                let mut acc: Option<String> = None;
                for (fname, sub) in fields {
                    let (f_ptr, f_ty) = self.field_ptr(val, sn, fname, out)?;
                    let f_val = self.load_value(&f_ty, &f_ptr, out);
                    let c = self.generate_struct_pattern_condition(&f_val, &f_ty, sub, out)?;
                    acc = Some(match acc {
                        None => c,
                        Some(a) => {
                            let r = self.new_reg();
                            out.push_str(&format!("  {} = and i1 {}, {}\n", r, a, c));
                            r
                        }
                    });
                }
                Ok(acc.unwrap_or_else(|| "true".to_string()))
            }
            Pattern::Variant { variant, .. } => {
                let base = deref_ty(ty);
                let Type::Custom(en) = &base else {
                    // Liaison libre sur un non-énum : toujours vrai.
                    return Ok("true".to_string());
                };
                if !self.is_enum(en) {
                    return Ok("true".to_string());
                }
                let enum_def = self.enum_map[en].clone();
                let v_idx = enum_def
                    .variants
                    .iter()
                    .position(|v| &v.name == variant)
                    .ok_or_else(|| format!("Variante inconnue '{}' pour '{}'", variant, en))?;
                let enum_ty_str = enum_type_name(en);
                let tag_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    tag_ptr, enum_ty_str, enum_ty_str, val
                ));
                let tag_val = self.new_reg();
                out.push_str(&format!(
                    "  {} = load i64, i64* {}, align 8\n",
                    tag_val, tag_ptr
                ));
                let r = self.new_reg();
                out.push_str(&format!("  {} = icmp eq i64 {}, {}\n", r, tag_val, v_idx));
                Ok(r)
            }
            Pattern::Int(_) | Pattern::IntRange { .. } => {
                self.generate_pattern_condition(val, ty, pattern, out)
            }
            Pattern::Or(items) => {
                let mut acc: Option<String> = None;
                for item in items {
                    let c = self.generate_struct_pattern_condition(val, ty, item, out)?;
                    acc = Some(match acc {
                        None => c,
                        Some(a) => {
                            let r = self.new_reg();
                            out.push_str(&format!("  {} = or i1 {}, {}\n", r, a, c));
                            r
                        }
                    });
                }
                Ok(acc.unwrap_or_else(|| "false".to_string()))
            }
        }
    }

    /// Liaisons d'un bras de match structurel (P2 vague 3) : copie les
    /// valeurs liées (champs, payloads de variantes imbriquées) dans des
    /// slots du bras, comme la liaison de variante de la branche enum.
    fn bind_pattern_vars(
        &mut self,
        pattern: &Pattern,
        ty: &Type,
        val: &str,
        arm_locals: &mut Locals,
        out: &mut String,
    ) -> Result<(), Diag> {
        let deref_ty = |t: &Type| match t {
            Type::Ref { pointee, .. } => (**pointee).clone(),
            t => t.clone(),
        };
        match pattern {
            Pattern::Wildcard | Pattern::Int(_) | Pattern::IntRange { .. } => Ok(()),
            Pattern::Ref { inner, .. } => {
                let ity = deref_ty(ty);
                self.bind_pattern_vars(inner, &ity, val, arm_locals, out)
            }
            Pattern::Or(items) => {
                // Le typeur interdit les liaisons dans les alternatives ;
                // on ne fait que valider la descente.
                for item in items {
                    self.bind_pattern_vars(item, ty, val, arm_locals, out)?;
                }
                Ok(())
            }
            Pattern::Variant {
                variant,
                bind_var: Some(var_name),
                ..
            } => {
                if var_name == "_" {
                    return Ok(());
                }
                let base = deref_ty(ty);
                let Type::Custom(en) = &base else {
                    return Err(format!(
                        "Erreur interne : liaison de variante '{}' sur '{}'",
                        variant, ty
                    ));
                };
                let enum_def = self.enum_map[en].clone();
                let vdef = enum_def
                    .variants
                    .iter()
                    .find(|v| &v.name == variant)
                    .ok_or_else(|| format!("Variante inconnue '{}' pour '{}'", variant, en))?;
                let payload_ty = vdef.payload_ty.as_ref().ok_or_else(|| {
                    format!(
                        "La variante '{}' ne transporte aucune valeur à lier à '{}'",
                        variant, var_name
                    )
                })?;
                let slot = self.alloca(payload_ty);
                let (p_size, _) = self.layout_size_and_align(payload_ty)?;
                if p_size > 0 {
                    let enum_ty_str = enum_type_name(en);
                    let payload_ptr =
                        self.emit_enum_payload_ptr(en, &enum_ty_str, val, payload_ty, out)?;
                    let v = self.load_value(payload_ty, &payload_ptr, out);
                    self.store_value(payload_ty, &v, &slot, out)?;
                }
                arm_locals.insert(var_name.clone(), (slot, payload_ty.clone()));
                Ok(())
            }
            Pattern::Variant {
                enum_name,
                variant,
                bind_var: None,
                ..
            } if enum_name.is_none() && variant != "_" => {
                // Liaison libre (`champ: nom`) sur un non-énum : copie de
                // la valeur du champ dans un slot du bras.
                let base = deref_ty(ty);
                let is_enum = matches!(&base, Type::Custom(en) if self.is_enum(en));
                if is_enum {
                    return Ok(());
                }
                let slot = self.alloca(ty);
                self.store_value(ty, val, &slot, out)?;
                arm_locals.insert(variant.clone(), (slot, ty.clone()));
                Ok(())
            }
            Pattern::Variant { .. } => Ok(()),
            Pattern::Struct { fields, .. } => {
                let base = deref_ty(ty);
                let Type::Custom(sn) = &base else {
                    return Err(format!(
                        "Erreur interne : déconstruction sur le type '{}'",
                        ty
                    ));
                };
                for (fname, sub) in fields {
                    let (f_ptr, f_ty) = self.field_ptr(val, sn, fname, out)?;
                    let f_val = self.load_value(&f_ty, &f_ptr, out);
                    self.bind_pattern_vars(sub, &f_ty, &f_val, arm_locals, out)?;
                }
                Ok(())
            }
        }
    }

    /// Boucle `प्रति i अनु …` : intervalle, entier (0..n) ou श्रेणी.
    fn generate_for(
        &mut self,
        var: &str,
        iter: &Expr,
        body: &[Statement],
        span: crate::diag::Span,
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<bool, Diag> {
        let cond_lbl = self.new_label("for.cond");
        let inc_lbl = self.new_label("for.inc");
        let body_lbl = self.new_label("for.body");
        let end_lbl = self.new_label("for.end");
        let mut body_locals = locals.clone();

        // Type de la variable, type du compteur (i64 pour une श्रेणी), valeur
        // initiale et borne, évaluées une seule fois avant la boucle.
        // (adresse du conteneur, type d'élément, conteneur fixe éventuel)
        let mut element_source: Option<(String, Type, ForContainer)> = None;
        let (var_ty, counter_ty, counter_init, bound_val, inclusive) = match iter.kind() {
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let (start, end) = match (start, end) {
                    (Some(s), Some(e)) => (s.as_ref(), e.as_ref()),
                    _ => {
                        return Err(
                            "Intervalle de boucle `प्रति` incomplet : les deux bornes sont requises (les bornes omises ne valent que pour les tranches)"
                                .to_string(),
                        );
                    }
                };
                let (sv, st) = self.generate_expr(start, locals, out)?;
                let (ev, et) = self.generate_expr(end, locals, out)?;
                let vt = match (crate::ty::int_const(start), crate::ty::int_const(end)) {
                    (None, Some(_)) => st.clone(),
                    (Some(_), None) => et.clone(),
                    (Some(_), Some(_)) => st.clone(),
                    (None, None) => {
                        if st == et {
                            st.clone()
                        } else if crate::ty::is_implicit(&st, &et) {
                            et.clone()
                        } else {
                            st.clone()
                        }
                    }
                };
                let sv = self.coerce(sv, start, &st, &vt, out)?;
                let ev = self.coerce(ev, end, &et, &vt, out)?;
                (vt.clone(), vt, sv, ev, *inclusive)
            }
            _ => {
                let (iv, it) = self.generate_expr(iter, locals, out)?;
                let (iv, it) = self.deref_if_ref(iv, &it, out);
                match it {
                    Type::VarintArray(elem) => {
                        let len = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_varint_len(i64* {})\n",
                            len, iv
                        ));
                        element_source = Some((iv, (*elem).clone(), ForContainer::Varint));
                        (
                            (*elem).clone(),
                            Type::Int(IntKind::I64),
                            "0".to_string(),
                            len,
                            false,
                        )
                    }
                    Type::DynBoundedArray(elem) => {
                        let len = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_array_len(i64* {})\n",
                            len, iv
                        ));
                        let bc = self.new_reg();
                        out.push_str(&format!(
                            "  {} = getelementptr inbounds i64, i64* {}, i64 1\n",
                            bc, iv
                        ));
                        element_source = Some((bc, (*elem).clone(), ForContainer::Header));
                        (
                            (*elem).clone(),
                            Type::Int(IntKind::I64),
                            "0".to_string(),
                            len,
                            false,
                        )
                    }
                    Type::Shreni(elem) | Type::FrozenArray(elem) | Type::GrowShrinkArray(elem) => {
                        let len = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_array_len(i64* {})\n",
                            len, iv
                        ));
                        element_source = Some((iv, (*elem).clone(), ForContainer::Header));
                        (
                            (*elem).clone(),
                            Type::Int(IntKind::I64),
                            "0".to_string(),
                            len,
                            false,
                        )
                    }
                    Type::FixedArray(elem, k) => {
                        let container = Type::FixedArray(elem.clone(), k);
                        element_source =
                            Some((iv, (*elem).clone(), ForContainer::Fixed(container)));
                        (
                            (*elem).clone(),
                            Type::Int(IntKind::I64),
                            "0".to_string(),
                            k.to_string(),
                            false,
                        )
                    }
                    Type::BoundedArray(elem, k) => {
                        let bounded_ty = Type::BoundedArray(elem.clone(), k);
                        let len = self.bounded_header_len(&iv, &bounded_ty, out);
                        let bc = self.new_reg();
                        out.push_str(&format!(
                            "  {} = bitcast {}* {} to i64*\n",
                            bc,
                            self.llvm_type(&bounded_ty),
                            iv
                        ));
                        element_source = Some((bc, (*elem).clone(), ForContainer::Header));
                        (
                            (*elem).clone(),
                            Type::Int(IntKind::I64),
                            "0".to_string(),
                            len,
                            false,
                        )
                    }
                    Type::Slice(elem) => {
                        let (_, len) = self.slice_field_ptrs(&iv, &elem, out);
                        element_source = Some((iv, (*elem).clone(), ForContainer::Slice));
                        (
                            (*elem).clone(),
                            Type::Int(IntKind::I64),
                            "0".to_string(),
                            len,
                            false,
                        )
                    }
                    t @ Type::Int(_) => (t.clone(), t, "0".to_string(), iv, false),
                    other => {
                        return Err(format!(
                            "Une boucle 'प्रति' parcourt un intervalle, un entier ou une श्रेणी, trouvé {}",
                            other
                        ));
                    }
                }
            }
        };

        let counter_slot = self.alloca(&counter_ty);
        self.store_value(&counter_ty, &counter_init, &counter_slot, out)?;
        let bound_slot = self.alloca(&counter_ty);
        self.store_value(&counter_ty, &bound_val, &bound_slot, out)?;
        let var_slot = if element_source.is_some() {
            self.alloca(&var_ty)
        } else {
            counter_slot.clone()
        };

        // Récupération par itération (PLAN_CORR_PILE_PAR_APPEL) : marque
        // après l'itérable (évalué une fois, ses allocations restent
        // sous la marque) et avant le premier test.
        let reclaim_mark = if self.loop_reclaimable(span) {
            let mark = self.new_reg();
            out.push_str(&format!("  {} = call i64 @agni_stack_used()\n", mark));
            Some(mark)
        } else {
            None
        };

        out.push_str(&format!("  br label %{}\n", cond_lbl));
        out.push_str(&format!("{}:\n", cond_lbl));
        let counter = self.new_reg();
        out.push_str(&format!(
            "  {} = load {}, {}* {}, align {}\n",
            counter,
            self.llvm_type(&counter_ty),
            self.llvm_type(&counter_ty),
            counter_slot,
            llvm_align(&counter_ty)
        ));
        let bound = self.new_reg();
        out.push_str(&format!(
            "  {} = load {}, {}* {}, align {}\n",
            bound,
            self.llvm_type(&counter_ty),
            self.llvm_type(&counter_ty),
            bound_slot,
            llvm_align(&counter_ty)
        ));
        let cmp = self.new_reg();
        let signed = matches!(&counter_ty, Type::Int(k) if k.is_signed());
        let pred = match (inclusive, signed) {
            (true, true) => "sle",
            (true, false) => "ule",
            (false, true) => "slt",
            (false, false) => "ult",
        };
        out.push_str(&format!(
            "  {} = icmp {} {} {}, {}\n",
            cmp,
            pred,
            self.llvm_type(&counter_ty),
            counter,
            bound
        ));
        out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n",
            cmp, body_lbl, end_lbl
        ));

        out.push_str(&format!("{}:\n", body_lbl));
        if let Some((arr, elem_ty, fixed_container)) = &element_source {
            let idx = self.new_reg();
            out.push_str(&format!(
                "  {} = load i64, i64* {}, align 8\n",
                idx, counter_slot
            ));
            let ptr = match fixed_container {
                // Compteur borné par k / longueur de tranche : vérification inutile.
                ForContainer::Fixed(ct) => self.emit_fixed_gep(arr, ct, &idx, false, out),
                ForContainer::Slice => {
                    let (base, _) = self.slice_field_ptrs(arr, elem_ty, out);
                    self.emit_elem_gep(&base, &idx, elem_ty, out)
                }
                ForContainer::Header => self.emit_array_element_ptr(arr, &idx, elem_ty, out),
                ForContainer::Varint => self.varint_elem_ptr(arr, &idx, elem_ty, out)?,
            };
            if matches!(
                elem_ty,
                Type::Custom(_)
                    | Type::FixedArray(_, _)
                    | Type::Slice(_)
                    | Type::BoundedArray(_, _)
            ) {
                // Les agrégats sont copiés depuis leur adresse en ligne.
                let elem_ty_str = self.llvm_type(elem_ty);
                self.emit_copy(&elem_ty_str, &ptr, &var_slot, out);
            } else {
                let elem_ty_str = self.llvm_type(elem_ty);
                let val = self.new_reg();
                out.push_str(&format!(
                    "  {} = load {}, {}* {}, align {}\n",
                    val,
                    elem_ty_str,
                    elem_ty_str,
                    ptr,
                    llvm_align(elem_ty)
                ));
                self.store_value(elem_ty, &val, &var_slot, out)?;
            }
        }
        body_locals.insert(var.to_string(), (var_slot, var_ty));

        let growable0 = self.ctx.growables.len();
        self.ctx.loop_stack.push(LoopLabels {
            cond_label: inc_lbl.clone(),
            end_label: end_lbl.clone(),
            entry_scope_depth: self.ctx.scope_stack.len(),
            growable_depth: growable0,
            defer_depth: self.ctx.defer_scopes.len(),
            reclaim_mark: reclaim_mark.clone(),
        });
        let body_term = self.generate_block(body, &mut body_locals, out);
        self.ctx.loop_stack.pop();
        let body_term = body_term?;
        if !body_term {
            self.emit_growable_restores(growable0, out);
            if let Some(mark) = &reclaim_mark {
                out.push_str(&format!("  call void @agni_stack_reclaim(i64 {})\n", mark));
            }
            out.push_str(&format!("  br label %{}\n", inc_lbl));
        }
        // Pas de libération d'identifiants ici (même raison que la boucle
        // `यावत्` ci-dessus) : les entrées restent jusqu'au retour.

        out.push_str(&format!("{}:\n", inc_lbl));
        let current = self.new_reg();
        out.push_str(&format!(
            "  {} = load {}, {}* {}, align {}\n",
            current,
            self.llvm_type(&counter_ty),
            self.llvm_type(&counter_ty),
            counter_slot,
            llvm_align(&counter_ty)
        ));
        // Intervalle inclusif : sortir avant d'incrémenter la dernière valeur,
        // sinon un compteur au maximum de son type reviendrait à zéro.
        if inclusive {
            let last_bound = self.new_reg();
            out.push_str(&format!(
                "  {} = load {}, {}* {}, align {}\n",
                last_bound,
                self.llvm_type(&counter_ty),
                self.llvm_type(&counter_ty),
                bound_slot,
                llvm_align(&counter_ty)
            ));
            let is_last = self.new_reg();
            out.push_str(&format!(
                "  {} = icmp eq {} {}, {}\n",
                is_last,
                self.llvm_type(&counter_ty),
                current,
                last_bound
            ));
            let step_lbl = self.new_label("for.step");
            out.push_str(&format!(
                "  br i1 {}, label %{}, label %{}\n",
                is_last, end_lbl, step_lbl
            ));
            out.push_str(&format!("{}:\n", step_lbl));
        }
        let next = self.new_reg();
        out.push_str(&format!(
            "  {} = add {} {}, 1\n",
            next,
            self.llvm_type(&counter_ty),
            current
        ));
        self.store_value(&counter_ty, &next, &counter_slot, out)?;
        out.push_str(&format!("  br label %{}\n", cond_lbl));

        out.push_str(&format!("{}:\n", end_lbl));
        if let Some(mark) = &reclaim_mark {
            // Sortie (test faux, dernier tour inclusif ou `त्यज`) :
            // récupération unique, idempotente si déjà rendue.
            out.push_str(&format!("  call void @agni_stack_reclaim(i64 {})\n", mark));
        }
        Ok(false)
    }

    /// La valeur d'une branche de `यदि` ou de `परीक्ष`, quand elle en rend
    /// une. `None` quand la branche n'en rend pas, y compris quand son code
    /// se termine par `प्रतिगच्छ`, `त्यज` ou `पुनः` : le bloc LLVM courant est
    /// alors refermé, et un bloc vide est rouvert pour la suite.
    fn generate_arm(
        &mut self,
        arm: &Expr,
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<Option<(String, Type)>, Diag> {
        let value = match arm.kind() {
            ExprKind::Block {
                stmts,
                has_value: true,
            } if !stmts.is_empty() => {
                let (last, head) = stmts.split_last().expect("non vide");
                let StatementKind::Expr(last_expr) = last.kind() else {
                    return Err(
                        "Erreur interne : la valeur d'un bloc devrait être une expression"
                            .to_string(),
                    );
                };
                if self.generate_block(head, locals, out)? {
                    self.reopen_block(out);
                    return Ok(None);
                }
                self.generate_expr(last_expr, locals, out)?
            }
            _ => self.generate_expr(arm, locals, out)?,
        };
        if value.1 == Type::Shunyam {
            Ok(None)
        } else {
            Ok(Some(value))
        }
    }

    /// Génère une branche : sa valeur est rangée dans le résultat (convertie
    /// au type du résultat s'il existe déjà), puis saute à la jonction.
    fn generate_branch(
        &mut self,
        arm: &Expr,
        locals: &mut Locals,
        result: &mut Option<(String, Type)>,
        merge_lbl: &str,
        out: &mut String,
    ) -> Result<(), Diag> {
        if let Some((val, ty)) = self.generate_arm(arm, locals, out)? {
            let (slot, res_ty) = match result {
                Some(existing) => existing.clone(),
                None => {
                    let slot = self.alloca(&ty);
                    *result = Some((slot.clone(), ty.clone()));
                    (slot, ty.clone())
                }
            };
            let val = self.coerce(val, arm, &ty, &res_ty, out)?;
            self.store_value(&res_ty, &val, &slot, out)?;
        }
        out.push_str(&format!("  br label %{}\n", merge_lbl));
        Ok(())
    }

    /// Valeur d'une jonction de branches (`यदि` / `परीक्ष`) : le slot de
    /// résultat a été rempli par chaque bras.
    ///
    /// Types dont la « valeur » est un pointeur vers un stockage — रूपम् / जाति,
    /// tableau fixe, tranche : le slot EST la valeur. Tout le reste (scalaires,
    /// agrégats de retours multiples, et RÉFÉRENCES : leur valeur est le
    /// pointeur lui-même) est chargé depuis le slot.
    fn load_merge_result(&mut self, slot: String, ty: Type, out: &mut String) -> (String, Type) {
        if matches!(
            ty,
            Type::Custom(_) | Type::FixedArray(_, _) | Type::Slice(_) | Type::BoundedArray(_, _)
        ) {
            (slot, ty)
        } else {
            let r = self.new_reg();
            out.push_str(&format!(
                "  {} = load {}, {}* {}, align {}\n",
                r,
                self.llvm_type(&ty),
                self.llvm_type(&ty),
                slot,
                llvm_align(&ty)
            ));
            (r, ty)
        }
    }

    /// Rouvre un bloc LLVM vide après un terminateur : la suite du code,
    /// inatteignable, a besoin d'un bloc ouvert.
    fn reopen_block(&mut self, out: &mut String) {
        let lbl = self.new_label("dead");
        out.push_str(&format!("{}:\n", lbl));
    }

    /// Un bloc en expression.
    fn generate_block_expression(
        &mut self,
        stmts: &[Statement],
        has_value: bool,
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let mut inner = locals.clone();
        if has_value && let Some((last, head)) = stmts.split_last() {
            let StatementKind::Expr(last_expr) = last.kind() else {
                return Err(
                    "Erreur interne : la valeur d'un bloc devrait être une expression".to_string(),
                );
            };
            if self.generate_block(head, &mut inner, out)? {
                self.reopen_block(out);
                return Ok(("0".to_string(), Type::Shunyam));
            }
            return self.generate_expr(last_expr, &inner, out);
        }
        if self.generate_block(stmts, &mut inner, out)? {
            self.reopen_block(out);
        }
        // Pas de libération d'identifiants ici : le typeur autorise de ranger
        // une tranche, une référence ou un champ issus de ce bloc dans une
        // variable extérieure (contrairement au `क्षेत्र`, dont l'analyse de
        // provenance borne les évasions). Libérer et réutiliser l'identifiant
        // écraserait leurs données ; les entrées restent donc dans
        // `growables` jusqu'au retour de fonction, qui les restaure toutes.
        Ok(("0".to_string(), Type::Shunyam))
    }

    /// `यदि … अन्यथा …` en expression.
    fn generate_if_expression(
        &mut self,
        cond: &Expr,
        then_branch: &Expr,
        else_branch: Option<&Expr>,
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (cond_val, cond_ty) = self.generate_expr(cond, locals, out)?;
        let cond_bool = self.emit_condition(cond_val, &cond_ty, out)?;

        let then_lbl = self.new_label("then");
        let else_lbl = self.new_label("else");
        let merge_lbl = self.new_label("merge");
        let false_target = if else_branch.is_some() {
            &else_lbl
        } else {
            &merge_lbl
        };
        out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n",
            cond_bool, then_lbl, false_target
        ));

        let mut result: Option<(String, Type)> = None;
        out.push_str(&format!("{}:\n", then_lbl));
        let mut then_locals = locals.clone();
        self.generate_branch(then_branch, &mut then_locals, &mut result, &merge_lbl, out)?;

        if let Some(else_branch) = else_branch {
            out.push_str(&format!("{}:\n", else_lbl));
            let mut else_locals = locals.clone();
            self.generate_branch(else_branch, &mut else_locals, &mut result, &merge_lbl, out)?;
        }

        // La jonction existe toujours (voir `generate_match`).
        out.push_str(&format!("{}:\n", merge_lbl));
        // Sans 'अन्यथा', le यदि ne rend pas de valeur (même si la branche
        // 'तर्हि' en produit une) : le typeur l'interdit là où une valeur est
        // attendue.
        let result = if else_branch.is_some() { result } else { None };
        Ok(match result {
            Some((slot, ty)) => self.load_merge_result(slot, ty, out),
            None => ("0".to_string(), Type::Shunyam),
        })
    }

    /// असमकालिक (asamakalika) : le corps devient une fonction `i8* (i8*)`
    /// recevant une structure littérale typée `{ T0, T1, ... }` (ou un tampon
    /// de 8 octets sans capture) des variables capturées PAR VALEUR :
    /// scalaires, pointeurs et agrégats (रूपम् / जाति / tranche / tableau fixe)
    /// sont copiés en ligne dans cet environnement tas puis recopiés dans les
    /// allocas de la tâche avant libération immédiate via `agni_env_free`.
    /// Les प्रतिज्ञा ne sont jamais capturées. Les poignées de tableau à
    /// stockage partagé mutable (श्रेणी, `T[..]`, varint, `T[>..<]`, `T[]`
    /// figé à contenu mutable, ou un agrégat qui en porte) sont RECOPIÉES
    /// à la capture (clone de la pile, [`Self::emit_capture_value`]) :
    /// une copie de poignée partagerait stockage et en-tête (longueur)
    /// entre le parent et la tâche, et un `योजय` du parent (ou une écriture
    /// d'élément du parent dans un `T[]`) pendant la tâche serait une
    /// course de données. Le varint se clone via `agni_varint_clone_sized`
    /// et ses éléments (pouvant porter des poignées, ex.
    /// `shreni[purnanka][varint]`) sont reclonés à +16, longueur LEB128.
    /// Le type porte-t-il un stockage partagé mutable derrière une poignée
    /// (श्रेणी, `T[..]`, varint, `T[>..<]`, ou tableau figé `T[]` dont le
    /// CONTENU reste mutable) directement, dans un champ, un payload, un
    /// élément ou un tuple ? Les tranches (vue de deux mots) n'ont pas de
    /// stockage propre ; les références sont refusées à la capture par la
    /// règle shared-nothing du typeur.
    fn type_holds_mutable_ds(&self, ty: &Type) -> bool {
        self.type_holds_mutable_ds_rec(ty, &mut HashSet::new())
    }

    fn type_holds_mutable_ds_rec(&self, ty: &Type, visiting: &mut HashSet<String>) -> bool {
        match ty {
            Type::Shreni(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::GrowShrinkArray(_)
            | Type::FrozenArray(_) => true,
            // Éléments en ligne : la capture copie le bloc entier, mais des
            // poignées imbriquées resteraient partagées avec le parent.
            Type::FixedArray(elem, k) | Type::BoundedArray(elem, k) => {
                *k > 0 && self.type_holds_mutable_ds_rec(elem, visiting)
            }
            Type::Tuple(types) => types
                .iter()
                .any(|t| self.type_holds_mutable_ds_rec(t, visiting)),
            Type::Custom(name) => {
                if let Some(info) = self.struct_map.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = info
                        .fields
                        .iter()
                        .any(|(_, f)| self.type_holds_mutable_ds_rec(f, visiting));
                    visiting.remove(name);
                    return res;
                }
                if let Some(e) = self.enum_map.get(name) {
                    if !visiting.insert(name.clone()) {
                        return false;
                    }
                    let res = e.variants.iter().any(|v| {
                        v.payload_ty
                            .as_ref()
                            .is_some_and(|t| self.type_holds_mutable_ds_rec(t, visiting))
                    });
                    visiting.remove(name);
                    return res;
                }
                false
            }
            _ => false,
        }
    }

    /// Valeur capturée pour l'environnement d'une tâche (`addr` : slot du
    /// parent) : simple lecture pour tout ce qui est déjà une vraie copie ;
    /// clone de pile pour les poignées de tableau à pile ; copie en ligne
    /// suivie du clonage des poignées internes pour les agrégats qui en
    /// portent. Voir [`Self::generate_async`].
    fn emit_capture_value(
        &mut self,
        ty: &Type,
        addr: &str,
        out: &mut String,
    ) -> Result<String, Diag> {
        if !self.type_holds_mutable_ds(ty) {
            return Ok(self.load_value(ty, addr, out));
        }
        match ty {
            Type::Shreni(_)
            | Type::GrowShrinkArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::FrozenArray(_) => {
                let src = self.load_value(ty, addr, out);
                self.emit_ds_handle_clone(ty, &src, out)
            }
            Type::Custom(_) | Type::FixedArray(_, _) | Type::BoundedArray(_, _) => {
                let val = self.load_value(ty, addr, out);
                let slot = self.alloca(ty);
                self.store_value(ty, &val, &slot, out)?;
                self.emit_inplace_ds_clone(ty, &slot, out)?;
                Ok(self.load_value(ty, &slot, out))
            }
            _ => Ok(self.load_value(ty, addr, out)),
        }
    }

    /// Clone la pile désignée par la poignée `src` (valeur `i64*`) du type
    /// `ty`, puis reclone récursivement les éléments porteurs de poignées.
    fn emit_ds_handle_clone(
        &mut self,
        ty: &Type,
        src: &str,
        out: &mut String,
    ) -> Result<String, Diag> {
        let elem_ty = match ty {
            Type::Shreni(e)
            | Type::GrowShrinkArray(e)
            | Type::DynBoundedArray(e)
            | Type::VarintArray(e)
            | Type::FrozenArray(e) => (**e).clone(),
            _ => return Ok(src.to_string()),
        };
        let (elem_size, _) = self.layout_size_and_align(&elem_ty)?;
        let clone = match ty {
            // Varint : clone runtime (en-tête LEB128 recopié), puis
            // reclone des éléments porteurs de poignée plus bas (accès
            // données à +16, longueur décodée).
            Type::VarintArray(_) => {
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_varint_clone_sized(i64* {}, i64 {})\n",
                    r, src, elem_size
                ));
                r
            }
            Type::DynBoundedArray(_) => {
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_array_clone_dyn(i64* {}, i64 {})\n",
                    r, src, elem_size
                ));
                r
            }
            // श्रेणी, `T[>..<]` et `T[]` partagent le layout [len][éléments].
            _ => {
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_array_clone(i64* {}, i64 {})\n",
                    r, src, elem_size
                ));
                r
            }
        };
        if self.type_holds_mutable_ds(&elem_ty) {
            // (base des éléments, longueur) selon la famille : en-tête à
            // +16 et longueur LEB128 pour le varint, [len][éléments] sinon.
            let (data, len) = if matches!(ty, Type::VarintArray(_)) {
                self.varint_parts(&clone, out)
            } else {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, clone
                ));
                let bytes = self.new_reg();
                out.push_str(&format!("  {} = bitcast i64* {} to i8*\n", bytes, clone));
                let off = if matches!(ty, Type::DynBoundedArray(_)) {
                    16
                } else {
                    8
                };
                let data = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds i8, i8* {}, i64 {}\n",
                    data, bytes, off
                ));
                (data, len)
            };
            let elem_c = elem_ty.clone();
            // `data : i8*` → `elem*` : GEP à stride `elem_size` depuis la
            // base des éléments.
            let elem_str = self.llvm_type(&elem_ty);
            let typed = self.new_reg();
            out.push_str(&format!(
                "  {} = bitcast i8* {} to {}*\n",
                typed, data, elem_str
            ));
            let elem_str_c = elem_str.clone();
            let typed_c = typed;
            self.emit_counted_loop(&len, out, &mut |cg, idx, out| {
                let elem_ptr = cg.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
                    elem_ptr, elem_str_c, elem_str_c, typed_c, idx
                ));
                cg.emit_inplace_ds_clone(&elem_c, &elem_ptr, out)?;
                Ok(())
            })?;
        }
        Ok(clone)
    }

    /// Clone en place les poignées de tableau à pile contenues dans
    /// l'agrégat pointé par `slot` (champ de रूपम्, élément de tableau
    /// fixe/borné) : poignée rechargée, pile reclonée, poignée neuve rangée.
    fn emit_inplace_ds_clone(
        &mut self,
        ty: &Type,
        slot: &str,
        out: &mut String,
    ) -> Result<(), Diag> {
        if !self.type_holds_mutable_ds(ty) {
            return Ok(());
        }
        match ty {
            Type::Shreni(_)
            | Type::GrowShrinkArray(_)
            | Type::DynBoundedArray(_)
            | Type::VarintArray(_)
            | Type::FrozenArray(_) => {
                let src = self.load_value(ty, slot, out);
                let dst = self.emit_ds_handle_clone(ty, &src, out)?;
                self.store_value(ty, &dst, slot, out)?;
                Ok(())
            }
            Type::Custom(name) => {
                if self.enum_map.contains_key(name) {
                    return Err(format!(
                        "Capture d'une जाति '{}' portant un tableau à pile dans une tâche असमकालिक non prise en charge : recopiez le tableau dans une variable locale avant le lancement",
                        name
                    ));
                }
                let Some(info) = self.struct_map.get(name).cloned() else {
                    return Ok(());
                };
                for (fname, fty) in &info.fields {
                    if !self.type_holds_mutable_ds(fty) {
                        continue;
                    }
                    let (fptr, _) = self.field_ptr(slot, name, fname, out)?;
                    self.emit_inplace_ds_clone(fty, &fptr, out)?;
                }
                Ok(())
            }
            Type::FixedArray(elem, k) => {
                let elem_c = (**elem).clone();
                for i in 0..*k {
                    let ptr = self.emit_fixed_gep(slot, ty, &i.to_string(), false, out);
                    self.emit_inplace_ds_clone(&elem_c, &ptr, out)?;
                }
                Ok(())
            }
            Type::BoundedArray(elem, _) => {
                let elem_c = (**elem).clone();
                let len = self.bounded_header_len(slot, ty, out);
                let slot_c = slot.to_string();
                self.emit_counted_loop(&len, out, &mut |cg, idx, out| {
                    let ptr = cg.emit_array_element_ptr_unchecked(&slot_c, idx, &elem_c, out);
                    cg.emit_inplace_ds_clone(&elem_c, &ptr, out)?;
                    Ok(())
                })
            }
            // Un tuple n'est jamais une variable capturable (déstructuré à
            // la déclaration) ; les tranches/tableaux figés n'ont pas
            // d'en-tête mutable, les autres types n'ont pas de poignée.
            _ => Ok(()),
        }
    }

    fn generate_async(
        &mut self,
        task_var: Option<&str>,
        result_ty: Type,
        body: &[Statement],
        locals: &mut Locals,
        out: &mut String,
    ) -> Result<(), Diag> {
        // Variables capturées : celles du parent référencées dans le corps,
        // triées par nom (IR déterministe), dédupliquées par stockage
        // (इदम् / idam partagent le même pointeur).
        let mut used = HashSet::new();
        collect_names_in_block(body, &mut used);
        let captured: BTreeMap<&String, &(String, Type)> = locals
            .iter()
            .filter(|(n, (_, ty))| used.contains(n.as_str()) && !matches!(ty, Type::Pratijna(_)))
            .collect();
        let mut slots: Vec<(String, Type)> = Vec::new();
        let mut name_slots: Vec<(String, usize)> = Vec::new();
        for (name, (addr, ty)) in captured {
            if matches!(
                ty,
                Type::Shunyam | Type::Tuple(_) | Type::TypeParam(_) | Type::Generic { .. }
            ) {
                return Err(format!(
                    "Type non capturable dans une tâche 'असमकालिक' pour '{}'",
                    name
                ));
            }
            let idx = match slots.iter().position(|(a, _)| a == addr) {
                Some(i) => i,
                None => {
                    slots.push((addr.clone(), ty.clone()));
                    slots.len() - 1
                }
            };
            name_slots.push((name.clone(), idx));
        }

        let env_raw = self.new_reg();
        let env_ty = if slots.is_empty() {
            out.push_str(&format!(
                "  {} = call i8* @agni_env_alloc(i64 8)\n",
                env_raw
            ));
            None
        } else {
            let field_tys: Vec<String> = slots.iter().map(|(_, ty)| self.llvm_type(ty)).collect();
            let env_ty = format!("{{ {} }}", field_tys.join(", "));
            let size_ptr = self.new_reg();
            out.push_str(&format!(
                "  {} = getelementptr {}, {}* null, i32 1\n",
                size_ptr, env_ty, env_ty
            ));
            let raw_size = self.new_reg();
            out.push_str(&format!(
                "  {} = ptrtoint {}* {} to i64\n",
                raw_size, env_ty, size_ptr
            ));
            let cmp = self.new_reg();
            out.push_str(&format!("  {} = icmp slt i64 {}, 8\n", cmp, raw_size));
            let alloc_size = self.new_reg();
            out.push_str(&format!(
                "  {} = select i1 {}, i64 8, i64 {}\n",
                alloc_size, cmp, raw_size
            ));
            out.push_str(&format!(
                "  {} = call i8* @agni_env_alloc(i64 {})\n",
                env_raw, alloc_size
            ));
            let env_typed = self.new_reg();
            out.push_str(&format!(
                "  {} = bitcast i8* {} to {}*\n",
                env_typed, env_raw, env_ty
            ));
            for (i, (addr, ty)) in slots.iter().enumerate() {
                let val = self.emit_capture_value(ty, addr, out)?;
                let field_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                    field_ptr, env_ty, env_ty, env_typed, i
                ));
                self.store_value(ty, &val, &field_ptr, out)?;
            }
            Some(env_ty)
        };

        let task_name = format!("agni_task.{}", self.task_counter);
        self.task_counter += 1;
        let signature = format!("define internal i8* @{}(i8* %env)", task_name);
        let task_text = self.emit_function(
            signature,
            FnKind::Task,
            &result_ty,
            body,
            |cg, t_locals, t_out| {
                if let Some(env_ty) = env_ty.as_ref() {
                    let env = cg.new_reg();
                    t_out.push_str(&format!("  {} = bitcast i8* %env to {}*\n", env, env_ty));
                    let mut addrs = Vec::new();
                    for (i, (_, ty)) in slots.iter().enumerate() {
                        let field_ptr = cg.new_reg();
                        t_out.push_str(&format!(
                            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 {}\n",
                            field_ptr, env_ty, env_ty, env, i
                        ));
                        let val = cg.load_value(ty, &field_ptr, t_out);
                        let a = cg.alloca(ty);
                        cg.store_value(ty, &val, &a, t_out)?;
                        addrs.push(a);
                    }
                    for (name, idx) in &name_slots {
                        t_locals.insert(name.clone(), (addrs[*idx].clone(), slots[*idx].1.clone()));
                    }
                }
                // L'environnement (heap) est déballé : libération immédiate
                t_out.push_str("  call void @agni_env_free(i8* %env)\n");
                Ok(())
            },
        )?;
        self.aux_functions.push_str(&task_text);

        let handle = self.new_reg();
        let result_size = self.layout_size_and_align(&result_ty)?.0.max(1);
        out.push_str(&format!(
            "  {} = call i8* @agni_task_spawn(i8* bitcast (i8* (i8*)* @{} to i8*), i8* {}, i64 {})\n",
            handle, task_name, env_raw, result_size
        ));
        if let Some(t) = task_var {
            let handle_ty = Type::Pratijna(Box::new(result_ty));
            let slot = self.alloca(&handle_ty);
            out.push_str(&format!("  store i8* {}, i8** {}, align 8\n", handle, slot));
            locals.insert(t.to_string(), (slot, handle_ty));
        }
        Ok(())
    }

    /// Évalue une expression de type नाडी (canal) : pointeur `i8*`.
    fn generate_channel(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<String, Diag> {
        let (ch, ty) = self.generate_expr(expr, locals, out)?;
        if ty != Type::Nadi {
            return Err(format!("Un canal नाडी (nadi) est attendu, trouvé {}", ty));
        }
        Ok(ch)
    }

    /// Génère l'appel au push dynamique (योजय / yojaya / push) sur une श्रेणी :
    /// variable locale croissante (pile propre, jamais de recopie) ou champ de
    /// `रूपम्` (pile commune, champ mis à jour en cas de recopie).
    fn generate_shreni_push(
        &mut self,
        object: &Expr,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        if args.len() != 1 {
            return Err(
                "La méthode 'योजय' (yojaya / push) attend exactement un argument".to_string(),
            );
        }
        enum PushTarget {
            OwnStack(i64),
            FieldSlot(String),
            RootField(i64, String),
            Inline,
        }
        let (obj_val, obj_ty, target) = match object.kind() {
            ExprKind::Variable(name) => {
                let (slot, var_ty) = match locals.get(name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                let obj_val = self.load_value(&var_ty, &slot, out);
                if matches!(var_ty, Type::BoundedArray(_, _) | Type::DynBoundedArray(_)) {
                    (obj_val, var_ty, PushTarget::Inline)
                } else {
                    let stack_id = self
                        .ctx
                        .growable_slots
                        .get(&slot)
                        .map(|(id, _)| *id)
                        .ok_or_else(|| {
                            format!(
                                "Erreur interne du compilateur : la variable '{}' n'a pas de pile propre pour 'योजय'",
                                name
                            )
                        })?;
                    (obj_val, var_ty, PushTarget::OwnStack(stack_id))
                }
            }
            ExprKind::FieldAccess {
                object: f_obj,
                field,
            } => {
                let (obj_ptr, struct_name) = self.generate_struct_ptr(f_obj, locals, out)?;
                let (f_ptr, f_ty) = self.field_ptr(&obj_ptr, &struct_name, field, out)?;
                let obj_val = self.load_value(&f_ty, &f_ptr, out);
                // Structure racine (P3) : push direct sur la pile propre du
                // champ, seulement pour une instance enregistrée (variable
                // locale initialisée par un littéral racine). Tout autre
                // accès (référence, champ imbriqué, réaffectation du champ)
                // retombe sur le chemin générique par champ, qui recopie sur
                // la pile commune si besoin.
                let is_root_field = self
                    .struct_map
                    .get(&struct_name)
                    .is_some_and(|info| info.root)
                    && matches!(f_ty, Type::Shreni(_) | Type::GrowShrinkArray(_));
                let entry = if is_root_field {
                    self.ctx
                        .root_instance_stacks
                        .get(&obj_ptr)
                        .and_then(|fields| fields.get(field))
                        .cloned()
                } else {
                    None
                };
                if let Some((stack_id, _)) = entry {
                    (obj_val, f_ty, PushTarget::RootField(stack_id, f_ptr))
                } else {
                    if is_root_field {
                        // Push par un chemin non enregistré (référence,
                        // imbrication) : le chemin générique peut déplacer le
                        // stockage du champ ; les piles propres enregistrées
                        // pour ce nom de champ ne décrivent plus rien de sûr
                        // (régression 1.4.2 de la revue du 12/12).
                        self.forget_root_instance_field_anywhere(field);
                    }
                    (obj_val, f_ty, PushTarget::FieldSlot(f_ptr))
                }
            }
            other => {
                return Err(format!(
                    "Erreur interne du compilateur : cible de 'योजय' non supportée : {:?}",
                    other
                ));
            }
        };
        let (elem_ty, bounded_cap) = match &obj_ty {
            Type::Shreni(e) | Type::GrowShrinkArray(e) => ((**e).clone(), None),
            Type::BoundedArray(e, k) => ((**e).clone(), Some(*k)),
            Type::DynBoundedArray(e) => ((**e).clone(), None),
            other => {
                return Err(format!(
                    "La méthode 'योजय' (yojaya / push) s'applique à une श्रेणi (tableau), trouvé '{}'",
                    other
                ));
            }
        };
        let elem_ty = &elem_ty;
        let dyn_bounded = matches!(obj_ty, Type::DynBoundedArray(_));
        let (val, val_ty) = self.generate_expr(&args[0], locals, out)?;
        let val = match self.try_shreni_convert(val.clone(), &val_ty, elem_ty, out) {
            Some(r) => r?,
            None => self.coerce(val, &args[0], &val_ty, elem_ty, out)?,
        };
        let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
        let (old_len, new_ptr) = if dyn_bounded {
            // Dyn-borné : en-tête en place, jamais de recopie ; panic si
            // la longueur atteint la capacité runtime. Défense identique à
            // la voie bornée statique ci-dessous : le GEP d'écriture n'est
            // pas vérifié, un en-tête incohérent (`len` négatif) deviendrait
            // une écriture arbitraire.
            let len = self.new_reg();
            out.push_str(&format!(
                "  {} = call i64 @agni_array_len(i64* {})\n",
                len, obj_val
            ));
            let cap = self.dyn_header_cap(&obj_val, out);
            let over = self.new_reg();
            out.push_str(&format!("  {} = icmp sge i64 {}, {}\n", over, len, cap));
            let neg = self.new_reg();
            out.push_str(&format!("  {} = icmp slt i64 {}, 0\n", neg, len));
            let bad = self.new_reg();
            out.push_str(&format!("  {} = or i1 {}, {}\n", bad, over, neg));
            self.emit_panic_if(
                &bad,
                "push (योजय) : capacité du tableau borné dépassée",
                out,
            );
            (len, obj_val.clone())
        } else if let Some(cap) = bounded_cap {
            // Borné : en-tête en place, jamais de recopie ; panic si pleine.
            // `len` négatif ne doit jamais arriver (les gardes de `resize`
            // l'interdisent) ; la comparaison signée seule suffirait à
            // l'interdire, mais défendre ici aussi `len < 0` verrouille la
            // classe entière : le GEP d'écriture plus bas n'est PAS vérifié
            // et un en-tête incohérent deviendrait une écriture arbitraire.
            let len = self.bounded_header_len(&obj_val, &obj_ty, out);
            let over = self.new_reg();
            out.push_str(&format!("  {} = icmp sge i64 {}, {}\n", over, len, cap));
            let neg = self.new_reg();
            out.push_str(&format!("  {} = icmp slt i64 {}, 0\n", neg, len));
            let bad = self.new_reg();
            out.push_str(&format!("  {} = or i1 {}, {}\n", bad, over, neg));
            self.emit_panic_if(
                &bad,
                "push (योजय) : capacité du tableau borné dépassée",
                out,
            );
            (len, obj_val.clone())
        } else {
            let old_len = self.new_reg();
            out.push_str(&format!(
                "  {} = call i64 @agni_array_len(i64* {})\n",
                old_len, obj_val
            ));
            let new_ptr = self.new_reg();
            match &target {
                PushTarget::OwnStack(stack_id) | PushTarget::RootField(stack_id, _) => {
                    out.push_str(&format!(
                        "  {} = call i64* @agni_array_push_id(i64 {}, i64* {}, i64 {})\n",
                        new_ptr, stack_id, obj_val, elem_size
                    ));
                }
                _ => {
                    out.push_str(&format!(
                        "  {} = call i64* @agni_array_push(i64* {}, i64 {})\n",
                        new_ptr, obj_val, elem_size
                    ));
                }
            }
            (old_len, new_ptr)
        };
        // `old_len` (< nouvelle longueur) est valide par construction.
        let dst = if dyn_bounded {
            self.dyn_elem_ptr_unchecked(&new_ptr, &old_len, elem_ty, out)
        } else {
            self.emit_array_element_ptr_unchecked(&new_ptr, &old_len, elem_ty, out)
        };
        // `store_value` couvre scalaires, agrégats par copie (Custom,
        // tableau fixe, borné) et tranches — pas seulement les structures.
        self.store_value(elem_ty, &val, &dst, out)?;
        if dyn_bounded {
            let next = self.new_reg();
            out.push_str(&format!("  {} = add i64 {}, 1\n", next, old_len));
            self.dyn_store_len(&obj_val, &next, out);
        }
        if bounded_cap.is_some() {
            let next = self.new_reg();
            out.push_str(&format!("  {} = add i64 {}, 1\n", next, old_len));
            let bc = self.new_reg();
            out.push_str(&format!(
                "  {} = bitcast {}* {} to i64*\n",
                bc,
                self.llvm_type(&obj_ty),
                obj_val
            ));
            out.push_str(&format!("  store i64 {}, i64* {}, align 8\n", next, bc));
        }
        if bounded_cap.is_none() && !dyn_bounded {
            let store_back = match &target {
                PushTarget::FieldSlot(f) => Some(f.clone()),
                PushTarget::RootField(_, f) => Some(f.clone()),
                _ => None,
            };
            if let Some(f_ptr) = store_back {
                out.push_str(&format!(
                    "  store i64* {}, i64** {}, align 8\n",
                    new_ptr, f_ptr
                ));
            }
        }
        Ok((new_ptr, obj_ty))
    }

    /// Rétrécissement d'une `श्रेणी` (P2 vague 2) : `pop` rend le dernier
    /// élément, `clear`/`resize` rendent le tableau — via le helper runtime
    /// `agni_array_set_len` (la pile propriétaire est localisée à
    /// l'exécution ; une recopie peut changer l'en-tête, d'où la réécriture
    /// du slot/la du champ dans tous les cas).
    fn generate_shreni_shrink(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        enum ShrinkTarget {
            VarSlot(String),
            FieldSlot(String),
        }
        let (obj_val, obj_ty, target) = match object.kind() {
            ExprKind::Variable(name) => {
                let (slot, var_ty) = match locals.get(name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                let obj_val = self.load_value(&var_ty, &slot, out);
                (obj_val, var_ty, ShrinkTarget::VarSlot(slot))
            }
            ExprKind::FieldAccess {
                object: f_obj,
                field,
            } => {
                let (obj_ptr, struct_name) = self.generate_struct_ptr(f_obj, locals, out)?;
                let (f_ptr, f_ty) = self.field_ptr(&obj_ptr, &struct_name, field, out)?;
                let obj_val = self.load_value(&f_ty, &f_ptr, out);
                (obj_val, f_ty, ShrinkTarget::FieldSlot(f_ptr))
            }
            other => {
                return Err(format!(
                    "Erreur interne du compilateur : cible de '{}' non supportée : {:?}",
                    method, other
                ));
            }
        };
        if let Type::DynBoundedArray(elem_ty) = &obj_ty {
            // Dyn-borné : en-têtes runtime (len slot 0, cap slot 1),
            // décalage éléments 16, adresse stable.
            let elem_ty = (**elem_ty).clone();
            let len_reg = self.new_reg();
            out.push_str(&format!(
                "  {} = call i64 @agni_array_len(i64* {})\n",
                len_reg, obj_val
            ));
            match method {
                "pop" => {
                    let is_empty = self.new_reg();
                    out.push_str(&format!("  {} = icmp eq i64 {}, 0\n", is_empty, len_reg));
                    self.emit_panic_if(
                        &is_empty,
                        "pop() sur un tableau borné vide (rétrécissement impossible)",
                        out,
                    );
                    let idx = self.new_reg();
                    out.push_str(&format!("  {} = sub i64 {}, 1\n", idx, len_reg));
                    let elem_ptr = self.dyn_elem_ptr_unchecked(&obj_val, &idx, &elem_ty, out);
                    let val = self.load_value(&elem_ty, &elem_ptr, out);
                    self.dyn_store_len(&obj_val, &idx, out);
                    return Ok((val, elem_ty));
                }
                "clear" => {
                    self.dyn_store_len(&obj_val, "0", out);
                    return Ok((obj_val.clone(), obj_ty.clone()));
                }
                _ => {
                    // resize : borné par la capacité runtime. Garde négatif
                    // identique à la voie `T[..k]` ci-dessous (un `n < 0`
                    // empoisonnerait l'en-tête, puis les push écriraient
                    // hors du stockage).
                    let (n_raw, n_ty) = self.generate_expr(&args[0], locals, out)?;
                    let n = self.emit_convert(&n_raw, &n_ty, &Type::Int(IntKind::I64), out)?;
                    let neg = self.new_reg();
                    out.push_str(&format!("  {} = icmp slt i64 {}, 0\n", neg, n));
                    self.emit_panic_if(&neg, "resize : nouvelle longueur négative", out);
                    let cap_reg = self.dyn_header_cap(&obj_val, out);
                    let over = self.new_reg();
                    out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", over, n, cap_reg));
                    self.emit_panic_if(
                        &over,
                        "resize : nouvelle longueur au-delà de la capacité du tableau borné",
                        out,
                    );
                    let growing = self.new_reg();
                    out.push_str(&format!(
                        "  {} = icmp sgt i64 {}, {}\n",
                        growing, n, len_reg
                    ));
                    let grow_lbl = self.new_label("dynbound.grow");
                    let done_lbl = self.new_label("dynbound.growdone");
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        growing, grow_lbl, done_lbl
                    ));
                    out.push_str(&format!("{}:\n", grow_lbl));
                    let zero_val: String = match &elem_ty {
                        // Les poignées (`T[]`, `T[..]`) valent leur pointeur :
                        // la valeur par défaut nulle, jamais l'adresse d'un alloca.
                        Type::Custom(_)
                        | Type::FixedArray(_, _)
                        | Type::BoundedArray(_, _)
                        | Type::Slice(_) => {
                            let tmp = self.alloca(&elem_ty);
                            let ty_str = self.llvm_type(&elem_ty);
                            out.push_str(&format!(
                                "  store {} zeroinitializer, {}* {}\n",
                                ty_str, ty_str, tmp
                            ));
                            tmp
                        }
                        _ => self.default_value(&elem_ty).to_string(),
                    };
                    let diff = self.new_reg();
                    out.push_str(&format!("  {} = sub i64 {}, {}\n", diff, n, len_reg));
                    let elem_c = elem_ty.clone();
                    let obj_c = obj_val.clone();
                    let len_c = len_reg.clone();
                    self.emit_counted_loop(&diff, out, &mut |cg, idx, out| {
                        let pos = cg.new_reg();
                        out.push_str(&format!("  {} = add i64 {}, {}\n", pos, len_c, idx));
                        let dst = cg.dyn_elem_ptr_unchecked(&obj_c, &pos, &elem_c, out);
                        cg.store_value(&elem_c, &zero_val, &dst, out)?;
                        Ok(())
                    })?;
                    out.push_str(&format!("  br label %{}\n", done_lbl));
                    out.push_str(&format!("{}:\n", done_lbl));
                    self.dyn_store_len(&obj_val, &n, out);
                    return Ok((obj_val.clone(), obj_ty.clone()));
                }
            }
        }
        if let Type::BoundedArray(elem_ty, cap) = &obj_ty {
            let elem_ty = (**elem_ty).clone();
            let cap = *cap;
            let len_reg = self.bounded_header_len(&obj_val, &obj_ty, out);
            match method {
                "pop" => {
                    let is_empty = self.new_reg();
                    out.push_str(&format!("  {} = icmp eq i64 {}, 0\n", is_empty, len_reg));
                    self.emit_panic_if(
                        &is_empty,
                        "pop() sur un tableau borné vide (rétrécissement impossible)",
                        out,
                    );
                    let idx = self.new_reg();
                    out.push_str(&format!("  {} = sub i64 {}, 1\n", idx, len_reg));
                    let elem_ptr =
                        self.emit_array_element_ptr_unchecked(&obj_val, &idx, &elem_ty, out);
                    let val = self.load_value(&elem_ty, &elem_ptr, out);
                    self.bounded_store_header(&obj_val, &obj_ty, &idx, out);
                    return Ok((val, elem_ty));
                }
                "clear" => {
                    self.bounded_store_header(&obj_val, &obj_ty, "0", out);
                    return Ok((obj_val.clone(), obj_ty.clone()));
                }
                _ => {
                    // resize
                    let (n_raw, n_ty) = self.generate_expr(&args[0], locals, out)?;
                    let n = self.emit_convert(&n_raw, &n_ty, &Type::Int(IntKind::I64), out)?;
                    // Un `n` négatif passerait le garde de capacité et
                    // empoisonnerait l'en-tête (`len` négatif) : tout push
                    // ultérieur écrirait hors du stockage (GEP à index
                    // négatif, sans panic). Même garde que le runtime pour
                    // les श्रेणी (`agni_array_set_len`).
                    let neg = self.new_reg();
                    out.push_str(&format!("  {} = icmp slt i64 {}, 0\n", neg, n));
                    self.emit_panic_if(&neg, "resize : nouvelle longueur négative", out);
                    let over = self.new_reg();
                    out.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", over, n, cap));
                    self.emit_panic_if(
                        &over,
                        "resize : nouvelle longueur au-delà de la capacité du tableau borné",
                        out,
                    );
                    let growing = self.new_reg();
                    out.push_str(&format!(
                        "  {} = icmp sgt i64 {}, {}\n",
                        growing, n, len_reg
                    ));
                    let grow_lbl = self.new_label("bounded.grow");
                    let done_lbl = self.new_label("bounded.growdone");
                    out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        growing, grow_lbl, done_lbl
                    ));
                    out.push_str(&format!("{}:\n", grow_lbl));
                    let zero_val: String = match &elem_ty {
                        Type::Custom(_)
                        | Type::FixedArray(_, _)
                        | Type::BoundedArray(_, _)
                        | Type::Slice(_) => {
                            let tmp = self.alloca(&elem_ty);
                            let ty_str = self.llvm_type(&elem_ty);
                            out.push_str(&format!(
                                "  store {} zeroinitializer, {}* {}\n",
                                ty_str, ty_str, tmp
                            ));
                            tmp
                        }
                        _ => self.default_value(&elem_ty).to_string(),
                    };
                    let diff = self.new_reg();
                    out.push_str(&format!("  {} = sub i64 {}, {}\n", diff, n, len_reg));
                    let elem_c = elem_ty.clone();
                    let obj_c = obj_val.clone();
                    let len_c = len_reg.clone();
                    self.emit_counted_loop(&diff, out, &mut |cg, idx, out| {
                        let pos = cg.new_reg();
                        out.push_str(&format!("  {} = add i64 {}, {}\n", pos, len_c, idx));
                        let dst = cg.emit_array_element_ptr_unchecked(&obj_c, &pos, &elem_c, out);
                        cg.store_value(&elem_c, &zero_val, &dst, out)?;
                        Ok(())
                    })?;
                    out.push_str(&format!("  br label %{}\n", done_lbl));
                    out.push_str(&format!("{}:\n", done_lbl));
                    self.bounded_store_header(&obj_val, &obj_ty, &n, out);
                    return Ok((obj_val.clone(), obj_ty.clone()));
                }
            }
        }
        let (Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty)) = &obj_ty else {
            return Err(format!(
                "Méthode '{}' inattendue sur '{}' (rétrécissement d'une श्रेणी attendu)",
                method, obj_ty
            ));
        };
        let elem_ty = (**elem_ty).clone();
        let (elem_size, _) = self.layout_size_and_align(&elem_ty)?;
        let len_reg = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64 @agni_array_len(i64* {})\n",
            len_reg, obj_val
        ));
        let mut popped: Option<(String, Type)> = None;
        let new_len: String = if method == "pop" {
            let is_empty = self.new_reg();
            out.push_str(&format!("  {} = icmp eq i64 {}, 0\n", is_empty, len_reg));
            self.emit_panic_if(
                &is_empty,
                "pop() sur une श्रेणी vide (rétrécissement impossible)",
                out,
            );
            let idx = self.new_reg();
            out.push_str(&format!("  {} = sub i64 {}, 1\n", idx, len_reg));
            let elem_ptr = self.emit_array_element_ptr_unchecked(&obj_val, &idx, &elem_ty, out);
            let val = self.load_value(&elem_ty, &elem_ptr, out);
            popped = Some((val, elem_ty.clone()));
            idx
        } else if method == "clear" {
            "0".to_string()
        } else {
            // resize
            let (n_raw, n_ty) = self.generate_expr(&args[0], locals, out)?;
            self.emit_convert(&n_raw, &n_ty, &Type::Int(IntKind::I64), out)?
        };
        let new_ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64* @agni_array_set_len(i64* {}, i64 {}, i64 {})\n",
            new_ptr, obj_val, new_len, elem_size
        ));
        match &target {
            ShrinkTarget::VarSlot(slot) | ShrinkTarget::FieldSlot(slot) => {
                out.push_str(&format!(
                    "  store i64* {}, i64** {}, align 8\n",
                    new_ptr, slot
                ));
            }
        }
        Ok(popped.unwrap_or((new_ptr, obj_ty)))
    }

    // =====================================================================
    // Arithmétique vérifiée
    // =====================================================================

    /// Émet un appel de panique runtime (🔥 अग्नि-प्रमाद) suivi de `unreachable`.
    /// Doit être appelé à l'intérieur d'un bloc de panique dédié.
    fn emit_panic(&mut self, msg: &str, out: &mut String) {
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

    /// Branche vers un bloc de panique si `cond` (i1) est vrai ; la génération
    /// se poursuit dans le bloc de continuation.
    fn emit_panic_if(&mut self, cond: &str, msg: &str, out: &mut String) {
        let panic_lbl = self.new_label("panic");
        let cont_lbl = self.new_label("cont");
        out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n",
            cond, panic_lbl, cont_lbl
        ));
        out.push_str(&format!("{}:\n", panic_lbl));
        self.emit_panic(msg, out);
        out.push_str(&format!("{}:\n", cont_lbl));
    }

    /// `+ - *` vérifiés (mode debug) sur un entier signé, via
    /// `@llvm.s*.with.overflow.iN` à la largeur de l'opération. Les entiers non
    /// signés bouclent par définition et ne sont jamais vérifiés.
    fn generate_checked_add_sub_mul(
        &mut self,
        op: &BinOp,
        l_val: &str,
        r_val: &str,
        k: IntKind,
        out: &mut String,
    ) -> String {
        let (intrinsic, op_label) = match op {
            BinOp::Add => ("sadd", "addition"),
            BinOp::Sub => ("ssub", "soustraction"),
            _ => ("smul", "multiplication"),
        };
        let bits = k.bits();
        self.overflow_intrinsics.insert((intrinsic, bits));
        let pair = self.new_reg();
        out.push_str(&format!(
            "  {pair} = call {{ i{bits}, i1 }} @llvm.{intrinsic}.with.overflow.i{bits}(i{bits} {l_val}, i{bits} {r_val})\n",
        ));
        let val = self.new_reg();
        out.push_str(&format!(
            "  {val} = extractvalue {{ i{bits}, i1 }} {pair}, 0\n"
        ));
        let ov = self.new_reg();
        out.push_str(&format!(
            "  {ov} = extractvalue {{ i{bits}, i1 }} {pair}, 1\n"
        ));
        let msg = if k == IntKind::I64 {
            format!("Débordement arithmétique : {op_label} de पूर्णाङ्कः (i64) hors limites")
        } else {
            format!(
                "Débordement arithmétique : {op_label} d'entier {} hors limites",
                k.name()
            )
        };
        self.emit_panic_if(&ov, &msg, out);
        val
    }

    /// `/ %` : gardes TOUJOURS émises (release inclus) contre la division par
    /// zéro et, sur un signé, MIN / -1 (comportement indéfini en LLVM, SIGFPE
    /// sur x86), puis `sdiv` / `srem` ou `udiv` / `urem` selon le signe.
    fn generate_checked_div(
        &mut self,
        op: &BinOp,
        l_val: &str,
        r_val: &str,
        k: IntKind,
        out: &mut String,
    ) -> String {
        let (op_label, signed_instr, unsigned_instr) = match op {
            BinOp::Div => ("division", "sdiv", "udiv"),
            _ => ("modulo", "srem", "urem"),
        };
        let ty = k.llvm();
        let what = if k == IntKind::I64 {
            "de पूर्णाङ्कः (i64)".to_string()
        } else {
            format!("d'entier {}", k.name())
        };
        let zero = self.new_reg();
        out.push_str(&format!("  {} = icmp eq {} {}, 0\n", zero, ty, r_val));
        self.emit_panic_if(
            &zero,
            &format!("Division par zéro : {op_label} {what}"),
            out,
        );

        if k.is_signed() {
            let is_min = self.new_reg();
            out.push_str(&format!(
                "  {} = icmp eq {} {}, {}\n",
                is_min,
                ty,
                l_val,
                k.min()
            ));
            let is_neg1 = self.new_reg();
            out.push_str(&format!("  {} = icmp eq {} {}, -1\n", is_neg1, ty, r_val));
            let bad = self.new_reg();
            out.push_str(&format!("  {} = and i1 {}, {}\n", bad, is_min, is_neg1));
            let detail = if k == IntKind::I64 {
                "(i64.MIN / -1)"
            } else {
                "(MIN / -1)"
            };
            self.emit_panic_if(
                &bad,
                &format!("Débordement arithmétique : {op_label} {what} hors limites {detail}"),
                out,
            );
        }

        let instr = if k.is_signed() {
            signed_instr
        } else {
            unsigned_instr
        };
        let res = self.new_reg();
        out.push_str(&format!(
            "  {} = {} {} {}, {}\n",
            res, instr, ty, l_val, r_val
        ));
        res
    }

    // =====================================================================
    // Expressions
    // =====================================================================

    /// Évalue une expression. Pour une valeur रूपम् / जाति, renvoie un
    /// POINTEUR vers son stockage (variable, champ, élément, ou temporaire
    /// hoisté) : le consommateur copie s'il doit posséder la valeur.
    fn generate_expr(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        // Une erreur interne désigne l'expression qui la provoque.
        let _span = crate::diag::enter(expr.span);
        match expr.kind() {
            // `null` hors contexte typé : pseudo-type référence optionnelle
            // vers i64 ; les sites typés passent par generate_expr_for_target.
            ExprKind::Null => Ok((
                "null".to_string(),
                Type::Ref {
                    pointee: Box::new(Type::Int(IntKind::I64)),
                    is_const: false,
                    optional: true,
                },
            )),
            ExprKind::Number(val) => Ok((val.to_string(), Type::Int(IntKind::I64))),
            // `मात्रा(T)` / `sizeof(T)` : taille en octets, constante entière.
            ExprKind::SizeOf { ty } => {
                let (size, _align) = self.layout_size_and_align(ty)?;
                Ok((size.to_string(), Type::Int(IntKind::I64)))
            }
            // `विस्थापनम्(T, champ)` / `offsetof(T, champ)` : décalage du champ,
            // constante entière.
            ExprKind::OffsetOf { ty, field } => {
                let struct_name = match ty {
                    Type::Custom(name) => explicit_global(name),
                    other => {
                        return Err(format!(
                            "विस्थापनम् (offsetof) : structure attendue, trouvé '{}'",
                            other
                        ));
                    }
                };
                let offset = self.layout_field_offset(struct_name, field)?;
                Ok((offset.to_string(), Type::Int(IntKind::I64)))
            }
            ExprKind::BigInt(val) => Ok((val.to_string(), Type::Int(IntKind::U64))),
            ExprKind::FloatLit { value, .. } => {
                Ok((format_llvm_float(*value), Type::Float(FloatKind::F64)))
            }
            ExprKind::Cast { expr, ty, checked } => {
                self.generate_cast(expr, ty, *checked, locals, out)
            }
            ExprKind::BoolLit(b) => Ok((if *b { "1" } else { "0" }.to_string(), Type::Satyam)),
            ExprKind::StringLit(s) => {
                // Littéral = `const u8[:]` statique (étape 11) : vue sur le
                // global NUL-terminé (l'octet 0 final sert les API C).
                let idx = self.get_or_create_string(s);
                let (_, byte_len) = escape_llvm_string(s);
                let data_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds [{} x i8], [{} x i8]* @str.{}, i32 0, i32 0\n",
                    data_ptr,
                    byte_len + 1,
                    byte_len + 1,
                    idx
                ));
                let slice_ty = Type::Slice(Box::new(Type::Int(IntKind::U8)));
                let slot = self.alloca(&slice_ty);
                let slice_ty_str = self.llvm_type(&slice_ty);
                let p0 = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    p0, slice_ty_str, slice_ty_str, slot
                ));
                out.push_str(&format!(
                    "  store i8* {}, i8** {}, align 8\n",
                    data_ptr, p0
                ));
                let p1 = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1\n",
                    p1, slice_ty_str, slice_ty_str, slot
                ));
                out.push_str(&format!(
                    "  store i64 {}, i64* {}, align 8\n",
                    byte_len, p1
                ));
                Ok((slot, slice_ty))
            }
            ExprKind::Variable(name) => {
                // Constante globale `नित्यम्` / `const` : sa valeur est
                // substituée. Résolue dans l'espace courant, puis global
                // (`::nom`, ou `ns::nom` déjà qualifié : global seulement),
                // comme au typage.
                let global = explicit_global(name);
                let qualified = if name.starts_with("::") || global.contains("::") {
                    None
                } else {
                    Some(qname(self.current_namespace.as_deref(), global))
                };
                let found = qualified
                    .as_deref()
                    .and_then(|k| self.const_values.get(k))
                    .or_else(|| self.const_values.get(global));
                if let Some((value, ty)) = found {
                    return Ok((value.clone(), ty.clone()));
                }
                // Fonction nommée comme valeur `vidhi` (P2 vague 6) :
                // pointeur de la fonction, transporté en `i8*`.
                let fn_found = if locals.contains_key(name) {
                    None
                } else {
                    qualified
                        .as_deref()
                        .and_then(|k| self.fn_sigs.get(k).map(|s| (k.to_string(), s.clone())))
                        .or_else(|| {
                            self.fn_sigs
                                .get(global)
                                .map(|s| (global.to_string(), s.clone()))
                        })
                };
                if let Some((key, sig)) = fn_found {
                    let r = self.new_reg();
                    let fnty = self.fn_pointer_type(&sig.params, &sig.return_type);
                    out.push_str(&format!(
                        "  {} = bitcast {}* @{} to i8*\n",
                        r,
                        fnty,
                        self.fn_symbol(&key)
                    ));
                    return Ok((
                        r,
                        Type::Vidhi {
                            params: sig.params,
                            ret: Box::new(sig.return_type),
                        },
                    ));
                }
                let (addr, var_ty) = match locals.get(name).cloned() {
                    Some(x) => x,
                    None => match self.global_slot_addr(name, out)? {
                        Some(x) => x,
                        None => {
                            return Err(format!("Variable non déclarée : '{}'", name));
                        }
                    },
                };
                let v = self.load_value(&var_ty, &addr, out);
                // Référence relative (P3) : offset -> pointeur présenté comme `T&`.
                if let Type::RelRef {
                    pointee: _,
                    bits: _,
                    signed: _,
                    pool,
                    is_const: _,
                } = &var_ty
                {
                    let (base, pool_ty, pool_val) = self.relref_pool(pool, locals, out)?;
                    return self.relref_to_ptr(&var_ty, &v, &base, Some((&pool_ty, pool_val.as_str())), out);
                }
                Ok((v, var_ty))
            }
            ExprKind::Idam => {
                let (reg, ty) =
                    IDAM_NAMES
                        .iter()
                        .find_map(|n| locals.get(*n))
                        .ok_or_else(|| {
                            "Utilisation de 'इदम्' / 'idam' hors d'une méthode".to_string()
                        })?;
                Ok((reg.clone(), ty.clone()))
            }
            ExprKind::StructInit { name, fields, .. } => {
                let info = self
                    .struct_map
                    .get(name)
                    .ok_or_else(|| format!("Structure inconnue '{}'", name))?
                    .clone();
                let s_ty = Type::Custom(name.clone());
                let tmp = self.alloca(&s_ty);
                // Champs manquants (rejetés par le typechecker) : mise à zéro
                if info
                    .fields
                    .iter()
                    .any(|(f, _)| !fields.iter().any(|(n, _)| n == f))
                {
                    let ty_str = self.llvm_type(&s_ty);
                    out.push_str(&format!(
                        "  store {} zeroinitializer, {}* {}\n",
                        ty_str, ty_str, tmp
                    ));
                }
                // Évaluation dans l'ordre du source
                for (f_name, f_expr) in fields {
                    let (f_ptr, f_ty) = self.field_ptr(&tmp, name, f_name, out)?;
                    // Structure racine (P3) : littéral de champ croissant sur
                    // la pile propre du champ.
                    if info.root
                        && let Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty) = &f_ty
                        && let ExprKind::ArrayLit(elements) = f_expr.kind()
                    {
                        let elem_ty = (**elem_ty).clone();
                        let (stack_id, saved) = self.root_instance_stack(&tmp, f_name, out);
                        let (handle, _) = self.generate_growable_literal(
                            elements,
                            Some(elem_ty),
                            stack_id,
                            &saved,
                            locals,
                            out,
                        )?;
                        out.push_str(&format!(
                            "  store i64* {}, i64** {}, align 8\n",
                            handle, f_ptr
                        ));
                        continue;
                    }
                    let (val, _) = self.generate_expr_for_target(f_expr, &f_ty, locals, out)?;
                    self.store_value(&f_ty, &val, &f_ptr, out)?;
                }
                // Champs omis avec défaut (P2 vague 3) : générés dans
                // l'ordre de déclaration, au site d'instanciation.
                for (idx, (f_name, _)) in info.fields.iter().enumerate() {
                    if fields.iter().any(|(n, _)| n == f_name) {
                        continue;
                    }
                    if let Some(def) = &info.defaults[idx] {
                        let (f_ptr, f_ty) = self.field_ptr(&tmp, name, f_name, out)?;
                        let (val, _) =
                            self.generate_expr_for_target(def, &f_ty, locals, out)?;
                        self.store_value(&f_ty, &val, &f_ptr, out)?;
                    }
                }
                Ok((tmp, s_ty))
            }
            ExprKind::FieldAccess { object, field } => {
                let (obj_ptr, struct_name) = self.generate_struct_ptr(object, locals, out)?;
                let (f_ptr, f_ty) = self.field_ptr(&obj_ptr, &struct_name, field, out)?;
                // Référence relative en champ (P3) : offset -> pointeur présenté.
                if let Type::RelRef { pool, .. } = &f_ty {
                    let off = self.load_value(&f_ty, &f_ptr, out);
                    let (base, pool_info) = if pool.is_empty() {
                        (obj_ptr.clone(), None)
                    } else {
                        let (base, pool_ty, pool_val) = self.relref_pool(pool, locals, out)?;
                        (base, Some((pool_ty, pool_val)))
                    };
                    return self.relref_to_ptr(&f_ty, &off, &base, pool_info.as_ref().map(|(t, v)| (t, v.as_str())), out);
                }
                // Champ रूपम् / जाति embarqué : son adresse est sa valeur
                let v = self.load_value(&f_ty, &f_ptr, out);
                Ok((v, f_ty))
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                if is_len_method(method) {
                    let (obj_val, obj_ty) = self.generate_expr(object, locals, out)?;
                    let (obj_val, obj_ty) = self.deref_if_ref(obj_val, &obj_ty, out);
                    if let Type::FixedArray(_, k) = obj_ty {
                        return Ok((k.to_string(), Type::Int(IntKind::I64)));
                    }
                    if matches!(obj_ty, Type::BoundedArray(_, _)) {
                        let len = self.bounded_header_len(&obj_val, &obj_ty, out);
                        return Ok((len, Type::Int(IntKind::I64)));
                    }
                    if let Type::Slice(elem) = &obj_ty {
                        let (_, len) = self.slice_field_ptrs(&obj_val, elem, out);
                        return Ok((len, Type::Int(IntKind::I64)));
                    }
                    if matches!(obj_ty, Type::VarintArray(_)) {
                        let len_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_varint_len(i64* {})\n",
                            len_reg, obj_val
                        ));
                        return Ok((len_reg, Type::Int(IntKind::I64)));
                    }
                    if let Type::Shreni(_)
                        | Type::FrozenArray(_)
                        | Type::DynBoundedArray(_)
                        | Type::GrowShrinkArray(_) = obj_ty
                    {
                        let len_reg = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_array_len(i64* {})\n",
                            len_reg, obj_val
                        ));
                        return Ok((len_reg, Type::Int(IntKind::I64)));
                    }
                    return self.generate_method_call(obj_val, obj_ty, method, args, locals, out);
                }
                if is_cap_method(method) {
                    let (obj_val, obj_ty) = self.generate_expr(object, locals, out)?;
                    let (obj_val, obj_ty) = self.deref_if_ref(obj_val, &obj_ty, out);
                    match &obj_ty {
                        Type::FixedArray(_, k) => {
                            return Ok((k.to_string(), Type::Int(IntKind::I64)));
                        }
                        Type::BoundedArray(_, k) => {
                            return Ok((k.to_string(), Type::Int(IntKind::I64)));
                        }
                        Type::Slice(elem) => {
                            let (_, len) = self.slice_field_ptrs(&obj_val, elem, out);
                            return Ok((len, Type::Int(IntKind::I64)));
                        }
                        Type::VarintArray(_) => {
                            let len_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = call i64 @agni_varint_len(i64* {})\n",
                                len_reg, obj_val
                            ));
                            return Ok((len_reg, Type::Int(IntKind::I64)));
                        }
                        Type::DynBoundedArray(_) => {
                            let cap_reg = self.dyn_header_cap(&obj_val, out);
                            return Ok((cap_reg, Type::Int(IntKind::I64)));
                        }
                        Type::FrozenArray(_) => {
                            let len_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = call i64 @agni_array_len(i64* {})\n",
                                len_reg, obj_val
                            ));
                            return Ok((len_reg, Type::Int(IntKind::I64)));
                        }
                        Type::Shreni(elem_ty) | Type::GrowShrinkArray(elem_ty) => {
                            let (elem_size, _) = self.layout_size_and_align(elem_ty)?;
                            let cap_reg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = call i64 @agni_array_cap(i64* {}, i64 {})\n",
                                cap_reg, obj_val, elem_size
                            ));
                            return Ok((cap_reg, Type::Int(IntKind::I64)));
                        }
                        _ => {
                            return self.generate_method_call(
                                obj_val, obj_ty, method, args, locals, out,
                            )
                        }
                    }
                }
                // Rétrécissement/push des tableaux — sauf si le receveur
                // est statiquement une structure : une méthode de
                // structure nommée `clear`/`pop`/... (ex. Dictionary)
                // prime sur le dispatch tableau (P2 vague 17).
                let receiver_is_struct = match self.static_object_ty(object, locals) {
                    Some(Type::Ref { pointee, .. }) => matches!(*pointee, Type::Custom(_)),
                    Some(Type::Custom(_)) => true,
                    _ => false,
                };
                if is_shrink_method(method) && !receiver_is_struct {
                    return self.generate_shreni_shrink(object, method, args, locals, out);
                }
                if is_push_method(method) && !receiver_is_struct {
                    // Push dynamique : étend la श्रेणी et retourne le tableau étendu
                    return self.generate_shreni_push(object, args, locals, out);
                }
                let (obj_ptr, obj_ty) = self.generate_expr(object, locals, out)?;
                // UFCS (P2 vague 3) : pas de méthode de la structure → la
                // fonction de son espace de noms, receveur en premier
                // argument (généré une seule fois ci-dessus).
                if let Type::Custom(s_name) = &obj_ty
                    && !self
                        .method_map
                        .contains_key(&(s_name.clone(), method.to_string()))
                {
                    let ns = split_ns_prefix(s_name).map(|(n, _)| n);
                    let key = crate::resolve::qname(ns, method);
                    if let Some(sig) = self.fn_sigs.get(&key).cloned()
                        && !sig.params.is_empty()
                    {
                        let mut arg_parts = vec![format!(
                            "{} {}",
                            self.llvm_param_type(&sig.params[0]),
                            obj_ptr
                        )];
                        arg_parts.extend(
                            self.generate_args(args, &sig.params[1..], locals, out)?,
                        );
                        let result = self.emit_call(
                            &format!("@{}", self.fn_symbol(&key)),
                            &sig.return_type,
                            &arg_parts,
                            out,
                        );
                        self.emit_longret_check(locals, out)?;
                        return Ok(result);
                    }
                }
                self.generate_method_call(obj_ptr, obj_ty, method, args, locals, out)
            }
            ExprKind::Unary { op, expr } => {
                let (val, ty) = self.generate_expr(expr, locals, out)?;
                let (val, ty) = self.deref_if_ref(val, &ty, out);
                match (op, &ty) {
                    (UnOp::Neg, Type::Int(k)) if k.is_signed() => {
                        let llvm = k.llvm();
                        let name = k.name();
                        // Mode debug : -MIN déborde (aucun opposé positif)
                        if self.debug_checks {
                            let is_min = self.new_reg();
                            out.push_str(&format!(
                                "  {} = icmp eq {} {}, {}\n",
                                is_min,
                                llvm,
                                val,
                                k.min()
                            ));
                            let msg = if *k == IntKind::I64 {
                                "Débordement arithmétique : négation de पूर्णाङ्कः (i64) hors limites (-i64.MIN)"
                                    .to_string()
                            } else {
                                format!(
                                    "Débordement arithmétique : négation d'entier {name} hors limites (-MIN)"
                                )
                            };
                            self.emit_panic_if(&is_min, &msg, out);
                        }
                        let r = self.new_reg();
                        out.push_str(&format!("  {} = sub {llvm} 0, {}\n", r, val));
                        Ok((r, ty))
                    }
                    (UnOp::Neg, Type::Float(f)) => {
                        let r = self.new_reg();
                        out.push_str(&format!("  {} = fneg {} {}\n", r, f.llvm(), val));
                        Ok((r, ty))
                    }
                    (UnOp::Not, Type::Satyam) => {
                        let r = self.new_reg();
                        out.push_str(&format!("  {} = xor i1 {}, true\n", r, val));
                        Ok((r, ty))
                    }
                    (UnOp::Not, other) => Err(format!(
                        "Erreur interne : l'opérateur '!' sur un '{}'",
                        other
                    )),
                    // Complément à un : ~x == x ^ -1 (tous les bits inversés)
                    (UnOp::BitNot, Type::Int(k)) => {
                        let r = self.new_reg();
                        out.push_str(&format!("  {} = xor {} {}, -1\n", r, k.llvm(), val));
                        Ok((r, ty))
                    }
                    (UnOp::Neg, other) => Err(format!(
                        "L'opérateur '-' ne peut pas s'appliquer au type '{}'",
                        other
                    )),
                    (UnOp::BitNot, other) => Err(format!(
                        "L'opérateur '~' ne peut pas s'appliquer au type '{}'",
                        other
                    )),
                }
            }
            ExprKind::Block { stmts, has_value } => {
                self.generate_block_expression(stmts, *has_value, &mut locals.clone(), out)
            }
            ExprKind::Lambda { .. } => Err(
                "Erreur interne : lambda non soulevée par la monomorphisation".to_string(),
            ),
            ExprKind::CallValue { callee, args } => {
                self.generate_indirect_call(callee, args, locals, out)
            }
            ExprKind::ConstIf {
                cond,
                then_branch,
                else_branch,
            } => {
                let custom = |n: &str| self.custom_def(n);
                let types = crate::const_eval::ConstTypes { custom: &custom };
                match crate::const_eval::eval_const_truthy(
                    cond,
                    &self.const_val_map,
                    &types,
                ) {
                    Some(true) => self.generate_expr(then_branch, locals, out),
                    Some(false) => match else_branch {
                        Some(e) => self.generate_expr(e, locals, out),
                        None => Ok(("0".to_string(), Type::Shunyam)),
                    },
                    None => Err(
                        "Erreur interne : condition de 'const yadi' non constante au codegen"
                            .to_string(),
                    ),
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.generate_if_expression(
                cond,
                then_branch,
                else_branch.as_deref(),
                &mut locals.clone(),
                out,
            ),
            ExprKind::Match { expr, arms } => self.generate_match(expr, arms, locals, out),
            ExprKind::Range { .. } => Err(
                "Un intervalle (.. / ..=) n'a pas de valeur : il s'écrit dans l'en-tête d'une boucle 'प्रति' ou dans un motif"
                    .to_string(),
            ),
            ExprKind::TupleLit(_) => Err(
                "Un agrégat de retours multiples ne s'écrit que dans 'प्रतिगच्छ a, b;' ; déstructurez un appel avec `mana a, b = ...`"
                    .to_string(),
            ),
            ExprKind::Binary {
                op: op @ (BinOp::And | BinOp::Or),
                left,
                right,
            } => {
                // '&&' / '||' : évaluation court-circuitée (l'opérande droit
                // n'est évalué que si nécessaire, ex. `i < n && arr[i] > 0`).
                // Le résultat transite par un alloca i1 hoisté : pas besoin de
                // connaître le bloc courant pour un phi (l'opérande droit peut
                // lui-même ouvrir des blocs).
                let is_and = matches!(op, BinOp::And);
                let slot = self.alloca(&Type::Satyam);
                let (l_val, l_ty) = self.generate_expr(left, locals, out)?;
                let l_bool = self.emit_condition(l_val, &l_ty, out)?;
                out.push_str(&format!("  store i1 {}, i1* {}, align 1\n", l_bool, slot));
                let rhs_lbl = self.new_label(if is_and { "and.rhs" } else { "or.rhs" });
                let end_lbl = self.new_label(if is_and { "and.end" } else { "or.end" });
                let (on_true, on_false) = if is_and {
                    (&rhs_lbl, &end_lbl)
                } else {
                    (&end_lbl, &rhs_lbl)
                };
                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    l_bool, on_true, on_false
                ));
                out.push_str(&format!("{}:\n", rhs_lbl));
                let (r_val, r_ty) = self.generate_expr(right, locals, out)?;
                let r_bool = self.emit_condition(r_val, &r_ty, out)?;
                out.push_str(&format!("  store i1 {}, i1* {}, align 1\n", r_bool, slot));
                out.push_str(&format!("  br label %{}\n{}:\n", end_lbl, end_lbl));
                let res = self.new_reg();
                out.push_str(&format!("  {} = load i1, i1* {}, align 1\n", res, slot));
                if l_ty == Type::Int(IntKind::I64) && r_ty == Type::Int(IntKind::I64) {
                    // Opérandes entiers : résultat logique 0 / 1 en पूर्णाङ्कः
                    let ext = self.new_reg();
                    out.push_str(&format!("  {} = zext i1 {} to i64\n", ext, res));
                    Ok((ext, Type::Int(IntKind::I64)))
                } else {
                    Ok((res, Type::Satyam))
                }
            }
            ExprKind::RefOf(inner) => {
                let (ptr, place_ty) = self.generate_place_ptr(inner, locals, out)?;
                // Lieu déjà de type référence (`&b.r`) : auto-déréférencement,
                // la référence du lieu elle-même.
                if matches!(place_ty, Type::Ref { .. }) {
                    return Ok((ptr, place_ty));
                }
                Ok((
                    ptr,
                    Type::Ref {
                        pointee: Box::new(place_ty),
                        is_const: false,
                        optional: false,
                    },
                ))
            }
            ExprKind::Binary { op, left, right } => {
                let (l_val, l_ty) = self.generate_expr(left, locals, out)?;
                let (r_val, r_ty) = self.generate_expr(right, locals, out)?;
                // Accès transparent (étape 9) — sauf `.==` / `.!=`, qui
                // comparent les pointeurs de référence eux-mêmes, et sauf
                // `== null` / `!= null` (comparaison au pointeur nul).
                let (l_val, l_ty, r_val, r_ty) = if matches!(op, BinOp::RefEq | BinOp::RefNe)
                    || (matches!(op, BinOp::Eq | BinOp::Ne)
                        && (matches!(left.kind(), ExprKind::Null)
                            || matches!(right.kind(), ExprKind::Null)))
                {
                        (l_val, l_ty, r_val, r_ty)
                    } else {
                        let (l_val, l_ty) = self.deref_if_ref(l_val, &l_ty, out);
                        let (r_val, r_ty) = self.deref_if_ref(r_val, &r_ty, out);
                        (l_val, l_ty, r_val, r_ty)
                    };
                self.generate_binary(
                    op,
                    Operand {
                        expr: left,
                        val: l_val,
                        ty: l_ty,
                    },
                    Operand {
                        expr: right,
                        val: r_val,
                        ty: r_ty,
                    },
                    out,
                )
            }
            ExprKind::Call {
                func,
                type_args,
                args,
            } => self.generate_call(func, type_args, args, locals, out),
            ExprKind::ArrayLit(elements) => {
                self.generate_array_literal(elements, None, locals, out)
            }
            ExprKind::RepeatLit { value, count } => {
                self.generate_repeat(value, count, None, locals, out)
            }
            ExprKind::IndexAccess { array, index } => {
                let (arr_val, arr_ty) = self.generate_expr(array, locals, out)?;
                let (arr_val, arr_ty) = self.deref_if_ref(arr_val, &arr_ty, out);
                // Tranche (étape 10) : index = intervalle.
                if let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = index.kind()
                {
                    return self.generate_slice_creation(
                        arr_val,
                        arr_ty,
                        start.as_deref(),
                        end.as_deref(),
                        *inclusive,
                        locals,
                        out,
                    );
                }
                let (elem_ty, fixed_container) = match &arr_ty {
                    Type::Shreni(e)
                    | Type::FrozenArray(e)
                    | Type::GrowShrinkArray(e) => ((**e).clone(), None),
                    Type::FixedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::BoundedArray(e, _) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::DynBoundedArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::VarintArray(e) => ((**e).clone(), Some(arr_ty.clone())),
                    Type::Slice(e) => ((**e).clone(), Some(arr_ty.clone())),
                    other => {
                        return Err(format!(
                            "L'indexation attend une श्रेणी (tableau), trouvé {}",
                            other
                        ));
                    }
                };
                let (idx_val, idx_ty) = self.generate_expr(index, locals, out)?;
                let idx_val =
                    self.emit_convert(&idx_val, &idx_ty, &Type::Int(IntKind::I64), out)?;
                // Motif save/restore : cf. `relref_to_ptr`.
                let saved_suppress = self.suppress_bounds;
                self.suppress_bounds = self.bound_proven(expr.span);
                let ptr = match &fixed_container {
                    Some(ct) => match ct {
                        Type::Slice(elem_ty) => {
                            let (base, len) = self.slice_field_ptrs(&arr_val, elem_ty, out);
                            self.emit_bounds_check(&idx_val, &len, out);
                            self.emit_elem_gep(&base, &idx_val, elem_ty, out)
                        }
                        Type::BoundedArray(elem_ty, _) => {
                            self.bounded_elem_ptr(&arr_val, ct, elem_ty, &idx_val, out)
                        }
                        Type::DynBoundedArray(elem_ty) => {
                            self.dyn_elem_ptr(&arr_val, &idx_val, elem_ty, out)
                        }
                        Type::VarintArray(_) => self.varint_elem_ptr(&arr_val, &idx_val, &elem_ty, out)?,
                        _ => self.emit_fixed_gep(&arr_val, ct, &idx_val, true, out),
                    },
                    None => self.emit_array_element_ptr(&arr_val, &idx_val, &elem_ty, out),
                };
                self.suppress_bounds = saved_suppress;
                // Pour une रूपम् / जाति / tableau fixe / tranche, on retourne
                // l'adresse de l'élément (pointeur), pas la valeur chargée.
                if matches!(
                    &elem_ty,
                    Type::Custom(_) | Type::FixedArray(_, _) | Type::Slice(_) | Type::BoundedArray(_, _)
                ) {
                    Ok((ptr, elem_ty))
                } else {
                    let elem_ty_str = self.llvm_type(&elem_ty);
                    let elem_align = llvm_align(&elem_ty);
                    let r = self.new_reg();
                    out.push_str(&format!(
                        "  {} = load {}, {}* {}, align {}\n",
                        r, elem_ty_str, elem_ty_str, ptr, elem_align
                    ));
                    Ok((r, elem_ty))
                }
            }
            ExprKind::EnumVariant {
                enum_name,
                variant,
                payload,
                ..
            } => {
                let v_idx = self
                    .enum_map
                    .get(enum_name)
                    .ok_or_else(|| format!("जाति inconnue '{}'", enum_name))?
                    .variants
                    .iter()
                    .position(|v| &v.name == variant)
                    .ok_or_else(|| {
                        format!(
                            "Variante inconnue '{}' pour la जाति '{}'",
                            variant, enum_name
                        )
                    })?;

                let payload_info = match payload {
                    Some(p) => {
                        // Conversion vers le type déclaré du payload (étape 11 :
                        // un littéral de chaîne y devient un tableau d'octets).
                        let declared = self
                            .enum_map
                            .get(enum_name)
                            .and_then(|d| d.variants[v_idx].payload_ty.clone());
                        match declared {
                            Some(pt) => {
                                let (val, _) =
                                    self.generate_expr_for_target(p, &pt, locals, out)?;
                                Some((val, pt))
                            }
                            None => {
                                let (val, ty) = self.generate_expr(p, locals, out)?;
                                Some((val, ty))
                            }
                        }
                    }
                    None => None,
                };

                let e_ty = Type::Custom(enum_name.clone());
                let enum_ty_str = self.llvm_type(&e_ty);
                let tmp = self.alloca(&e_ty);
                let tag_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    tag_ptr, enum_ty_str, enum_ty_str, tmp
                ));
                out.push_str(&format!(
                    "  store i64 {}, i64* {}, align 8\n",
                    v_idx, tag_ptr
                ));
                if let Some((val, p_ty)) = payload_info {
                    let (p_size, _) = self.layout_size_and_align(&p_ty)?;
                    if p_size > 0 {
                        let payload_ptr = self.emit_enum_payload_ptr(
                            enum_name,
                            &enum_ty_str,
                            &tmp,
                            &p_ty,
                            out,
                        )?;
                        self.store_value(&p_ty, &val, &payload_ptr, out)?;
                    }
                }
                Ok((tmp, e_ty))
            }
            ExprKind::Await(e) => {
                let (handle, ty) = self.generate_expr(e, locals, out)?;
                let elem_ty = match ty {
                    Type::Pratijna(elem) => *elem,
                    other => {
                        return Err(format!(
                            "'प्रतीक्षस्व' (pratikshasva / await) attend une प्रतिज्ञा (pratijna), trouvé {}",
                            other
                        ));
                    }
                };
                let elem_str = self.llvm_type(&elem_ty);
                let zero_size = self.layout_size_and_align(&elem_ty)?.0 == 0;
                let slot = if zero_size {
                    self.alloca(&Type::Int(IntKind::U8))
                } else {
                    self.alloca(&elem_ty)
                };
                let bc = if zero_size {
                    slot.clone()
                } else {
                    let bc = self.new_reg();
                    out.push_str(&format!(
                        "  {} = bitcast {}* {} to i8*\n",
                        bc, elem_str, slot
                    ));
                    bc
                };
                out.push_str(&format!(
                    "  call void @agni_task_await_into(i8* {}, i8* {})\n",
                    handle, bc
                ));
                let value = if zero_size {
                    "zeroinitializer".to_string()
                } else {
                    self.load_value(&elem_ty, &slot, out)
                };
                Ok((value, elem_ty))
            }
            ExprKind::ChanRecv(ch) => {
                let ch = self.generate_channel(ch, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!("  {} = call i64 @agni_nadi_recv(i8* {})\n", r, ch));
                Ok((r, Type::Int(IntKind::I64)))
            }
        }
    }

    /// Appel de méthode sur un objet déjà évalué (`obj` : pointeur vers la
    /// valeur, passé tel quel comme इदम्).
    /// Type statique d'un receveur-lieu sans l'évaluer (variable locale,
    /// champ, élément, déréférencement) : sert à décider si `push`/
    /// rétrécissement visent un tableau ou une méthode de structure.
    fn static_object_ty(&self, expr: &Expr, locals: &Locals) -> Option<Type> {
        match expr.kind() {
            ExprKind::Idam => IDAM_NAMES
                .iter()
                .find_map(|n| locals.get(*n))
                .map(|(_, t)| t.clone()),
            ExprKind::Variable(name) => locals.get(name).map(|(_, t)| t.clone()),
            ExprKind::FieldAccess { object, field } => {
                let obj_ty = self.static_object_ty(object, locals)?;
                let base = match &obj_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                let Type::Custom(name) = &base else {
                    return None;
                };
                let info = self.struct_map.get(crate::resolve::explicit_global(name))?;
                info.fields
                    .iter()
                    .find(|(fname, _)| fname == field)
                    .map(|(_, t)| t.clone())
            }
            ExprKind::IndexAccess { array, .. } => {
                let arr_ty = self.static_object_ty(array, locals)?;
                let base = match &arr_ty {
                    Type::Ref { pointee, .. } => (**pointee).clone(),
                    t => t.clone(),
                };
                match base {
                    Type::Shreni(e)
                    | Type::GrowShrinkArray(e)
                    | Type::FrozenArray(e)
                    | Type::DynBoundedArray(e)
                    | Type::VarintArray(e)
                    | Type::FixedArray(e, _)
                    | Type::Slice(e)
                    | Type::BoundedArray(e, _) => Some((*e).clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn generate_method_call(
        &mut self,
        obj: String,
        obj_ty: Type,
        method: &str,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        // Un retour longue distance peut être armé dans une méthode : le
        // cadre appelant doit le tester ensuite, comme après un appel simple.
        let result = self.generate_method_call_inner(obj, obj_ty, method, args, locals, out);
        if result.is_ok() {
            self.emit_longret_check(locals, out)?;
        }
        result
    }

    fn generate_method_call_inner(
        &mut self,
        obj: String,
        obj_ty: Type,
        method: &str,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let type_name = match &obj_ty {
            Type::Custom(n) => n.clone(),
            // Récepteur référence (étape 9) : `obj` est déjà le pointeur
            // de structure désigné.
            Type::Ref { pointee: inner, .. } => match &**inner {
                Type::Custom(n) => n.clone(),
                other => {
                    return Err(format!(
                        "Méthode '{}' appelée sur une valeur non-structure ({})",
                        method, other
                    ));
                }
            },
            other => {
                return Err(format!(
                    "Méthode '{}' appelée sur une valeur non-structure ({})",
                    method, other
                ));
            }
        };
        let m_info = self
            .method_map
            .get(&(type_name.clone(), method.to_string()))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "Méthode inconnue '{}' sur structure '{}'",
                    method, type_name
                )
            })?;
        let param_tys: Vec<Type> = m_info.params.iter().map(|p| p.ty.clone()).collect();
        let mut arg_parts = vec![format!("{}* {}", self.custom_ty(&type_name), obj)];
        arg_parts.extend(self.generate_args(args, &param_tys, locals, out)?);
        Ok(self.emit_call(
            &format!("@{}", m_info.mangled_name),
            &m_info.return_type,
            &arg_parts,
            out,
        ))
    }

    /// Opération binaire. Chaînes, puis booléens, puis numérique : les deux
    /// opérandes sont amenés à leur type commun (règles partagées avec le
    /// typechecker, `ty::common_type`) avant l'opération.
    fn generate_binary(
        &mut self,
        op: &BinOp,
        left: Operand<'_>,
        right: Operand<'_>,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let Operand {
            expr: left_expr,
            val: l_val,
            ty: l_ty,
        } = left;
        let Operand {
            expr: right_expr,
            val: r_val,
            ty: r_ty,
        } = right;
        let (l_val, r_val, l_ty, r_ty) = (l_val.as_str(), r_val.as_str(), &l_ty, &r_ty);
        let res = self.new_reg();

        // Étape 9 : `.==` / `.!=` — identité des références (pointeurs).
        if matches!(op, BinOp::RefEq | BinOp::RefNe) {
            // `.== null` : le littéral nul prend le type pointeur de l'autre
            // opérande (son pseudo-type i64* ne suffit pas pour les structs).
            let (ptr_ty, l_val, r_val) = if matches!(left_expr.kind(), ExprKind::Null) {
                (self.llvm_type(r_ty), "null", r_val)
            } else if matches!(right_expr.kind(), ExprKind::Null) {
                (self.llvm_type(l_ty), l_val, "null")
            } else {
                (self.llvm_type(l_ty), l_val, r_val)
            };
            let pred = if matches!(op, BinOp::RefEq) {
                "eq"
            } else {
                "ne"
            };
            out.push_str(&format!(
                "  {} = icmp {} {} {}, {}\n",
                res, pred, ptr_ty, l_val, r_val
            ));
            return Ok((res, Type::Satyam));
        }

        // `== null` / `!= null` sur une référence optionnelle : comparaison
        // de pointeurs au nul (même émission que `.==`).
        if matches!(op, BinOp::Eq | BinOp::Ne)
            && (matches!(left_expr.kind(), ExprKind::Null)
                || matches!(right_expr.kind(), ExprKind::Null))
        {
            let (ptr_ty, lv, rv) = if matches!(left_expr.kind(), ExprKind::Null) {
                (self.llvm_type(r_ty), "null", r_val)
            } else {
                (self.llvm_type(l_ty), l_val, "null")
            };
            let pred = if matches!(op, BinOp::Eq) { "eq" } else { "ne" };
            out.push_str(&format!(
                "  {} = icmp {} {} {}, {}\n",
                res, pred, ptr_ty, lv, rv
            ));
            return Ok((res, Type::Satyam));
        }

        // Famille `u8` (étape 11) : concaténation et comparaison d'octets.
        if crate::ty::is_u8_family(l_ty) && crate::ty::is_u8_family(r_ty) {
            return match op {
                BinOp::Add => {
                    let (ld, ll) = self.u8_family_parts(l_val, l_ty, out);
                    let (rd, rl) = self.u8_family_parts(r_val, r_ty, out);
                    out.push_str(&format!(
                        "  {} = call i64* @agni_bytes_concat(i8* {}, i64 {}, i8* {}, i64 {})\n",
                        res, ld, ll, rd, rl
                    ));
                    Ok((res, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
                }
                BinOp::Eq | BinOp::Ne => {
                    let (ld, ll) = self.u8_family_parts(l_val, l_ty, out);
                    let (rd, rl) = self.u8_family_parts(r_val, r_ty, out);
                    let cmp = self.new_reg();
                    out.push_str(&format!(
                        "  {} = call i64 @agni_bytes_cmp(i8* {}, i64 {}, i8* {}, i64 {})\n",
                        cmp, ld, ll, rd, rl
                    ));
                    let pred = if matches!(op, BinOp::Eq) { "eq" } else { "ne" };
                    out.push_str(&format!("  {} = icmp {} i64 {}, 0\n", res, pred, cmp));
                    Ok((res, Type::Satyam))
                }
                _ => Err(format!(
                    "Opération binaire non supportée sur la famille chaîne (u8) : {:?}",
                    op
                )),
            };
        }

        if *l_ty == Type::Satyam || *r_ty == Type::Satyam {
            let instr = match op {
                BinOp::Or => "or i1",
                BinOp::And => "and i1",
                BinOp::Eq => "icmp eq i1",
                BinOp::Ne => "icmp ne i1",
                _ => return Err("Opération non supportée sur les booléens".to_string()),
            };
            out.push_str(&format!("  {} = {} {}, {}\n", res, instr, l_val, r_val));
            return Ok((res, Type::Satyam));
        }

        if !l_ty.is_numeric() || !r_ty.is_numeric() {
            return Err(format!(
                "Opération binaire {:?} non supportée entre {} et {}",
                op, l_ty, r_ty
            ));
        }

        let common =
            crate::ty::common_type(*op, &(l_ty.clone(), left_expr), &(r_ty.clone(), right_expr))?;
        let l_val = self.coerce(l_val.to_string(), left_expr, l_ty, &common, out)?;
        let r_val = self.coerce(r_val.to_string(), right_expr, r_ty, &common, out)?;

        if let Type::Int(k) = common {
            return self.generate_int_binary(*op, k, &l_val, &r_val, out);
        }
        let Type::Float(f) = common else {
            return Err(format!(
                "Erreur interne : type commun inattendu '{}'",
                common
            ));
        };
        let instr = match op {
            BinOp::Add => "fadd",
            BinOp::Sub => "fsub",
            BinOp::Mul => "fmul",
            BinOp::Div => "fdiv",
            BinOp::Eq => "fcmp oeq",
            BinOp::Ne => "fcmp une",
            BinOp::Lt => "fcmp olt",
            BinOp::Le => "fcmp ole",
            BinOp::Gt => "fcmp ogt",
            BinOp::Ge => "fcmp oge",
            BinOp::Mod => {
                return Err(
                    "L'opérateur modulo '%' n'est pas supporté sur les flottants ('दशांशः')"
                        .to_string(),
                );
            }
            BinOp::Or | BinOp::And => {
                return Err("Opérateurs logiques non supportés sur les flottants".to_string());
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                return Err(
                    "Les opérateurs bit à bit ne sont pas supportés sur les flottants ('दशांशः')"
                        .to_string(),
                );
            }
            BinOp::RefEq | BinOp::RefNe => {
                return Err("Identité de références non supportée sur les flottants".to_string());
            }
        };
        let is_cmp = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        let res_ty = if is_cmp { Type::Satyam } else { Type::Float(f) };
        out.push_str(&format!(
            "  {} = {} {} {}, {}\n",
            res,
            instr,
            f.llvm(),
            l_val,
            r_val
        ));
        Ok((res, res_ty))
    }

    /// Opération sur deux entiers déjà au même type `k` (compteur de décalage
    /// excepté : il est amené au type de gauche puis masqué).
    fn generate_int_binary(
        &mut self,
        op: BinOp,
        k: IntKind,
        l_val: &str,
        r_val: &str,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let int = Type::Int(k);
        let ty = k.llvm();
        let res = self.new_reg();
        match op {
            // Division / modulo : toujours vérifiés (release inclus)
            BinOp::Div | BinOp::Mod => {
                return Ok((self.generate_checked_div(&op, l_val, r_val, k, out), int));
            }
            // Mode debug : débordement de + - * vérifié sur les signés
            BinOp::Add | BinOp::Sub | BinOp::Mul if self.debug_checks && k.is_signed() => {
                return Ok((
                    self.generate_checked_add_sub_mul(&op, l_val, r_val, k, out),
                    int,
                ));
            }
            BinOp::Shl | BinOp::Shr => {
                // LLVM rend poison si le compteur >= largeur : masquage
                // (cnt & largeur-1) ; à droite, arithmétique sur un signé
                // (le bit de signe est recopié), logique sur un non signé.
                let masked = self.new_reg();
                out.push_str(&format!(
                    "  {} = and {} {}, {}\n",
                    masked,
                    ty,
                    r_val,
                    k.bits() - 1
                ));
                let instr = match op {
                    BinOp::Shl => "shl",
                    _ if k.is_signed() => "ashr",
                    _ => "lshr",
                };
                out.push_str(&format!(
                    "  {} = {} {} {}, {}\n",
                    res, instr, ty, l_val, masked
                ));
            }
            _ => {
                let signed = k.is_signed();
                let instr = match op {
                    BinOp::Or | BinOp::BitOr => format!("or {ty}"),
                    BinOp::And | BinOp::BitAnd => format!("and {ty}"),
                    BinOp::BitXor => format!("xor {ty}"),
                    BinOp::Add => format!("add {ty}"),
                    BinOp::Sub => format!("sub {ty}"),
                    BinOp::Mul => format!("mul {ty}"),
                    BinOp::Eq => format!("icmp eq {ty}"),
                    BinOp::Ne => format!("icmp ne {ty}"),
                    BinOp::Lt => format!("icmp {} {ty}", if signed { "slt" } else { "ult" }),
                    BinOp::Le => format!("icmp {} {ty}", if signed { "sle" } else { "ule" }),
                    BinOp::Gt => format!("icmp {} {ty}", if signed { "sgt" } else { "ugt" }),
                    BinOp::Ge => format!("icmp {} {ty}", if signed { "sge" } else { "uge" }),
                    BinOp::Div | BinOp::Mod | BinOp::Shl | BinOp::Shr => {
                        unreachable!("traités ci-dessus")
                    }
                    BinOp::RefEq | BinOp::RefNe => {
                        unreachable!("traités en tête de generate_binary")
                    }
                };
                out.push_str(&format!("  {} = {} {}, {}\n", res, instr, l_val, r_val));
            }
        }
        let is_cmp = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        Ok((res, if is_cmp { Type::Satyam } else { int }))
    }

    /// Lecture-modification-écriture pour une assignation composée (`x op= e`).
    /// `current_val` est la valeur chargée de l'emplacement `slot` (type `ty`);
    /// on calcule `current_val op rhs`, on coercit le résultat à `ty` et on le
    /// stocke.
    #[allow(clippy::too_many_arguments)]
    fn assign_op_store(
        &mut self,
        slot: &str,
        ty: &Type,
        op: BinOp,
        current_val: &str,
        rhs: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(), Diag> {
        let (rhs_val, rhs_ty) = self.generate_expr(rhs, locals, out)?;
        let rhs_val = self.coerce(rhs_val, rhs, &rhs_ty, ty, out)?;
        let gauche = ExprKind::Variable("__gauche_op__".to_string()).into();
        let (result, _result_ty) = self.generate_binary(
            &op,
            Operand {
                expr: &gauche,
                val: current_val.to_string(),
                ty: ty.clone(),
            },
            Operand {
                expr: rhs,
                val: rhs_val,
                ty: ty.clone(),
            },
            out,
        )?;
        self.store_value(ty, &result, slot, out)?;
        Ok(())
    }

    /// Amène une valeur au type `target` : rien à faire si les types sont
    /// égaux, ou pour deux श्रेणी (même représentation, un pointeur : le
    /// littéral vide `[]` prend le type de sa destination) ; un littéral
    /// flottant destiné à `f32` devient une constante `float` arrondie une
    /// seule fois depuis son texte ; sinon conversion implicite.
    fn coerce(
        &mut self,
        val: String,
        expr: &Expr,
        ty: &Type,
        target: &Type,
        out: &mut String,
    ) -> Result<String, Diag> {
        let both_arrays = matches!(ty, Type::Shreni(_)) && matches!(target, Type::Shreni(_));
        // Références vers le même désigné : seul le `const` diffère, même LLVM.
        let same_ref_pointee = match (ty, target) {
            (Type::Ref { pointee: a, .. }, Type::Ref { pointee: b, .. }) => a == b,
            _ => false,
        };
        if ty == target || both_arrays || same_ref_pointee {
            return Ok(val);
        }
        if let (ExprKind::FloatLit { value, text }, Type::Float(FloatKind::F32)) =
            (expr.kind(), target)
        {
            return Ok(llvm_float32_constant(*value, text));
        }
        // Littéral `null` vers une référence optionnelle quelconque : la
        // valeur nulle ne dépend pas du type par défaut de l'expression.
        if matches!(expr.kind(), ExprKind::Null) && matches!(target, Type::Ref { .. }) {
            return Ok("null".to_string());
        }
        self.emit_convert(&val, ty, target, out)
    }

    /// Conversion numérique `from` → `to` (les casts explicites passent par
    /// ici aussi) : `sext` / `zext`, `trunc`, `sitofp` / `uitofp`, `fpext`,
    /// `fptrunc`. À largeur égale, un changement de signe ne change pas les bits.
    fn emit_convert(
        &mut self,
        val: &str,
        from: &Type,
        to: &Type,
        out: &mut String,
    ) -> Result<String, Diag> {
        if let Type::Index { base, .. } = from {
            return self.emit_convert(val, base, to, out);
        }
        if let Type::Index { base, .. } = to {
            return self.emit_convert(val, from, base, out);
        }
        if from == to {
            return Ok(val.to_string());
        }
        let r = self.new_reg();
        match (from, to) {
            (Type::Int(a), Type::Int(b)) if a.bits() == b.bits() => return Ok(val.to_string()),
            (Type::Int(a), Type::Int(b)) if a.bits() < b.bits() => {
                let op = if a.is_signed() { "sext" } else { "zext" };
                out.push_str(&format!(
                    "  {} = {} {} {} to {}\n",
                    r,
                    op,
                    a.llvm(),
                    val,
                    b.llvm()
                ));
            }
            (Type::Int(_), Type::Int(b)) => {
                let from_name = self.llvm_type(from);
                out.push_str(&format!(
                    "  {} = trunc {} {} to {}\n",
                    r,
                    from_name,
                    val,
                    b.llvm()
                ));
            }
            (Type::Int(a), Type::Float(f)) => {
                let op = if a.is_signed() { "sitofp" } else { "uitofp" };
                out.push_str(&format!(
                    "  {} = {} {} {} to {}\n",
                    r,
                    op,
                    a.llvm(),
                    val,
                    f.llvm()
                ));
            }
            (Type::Float(FloatKind::F32), Type::Float(FloatKind::F64)) => {
                out.push_str(&format!("  {} = fpext float {} to double\n", r, val));
            }
            (Type::Float(FloatKind::F64), Type::Float(FloatKind::F32)) => {
                out.push_str(&format!("  {} = fptrunc double {} to float\n", r, val));
            }
            _ => {
                return Err(format!(
                    "Erreur interne : pas de conversion de '{}' vers '{}'",
                    from, to
                ));
            }
        }
        Ok(r)
    }

    /// Flottant → entier `k` : troncature vers zéro, saturation aux bornes de
    /// `k`, NaN → 0. Jamais de comportement indéfini : la valeur est ramenée
    /// dans la plage convertible avant `fptosi` / `fptoui` (qui rendent poison
    /// hors plage), puis les cas saturés sont substitués.
    fn emit_float_to_int(&mut self, v: &str, f: FloatKind, k: IntKind, out: &mut String) -> String {
        let ft = f.llvm();
        let zero = format!("{ft} 0.000000e+00");
        let nan = self.new_reg();
        out.push_str(&format!("  {} = fcmp une {} {}, {}\n", nan, ft, v, v));
        let v0 = self.new_reg();
        out.push_str(&format!(
            "  {} = select i1 {}, {zero}, {} {}\n",
            v0, nan, ft, v
        ));
        let lo = self.new_reg();
        out.push_str(&format!(
            "  {} = fcmp olt {} {}, {:?}\n",
            lo,
            ft,
            v0,
            k.min() as f64
        ));
        let v1 = self.new_reg();
        out.push_str(&format!(
            "  {} = select i1 {}, {zero}, {} {}\n",
            v1, lo, ft, v0
        ));
        let hi = self.new_reg();
        out.push_str(&format!(
            "  {} = fcmp oge {} {}, {:?}\n",
            hi,
            ft,
            v1,
            (k.max() + 1) as f64
        ));
        let v2 = self.new_reg();
        out.push_str(&format!(
            "  {} = select i1 {}, {zero}, {} {}\n",
            v2, hi, ft, v1
        ));
        let conv = self.new_reg();
        let instr = if k.is_signed() { "fptosi" } else { "fptoui" };
        out.push_str(&format!("  {} = {} {} {} to i64\n", conv, instr, ft, v2));
        let c1 = self.new_reg();
        out.push_str(&format!(
            "  {} = select i1 {}, i64 {}, i64 {}\n",
            c1,
            lo,
            k.min(),
            conv
        ));
        let c2 = self.new_reg();
        out.push_str(&format!(
            "  {} = select i1 {}, i64 {}, i64 {}\n",
            c2,
            hi,
            k.max(),
            c1
        ));
        if k.bits() == 64 {
            c2
        } else {
            let r = self.new_reg();
            out.push_str(&format!("  {} = trunc i64 {} to {}\n", r, c2, k.llvm()));
            r
        }
    }

    /// `expr as T` (vérifié en mode debug : avorte si la valeur change) ou
    /// `expr as! T` (jamais vérifié). Une conversion vers un flottant n'est
    /// jamais vérifiée : elle arrondit comme le fait l'arithmétique flottante.
    fn generate_cast(
        &mut self,
        expr: &Expr,
        target: &Type,
        checked: bool,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let (val, ty) = self.generate_expr(expr, locals, out)?;
        let check = checked && self.debug_checks && ty != *target;
        match (&ty, target) {
            (Type::Int(a), Type::Int(b)) => {
                let to_val = self.emit_convert(&val, &ty, target, out)?;
                // Rétrécissement : la valeur élargie en retour doit être égale
                // à l'originale (élargissement et changement de signe à largeur
                // égale : rien à vérifier).
                if check && a.bits() > b.bits() {
                    let back = self.new_reg();
                    let op = if b.is_signed() { "sext" } else { "zext" };
                    out.push_str(&format!(
                        "  {} = {} {} {} to {}\n",
                        back,
                        op,
                        b.llvm(),
                        to_val,
                        a.llvm()
                    ));
                    let same = self.new_reg();
                    out.push_str(&format!(
                        "  {} = icmp eq {} {}, {}\n",
                        same,
                        a.llvm(),
                        back,
                        val
                    ));
                    let lost = self.new_reg();
                    out.push_str(&format!("  {} = xor i1 {}, true\n", lost, same));
                    self.emit_panic_if(
                        &lost,
                        &format!(
                            "Conversion `as` : la valeur n'est pas représentable dans un '{}'",
                            b.name()
                        ),
                        out,
                    );
                }
                Ok((to_val, target.clone()))
            }
            (Type::Int(_), Type::Float(_)) | (Type::Float(_), Type::Float(_)) => {
                Ok((self.emit_convert(&val, &ty, target, out)?, target.clone()))
            }
            (Type::Float(f), Type::Int(k)) => {
                let to_val = self.emit_float_to_int(&val, *f, *k, out);
                // Exactitude : la valeur convertie, rebasculée en flottant,
                // doit être égale à l'originale (NaN exclu par `oeq`).
                if check {
                    let wide = self.new_reg();
                    out.push_str(&format!(
                        "  {} = {} {} {} to {}\n",
                        wide,
                        if k.is_signed() { "sitofp" } else { "uitofp" },
                        k.llvm(),
                        to_val,
                        f.llvm()
                    ));
                    let same = self.new_reg();
                    out.push_str(&format!(
                        "  {} = fcmp oeq {} {}, {}\n",
                        same,
                        f.llvm(),
                        wide,
                        val
                    ));
                    let lost = self.new_reg();
                    out.push_str(&format!("  {} = xor i1 {}, true\n", lost, same));
                    self.emit_panic_if(
                        &lost,
                        &format!(
                            "Conversion `as` : la valeur n'est pas représentable dans un '{}'",
                            k.llvm()
                        ),
                        out,
                    );
                }
                Ok((to_val, target.clone()))
            }
            _ => Err(format!(
                "Erreur interne : cast de '{}' vers '{}' non prévu",
                ty, target
            )),
        }
    }

    /// Appel d'une fonction intégrée `@agni_*` du runtime : chaque argument
    /// a le type LLVM donné dans `arg_tys` (arité garantie par le typechecker).
    fn call_runtime(
        &mut self,
        runtime_fn: &str,
        ret: Type,
        arg_tys: &[&str],
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let mut parts = Vec::new();
        for (i, ty) in arg_tys.iter().enumerate() {
            let e = args.get(i).ok_or_else(|| {
                format!(
                    "Erreur interne : argument {} manquant pour '{}'",
                    i + 1,
                    runtime_fn
                )
            })?;
            let (v, actual) = self.generate_expr(e, locals, out)?;
            // Les primitives du runtime prennent `i64` et `double` : un entier
            // d'une autre largeur y est élargi, un `f32` promu.
            let declared = match *ty {
                "i64" => Type::Int(IntKind::I64),
                "double" => Type::Float(FloatKind::F64),
                _ => actual.clone(),
            };
            let v = self.coerce(v, e, &actual, &declared, out)?;
            parts.push(format!("{} {}", ty, v));
        }
        if ret == Type::Shunyam {
            out.push_str(&format!(
                "  call void @{}({})\n",
                runtime_fn,
                parts.join(", ")
            ));
            return Ok(("0".to_string(), Type::Shunyam));
        }
        let r = self.new_reg();
        out.push_str(&format!(
            "  {} = call {} @{}({})\n",
            r,
            self.llvm_type(&ret),
            runtime_fn,
            parts.join(", ")
        ));
        Ok((r, ret))
    }

    fn generate_call(
        &mut self,
        func: &str,
        type_args: &[Type],
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        use Type::*;
        let rt = |cg: &mut Self, f: &str, ret: Type, tys: &[&str], out: &mut String| {
            cg.call_runtime(f, ret, tys, args, locals, out)
        };
        match func {
            "mudraya" => self.generate_mudraya(args, locals, out),
            "smriti_upayogah" | "स्मृति_उपयोगः" => {
                rt(self, "agni_stack_used", Int(IntKind::I64), &[], out)
            }
            "dairghyam" | "दीर्घता" => {
                let arg = args.first().ok_or_else(|| {
                    "La fonction 'dairghyam' attend exactement un argument".to_string()
                })?;
                let (val, ty) = self.generate_expr(arg, locals, out)?;
                let (val, ty) = self.deref_if_ref(val, &ty, out);
                match ty {
                    Type::FixedArray(_, k) => Ok((k.to_string(), Type::Int(IntKind::I64))),
                    Type::Slice(elem) => {
                        let (_, len) = self.slice_field_ptrs(&val, &elem, out);
                        Ok((len, Type::Int(IntKind::I64)))
                    }
                    // La longueur `T[varint]` est codée en LEB128 : lire
                    // l'en-tête brut donnait 456 pour 200 éléments.
                    Type::VarintArray(_) => {
                        let r = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_varint_len(i64* {})\n",
                            r, val
                        ));
                        Ok((r, Type::Int(IntKind::I64)))
                    }
                    _ => {
                        let r = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @agni_array_len(i64* {})\n",
                            r, val
                        ));
                        Ok((r, Type::Int(IntKind::I64)))
                    }
                }
            }
            "queue_new" => {
                let elem = type_args.first().ok_or_else(|| {
                    "Erreur interne : queue_new sans paramètre de type".to_string()
                })?;
                let (cap_val, cap_ty) = self.generate_expr(&args[0], locals, out)?;
                let cap_val =
                    self.emit_convert(&cap_val, &cap_ty, &Type::Int(IntKind::I64), out)?;
                let (mut elem_size, _) = self.layout_size_and_align(elem)?;
                if elem_size == 0 {
                    elem_size = 1;
                }
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @agni_tqueue_new(i64 {}, i64 {})\n",
                    r, cap_val, elem_size
                ));
                Ok((r, Type::Queue(Box::new(elem.clone()))))
            }
            "queue_send" | "queue_recv" | "queue_try_recv" | "queue_close" | "queue_len"
            | "queue_capacity" => {
                let (qv, qt) = self.generate_expr(&args[0], locals, out)?;
                let (qv, qt) = self.deref_if_ref(qv, &qt, out);
                let elem_ty = match &qt {
                    Type::Queue(e) => (**e).clone(),
                    other => {
                        return Err(format!(
                            "Erreur interne : '{func}' sur un non-canal typé '{other}'"
                        ));
                    }
                };
                let elem_str = self.llvm_type(&elem_ty);
                // Type de taille nulle : le runtime force elem_size=1, les
                // tampons sont donc des octets (jamais un alloca {} de 0 octet).
                let zero_size = self.layout_size_and_align(&elem_ty)?.0 == 0;
                match func {
                    "queue_close" => {
                        out.push_str(&format!(
                            "  call void @agni_tqueue_close(i8* {})
",
                            qv
                        ));
                        Ok(("0".to_string(), Type::Shunyam))
                    }
                    "queue_len" | "queue_capacity" => {
                        let fname = if func == "queue_len" {
                            "agni_tqueue_len"
                        } else {
                            "agni_tqueue_capacity"
                        };
                        let r = self.new_reg();
                        out.push_str(&format!("  {} = call i64 @{} (i8* {})\n", r, fname, qv));
                        Ok((r, Type::Int(IntKind::I64)))
                    }
                    "queue_send" => {
                        let (val, _) =
                            self.generate_expr_for_target(&args[1], &elem_ty, locals, out)?;
                        // Taille nulle : tampon octet, aucun store (valeur vide).
                        let tmp = if zero_size {
                            self.alloca(&Type::Int(IntKind::U8))
                        } else {
                            let tmp = self.alloca(&elem_ty);
                            self.store_value(&elem_ty, &val, &tmp, out)?;
                            tmp
                        };
                        let bc = if zero_size {
                            tmp
                        } else {
                            let bc = self.new_reg();
                            out.push_str(&format!(
                                "  {} = bitcast {}* {} to i8*\n",
                                bc, elem_str, tmp
                            ));
                            bc
                        };
                        out.push_str(&format!(
                            "  call void @agni_tqueue_send(i8* {}, i8* {})\n",
                            qv, bc
                        ));
                        Ok(("0".to_string(), Type::Shunyam))
                    }
                    _ => {
                        // recv / try_recv : tampon de sortie + défaut.
                        let try_only = func == "queue_try_recv";
                        let (dval, _) =
                            self.generate_expr_for_target(&args[1], &elem_ty, locals, out)?;
                        let def_slot = if zero_size {
                            self.alloca(&Type::Int(IntKind::U8))
                        } else {
                            let def_slot = self.alloca(&elem_ty);
                            self.store_value(&elem_ty, &dval, &def_slot, out)?;
                            def_slot
                        };
                        let out_slot = if zero_size {
                            self.alloca(&Type::Int(IntKind::U8))
                        } else {
                            self.alloca(&elem_ty)
                        };
                        let bc = if zero_size {
                            out_slot.clone()
                        } else {
                            let bc = self.new_reg();
                            out.push_str(&format!(
                                "  {} = bitcast {}* {} to i8*\n",
                                bc, elem_str, out_slot
                            ));
                            bc
                        };
                        let fname = if try_only {
                            "agni_tqueue_try_recv"
                        } else {
                            "agni_tqueue_recv"
                        };
                        let status = self.new_reg();
                        out.push_str(&format!(
                            "  {} = call i64 @{} (i8* {}, i8* {})\n",
                            status, fname, qv, bc
                        ));
                        let is_zero = self.new_reg();
                        out.push_str(&format!("  {} = icmp eq i64 {}, 0\n", is_zero, status));
                        let copy_lbl = self.new_label("queue.defcopy");
                        let done_lbl = self.new_label("queue.done");
                        out.push_str(&format!(
                            "  br i1 {}, label %{}, label %{}\n{}:\n",
                            is_zero, copy_lbl, done_lbl, copy_lbl
                        ));
                        if !zero_size {
                            let dloaded = self.load_value(&elem_ty, &def_slot, out);
                            self.store_value(&elem_ty, &dloaded, &out_slot, out)?;
                        }
                        out.push_str(&format!("  br label %{}\n{}:\n", done_lbl, done_lbl));
                        if try_only {
                            let ok = self.new_reg();
                            out.push_str(&format!("  {} = trunc i64 {} to i1\n", ok, status));
                            let value = if zero_size {
                                "zeroinitializer".to_string()
                            } else if matches!(
                                elem_ty,
                                Type::Custom(_)
                                    | Type::FixedArray(_, _)
                                    | Type::Slice(_)
                                    | Type::BoundedArray(_, _)
                            ) {
                                let r = self.new_reg();
                                out.push_str(&format!(
                                    "  {} = load {}, {}* {}, align {}\n",
                                    r,
                                    elem_str,
                                    elem_str,
                                    out_slot,
                                    llvm_align(&elem_ty)
                                ));
                                r
                            } else {
                                self.load_value(&elem_ty, &out_slot, out)
                            };
                            let ret_ty = Type::Tuple(vec![elem_ty.clone(), Type::Satyam]);
                            let ty_str = self.llvm_type(&ret_ty);
                            let base = self.new_reg();
                            out.push_str(&format!(
                                "  {} = insertvalue {} zeroinitializer, {} {}, 0\n",
                                base, ty_str, elem_str, value
                            ));
                            let agg = self.new_reg();
                            out.push_str(&format!(
                                "  {} = insertvalue {} {}, i1 {}, 1\n",
                                agg, ty_str, base, ok
                            ));
                            Ok((agg, ret_ty))
                        } else if zero_size {
                            Ok(("zeroinitializer".to_string(), elem_ty))
                        } else {
                            let value = self.load_value(&elem_ty, &out_slot, out);
                            Ok((value, elem_ty))
                        }
                    }
                }
            }
            "nadi_new" | "नाडी_नवीन" => {
                rt(self, "agni_nadi_new", Nadi, &["i64"], out)
            }
            "vargamulam" | "वर्गमूलम्" => rt(
                self,
                "agni_vargamulam",
                Float(FloatKind::F64),
                &["double"],
                out,
            ),
            "ghatam" | "घातम्" => rt(
                self,
                "agni_ghatam",
                Float(FloatKind::F64),
                &["double", "double"],
                out,
            ),
            "paramamulyam" | "परममूल्यम्" => {
                rt(self, "agni_paramamulyam", Int(IntKind::I64), &["i64"], out)
            }
            "anka_patha" | "अङ्क_पठ" | "parse_int" => {
                let a = args
                    .first()
                    .ok_or_else(|| "La fonction 'anka_patha' attend un argument".to_string())?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_anka_patha(i8* {})\n",
                    r, cstr
                ));
                Ok((r, Type::Int(IntKind::I64)))
            }
            "dashamsha_patha" | "दशांश_पठ" | "parse_float" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'dashamsha_patha' attend un argument".to_string()
                })?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call double @agni_dashamsha_patha(i8* {})\n",
                    r, cstr
                ));
                Ok((r, Type::Float(FloatKind::F64)))
            }
            "os_spawn" => {
                let path = args
                    .first()
                    .ok_or_else(|| "La fonction 'os_spawn' attend un chemin".to_string())?;
                let argv = args.get(1).ok_or_else(|| {
                    "La fonction 'os_spawn' attend une liste d'arguments".to_string()
                })?;
                let path_c = self.gen_u8_cstr(path, locals, out)?;
                let (argv_val, _argv_ty) = self.generate_expr(argv, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_os_spawn(i8* {}, i64* {})\n",
                    r, path_c, argv_val
                ));
                Ok((r, Type::Int(IntKind::I64)))
            }
            "os_env" => {
                let a = args
                    .first()
                    .ok_or_else(|| "La fonction 'os_env' attend un argument".to_string())?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_env_get(i8* {})\n",
                    r, cstr
                ));
                Ok((r, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "os_read_bytes" => {
                let a = args
                    .first()
                    .ok_or_else(|| "La fonction 'os_read_bytes' attend un argument".to_string())?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_os_read_bytes(i8* {})\n",
                    r, cstr
                ));
                Ok((r, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "os_read_dir" => {
                let a = args
                    .first()
                    .ok_or_else(|| "La fonction 'os_read_dir' attend un argument".to_string())?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_os_read_dir(i8* {})\n",
                    r, cstr
                ));
                Ok((
                    r,
                    Type::Shreni(Box::new(Type::Shreni(Box::new(Type::Int(IntKind::U8))))),
                ))
            }
            "os_write_bytes" => {
                if args.len() != 2 {
                    return Err("La fonction 'os_write_bytes' attend deux arguments".to_string());
                }
                let p = self.gen_u8_cstr(&args[0], locals, out)?;
                let (dv, dt) = self.generate_expr(&args[1], locals, out)?;
                let (dv, dt) = self.deref_if_ref(dv, &dt, out);
                let (data, len) = self.u8_family_parts(&dv, &dt, out);
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_os_write_bytes(i8* {}, i8* {}, i64 {})\n",
                    r, p, data, len
                ));
                Ok((r, Type::Int(IntKind::I64)))
            }
            "binary_f64_bytes" => {
                let (vval, vty) = self.generate_expr(&args[0], locals, out)?;
                let vval = self.emit_convert(&vval, &vty, &Type::Float(FloatKind::F64), out)?;
                let (lval, lty) = self.generate_expr(&args[1], locals, out)?;
                let lval = if matches!(lty, Type::Satyam) {
                    let r = self.new_reg();
                    out.push_str(&format!("  {} = zext i1 {} to i64\n", r, lval));
                    r
                } else {
                    self.emit_convert(&lval, &lty, &Type::Int(IntKind::I64), out)?
                };
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_f64_bytes(double {}, i64 {})\n",
                    r, vval, lval
                ));
                Ok((r, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "binary_read_f64" => {
                let (bval, bty) = self.generate_expr(&args[0], locals, out)?;
                let (bval, bty) = self.deref_if_ref(bval, &bty, out);
                let (data, len) = self.u8_family_parts(&bval, &bty, out);
                let (oval, oty) = self.generate_expr(&args[1], locals, out)?;
                let oval = self.emit_convert(&oval, &oty, &Type::Int(IntKind::I64), out)?;
                let (lval, lty) = self.generate_expr(&args[2], locals, out)?;
                let lval = if matches!(lty, Type::Satyam) {
                    let r = self.new_reg();
                    out.push_str(&format!("  {} = zext i1 {} to i64\n", r, lval));
                    r
                } else {
                    self.emit_convert(&lval, &lty, &Type::Int(IntKind::I64), out)?
                };
                let slot = self.alloca(&Type::Float(FloatKind::F64));
                out.push_str(&format!("  store double 0.0, double* {}, align 8\n", slot));
                let okraw = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_f64_from_bytes(i8* {}, i64 {}, i64 {}, i64 {}, double* {})\n",
                    okraw, data, len, oval, lval, slot
                ));
                let value = self.new_reg();
                out.push_str(&format!(
                    "  {} = load double, double* {}, align 8\n",
                    value, slot
                ));
                let ok = self.new_reg();
                out.push_str(&format!("  {} = trunc i64 {} to i1\n", ok, okraw));
                let ret_ty = Type::Tuple(vec![Type::Float(FloatKind::F64), Type::Satyam]);
                let ty_str = self.llvm_type(&ret_ty);
                let base = self.new_reg();
                out.push_str(&format!(
                    "  {} = insertvalue {} zeroinitializer, double {}, 0\n",
                    base, ty_str, value
                ));
                let agg = self.new_reg();
                out.push_str(&format!(
                    "  {} = insertvalue {} {}, i1 {}, 1\n",
                    agg, ty_str, base, ok
                ));
                Ok((agg, ret_ty))
            }
            "os_is_dir" | "os_is_file" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'os_is_dir'/'os_is_file' attend un argument".to_string()
                })?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let raw = self.new_reg();
                let fname = if func == "os_is_dir" {
                    "agni_os_is_dir"
                } else {
                    "agni_os_is_file"
                };
                out.push_str(&format!("  {} = call i64 @{} (i8* {})\n", raw, fname, cstr));
                let r = self.new_reg();
                out.push_str(&format!("  {} = trunc i64 {} to i1\n", r, raw));
                Ok((r, Type::Satyam))
            }
            "os_platform" => {
                let r = self.new_reg();
                out.push_str(&format!("  {} = call i8* @agni_os_platform()\n", r));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
                    w, r
                ));
                Ok((w, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "sanchika_patha" | "सञ्चिका_पठ" => {
                let a = args
                    .first()
                    .ok_or_else(|| "La fonction 'sanchika_patha' attend un argument".to_string())?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @agni_sanchika_patha(i8* {})\n",
                    r, cstr
                ));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
                    w, r
                ));
                Ok((w, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "sanchika_likha" | "सञ्चिका_लिख" => {
                if args.len() != 2 {
                    return Err("La fonction 'sanchika_likha' attend deux arguments".to_string());
                }
                let p = self.gen_u8_cstr(&args[0], locals, out)?;
                let c = self.gen_u8_cstr(&args[1], locals, out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_sanchika_likha(i8* {}, i8* {})\n",
                    r, p, c
                ));
                Ok((r, Type::Int(IntKind::I64)))
            }
            "unicode_nfd" | "unicode_nfc" => {
                let a = args
                    .first()
                    .ok_or_else(|| format!("La fonction '{func}' attend un argument"))?;
                let target = Type::Shreni(Box::new(Type::Int(IntKind::U8)));
                let (val, ty) = self.generate_expr_for_target(a, &target, locals, out)?;
                let (data, len) = self.u8_family_parts(&val, &ty, out);
                let outlen_slot = self.alloca(&Type::Int(IntKind::I64));
                let sym = if func == "unicode_nfc" {
                    "agni_unicode_nfc"
                } else {
                    "agni_unicode_nfd"
                };
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @{} (i8* {}, i64 {}, i64* {})\n",
                    r, sym, data, len, outlen_slot
                ));
                let olen = self.new_reg();
                out.push_str(&format!("  {} = load i64, i64* {}\n", olen, outlen_slot));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_bytes_to_shreni(i8* {}, i64 {})\n",
                    w, r, olen
                ));
                Ok((w, target))
            }
            "patha_pankti" | "पठ_पङ्क्ति" => {
                let r = self.new_reg();
                out.push_str(&format!("  {} = call i8* @agni_patha_pankti()\n", r));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
                    w, r
                ));
                Ok((w, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "virama" | "विराम" => rt(self, "agni_virama", Shunyam, &["i64"], out),
            "samarpana" | "समर्पण" => rt(self, "agni_samarpana", Shunyam, &[], out),
            "samaya_mili" | "समय_मिलि" => {
                rt(self, "agni_samaya_mili", Int(IntKind::I64), &[], out)
            }
            "args" | "तर्काः" | "tarkah" => rt(
                self,
                "agni_args",
                Type::Shreni(Box::new(Type::Shreni(Box::new(Type::Int(IntKind::U8))))),
                &[],
                out,
            ),
            "vakya_dairghyam" | "वाक्य_दीर्घता" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'vakya_dairghyam' attend un argument".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let (val, ty) = self.deref_if_ref(val, &ty, out);
                let (_, len) = self.u8_family_parts(&val, &ty, out);
                Ok((len, Type::Int(IntKind::I64)))
            }
            "vakya_antarbhavati" | "वाक्य_अंतर्भवति" => {
                if args.len() != 2 {
                    return Err(
                        "La fonction 'vakya_antarbhavati' attend deux arguments".to_string()
                    );
                }
                let (hv, ht) = self.generate_expr(&args[0], locals, out)?;
                let (hv, ht) = self.deref_if_ref(hv, &ht, out);
                let (hd, hl) = self.u8_family_parts(&hv, &ht, out);
                let (nv, nt) = self.generate_expr(&args[1], locals, out)?;
                let (nv, nt) = self.deref_if_ref(nv, &nt, out);
                let (nd, nl) = self.u8_family_parts(&nv, &nt, out);
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_bytes_contains(i8* {}, i64 {}, i8* {}, i64 {})\n",
                    r, hd, hl, nd, nl
                ));
                Ok((r, Type::Int(IntKind::I64)))
            }
            "vakya_tulana" | "वाक्य_तुलना" => {
                if args.len() != 2 {
                    return Err("La fonction 'vakya_tulana' attend deux arguments".to_string());
                }
                let (av, at) = self.generate_expr(&args[0], locals, out)?;
                let (av, at) = self.deref_if_ref(av, &at, out);
                let (ad, al) = self.u8_family_parts(&av, &at, out);
                let (bv, bt) = self.generate_expr(&args[1], locals, out)?;
                let (bv, bt) = self.deref_if_ref(bv, &bt, out);
                let (bd, bl) = self.u8_family_parts(&bv, &bt, out);
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_bytes_cmp(i8* {}, i64 {}, i8* {}, i64 {})\n",
                    r, ad, al, bd, bl
                ));
                Ok((r, Type::Int(IntKind::I64)))
            }
            "parse_float_exact" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'parse_float_exact' attend une chaîne".to_string()
                })?;
                let cstr = self.gen_u8_cstr(a, locals, out)?;
                let slot = self.alloca(&Type::Int(IntKind::I64));
                out.push_str(&format!("  store i64 0, i64* {}, align 8\n", slot));
                let value = self.new_reg();
                out.push_str(&format!(
                    "  {} = call double @agni_strtod_checked(i8* {}, i64* {})\n",
                    value, cstr, slot
                ));
                let okraw = self.new_reg();
                out.push_str(&format!("  {} = load i64, i64* {}, align 8\n", okraw, slot));
                let ok = self.new_reg();
                out.push_str(&format!("  {} = trunc i64 {} to i1\n", ok, okraw));
                let ret_ty = Type::Tuple(vec![Type::Float(FloatKind::F64), Type::Satyam]);
                let ty_str = self.llvm_type(&ret_ty);
                let base = self.new_reg();
                out.push_str(&format!(
                    "  {} = insertvalue {} zeroinitializer, double {}, 0\n",
                    base, ty_str, value
                ));
                let agg = self.new_reg();
                out.push_str(&format!(
                    "  {} = insertvalue {} {}, i1 {}, 1\n",
                    agg, ty_str, base, ok
                ));
                Ok((agg, ret_ty))
            }
            "format_float_short" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'format_float_short' attend un flottant".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let val = self.emit_convert(&val, &ty, &Type::Float(FloatKind::F64), out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @agni_format_float_shortest(double {})\n",
                    r, val
                ));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
                    w, r
                ));
                Ok((w, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "float_is_finite" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'float_is_finite' attend un flottant".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let val = self.emit_convert(&val, &ty, &Type::Float(FloatKind::F64), out)?;
                let raw = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_float_is_finite(double {})\n",
                    raw, val
                ));
                let r = self.new_reg();
                out.push_str(&format!("  {} = trunc i64 {} to i1\n", r, raw));
                Ok((r, Type::Satyam))
            }
            "format_float_exact" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'format_float_exact' attend un flottant".to_string()
                })?;
                let b = args.get(1).ok_or_else(|| {
                    "La fonction 'format_float_exact' attend un nombre de décimales".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let val = self.emit_convert(&val, &ty, &Type::Float(FloatKind::F64), out)?;
                let (dec, dty) = self.generate_expr(b, locals, out)?;
                let dec = self.emit_convert(&dec, &dty, &Type::Int(IntKind::I64), out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @agni_format_float_dec(double {}, i64 {})\n",
                    r, val, dec
                ));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
                    w, r
                ));
                Ok((w, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "vakya_sankhya" | "वाक्य_संख्या" => {
                let a = args
                    .first()
                    .ok_or_else(|| "La fonction 'vakya_sankhya' attend un argument".to_string())?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let val = self.emit_convert(&val, &ty, &Type::Int(IntKind::I64), out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i8* @agni_vakya_sankhya(i64 {})\n",
                    r, val
                ));
                let w = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
                    w, r
                ));
                Ok((w, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "varint_encodage" | "varint_encode" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'varint_encodage' attend un argument".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let val = self.emit_convert(&val, &ty, &Type::Int(IntKind::Varint), out)?;
                let r = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_varint_encode(i64 {})\n",
                    r, val
                ));
                Ok((r, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
            }
            "varint_decodage" | "varint_decode" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'varint_decodage' attend un argument".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                let (val, ty) = self.deref_if_ref(val, &ty, out);
                let (data, len) = self.u8_family_parts(&val, &ty, out);
                let val_slot = self.alloca(&Type::Int(IntKind::I64));
                out.push_str(&format!("  store i64 0, i64* {}, align 8\n", val_slot));
                let consumed = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_varint_decode_bytes(i8* {}, i64 {}, i64* {})\n",
                    consumed, data, len, val_slot
                ));
                let value = self.new_reg();
                out.push_str(&format!(
                    "  {} = load i64, i64* {}, align 8\n",
                    value, val_slot
                ));
                let ret_ty = Type::Tuple(vec![Type::Int(IntKind::Varint), Type::Int(IntKind::I64)]);
                // Valeur agrégat (comme un appel multi-retours) : la
                // déconstruction l'extrait par `extractvalue`.
                let ty_str = self.llvm_type(&ret_ty);
                let base = self.new_reg();
                out.push_str(&format!(
                    "  {} = insertvalue {} zeroinitializer, i64 {}, 0\n",
                    base, ty_str, value
                ));
                let agg = self.new_reg();
                out.push_str(&format!(
                    "  {} = insertvalue {} {}, i64 {}, 1\n",
                    agg, ty_str, base, consumed
                ));
                Ok((agg, ret_ty))
            }
            "parivartaya" | "परिवर्तय" | "convert" => {
                let e = args
                    .first()
                    .ok_or_else(|| "La fonction 'parivartaya' attend un argument".to_string())?;
                let (v, ty) = self.generate_expr(e, locals, out)?;
                self.generate_parivartaya(&v, &ty, out)
            }
            "copy" | "प्रतिलिपि" | "pratilipi" => {
                let a = args.first().ok_or_else(|| {
                    "La fonction 'copy' attend exactement un argument".to_string()
                })?;
                let (val, ty) = self.generate_expr(a, locals, out)?;
                self.generate_deep_copy(val, &ty, locals, out)
            }
            "memcpy" => self.generate_memcpy(args, locals, out),
            "format" => self.generate_format(args, locals, out),
            "print" => self.generate_print(args, locals, out),
            "memset" => self.generate_memset(args, locals, out),
            _ => {
                // Resolve an eventual qualified call (ns::func). Otherwise use
                // the current namespace, then the global namespace.
                // Le nom est qualifié par la résolution (`ns::f`, ou `f` dans
                // l'espace global) ; `::f` (global explicite) est ramené à `f`.
                let func = crate::resolve::explicit_global(func);
                // Variable `vidhi` locale portant le même nom : appel
                // indirect (elle masque la fonction homonyme, comme une
                // variable locale masque une globale).
                let vidhi_var = locals.get(func).is_some_and(|(_, t)| match t {
                    Type::Vidhi { .. } => true,
                    Type::Ref { pointee, .. } => matches!(**pointee, Type::Vidhi { .. }),
                    _ => false,
                });
                if vidhi_var {
                    let callee_expr = Expr::new(
                        ExprKind::Variable(func.to_string()),
                        crate::diag::Span::NONE,
                    );
                    return self.generate_indirect_call(&callee_expr, args, locals, out);
                }
                let sig = self
                    .fn_sigs
                    .get(func)
                    .cloned()
                    .ok_or_else(|| format!("Fonction inconnue : '{}'", func))?;
                if let Some(symbol) = self.extern_symbols.get(func).cloned() {
                    return self.generate_extern_call(&symbol, &sig, args, locals, out);
                }
                let arg_parts = self.generate_args(args, &sig.params, locals, out)?;
                let res = self.emit_call(
                    &format!("@{}", self.fn_symbol(func)),
                    &sig.return_type,
                    &arg_parts,
                    out,
                );
                self.emit_longret_check(locals, out)?;
                Ok(res)
            }
        }
    }

    /// Type LLVM d'un paramètre / retour à la frontière C : `वाक्यम्`
    /// (`श्रेणी[u8]`) devient un pointeur d'octets, `T&` le pointeur vers le
    /// désigné, les scalaires leur type LLVM usuel.
    fn extern_llvm_type(&self, ty: &Type) -> String {
        match ty {
            Type::Shreni(e) if **e == Type::Int(IntKind::U8) => "i8*".to_string(),
            _ => self.llvm_type(ty),
        }
    }

    /// Appel direct à une fonction C déclarée `extern` : scalaires convertis
    /// par valeur, `T&` par pointeur vers le désigné, `वाक्यम्` par pointeur
    /// du premier octet (chaîne NUL dans son stockage Agni). Aucune
    /// interaction avec les piles Agni (frontière crue, D6).
    fn generate_extern_call(
        &mut self,
        symbol: &str,
        sig: &FnSig,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let mut parts = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let Some(pty) = sig.params.get(i) else {
                let (val, ty) = self.generate_expr(arg, locals, out)?;
                parts.push(format!("{} {}", self.llvm_type(&ty), val));
                continue;
            };
            if matches!(pty, Type::Shreni(e) if **e == Type::Int(IntKind::U8)) {
                // Chaîne C terminée par NUL : une `वाक्यम्` construite
                // dynamiquement (`yojaya`, `string_trim`…) n'a pas de NUL
                // dans son stockage — le passer brut lisait au-delà.
                let cstr = self.gen_u8_cstr(arg, locals, out)?;
                parts.push(format!("i8* {}", cstr));
            } else {
                let (val, _ty) = self.generate_expr_for_target(arg, pty, locals, out)?;
                parts.push(format!("{} {}", self.extern_llvm_type(pty), val));
            }
        }
        Ok(self.emit_call(&format!("@{}", symbol), &sig.return_type, &parts, out))
    }

    /// Boucle comptée `0..count` (remplissages de copy/memcpy/memset) :
    /// `body` reçoit le registre d'indice à chaque tour.
    fn emit_counted_loop(
        &mut self,
        count: &str,
        out: &mut String,
        body: &mut dyn FnMut(&mut Self, &str, &mut String) -> Result<(), Diag>,
    ) -> Result<(), Diag> {
        let idx_slot = self.alloca(&Type::Int(IntKind::I64));
        out.push_str(&format!("  store i64 0, i64* {}, align 8\n", idx_slot));
        let cond_lbl = self.new_label("loop.count.cond");
        let body_lbl = self.new_label("loop.count.body");
        let end_lbl = self.new_label("loop.count.end");
        out.push_str(&format!("  br label %{}\n", cond_lbl));
        out.push_str(&format!("{}:\n", cond_lbl));
        let ld = self.new_reg();
        out.push_str(&format!(
            "  {} = load i64, i64* {}, align 8\n",
            ld, idx_slot
        ));
        let cmp = self.new_reg();
        out.push_str(&format!("  {} = icmp slt i64 {}, {}\n", cmp, ld, count));
        out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n",
            cmp, body_lbl, end_lbl
        ));
        out.push_str(&format!("{}:\n", body_lbl));
        body(self, &ld, out)?;
        let next = self.new_reg();
        out.push_str(&format!("  {} = add i64 {}, 1\n", next, ld));
        out.push_str(&format!(
            "  store i64 {}, i64* {}, align 8\n",
            next, idx_slot
        ));
        out.push_str(&format!("  br label %{}\n", cond_lbl));
        out.push_str(&format!("{}:\n", end_lbl));
        Ok(())
    }

    /// Pointeur typé vers l'élément `idx` depuis une base de données
    /// (déjà l'adresse du premier élément).
    fn elem_ptr_at(&mut self, base: &str, elem_ty: &Type, idx: &str, out: &mut String) -> String {
        let r = self.new_reg();
        let elem_str = self.llvm_type(elem_ty);
        out.push_str(&format!(
            "  {} = getelementptr inbounds {}, {}* {}, i64 {}\n",
            r, elem_str, elem_str, base, idx
        ));
        r
    }

    /// Base de données + longueur d'une famille de tableaux pour
    /// `memcpy`/`memset` : (base, type d'élément, longueur).
    fn array_base_len(
        &mut self,
        expr: &Expr,
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type, String), Diag> {
        let (val, ty) = self.generate_expr(expr, locals, out)?;
        let (val, ty) = self.deref_if_ref(val, &ty, out);
        match &ty {
            Type::Shreni(elem) | Type::FrozenArray(elem) | Type::GrowShrinkArray(elem) => {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, val
                ));
                let base = self.emit_array_element_ptr_unchecked(&val, "0", elem, out);
                Ok((base, (**elem).clone(), len))
            }
            Type::VarintArray(elem) => {
                let (ptr, len) = self.varint_parts(&val, out);
                Ok((ptr, (**elem).clone(), len))
            }
            Type::DynBoundedArray(elem) => {
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, val
                ));
                let base = self.dyn_elem_ptr_unchecked(&val, "0", elem, out);
                Ok((base, (**elem).clone(), len))
            }
            Type::Slice(elem) => {
                let (base, len) = self.slice_field_ptrs(&val, elem, out);
                Ok((base, (**elem).clone(), len))
            }
            Type::FixedArray(elem, k) => {
                let base = self.emit_fixed_gep(&val, &ty, "0", false, out);
                Ok((base, (**elem).clone(), k.to_string()))
            }
            Type::BoundedArray(elem, _) => {
                let b_ty = self.llvm_type(&ty);
                let len_ptr = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                    len_ptr, b_ty, b_ty, val
                ));
                let len = self.new_reg();
                out.push_str(&format!("  {} = load i64, i64* {}\n", len, len_ptr));
                let base = self.new_reg();
                out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 1, i64 0\n",
                    base, b_ty, b_ty, val
                ));
                Ok((base, (**elem).clone(), len))
            }
            other => Err(format!(
                "Erreur interne : famille de tableaux attendue pour memcpy/memset, trouvé '{}'",
                other
            )),
        }
    }

    /// Copie profonde (P2 vague 4) : les `श्रेणी` sont réallouées et
    /// remplies d'éléments copiés récursivement ; les `रूपम्` champ par
    /// champ ; tranches/tableaux fixes matérialisés en `श्रेणी`.
    fn generate_deep_copy(
        &mut self,
        val: String,
        ty: &Type,
        _locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        match ty {
            Type::Ref { .. } => {
                let (v, t) = self.deref_if_ref(val, ty, out);
                self.generate_deep_copy(v, &t, _locals, out)
            }
            Type::GrowShrinkArray(elem) => {
                let (arr, _) = self.generate_deep_copy(
                    val,
                    &Type::Shreni(Box::new((**elem).clone())),
                    _locals,
                    out,
                )?;
                Ok((arr, ty.clone()))
            }
            Type::VarintArray(elem) => {
                let (elem_size, _) = self.layout_size_and_align(elem)?;
                let arr = self.new_reg();
                if elem_size == 1 {
                    out.push_str(&format!(
                        "  {} = call i64* @agni_varint_clone(i64* {})\n",
                        arr, val
                    ));
                } else {
                    out.push_str(&format!(
                        "  {} = call i64* @agni_varint_clone_sized(i64* {}, i64 {})\n",
                        arr, val, elem_size
                    ));
                }
                Ok((arr, ty.clone()))
            }
            Type::DynBoundedArray(elem) => {
                let elem = (**elem).clone();
                let (elem_size, _) = self.layout_size_and_align(&elem)?;
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, val
                ));
                let cap = self.dyn_header_cap(&val, out);
                let arr = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_array_new_dyn(i64 {}, i64 {}, i64 {})\n",
                    arr, len, cap, elem_size
                ));
                let src_base = self.dyn_elem_ptr_unchecked(&val, "0", &elem, out);
                let dst_base = self.dyn_elem_ptr_unchecked(&arr, "0", &elem, out);
                let elem_c = elem.clone();
                self.emit_counted_loop(&len, out, &mut |cg, idx, out| {
                    let sptr = cg.elem_ptr_at(&src_base, &elem_c, idx, out);
                    let sval = cg.load_value(&elem_c, &sptr, out);
                    let (copied, _) = cg.generate_deep_copy(sval, &elem_c, _locals, out)?;
                    let dptr = cg.elem_ptr_at(&dst_base, &elem_c, idx, out);
                    cg.store_value(&elem_c, &copied, &dptr, out)?;
                    Ok(())
                })?;
                Ok((arr, ty.clone()))
            }
            Type::FrozenArray(elem) => {
                let (arr, _) = self.generate_deep_copy(
                    val,
                    &Type::Shreni(Box::new((**elem).clone())),
                    _locals,
                    out,
                )?;
                Ok((arr, ty.clone()))
            }
            Type::Shreni(elem) => {
                let elem = (**elem).clone();
                let (elem_size, _) = self.layout_size_and_align(&elem)?;
                let len = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64 @agni_array_len(i64* {})\n",
                    len, val
                ));
                let arr = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_array_new(i64 {}, i64 {})\n",
                    arr, len, elem_size
                ));
                let src_base = self.emit_array_element_ptr_unchecked(&val, "0", &elem, out);
                let dst_base = self.emit_array_element_ptr_unchecked(&arr, "0", &elem, out);
                let elem_c = elem.clone();
                self.emit_counted_loop(&len, out, &mut |cg, idx, out| {
                    let sptr = cg.elem_ptr_at(&src_base, &elem_c, idx, out);
                    let sval = cg.load_value(&elem_c, &sptr, out);
                    let (copied, _) = cg.generate_deep_copy(sval, &elem_c, _locals, out)?;
                    let dptr = cg.elem_ptr_at(&dst_base, &elem_c, idx, out);
                    cg.store_value(&elem_c, &copied, &dptr, out)?;
                    Ok(())
                })?;
                Ok((arr, Type::Shreni(Box::new(elem))))
            }
            Type::Slice(elem) => {
                let elem = (**elem).clone();
                let (elem_size, _) = self.layout_size_and_align(&elem)?;
                let (src_base, len) = self.slice_field_ptrs(&val, &elem, out);
                let arr = self.new_reg();
                out.push_str(&format!(
                    "  {} = call i64* @agni_array_new(i64 {}, i64 {})\n",
                    arr, len, elem_size
                ));
                let dst_base = self.emit_array_element_ptr_unchecked(&arr, "0", &elem, out);
                let elem_c = elem.clone();
                self.emit_counted_loop(&len, out, &mut |cg, idx, out| {
                    let sptr = cg.elem_ptr_at(&src_base, &elem_c, idx, out);
                    let sval = cg.load_value(&elem_c, &sptr, out);
                    let (copied, _) = cg.generate_deep_copy(sval, &elem_c, _locals, out)?;
                    let dptr = cg.elem_ptr_at(&dst_base, &elem_c, idx, out);
                    cg.store_value(&elem_c, &copied, &dptr, out)?;
                    Ok(())
                })?;
                Ok((arr, Type::Shreni(Box::new(elem))))
            }
            Type::FixedArray(elem, k) => {
                // Une FixedArray est un agrégat inline : allouer via
                // `agni_array_new` (pointeur `i64*`) et le ranger comme
                // `[k x T]` confondait deux représentations (SIGSEGV à la
                // copie d'une structure portant un champ tableau fixe).
                // Copie élément par élément dans un nouvel agrégat.
                let elem = (**elem).clone();
                let dst = self.alloca(ty);
                let src_base = self.emit_fixed_gep(&val, ty, "0", false, out);
                let dst_base = self.emit_fixed_gep(&dst, ty, "0", false, out);
                let elem_c = elem.clone();
                let cnt = k.to_string();
                self.emit_counted_loop(&cnt, out, &mut |cg, idx, out| {
                    let sptr = cg.elem_ptr_at(&src_base, &elem_c, idx, out);
                    let sval = cg.load_value(&elem_c, &sptr, out);
                    let (copied, _) = cg.generate_deep_copy(sval, &elem_c, _locals, out)?;
                    let dptr = cg.elem_ptr_at(&dst_base, &elem_c, idx, out);
                    cg.store_value(&elem_c, &copied, &dptr, out)?;
                    Ok(())
                })?;
                Ok((dst, ty.clone()))
            }
            Type::BoundedArray(elem, _) => {
                // Agrégat inline (en-tête + éléments) : copie complète puis
                // copie profonde des éléments vivants seulement — au-delà de
                // la longueur, l'inline contient des déchets.
                let elem = (**elem).clone();
                let dst = self.alloca(ty);
                self.store_value(ty, &val, &dst, out)?;
                let len = self.bounded_header_len(&dst, ty, out);
                let elem_c = elem.clone();
                self.emit_counted_loop(&len, out, &mut |cg, idx, out| {
                    let ptr = cg.emit_array_element_ptr_unchecked(&dst, idx, &elem_c, out);
                    let sval = cg.load_value(&elem_c, &ptr, out);
                    let (copied, _) = cg.generate_deep_copy(sval, &elem_c, _locals, out)?;
                    cg.store_value(&elem_c, &copied, &ptr, out)?;
                    Ok(())
                })?;
                Ok((dst, ty.clone()))
            }
            Type::Custom(name) => {
                let key = explicit_global(name);
                if self.enum_map.contains_key(key) {
                    let tmp = self.alloca(ty);
                    self.store_value(ty, &val, &tmp, out)?;
                    // Copie profonde du payload selon le discriminant : le
                    // store superficiel ci-dessus partage les pointeurs
                    // Data Stack du payload avec la source.
                    let payload_cases: Vec<(usize, Type)> = self
                        .enum_map
                        .get(key)
                        .map(|def| {
                            def.variants
                                .iter()
                                .enumerate()
                                .filter_map(|(idx, v)| v.payload_ty.clone().map(|pt| (idx, pt)))
                                .collect()
                        })
                        .unwrap_or_default();
                    if !payload_cases.is_empty() {
                        let ty_str = self.llvm_type(ty);
                        let tag_ptr = self.new_reg();
                        out.push_str(&format!(
                            "  {} = getelementptr inbounds {}, {}* {}, i32 0, i32 0\n",
                            tag_ptr, ty_str, ty_str, tmp
                        ));
                        let tag_val = self.new_reg();
                        out.push_str(&format!(
                            "  {} = load i64, i64* {}, align 8\n",
                            tag_val, tag_ptr
                        ));
                        let merge_lbl = self.new_label("copyenum.end");
                        let mut case_labels: Vec<String> = Vec::new();
                        let mut case_list: Vec<String> = Vec::new();
                        for (idx, _) in &payload_cases {
                            let lbl = self.new_label("copyenum.case");
                            case_list.push(format!("i64 {}, label %{}", idx, lbl));
                            case_labels.push(lbl);
                        }
                        out.push_str(&format!(
                            "  switch i64 {}, label %{} [ {} ]\n",
                            tag_val,
                            merge_lbl,
                            case_list.join(" ")
                        ));
                        for (lbl, (_, p_ty)) in case_labels.iter().zip(payload_cases.iter()) {
                            out.push_str(&format!("{}:\n", lbl));
                            let src_ptr =
                                self.emit_enum_payload_ptr(name, &ty_str, &val, p_ty, out)?;
                            let sval = self.load_value(p_ty, &src_ptr, out);
                            let (copied, _) = self.generate_deep_copy(sval, p_ty, _locals, out)?;
                            let dst_ptr =
                                self.emit_enum_payload_ptr(name, &ty_str, &tmp, p_ty, out)?;
                            self.store_value(p_ty, &copied, &dst_ptr, out)?;
                            out.push_str(&format!("  br label %{} \n", merge_lbl));
                        }
                        out.push_str(&format!("{}:\n", merge_lbl));
                    }
                    return Ok((tmp, ty.clone()));
                }
                let fields = self
                    .struct_map
                    .get(key)
                    .map(|info| info.fields.clone())
                    .ok_or_else(|| format!("Structure inconnue '{}'", name))?;
                let tmp = self.alloca(ty);
                let ty_str = self.llvm_type(ty);
                out.push_str(&format!(
                    "  store {} zeroinitializer, {}* {}\n",
                    ty_str, ty_str, tmp
                ));
                for (fname, f_ty) in &fields {
                    let (sptr, _) = self.field_ptr(&val, name, fname, out)?;
                    let sval = self.load_value(f_ty, &sptr, out);
                    let (copied, _) = self.generate_deep_copy(sval, f_ty, _locals, out)?;
                    let (dptr, _) = self.field_ptr(&tmp, name, fname, out)?;
                    self.store_value(f_ty, &copied, &dptr, out)?;
                }
                Ok((tmp, ty.clone()))
            }
            t => Ok((val, t.clone())),
        }
    }

    /// `memcpy(dst, src)` : copie `min(len(dst), len(src))` éléments.
    fn generate_memcpy(
        &mut self,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        if args.len() != 2 {
            return Err("La fonction 'memcpy' attend exactement deux arguments".to_string());
        }
        let (dst_base, elem_ty, dst_len) = self.array_base_len(&args[0], locals, out)?;
        let (src_base, _, src_len) = self.array_base_len(&args[1], locals, out)?;
        let cmp = self.new_reg();
        out.push_str(&format!(
            "  {} = icmp sle i64 {}, {}\n",
            cmp, dst_len, src_len
        ));
        let n = self.new_reg();
        out.push_str(&format!(
            "  {} = select i1 {}, i64 {}, i64 {}\n",
            n, cmp, dst_len, src_len
        ));
        let elem_c = elem_ty.clone();
        self.emit_counted_loop(&n, out, &mut |cg, idx, out| {
            let sptr = cg.elem_ptr_at(&src_base, &elem_c, idx, out);
            let sval = cg.load_value(&elem_c, &sptr, out);
            let dptr = cg.elem_ptr_at(&dst_base, &elem_c, idx, out);
            cg.store_value(&elem_c, &sval, &dptr, out)?;
            Ok(())
        })?;
        Ok(("0".to_string(), Type::Shunyam))
    }

    /// `memset(dst, val)` : remplit chaque élément de `dst` avec `val`.
    fn generate_memset(
        &mut self,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        if args.len() != 2 {
            return Err("La fonction 'memset' attend exactement deux arguments".to_string());
        }
        let (dst_base, elem_ty, dst_len) = self.array_base_len(&args[0], locals, out)?;
        let (val, _) = self.generate_expr_for_target(&args[1], &elem_ty, locals, out)?;
        let elem_c = elem_ty.clone();
        self.emit_counted_loop(&dst_len, out, &mut |cg, idx, out| {
            let dptr = cg.elem_ptr_at(&dst_base, &elem_c, idx, out);
            cg.store_value(&elem_c, &val, &dptr, out)?;
            Ok(())
        })?;
        Ok(("0".to_string(), Type::Shunyam))
    }

    /// मुद्रय (printf) : les entiers sont élargis en i64 (signé ou non), les
    /// flottants promus en double, satyam promu en i64 (zext), vakyam i8*.
    fn generate_mudraya(
        &mut self,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let fmt = args
            .first()
            .ok_or_else(|| "mudraya() attend au moins une chaîne de format".to_string())?;
        let (fmt_val, fmt_ty) = self.generate_expr(fmt, locals, out)?;
        let (fmt_val, fmt_ty) = self.deref_if_ref(fmt_val, &fmt_ty, out);
        let fmt_ptr = if crate::ty::is_u8_family(&fmt_ty) {
            self.u8_family_parts(&fmt_val, &fmt_ty, out).0
        } else {
            fmt_val
        };
        let mut parts = vec![format!("i8* {}", fmt_ptr)];
        for arg in &args[1..] {
            let (val, ty) = self.generate_expr(arg, locals, out)?;
            let (val, ty) = self.deref_if_ref(val, &ty, out);
            parts.push(self.prepare_print_value(val, &ty, out)?);
        }
        let call_reg = self.new_reg();
        out.push_str(&format!(
            "  {} = call i32 (i8*, ...) @printf({})\n",
            call_reg,
            parts.join(", ")
        ));
        out.push_str("  call i32 @fflush(i8* null)\n");
        let r = self.new_reg();
        out.push_str(&format!("  {} = sext i32 {} to i64\n", r, call_reg));
        Ok((r, Type::Int(IntKind::I64)))
    }

    /// Conversion d'une valeur déjà générée (et déréférencée) en opérande
    /// d'affichage pour `printf`-like : entiers élargis en i64, flottants
    /// promus en double, सत्यम् en i64, famille `u8` en copie C (%)s.
    fn prepare_print_value(
        &mut self,
        val: String,
        ty: &Type,
        out: &mut String,
    ) -> Result<String, Diag> {
        if crate::ty::is_u8_family(ty) {
            let (data, len) = self.u8_family_parts(&val, ty, out);
            let cstr = self.new_reg();
            out.push_str(&format!(
                "  {} = call i8* @agni_bytes_to_cstr(i8* {}, i64 {})\n",
                cstr, data, len
            ));
            return Ok(format!("i8* {}", cstr));
        }
        match ty {
            Type::Int(k) => {
                let wide = if k.bits() == 64 {
                    val
                } else {
                    let r = self.new_reg();
                    let op = if k.is_signed() { "sext" } else { "zext" };
                    out.push_str(&format!("  {} = {} {} {} to i64\n", r, op, k.llvm(), val));
                    r
                };
                Ok(format!("i64 {}", wide))
            }
            Type::Float(FloatKind::F64) => Ok(format!("double {}", val)),
            Type::Float(FloatKind::F32) => {
                let r = self.new_reg();
                out.push_str(&format!("  {} = fpext float {} to double\n", r, val));
                Ok(format!("double {}", r))
            }
            Type::Satyam => {
                let z = self.new_reg();
                out.push_str(&format!("  {} = zext i1 {} to i64\n", z, val));
                Ok(format!("i64 {}", z))
            }
            other => Err(format!(
                "fonction d'affichage : valeur de type {} non affichable",
                other
            )),
        }
    }

    /// `format(fmt, args...)` (P2 vague 8) : `agni_format` puis conversion
    /// du tampon C en `श्रेणी[u8]`.
    fn generate_format(
        &mut self,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let fmt = args
            .first()
            .ok_or_else(|| "format() attend au moins une chaîne de format".to_string())?;
        let (fmt_val, fmt_ty) = self.generate_expr(fmt, locals, out)?;
        let (fmt_val, fmt_ty) = self.deref_if_ref(fmt_val, &fmt_ty, out);
        let fmt_ptr = if crate::ty::is_u8_family(&fmt_ty) {
            let (p, l) = self.u8_family_parts(&fmt_val, &fmt_ty, out);
            let cstr = self.new_reg();
            out.push_str(&format!(
                "  {} = call i8* @agni_bytes_to_cstr(i8* {}, i64 {})\n",
                cstr, p, l
            ));
            cstr
        } else {
            fmt_val
        };
        let mut parts = vec![format!("i8* {}", fmt_ptr)];
        for arg in &args[1..] {
            let (val, ty) = self.generate_expr(arg, locals, out)?;
            let (val, ty) = self.deref_if_ref(val, &ty, out);
            parts.push(self.prepare_print_value(val, &ty, out)?);
        }
        let buf = self.new_reg();
        out.push_str(&format!(
            "  {} = call i8* (i8*, ...) @agni_format({})\n",
            buf,
            parts.join(", ")
        ));
        let wrap = self.new_reg();
        out.push_str(&format!(
            "  {} = call i64* @agni_cstr_to_shreni(i8* {})\n",
            wrap, buf
        ));
        Ok((wrap, Type::Shreni(Box::new(Type::Int(IntKind::U8)))))
    }

    /// `print(args...)` (P2 vague 8) : spécifications inférées des types,
    /// jointes par des espaces, saut de ligne final.
    fn generate_print(
        &mut self,
        args: &[Expr],
        locals: &Locals,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let mut specs = String::new();
        let mut parts: Vec<String> = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let (val, ty) = self.generate_expr(arg, locals, out)?;
            let (val, ty) = self.deref_if_ref(val, &ty, out);
            if i > 0 {
                specs.push(' ');
            }
            if crate::ty::is_u8_family(&ty) {
                specs.push_str("%s");
            } else if matches!(&ty, Type::Int(k) if !k.is_signed()) {
                specs.push_str("%lu");
            } else if ty.is_integer() || ty == Type::Satyam {
                specs.push_str("%ld");
            } else if ty.is_float() {
                specs.push_str("%f");
            } else {
                return Err(format!(
                    "print() ne peut pas afficher une valeur de type {}",
                    ty
                ));
            }
            parts.push(self.prepare_print_value(val, &ty, out)?);
        }
        // Pas de saut de ligne dans le tampon : le printf final l'ajoute.
        let fmt_idx = self.get_or_create_string(&specs);
        let fmt_ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds [{} x i8], [{} x i8]* @str.{}, i32 0, i32 0\n",
            fmt_ptr,
            specs.len() + 1,
            specs.len() + 1,
            fmt_idx
        ));
        let buf = self.new_reg();
        let mut call_parts = vec![format!("i8* {}", fmt_ptr)];
        call_parts.extend(parts);
        out.push_str(&format!(
            "  {} = call i8* (i8*, ...) @agni_format({})\n",
            buf,
            call_parts.join(", ")
        ));
        let nl_idx = self.get_or_create_string("%s\n");
        let nl_ptr = self.new_reg();
        out.push_str(&format!(
            "  {} = getelementptr inbounds [4 x i8], [4 x i8]* @str.{}, i32 0, i32 0\n",
            nl_ptr, nl_idx
        ));
        out.push_str(&format!(
            "  call i32 (i8*, ...) @printf(i8* {}, i8* {})\n",
            nl_ptr, buf
        ));
        out.push_str("  call i32 @fflush(i8* null)\n");
        Ok(("0".to_string(), Type::Shunyam))
    }

    /// `parivartaya` / `परिवर्तय` : entier → `f64`, flottant → `i64` (troncature
    /// vers zéro avec saturation aux bornes, NaN → 0). `as` / `as!` sont la
    /// forme générale, vers n'importe quel type numérique.
    fn generate_parivartaya(
        &mut self,
        v: &str,
        ty: &Type,
        out: &mut String,
    ) -> Result<(String, Type), Diag> {
        let f64_ty = Type::Float(FloatKind::F64);
        let i64_ty = Type::Int(IntKind::I64);
        match ty {
            Type::Int(_) => {
                let res = self.emit_convert(v, ty, &f64_ty, out)?;
                Ok((res, f64_ty))
            }
            Type::Float(_) => {
                let widened = self.emit_convert(v, ty, &f64_ty, out)?;
                let res = self.emit_float_to_int(&widened, FloatKind::F64, IntKind::I64, out);
                Ok((res, i64_ty))
            }
            other => Err(format!(
                "La fonction 'parivartaya' convertit un 'पूर्णाङ्कः' (purnanka) en 'दशांशः' (dashamsha) ou inversement, trouvé '{}'",
                other
            )),
        }
    }
}

/// Constante LLVM de type `float` pour un littéral flottant du source : la
/// valeur est arrondie une seule fois, du texte décimal vers `f32`, puis
/// donnée en hexadécimal (la forme que LLVM exige pour un `float` : le motif
/// IEEE du `f32` élargi en `double`).
fn llvm_float32_constant(value: f64, text: &str) -> String {
    let single = text.parse::<f32>().unwrap_or(value as f32);
    format!("0x{:016X}", f64::from(single).to_bits())
}

/// Noms sous lesquels l'instance courante d'une méthode est visible.
const IDAM_NAMES: [&str; 2] = ["इदम्", "idam"];

/// Déclarations libc et runtime Agni (contrat §3).
/// Nombre maximal de globales par programme : une par slot et par
/// initialiseur du runtime (`AGNI_GLOBAL_SLOTS`, `AGNI_GLOBAL_INITS_MAX` dans
/// `runtime/runtime.c`) — gardés en cohérence par un test.
pub(crate) const MAX_GLOBALS: usize = 128;

pub(crate) const RUNTIME_DECLS: &str = "declare i32 @printf(i8*, ...)
declare i32 @fflush(i8*)
declare void @agni_init()
declare void @agni_set_args(i32, i8**)
declare i64* @agni_args()
declare i64 @agni_stack_save()
declare void @agni_stack_restore(i64)
declare void @agni_stack_reclaim(i64)
declare i8* @agni_stack_alloc(i64)
declare i64 @agni_stack_used()
declare i64 @agni_mark_depth()
declare i64* @agni_array_promote(i64*, i64, i64, i64)
declare i64 @agni_promote_begin(i64, i64)
declare i64* @agni_promote_clone_array(i64*, i64, i64)
declare i64* @agni_array_new_dyn(i64, i64, i64)
declare i64* @agni_array_from_bytes_dyn(i8*, i64, i64, i64)
declare i64* @agni_promote_clone_dyn(i64*, i64, i64)
declare i64 @agni_varint_len(i64*)
declare i64* @agni_varint_from_bytes(i8*, i64)
declare i64* @agni_varint_clone(i64*)
declare i64* @agni_varint_from_elems(i8*, i64, i64)
declare i64* @agni_varint_clone_sized(i64*, i64)
declare i8* @agni_varint_elem_sized(i64*, i64, i64)
declare i64* @agni_promote_clone_varint_sized(i64*, i64, i64)
declare i8* @agni_varint_elem(i64*, i64)
declare i64* @agni_promote_clone_varint(i64*, i64)
declare i64* @agni_varint_encode(i64)
declare i64 @agni_varint_decode_bytes(i8*, i64, i64*)
declare void @agni_promote_finish(i64, i64)
declare void @agni_bounds_check(i64, i64)
declare i64* @agni_array_from_bytes(i8*, i64, i64)
declare i64* @agni_bytes_to_shreni(i8*, i64)
declare i8* @agni_unicode_nfd(i8*, i64, i64*)
declare i8* @agni_unicode_nfc(i8*, i64, i64*)
declare i64* @agni_cstr_to_shreni(i8*)
declare i8* @agni_bytes_to_cstr(i8*, i64)
declare i64* @agni_bytes_concat(i8*, i64, i8*, i64)
declare i64 @agni_bytes_cmp(i8*, i64, i8*, i64)
declare i64 @agni_bytes_contains(i8*, i64, i8*, i64)
declare i64* @agni_array_new(i64, i64)
declare i64* @agni_array_clone(i64*, i64)
declare i64* @agni_array_clone_dyn(i64*, i64)
declare i64 @agni_array_len(i64*)
declare i64* @agni_array_push(i64*, i64)
declare i64 @agni_stack_top_id(i64)
declare void @agni_stack_set_top_id(i64, i64)
declare i8* @agni_stack_alloc_id(i64, i64)
declare i64* @agni_array_push_id(i64, i64*, i64)
declare i8* @agni_global_slot(i64, i64)
declare i8* @agni_format(i8*, ...)
declare i8* @agni_format_float_dec(double, i64)
declare void @agni_register_global_init(i8*)
declare i64* @agni_array_set_len(i64*, i64, i64)
declare i64 @agni_array_cap(i64*, i64)
declare i64* @agni_array_reset_to_stack(i64, i64, i64*, i64)
declare void @agni_panic(i8*) noreturn
declare i8* @agni_task_spawn(i8*, i8*, i64)
declare void @agni_task_await_into(i8*, i8*)
declare i64 @agni_task_mark()
declare void @agni_task_join_from(i64)
declare i8* @agni_nadi_new(i64)
declare i8* @agni_tqueue_new(i64, i64)
declare void @agni_tqueue_send(i8*, i8*)
declare i64 @agni_tqueue_recv(i8*, i8*)
declare i64 @agni_tqueue_try_recv(i8*, i8*)
declare void @agni_tqueue_close(i8*)
declare i64 @agni_tqueue_len(i8*)
declare i64 @agni_tqueue_capacity(i8*)
declare void @agni_nadi_send(i8*, i64)
declare i64 @agni_nadi_recv(i8*)
declare double @agni_vargamulam(double)
declare double @agni_ghatam(double, double)
declare i64 @agni_paramamulyam(i64)
declare void @agni_virama(i64)
declare void @agni_samarpana()
declare i64 @agni_samaya_mili()
declare i8* @agni_sanchika_patha(i8*)
declare i64* @agni_env_get(i8*)
declare i64* @agni_os_read_dir(i8*)
declare i64* @agni_os_read_bytes(i8*)
declare i64 @agni_os_write_bytes(i8*, i8*, i64)
declare i64 @agni_os_spawn(i8*, i64*)
declare i8* @agni_os_platform()
declare i64 @agni_os_is_dir(i8*)
declare i64* @agni_f64_bytes(double, i64)
declare i64 @agni_f64_from_bytes(i8*, i64, i64, i64, double*)
declare i64 @agni_os_is_file(i8*)
declare i64 @agni_sanchika_likha(i8*, i8*)
declare i8* @agni_patha_pankti()
declare i8* @agni_vakya_sankhya(i64)
declare i64 @agni_anka_patha(i8*)
declare double @agni_dashamsha_patha(i8*)
declare double @agni_strtod_checked(i8*, i64*)
declare i64 @agni_float_is_finite(double)
declare i8* @agni_format_float_shortest(double)
declare i8* @agni_env_alloc(i64)
declare void @agni_env_free(i8*)
declare void @agni_longret_set(i64, i8*, i64)
declare i64 @agni_longret_active()
declare void @agni_longret_take(i8*, i64)
declare void @agni_set_loc(i8*)
declare void @agni_frame_push(i8*)
declare void @agni_frame_pop()
";

fn is_push_method(m: &str) -> bool {
    matches!(m, "yojaya" | "योजय" | "push")
}

fn is_len_method(m: &str) -> bool {
    matches!(m, "dairghyam" | "दीर्घता" | "len")
}

fn is_cap_method(m: &str) -> bool {
    matches!(m, "cap" | "kshamata" | "क्षमता")
}

fn is_shrink_method(m: &str) -> bool {
    matches!(m, "pop" | "clear" | "resize")
}

/// Vrai si le corps lance (directement, hors corps de tâches imbriquées) une
/// tâche असमकालिक : il faut alors joindre les tâches avant chaque `ret`.
fn contains_async(stmts: &[Statement]) -> bool {
    stmts.iter().any(|s| match s.kind() {
        StatementKind::Async { .. } => true,
        StatementKind::Scope(body) => contains_async(body),
        StatementKind::VarDecl { init, .. }
        | StatementKind::TupleDecl { init, .. }
        | StatementKind::Assign { expr: init, .. }
        | StatementKind::RefAssign { expr: init, .. }
        | StatementKind::AssignOp { expr: init, .. }
        | StatementKind::ChanSend { expr: init, .. } => expr_contains_async(init),
        StatementKind::FieldAssign { object, expr, .. }
        | StatementKind::FieldAssignOp { object, expr, .. } => {
            expr_contains_async(object) || expr_contains_async(expr)
        }
        StatementKind::IndexAssign { array, index, expr }
        | StatementKind::IndexAssignOp {
            array, index, expr, ..
        } => expr_contains_async(array) || expr_contains_async(index) || expr_contains_async(expr),
        StatementKind::For { iter, body, .. } => expr_contains_async(iter) || contains_async(body),
        StatementKind::While { cond, body } => expr_contains_async(cond) || contains_async(body),
        StatementKind::Guard { cond, else_body } => {
            expr_contains_async(cond) || contains_async(else_body)
        }
        StatementKind::Defer { body } => contains_async(body),
        StatementKind::ConstFor { body, .. } => contains_async(body),
        StatementKind::Return(Some(e)) | StatementKind::ReturnFrom { expr: Some(e), .. } => {
            expr_contains_async(e)
        }
        StatementKind::Assert { cond, .. } => expr_contains_async(cond),
        StatementKind::Expr(e) => expr_contains_async(e),
        StatementKind::Break
        | StatementKind::Continue
        | StatementKind::Return(None)
        | StatementKind::ReturnFrom { expr: None, .. } => false,
    })
}

fn expr_contains_async(e: &Expr) -> bool {
    match e.kind() {
        ExprKind::Number(_)
        | ExprKind::BigInt(_)
        | ExprKind::FloatLit { .. }
        | ExprKind::StringLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Variable(_)
        | ExprKind::Idam
        | ExprKind::Null
        | ExprKind::SizeOf { .. }
        | ExprKind::OffsetOf { .. } => false,
        ExprKind::Cast { expr, .. }
        | ExprKind::Unary { expr, .. }
        | ExprKind::RefOf(expr)
        | ExprKind::Await(expr)
        | ExprKind::ChanRecv(expr)
        | ExprKind::FieldAccess { object: expr, .. } => expr_contains_async(expr),
        ExprKind::StructInit { fields, .. } => fields.iter().any(|(_, e)| expr_contains_async(e)),
        ExprKind::MethodCall { object, args, .. } => {
            expr_contains_async(object) || args.iter().any(expr_contains_async)
        }
        ExprKind::ArrayLit(items) | ExprKind::TupleLit(items) => {
            items.iter().any(expr_contains_async)
        }
        ExprKind::RepeatLit { value, count } => {
            expr_contains_async(value) || expr_contains_async(count)
        }
        ExprKind::IndexAccess { array, index } => {
            expr_contains_async(array) || expr_contains_async(index)
        }
        ExprKind::Binary { left, right, .. } => {
            expr_contains_async(left) || expr_contains_async(right)
        }
        ExprKind::Call { args, .. } => args.iter().any(expr_contains_async),
        ExprKind::EnumVariant { payload, .. } => {
            payload.as_deref().is_some_and(expr_contains_async)
        }
        ExprKind::Block { stmts, .. } => contains_async(stmts),
        ExprKind::Lambda { body, .. } => expr_contains_async(body),
        ExprKind::CallValue { callee, args } => {
            expr_contains_async(callee) || args.iter().any(expr_contains_async)
        }
        ExprKind::ConstIf {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_contains_async(cond)
                || expr_contains_async(then_branch)
                || else_branch.as_deref().is_some_and(expr_contains_async)
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_contains_async(cond)
                || expr_contains_async(then_branch)
                || else_branch.as_deref().is_some_and(expr_contains_async)
        }
        ExprKind::Match { expr, arms } => {
            expr_contains_async(expr) || arms.iter().any(|a| expr_contains_async(&a.body))
        }
        ExprKind::Range { start, end, .. } => {
            start.as_deref().is_some_and(expr_contains_async)
                || end.as_deref().is_some_and(expr_contains_async)
        }
    }
}

/// Noms de variables référencés dans un bloc (sur-approximation : un nom
/// redéclaré dans le bloc est aussi compté). Sert au calcul des captures.
pub(crate) fn collect_names_in_block(stmts: &[Statement], names: &mut HashSet<String>) {
    for s in stmts {
        match s.kind() {
            StatementKind::VarDecl { init, .. } | StatementKind::TupleDecl { init, .. } => {
                collect_names_in_expr(init, names)
            }
            StatementKind::Assign { name, expr } => {
                names.insert(name.clone());
                collect_names_in_expr(expr, names);
            }
            StatementKind::RefAssign { place, expr } => {
                collect_names_in_expr(place, names);
                collect_names_in_expr(expr, names);
            }
            StatementKind::FieldAssign { object, expr, .. } => {
                collect_names_in_expr(object, names);
                collect_names_in_expr(expr, names);
            }
            StatementKind::IndexAssign { array, index, expr } => {
                collect_names_in_expr(array, names);
                collect_names_in_expr(index, names);
                collect_names_in_expr(expr, names);
            }
            StatementKind::AssignOp { name, expr, .. } => {
                names.insert(name.clone());
                collect_names_in_expr(expr, names);
            }
            StatementKind::FieldAssignOp { object, expr, .. } => {
                collect_names_in_expr(object, names);
                collect_names_in_expr(expr, names);
            }
            StatementKind::IndexAssignOp {
                array, index, expr, ..
            } => {
                collect_names_in_expr(array, names);
                collect_names_in_expr(index, names);
                collect_names_in_expr(expr, names);
            }
            StatementKind::Scope(b) | StatementKind::Async { body: b, .. } => {
                collect_names_in_block(b, names)
            }
            StatementKind::ChanSend { channel, expr } => {
                collect_names_in_expr(channel, names);
                collect_names_in_expr(expr, names);
            }
            StatementKind::While { cond, body } => {
                collect_names_in_expr(cond, names);
                collect_names_in_block(body, names);
            }
            StatementKind::Guard { cond, else_body } => {
                collect_names_in_expr(cond, names);
                collect_names_in_block(else_body, names);
            }
            StatementKind::Defer { body } => {
                collect_names_in_block(body, names);
            }
            StatementKind::ConstFor { body, .. } => {
                collect_names_in_block(body, names);
            }
            StatementKind::For { iter, body, .. } => {
                collect_names_in_expr(iter, names);
                collect_names_in_block(body, names);
            }
            StatementKind::Assert { cond, .. } => collect_names_in_expr(cond, names),
            StatementKind::Return(Some(e))
            | StatementKind::ReturnFrom { expr: Some(e), .. }
            | StatementKind::Expr(e) => collect_names_in_expr(e, names),
            StatementKind::Return(None)
            | StatementKind::ReturnFrom { expr: None, .. }
            | StatementKind::Break
            | StatementKind::Continue => {}
        }
    }
}

pub(crate) fn collect_names_in_expr(e: &Expr, names: &mut HashSet<String>) {
    match e.kind() {
        ExprKind::Variable(n) => {
            names.insert(n.clone());
        }
        ExprKind::Idam => {
            for n in IDAM_NAMES {
                names.insert(n.to_string());
            }
        }
        ExprKind::Number(_)
        | ExprKind::BigInt(_)
        | ExprKind::FloatLit { .. }
        | ExprKind::StringLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::SizeOf { .. }
        | ExprKind::OffsetOf { .. } => {}
        ExprKind::Cast { expr, .. } => collect_names_in_expr(expr, names),
        ExprKind::Unary { expr, .. } => collect_names_in_expr(expr, names),
        ExprKind::StructInit { fields, .. } => fields
            .iter()
            .for_each(|(_, f)| collect_names_in_expr(f, names)),
        ExprKind::FieldAccess { object, .. } => collect_names_in_expr(object, names),
        ExprKind::RefOf(inner) => collect_names_in_expr(inner, names),
        ExprKind::MethodCall { object, args, .. } => {
            collect_names_in_expr(object, names);
            args.iter().for_each(|a| collect_names_in_expr(a, names));
        }
        ExprKind::ArrayLit(items) => items.iter().for_each(|a| collect_names_in_expr(a, names)),
        ExprKind::RepeatLit { value, count } => {
            collect_names_in_expr(value, names);
            collect_names_in_expr(count, names);
        }
        ExprKind::IndexAccess { array, index } => {
            collect_names_in_expr(array, names);
            collect_names_in_expr(index, names);
        }
        ExprKind::Binary { left, right, .. } => {
            collect_names_in_expr(left, names);
            collect_names_in_expr(right, names);
        }
        ExprKind::Call { args, .. } | ExprKind::TupleLit(args) => {
            args.iter().for_each(|a| collect_names_in_expr(a, names))
        }
        ExprKind::EnumVariant { payload, .. } => {
            if let Some(p) = payload {
                collect_names_in_expr(p, names);
            }
        }
        ExprKind::Await(x) | ExprKind::ChanRecv(x) => collect_names_in_expr(x, names),
        ExprKind::Block { stmts, .. } => collect_names_in_block(stmts, names),
        ExprKind::Lambda { body, .. } => collect_names_in_expr(body, names),
        ExprKind::CallValue { callee, args } => {
            collect_names_in_expr(callee, names);
            for a in args {
                collect_names_in_expr(a, names);
            }
        }
        ExprKind::ConstIf {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_names_in_expr(cond, names);
            collect_names_in_expr(then_branch, names);
            if let Some(e) = else_branch {
                collect_names_in_expr(e, names);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_names_in_expr(cond, names);
            collect_names_in_expr(then_branch, names);
            if let Some(e) = else_branch {
                collect_names_in_expr(e, names);
            }
        }
        ExprKind::Match { expr, arms } => {
            collect_names_in_expr(expr, names);
            for a in arms {
                collect_names_in_expr(&a.body, names);
            }
        }
        ExprKind::Range { start, end, .. } => {
            if let Some(start) = start {
                collect_names_in_expr(start, names);
            }
            if let Some(end) = end {
                collect_names_in_expr(end, names);
            }
        }
    }
}

/// Alignement de stockage d'un type scalaire. Un champ de petite taille
/// n'est pas forcément aligné sur 8 octets : annoncer plus que l'adresse réelle
/// serait un comportement indéfini pour LLVM.
fn llvm_align(ty: &Type) -> usize {
    match ty {
        Type::Satyam | Type::Shunyam => 1,
        Type::Int(k) => (k.bits() / 8).max(1) as usize,
        Type::Float(FloatKind::F32) => 4,
        Type::FixedArray(elem, _) => llvm_align(elem),
        Type::RelRef { bits, .. } => (*bits / 8).max(1) as usize,
        Type::Index { base, .. } => llvm_align(base),
        Type::BoundedArray(elem, _) => llvm_align(elem).max(8),
        Type::FrozenArray(_)
        | Type::DynBoundedArray(_)
        | Type::VarintArray(_)
        | Type::GrowShrinkArray(_) => 8,
        _ => 8,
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

/// Encodage injectif d'un identifiant Agni en fragment de symbole LLVM :
/// caractère ASCII alphanumérique conservé, tout autre caractère (y compris
/// `_`) remplacé par `_<HEX>_` (code point en hexadécimal majuscule).
pub fn mangle(s: &str) -> String {
    let mut res = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            res.push(c);
        } else {
            res.push_str(&format!("_{:X}_", c as u32));
        }
    }
    res
}

fn split_ns_prefix(name: &str) -> Option<(&str, &str)> {
    let limit = name.find('<').unwrap_or(name.len());
    name[..limit]
        .find("::")
        .map(|i| (&name[..i], &name[i + 2..]))
}

/// Symbole d'une fonction désignée par son nom résolu : `nom` dans l'espace
/// global, `ns::nom` dans un espace de noms (`main` reste `main`).
pub fn function_symbol(name: &str) -> String {
    if name == "main" {
        return "main".to_string();
    }
    match split_ns_prefix(name) {
        Some((ns, name)) => format!("agni_f.{}.{}", mangle(ns), mangle(name)),
        None => format!("agni_f.{}", mangle(name)),
    }
}

/// Symbole C d'une fonction `export` (P3) : nom brut si ASCII sûr,
/// sinon mangling habituel ; espace de noms joint par `_`.
pub fn export_symbol(f: &Function) -> String {
    fn part(s: &str) -> String {
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            s.to_string()
        } else {
            mangle(s)
        }
    }
    match &f.namespace {
        Some(ns) => format!("{}_{}", part(ns), part(&f.name)),
        None => part(&f.name),
    }
}

/// Symbole d'une méthode d'une रूपम् désignée par son nom résolu :
/// `agni_m.[<espace>.]<structure>.<méthode>`.
pub fn method_symbol(struct_name: &str, method: &str) -> String {
    match split_ns_prefix(struct_name) {
        Some((ns, s)) => format!("agni_m.{}.{}.{}", mangle(ns), mangle(s), mangle(method)),
        None => format!("agni_m.{}.{}", mangle(struct_name), mangle(method)),
    }
}

/// Deux espaces de noms peuvent déclarer une रूपम् du même nom : le type
/// LLVM porte le nom qualifié.
fn struct_type_name(name: &str) -> String {
    format!("%struct.{}", mangle(name))
}

fn enum_type_name(name: &str) -> String {
    format!("%enum.{}", mangle(name))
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
        let mut program = parser.parse_program().unwrap();
        if crate::monomorph::has_generics(&program) {
            program = crate::monomorph::monomorphize(&program).unwrap();
        }
        let typechecker = TypeChecker::new();
        let info = typechecker.check_concrete_with_info(&program).unwrap();
        let mut codegen = CodeGen::new(debug_checks);
        codegen.set_proven_bounds(info.proven_bounds);
        codegen.set_reclaim_hints(info.reclaim_hints);
        codegen.generate(&program).unwrap()
    }

    /// Lexer -> Parser seulement (sans typechecker) : pour construire un AST
    /// puis le compléter à la main (syntaxe nadi / pratijna / `mana t =
    /// asamakalika` pas encore disponible dans ce module).
    fn parse_only(code: &str) -> Program {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_program().unwrap()
    }

    /// Parser -> CodeGen (release), sans typechecker.
    fn ir_of(code: &str) -> String {
        ir_of_program(&parse_only(code))
    }

    fn ir_of_program(program: &Program) -> String {
        CodeGen::new(false)
            .generate(program)
            .unwrap_or_else(|e| panic!("échec de génération : {}", e))
    }

    /// Texte de la fonction dont la ligne `define` contient `needle`.
    fn function_body<'a>(ir: &'a str, needle: &str) -> &'a str {
        let start = ir
            .lines()
            .find(|l| l.starts_with("define ") && l.contains(needle))
            .map(|l| ir.find(l).unwrap())
            .unwrap_or_else(|| panic!("fonction '{}' absente :\n{}", needle, ir));
        let end = ir[start..]
            .find("\n}\n")
            .map(|e| start + e + 3)
            .unwrap_or(ir.len());
        &ir[start..end]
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
        assert!(
            ir.contains("extractvalue { i64, i1 }"),
            "champs de paire extraits"
        );
        assert!(
            ir.contains("call void @agni_panic("),
            "panic runtime appelée"
        );
        assert!(
            ir.contains("unreachable"),
            "bloc de débordement terminé par unreachable"
        );
        // Le message FR est échappé octet par octet dans l'IR ('é' -> \C3\A9),
        // on vérifie donc un préfixe ASCII pur.
        assert!(
            ir.contains("bordement arithm"),
            "message FR présent (échappé)"
        );
    }

    #[test]
    fn test_release_mode_has_no_overflow_checks() {
        // + - * enveloppants en release : ni intrinsic ni panique (le
        // programme ne contient aucune division, seule opération toujours
        // vérifiée — cf. test_release_mode_still_checks_division).
        let ir = generate_ir(OVERFLOW_SRC, false);
        assert!(
            !ir.contains("with.overflow"),
            "l'IR non-debug ne doit contenir aucun intrinsic d'overflow :\n{}",
            ir
        );
        assert!(
            !ir.contains("call void @agni_panic("),
            "l'IR non-debug ne doit pas appeler agni_panic pour + - *"
        );
        assert!(
            ir.contains(" = add i64 "),
            "addition i64 brute (wrap silencieux)"
        );
    }

    #[test]
    fn test_release_mode_still_checks_division() {
        let code = r#"
        karyam d(a: purnanka, b: purnanka) -> purnanka { pratigaccha a / b; }
        karyam m(a: purnanka, b: purnanka) -> purnanka { pratigaccha a % b; }
        karyam mukhyam() -> purnanka { pratigaccha d(10, 2) + m(7, 3); }
        "#;
        let ir = generate_ir(code, false);
        let d = function_body(&ir, "@agni_f.d(");
        assert!(
            d.contains("icmp eq i64 %arg") || d.contains("icmp eq i64 %r"),
            "garde du diviseur :\n{}",
            d
        );
        assert!(
            d.contains(", -9223372036854775808"),
            "garde i64.MIN / -1 :\n{}",
            d
        );
        assert!(
            d.contains("call void @agni_panic("),
            "panique en release :\n{}",
            d
        );
        // La garde précède l'instruction (pas de sdiv brut avant le test)
        let guard = d.find("icmp eq i64").unwrap();
        let sdiv = d.find(" = sdiv i64 ").expect("sdiv émis");
        assert!(guard < sdiv, "garde avant sdiv :\n{}", d);
        let m = function_body(&ir, "@agni_f.m(");
        assert!(
            m.contains(" = srem i64 ") && m.contains("call void @agni_panic("),
            "srem gardé :\n{}",
            m
        );
        assert!(
            ir.contains("Division par z"),
            "message « Division par zéro »"
        );
        assert!(
            !ir.contains("with.overflow"),
            "pas d'intrinsic d'overflow en release"
        );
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
        assert!(
            ir.contains("icmp eq i64"),
            "comparaison explicite du diviseur"
        );
        assert!(
            ir.contains("Division par z"),
            "message division par zéro présent"
        );
        // Garde i64.MIN / -1
        assert!(
            ir.contains("-9223372036854775808"),
            "constante i64.MIN comparée"
        );
        // Les opérations réelles survivent dans les blocs de continuation
        assert!(
            ir.contains(" = sdiv i64 "),
            "sdiv toujours émis après les gardes"
        );
        assert!(
            ir.contains(" = srem i64 "),
            "srem toujours émis après les gardes"
        );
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
        assert!(
            ir.contains(" = sub i64 0, "),
            "négation émise après la garde"
        );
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
        assert!(
            ir.contains(" = sitofp i64 "),
            "conversion i64 -> double par sitofp :\n{}",
            ir
        );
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
            parivartya i = 0 ;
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
    fn test_if_expression_value_slot() {
        // Un 'yadi' en expression range sa valeur dans un alloca hoisté,
        // rempli par chaque bras et lu à la jonction 'merge'.
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana x = yadi (1 < 2) { 10 } anyatha { 20 };
            mudraya("%ld\n", x);
            pratigaccha 0;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(
            ir.matches(" = alloca i64,").count() >= 2,
            "un alloca pour 'x' et un pour le résultat du यदि :\n{}",
            ir
        );
        assert!(ir.contains("merge"), "bloc de jonction attendu :\n{}", ir);
        assert!(
            ir.contains(" = load i64, i64*"),
            "lecture du résultat à la jonction :\n{}",
            ir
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
        assert!(
            ir.contains(" = fptosi double "),
            "conversion double -> i64 par fptosi"
        );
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
        assert!(
            ir.contains(" = and i64 "),
            "ET bit à bit sur पूर्णाङ्कः :\n{}",
            ir
        );
        assert!(
            ir.contains(" = or i64 "),
            "OU bit à bit sur पूर्णाङ्कः :\n{}",
            ir
        );
        assert!(
            ir.contains(" = xor i64 "),
            "XOR bit à bit sur पूर्णाङ्कः :\n{}",
            ir
        );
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
        assert!(
            ir.contains(" = xor i64 "),
            "complément à un (~x == x ^ -1) :\n{}",
            ir
        );
        assert!(
            ir.contains(" = xor i64 %"),
            "compteur et opérande réels :\n{}",
            ir
        );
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
        assert!(
            ir.contains(" = ashr i64 "),
            "décalage arithmétique à droite pour le signé :\n{}",
            ir
        );
        assert!(
            !ir.contains(" = lshr i64 "),
            "pas de décalage logique pour पूर्णाङ्कः (i64 signé)"
        );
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
        assert!(
            !ir.contains("call void @agni_panic("),
            "aucun appel de panique émis :\n{}",
            ir
        );
        assert!(
            ir.contains(" = and i64 "),
            "les opérations bit à bit restent émises en mode debug :\n{}",
            ir
        );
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
            parivartya i = 0 ;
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
        assert!(
            ir.contains("while.cond."),
            "labels while.cond présents :\n{}",
            ir
        );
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
            parivartya i = 0 ;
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
        // Les rollbacks (marque du क्षेत्र commune, puis pile propre de la
        // variable croissante antarani) doivent précéder le saut, dans cet ordre.
        let restore_idx = lines[..br_idx]
            .iter()
            .rposition(|l| l.contains("call void @agni_stack_restore("))
            .unwrap_or_else(|| panic!("agni_stack_restore absent avant tyaj :\n{}", ir));
        let own_idx = lines[..br_idx]
            .iter()
            .rposition(|l| l.contains("call void @agni_stack_set_top_id("))
            .unwrap_or_else(|| panic!("restauration de pile propre absente avant tyaj :\n{}", ir));
        assert!(
            restore_idx < own_idx,
            "rollback commun avant restauration propre :\n{}",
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
        let count = ir
            .matches(format!("br label %{}", cond_label).as_str())
            .count();
        assert_eq!(
            count, 2,
            "entrée de boucle + punah attendus comme branchements vers {} :\n{}",
            cond_label, ir
        );
    }

    // =====================================================================
    // Sémantique par valeur des रूपम् / जाति, tâches, canaux, mangling
    // =====================================================================

    /// Échoue si un `alloca` apparaît hors du bloc 'entry' d'une fonction.
    fn assert_allocas_in_entry(ir: &str) {
        let mut in_entry = false;
        let mut current = "";
        for line in ir.lines() {
            if line.starts_with("define ") {
                current = line;
                in_entry = false;
            } else if line == "entry:" {
                in_entry = true;
            } else if line.ends_with(':') && !line.starts_with(' ') {
                in_entry = false;
            } else if line.contains(" = alloca ") {
                assert!(
                    in_entry,
                    "alloca hors du bloc entry dans {} : {}\n{}",
                    current, line, ir
                );
            }
        }
    }

    /// Échoue si une fonction utilise un registre `%rN` qu'elle ne définit pas
    /// (fuite d'état entre une fonction parente et un corps de tâche).
    fn assert_registers_local(ir: &str) {
        let mut rest = ir;
        while let Some(start) = rest.find("\ndefine ") {
            let body_start = start + 1;
            let end = rest[body_start..]
                .find("\n}\n")
                .map(|e| body_start + e)
                .unwrap_or(rest.len());
            let body = &rest[body_start..end];
            let mut defined = HashSet::new();
            for l in body.lines() {
                if let Some(def) = l.trim_start().strip_prefix("%r")
                    && let Some(eq) = def.find(" = ")
                {
                    defined.insert(format!("%r{}", &def[..eq]));
                }
            }
            let bytes = body.as_bytes();
            let mut i = 0;
            while let Some(pos) = body[i..].find("%r") {
                let s = i + pos + 2;
                let mut e = s;
                while e < bytes.len() && bytes[e].is_ascii_digit() {
                    e += 1;
                }
                if e > s {
                    let reg = &body[i + pos..e];
                    assert!(
                        defined.contains(reg),
                        "registre {} utilisé sans être défini dans :\n{}",
                        reg,
                        body
                    );
                }
                i = e.max(s);
            }
            rest = &rest[end..];
        }
    }

    /// Registre `@str.N` de la chaîne littérale `text` (encodée LLVM).
    fn string_global(ir: &str, encoded: &str) -> Option<String> {
        ir.lines()
            .find(|l| l.starts_with("@str.") && l.contains(&format!("c\"{}\\00\"", encoded)))
            .map(|l| l.split(' ').next().unwrap().to_string())
    }

    fn main_body_mut(program: &mut Program) -> &mut Vec<Statement> {
        &mut program
            .functions
            .iter_mut()
            .find(|f| f.name == "main")
            .expect("fonction main")
            .body
    }

    /// Structures imbriquées, जाति retournées / en payload, méthodes, श्रेणी
    /// de रूपम्, appels utilisés comme valeurs partout.
    const VALUES_SRC: &str = r#"
    rupam In { a: purnanka, b: purnanka }
    rupam Out { i: In, z: purnanka, f: satyam }
    jati opt { asti(In), nasti, sankhya(dashamsha), shabda(vakyam), suchi(shreni[purnanka]) }

    In sadhayati {
        karyam yogah() -> purnanka { pratigaccha idam.a + idam.b; }
        karyam vardhaya(n: purnanka) -> shunyam { idam.a = idam.a + n; }
        karyam dvigunam() -> In { pratigaccha In { a: idam.a * 2, b: idam.b * 2 }; }
        karyam vikalpa() -> opt { pratigaccha opt::asti(idam); }
    }

    karyam mk(a: purnanka, b: purnanka) -> In { pratigaccha In { a: a, b: b }; }
    karyam mko(v: purnanka) -> opt {
        yadi (v > 0) { pratigaccha opt::asti(mk(v, v + 1)); }
        pratigaccha opt::nasti;
    }
    karyam badal(p: In) -> purnanka { p.a = 1000; pratigaccha p.a; }
    karyam ex(o: Out) -> In { pratigaccha o.i; }

    karyam mukhyam() -> purnanka {
        mana o = Out { i: In { a: 5, b: 6 }, z: 9, f: satyam };
        mudraya("%ld %ld %ld\n", o.i.b, o.z, o.f);
        o.i.a = 50;
        o.i = mk(7, 8);
        mana q = o.i;
        mudraya("%ld %ld\n", mk(1, 2).b, mk(3, 4).yogah());
        mudraya("%ld\n", mk(3, 4).dvigunam().dvigunam().a);
        mana p = mk(10, 20);
        mudraya("%ld %ld\n", badal(p), ex(o).b);
        p.vardhaya(5);
        mana arr = [mk(1, 1), In { a: 2, b: 2 }, p];
        arr[1].a = 77;
        mana e = arr[1];
        arr[0] = q;
        arr.push(mk(31, 32));
        mudraya("%ld %ld\n", arr[3].yogah(), e.a);
        parivartya i = 0;
        yavat (i < 10) {
            mana t = mko(i);
            pariksha t {
                opt::asti(v) => { v.b = 0; mudraya("%ld\n", v.a); },
                opt::nasti => { mudraya("nasti\n"); }
            }
            pariksha mk(i, i).vikalpa() {
                opt::asti(w) => { mudraya("%ld\n", w.b); },
                opt::nasti => { mudraya("x\n"); }
            }
            parivartya k = opt::sankhya(2.5);
            k = opt::shabda("s");
            k = opt::suchi([1, 2]);
            i = i + 1;
        }
        pratigaccha 0;
    }
    "#;

    /// Tâches : captures de tous types, poignée प्रतिज्ञा, `pratigaccha`
    /// dans un corps de tâche (dans un क्षेत्र), tâches imbriquées, captures
    /// d'`idam`. Les paramètres `ch` sont ensuite retypés en नाडी et la
    /// première tâche de main reçoit la poignée `t` (AST complété à la main).
    const ASYNC_SRC: &str = r#"
    rupam P { x: purnanka, s: vakyam }
    jati E { ek(purnanka), do }
    P sadhayati {
        karyam prakshepa(ch: purnanka) -> shunyam {
            asamakalika { preshaya(ch, idam.x); }
        }
    }
    karyam karya(ch: purnanka, n: purnanka) -> purnanka {
        kshetram {
            mana tmp = [n, n * 2];
            asamakalika {
                kshetram { mana z = [1]; pratigaccha tmp[1] + z[0]; }
            }
            pratigaccha n;
        }
    }
    karyam mukhyam() -> purnanka {
        mana f = 1.5;
        mana b = satyam;
        mana s = "shabda";
        mana a = [1, 2, 3];
        mana p = P { x: 7, s: "pa" };
        mana e = E::ek(5);
        mana ca = nadi_new(10);
        asamakalika {
            mana local = f;
            mudraya("%f %ld %s %ld %ld\n", local, b, s, a[1], p.x);
            pariksha e { E::ek(v) => { preshaya(ca, v); }, E::do => { preshaya(ca, 0); } }
            asamakalika { preshaya(ca, a[2]); }
            pratigaccha 3;
        }
        mana r = pratikshasva(t);
        mudraya("%ld %ld\n", r, svikuru(ca));
        p.prakshepa(ca);
        pratigaccha karya(ca, r);
    }
    karyam suchi(n: purnanka) -> shreni[purnanka] {
        kshetram {
            mana r = [n];
            asamakalika { mudraya("%ld\n", n); }
            pratigaccha r;
        }
    }
    "#;

    fn async_program() -> Program {
        let mut program = parse_only(ASYNC_SRC);
        for f in program
            .functions
            .iter_mut()
            .chain(program.impls.iter_mut().flat_map(|i| i.methods.iter_mut()))
        {
            for p in f.params.iter_mut().filter(|p| p.name == "ch") {
                p.ty = Type::Nadi;
            }
        }
        let body = main_body_mut(&mut program);
        let task = body
            .iter_mut()
            .find(|s| matches!(s.kind(), StatementKind::Async { .. }))
            .expect("asamakalika dans main");
        if let StatementKind::Async { task_var, .. } = &mut task.kind {
            *task_var = Some("t".to_string());
        }
        program
    }

    const CHANNEL_SRC: &str = r#"
    karyam mukhyam() -> purnanka {
        mana ca = nadi_new(5);
        preshaya(ca, 41);
        mana r = svikuru(ca) + 1;
        mudraya("%ld\n", r);
        pratigaccha 0;
    }
    "#;

    /// `pariksha` dont les bras `b` / `g` sont ensuite transformés en joker.
    const MATCH_SRC: &str = r#"
    jati c { r, g, b }
    karyam mukhyam() -> purnanka {
        mana v: c = c::g;
        pariksha v {
            c::r => { mudraya("R\n"); },
            c::b => { mudraya("W\n"); },
            c::g => { mudraya("G\n"); }
        }
        pratigaccha 0;
    }
    "#;

    /// Transforme le bras de variante `variant` du premier pariksha de main en joker.
    fn match_program_with_wildcard(variant: &str) -> Program {
        let mut program = parse_only(MATCH_SRC);
        for s in main_body_mut(&mut program).iter_mut() {
            let StatementKind::Expr(e) = &mut s.kind else {
                continue;
            };
            if let ExprKind::Match { arms, .. } = &mut e.kind {
                let arm = arms
                    .iter_mut()
                    .find(|a| matches!(&a.pattern, Pattern::Variant { variant: v, .. } if v == variant))
                    .unwrap();
                arm.pattern = Pattern::Wildcard;
            }
        }
        program
    }

    const DEFAULT_RET_SRC: &str = r#"
    rupam P { x: purnanka }
    jati opt { asti(purnanka), nasti }
    karyam fe(x: purnanka) -> opt { yadi (x > 0) { pratigaccha opt::asti(x); } }
    karyam fs(x: purnanka) -> P { yadi (x > 0) { pratigaccha P { x: x }; } }
    karyam fd(x: purnanka) -> dashamsha { yadi (x > 0) { pratigaccha 1.5; } }
    karyam mukhyam() -> purnanka { mana o = fe(1); mana p = fs(1); pratigaccha p.x; }
    "#;

    // --- Point 1 : जाति retournée par valeur ---
    #[test]
    fn test_enum_returned_by_value() {
        let ir = ir_of(VALUES_SRC);
        let mko = function_body(&ir, "@agni_f.mko(");
        assert!(
            mko.starts_with("define %enum.opt @agni_f.mko(i64 %arg.0)"),
            "{}",
            mko
        );
        assert!(
            mko.contains("ret %enum.opt %r"),
            "retour d'agrégat :\n{}",
            mko
        );
        assert!(
            !mko.contains("ret %enum.opt*"),
            "jamais de pointeur vers la pile de l'appelé :\n{}",
            mko
        );
        let main = function_body(&ir, "@main(");
        assert!(main.contains(" = call %enum.opt @agni_f.mko("), "{}", main);
        // Variable जाति : stockage propre (alloca de l'agrégat, pas d'un pointeur)
        assert!(ir.contains(" = alloca %enum.opt, align 8"));
        assert!(!ir.contains("alloca %enum.opt*"));
    }

    // --- Point 2 : aucun alloca hors du bloc entry ---
    #[test]
    fn test_all_allocas_hoisted_to_entry() {
        assert_allocas_in_entry(&ir_of(VALUES_SRC));
        assert_allocas_in_entry(&ir_of_program(&async_program()));
        let loop_src = r#"
        jati c { r, g }
        karyam mukhyam() -> purnanka {
            parivartya v: c = c::r; parivartya i = 0;
            yavat (i < 50000000) { v = c::g; i = i + 1; }
            pratigaccha 0;
        }
        "#;
        let ir = ir_of(loop_src);
        assert_allocas_in_entry(&ir);
        assert_eq!(
            ir.matches(" = alloca %enum.c").count(),
            3,
            "v + deux temporaires :\n{}",
            ir
        );
    }

    // --- Point 3 : champs रूपम् embarqués par valeur ---
    /// (taille, alignement) LLVM d'un type tel qu'émis dans l'IR — miroir de
    /// la data layout de la cible : alignement naturel seul, taille de la
    /// structure arrondie à l'alignement de son membre le plus aligné.
    fn llvm_size_align(ty: &str, structs: &HashMap<String, Vec<String>>) -> Option<(u64, u64)> {
        let ty = ty.trim();
        if ty.ends_with('*') {
            return Some((8, 8));
        }
        // Les clés de `structs` sont les noms de types LLVM (`%struct.X`).
        if ty.starts_with('%') {
            let (_, size, align) = llvm_struct_layout(structs.get(ty)?, structs)?;
            return Some((size, align));
        }
        if let Some(inner) = ty.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            let (n, elem) = inner.split_once(" x ")?;
            let (size, align) = llvm_size_align(elem, structs)?;
            return Some((size * n.parse::<u64>().ok()?, align));
        }
        if ty.starts_with('{') {
            let inner = ty.strip_prefix('{').and_then(|t| t.strip_suffix('}'))?;
            let members: Vec<String> = split_llvm_members(inner);
            let (_, size, align) = llvm_struct_layout(&members, structs)?;
            return Some((size, align));
        }
        Some(match ty {
            "double" => (8, 8),
            "float" => (4, 4),
            "i1" | "i8" => (1, 1),
            "i16" => (2, 2),
            "i32" => (4, 4),
            "i64" => (8, 8),
            _ => return None,
        })
    }

    fn split_llvm_members(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        let mut cur = String::new();
        for c in s.chars() {
            match c {
                '{' | '[' => {
                    depth += 1;
                    cur.push(c);
                }
                '}' | ']' => {
                    depth -= 1;
                    cur.push(c);
                }
                ',' if depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
                _ => cur.push(c),
            }
        }
        if !cur.trim().is_empty() {
            out.push(cur.trim().to_string());
        }
        out
    }

    /// (offset des membres, taille, alignement) d'un type structure LLVM.
    fn llvm_struct_layout(
        members: &[String],
        structs: &HashMap<String, Vec<String>>,
    ) -> Option<(Vec<u64>, u64, u64)> {
        let mut offsets = Vec::new();
        let mut offset = 0u64;
        let mut max_align = 1u64;
        for m in members {
            let (size, align) = llvm_size_align(m, structs)?;
            offset = offset.div_ceil(align) * align;
            offsets.push(offset);
            offset += size;
            max_align = max_align.max(align);
        }
        Some((offsets, offset.div_ceil(max_align) * max_align, max_align))
    }

    #[test]
    fn emitted_struct_types_match_the_layout_model() {
        // Revue du 13/12 (C5) : `sizeof`, `offsetof` et les copies viennent du
        // modèle (`ty::layout_*`), les accès aux champs de l'agencement LLVM.
        // Les deux doivent coïncider, alignements déclarés compris.
        let src = concat!(
            "rupam align(16) Inner { a: purnanka }\n",
            "rupam align(32) Wide { i: Inner, b: satyam, t: purnanka[3], c: i32 }\n",
            "rupam Outer { x: purnanka, inner: Inner, w: Wide, y: purnanka, f: dashamsha, s: i8[3] }\n",
            "rupam Plain { a: i32, b: i8, c: purnanka }\n",
            "karyam mukhyam() -> purnanka { pratigaccha 0; }\n",
        );
        let program = parse_only(src);
        let mut cg = CodeGen::new(false);
        cg.register_types(&program);
        let structs: HashMap<String, Vec<String>> = cg
            .struct_map
            .iter()
            .map(|(k, info)| (struct_type_name(k), info.llvm_members.clone()))
            .collect();
        assert_eq!(structs.len(), 4);
        for (key, info) in &cg.struct_map {
            let members = &structs[&struct_type_name(key)];
            let (offsets, llvm_size, _) = llvm_struct_layout(members, &structs)
                .unwrap_or_else(|| panic!("membres illisibles : {members:?}"));
            let (model_size, _) = cg
                .layout_size_and_align(&Type::Custom(key.clone()))
                .unwrap();
            assert_eq!(
                llvm_size, model_size,
                "{key} : taille LLVM {llvm_size} ≠ taille du modèle {model_size} ({members:?})"
            );
            for (i, (fname, _)) in info.fields.iter().enumerate() {
                let model_off = cg.layout_field_offset(key, fname).unwrap();
                let llvm_idx = info.llvm_index[i];
                assert_eq!(
                    offsets[llvm_idx], model_off,
                    "{key}.{fname} : offset LLVM {} ≠ offset du modèle {model_off} ({members:?})",
                    offsets[llvm_idx]
                );
            }
        }
        // Sans alignement déclaré, l'agencement naturel suffit : pas de bourrage.
        assert_eq!(
            structs[&struct_type_name("Plain")],
            vec!["i32", "i8", "i64"]
        );
        // Avec : un bourrage précède chaque champ que le modèle place plus
        // loin que l'alignement naturel.
        let outer = &structs[&struct_type_name("Outer")];
        assert_eq!(outer[..3], ["i64", "[8 x i8]", "%struct.Inner"]);
        // … et l'indice LLVM d'un champ compte les bourrages.
        let outer_info = &cg.struct_map["Outer"];
        assert_eq!(outer_info.llvm_index, vec![0, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn globals_beyond_the_runtime_capacity_are_rejected_at_compile_time() {
        // Revue du 13/12 (B1) : le runtime n'a qu'un nombre borné de slots et
        // d'initialiseurs ; un programme qui dépasse la borne doit être
        // refusé par le compilateur, pas paniquer à son démarrage.
        let program = |n: usize| {
            let mut src = String::new();
            for i in 0..n {
                src.push_str(&format!("global mana g{i}: purnanka = {i};\n"));
            }
            src.push_str("karyam mukhyam() -> purnanka { pratigaccha 0; }\n");
            CodeGen::new(false).generate(&parse_only(&src))
        };
        let ir = program(MAX_GLOBALS).expect("dans la borne du runtime");
        assert!(ir.contains("define i32 @main"));
        let err = program(MAX_GLOBALS + 1).expect_err("accepté à tort");
        assert!(
            err.contains(&format!("{} au maximum", MAX_GLOBALS)),
            "{err}"
        );
        // La borne du runtime est celle du compilateur.
        let runtime = include_str!("../runtime/runtime.c");
        assert!(
            runtime.contains(&format!("#define AGNI_GLOBAL_SLOTS {}", MAX_GLOBALS))
                && runtime.contains("#define AGNI_GLOBAL_INITS_MAX AGNI_GLOBAL_SLOTS"),
            "borne des globales incohérente entre codegen et runtime"
        );
    }

    #[test]
    fn test_nested_struct_fields_embedded_by_value() {
        let ir = ir_of(VALUES_SRC);
        assert!(
            ir.contains("%struct.Out = type { %struct.In, i64, i1 }"),
            "{}",
            ir
        );
        assert!(ir.contains("%struct.In = type { i64, i64 }"));
        // Accès o.i.b : GEP sur le GEP du champ, jamais un chargement de pointeur
        assert!(!ir.contains("load %struct.In*"), "{}", ir);
        let main = function_body(&ir, "@main(");
        assert!(
            main.contains("getelementptr inbounds %struct.Out, %struct.Out* %r")
                && main.contains("getelementptr inbounds %struct.In, %struct.In* %r"),
            "{}",
            main
        );
        // Affectation d'un champ रूपम् : copie d'agrégat dans le champ
        assert!(main.contains("store %struct.In %r"), "{}", main);
    }

    // --- Point 4 : retour de रूपम् par valeur (fonctions et méthodes) ---
    #[test]
    fn test_struct_returned_by_value_from_functions_and_methods() {
        let ir = ir_of(VALUES_SRC);
        let mk = function_body(&ir, "@agni_f.mk(");
        assert!(
            mk.starts_with("define %struct.In @agni_f.mk(i64 %arg.0, i64 %arg.1)"),
            "{}",
            mk
        );
        assert!(mk.contains("ret %struct.In %r"), "{}", mk);
        let ex = function_body(&ir, "@agni_f.ex(");
        assert!(
            ex.contains("ret %struct.In %r"),
            "retour d'un champ embarqué :\n{}",
            ex
        );
        let m = function_body(&ir, "@agni_m.In.dvigunam(");
        assert!(
            m.starts_with("define %struct.In @agni_m.In.dvigunam(%struct.In* %arg.idam)"),
            "{}",
            m
        );
        assert!(m.contains("ret %struct.In %r"), "{}", m);
        let main = function_body(&ir, "@main(");
        // Résultats d'appel utilisés comme objets : champ direct et méthode chaînée
        assert!(
            main.contains(" = call %struct.In @agni_m.In.dvigunam(%struct.In* %r"),
            "{}",
            main
        );
        assert!(
            main.contains(" = call i64 @agni_m.In.yogah(%struct.In* %r"),
            "{}",
            main
        );
    }

    // --- Point 5 : paramètres रूपम् copiés à l'entrée, idam excepté ---
    #[test]
    fn test_struct_params_copied_on_entry_except_idam() {
        let ir = ir_of(VALUES_SRC);
        let badal = function_body(&ir, "@agni_f.badal(");
        assert!(
            badal.starts_with("define i64 @agni_f.badal(%struct.In* %arg.0)"),
            "{}",
            badal
        );
        assert!(
            badal.contains("load %struct.In, %struct.In* %arg.0"),
            "copie du paramètre :\n{}",
            badal
        );
        let vardhaya = function_body(&ir, "@agni_m.In.vardhaya(");
        assert!(
            !vardhaya.contains("load %struct.In, %struct.In* %arg.idam"),
            "idam non copié :\n{}",
            vardhaya
        );
        assert!(
            vardhaya.contains("getelementptr inbounds %struct.In, %struct.In* %arg.idam"),
            "mutation en place via idam :\n{}",
            vardhaya
        );
    }

    // --- Étape II : payloads de जाति en ligne à leur taille réelle (plus de
    // créneau i64 ni de copie sur la Data Stack pour une जाति). ---
    #[test]
    fn test_struct_in_array_inline_enum_payload_in_slot() {
        let ir = ir_of(VALUES_SRC);
        assert!(
            ir.contains("%enum.opt = type { i64, %struct.In }"),
            "zone du plus grand payload :\n{}",
            ir
        );
        let main = function_body(&ir, "@main(");
        // Tableau de structures : 16 octets par élément, GEP typé, pas de créneau.
        assert!(
            main.contains("call i64* @agni_array_new(i64 3, i64 16)"),
            "struct_array en ligne :\n{}",
            main
        );
        assert!(
            !ir.contains("ptrtoint %struct.In*") && !main.contains("inttoptr i64"),
            "plus de pointeur caché ni de conversion créneau :\n{}",
            ir
        );
        // Construction d'un payload struct (mko) : copie directe en ligne, pas de Data Stack.
        let mko = function_body(&ir, "@agni_f.mko(");
        assert!(
            !mko.contains("@agni_stack_alloc")
                && !mko.contains("inttoptr i64")
                && mko.contains("bitcast %struct.In* ")
                && mko.contains("load %struct.In, %struct.In*"),
            "{}",
            mko
        );
        // Lecture du payload struct : bitcast de la zone puis copie directe.
        assert!(
            main.contains("bitcast %struct.In* ") && main.contains("to %struct.In*"),
            "{}",
            main
        );
        // Payload flottant : stockage double direct après bitcast.
        assert!(
            main.contains("to double*") && main.contains("store double 2.5, double*"),
            "{}",
            main
        );
        // Payload chaîne (étape 11) : littéral converti en tableau d'octets,
        // rangé directement comme `i64*` sans `ptrtoint`.
        assert!(
            main.contains("@agni_array_from_bytes")
                && main.contains("to i64**")
                && !main.contains("ptrtoint i64*"),
            "conversion tranche->tableau en ligne :\n{}",
            main
        );
    }

    // --- Point 7 : retour par défaut bien typé ---
    #[test]
    fn test_default_return_is_well_typed() {
        let ir = ir_of(DEFAULT_RET_SRC);
        assert!(
            function_body(&ir, "@agni_f.fe(").contains("ret %enum.opt zeroinitializer"),
            "{}",
            ir
        );
        assert!(
            function_body(&ir, "@agni_f.fs(").contains("ret %struct.P zeroinitializer"),
            "{}",
            ir
        );
        assert!(
            function_body(&ir, "@agni_f.fd(").contains("ret double 0.0"),
            "{}",
            ir
        );
        assert!(
            !ir.contains("* null\n"),
            "aucun retour de pointeur nul pour un agrégat :\n{}",
            ir
        );
    }

    // --- Point 8 : asamakalika ---
    #[test]
    fn test_async_captures_all_types_by_value() {
        let ir = ir_of_program(&async_program());
        let main = function_body(&ir, "@main(");
        let task = function_body(&ir, "@agni_task.2(");
        assert!(
            task.starts_with("define internal i8* @agni_task.2(i8* %env)"),
            "{}",
            task
        );
        let env_ty = "{ i64*, i1, i8*, %enum.E, double, %struct.P, { i8*, i64 } }";
        // Parent : structure littérale typée, taille via GEP null (>= 8), pas de créneau ni Data Stack
        assert!(
            main.contains(&format!(
                "getelementptr {}, {}* null, i32 1",
                env_ty, env_ty
            )),
            "{}",
            main
        );
        assert!(main.contains("select i1"), "{}", main);
        assert!(
            !main.contains("getelementptr %struct.P, %struct.P* null, i32 1")
                && !main.contains("getelementptr %enum.E, %enum.E* null, i32 1")
                && !main.contains("agni_stack_alloc"),
            "{}",
            main
        );
        // Déballage typé dans la tâche avant agni_env_free, sans créneau i64
        let unpack = task
            .split("call void @agni_env_free")
            .next()
            .expect("agni_env_free absent");
        assert!(
            unpack.contains(&format!("bitcast i8* %env to {}*", env_ty)),
            "{}",
            unpack
        );
        assert!(
            unpack.contains("alloca double")
                && unpack.contains("alloca i1")
                && unpack.contains("alloca i8*")
                && unpack.contains("alloca i64*")
                && unpack.contains("alloca %struct.P")
                && unpack.contains("alloca %enum.E")
                && unpack.contains("alloca { i8*, i64 }"),
            "{}",
            unpack
        );
        assert!(
            unpack.contains("load %struct.P, %struct.P*")
                && unpack.contains("store %struct.P %")
                && unpack.contains("load %enum.E, %enum.E*")
                && unpack.contains("store %enum.E %"),
            "{}",
            unpack
        );
        assert!(
            !unpack.contains("inttoptr")
                && !unpack.contains("trunc")
                && !unpack.contains("bitcast i64"),
            "plus de conversion de créneau au déballage :\n{}",
            unpack
        );
        assert!(
            !task.contains("%var."),
            "registres uniques, pas de noms dérivés :\n{}",
            task
        );
        // Corps de tâche : pratigaccha 3 → snapshot tas du résultat plat ;
        // fin de corps → zéro-initialisation du tampon.
        assert!(
            task.contains("call i8* @agni_env_alloc(i64 8)")
                && task.contains("store i64 3, i64* %r")
                && task.contains("ret i8* %r"),
            "{}",
            task
        );
        assert_registers_local(&ir);
    }

    #[test]
    fn test_async_captures_ds_handles_by_deep_copy() {
        // Revue du 21/12 (M1) : une श्रेणी capturée doit être clonée à
        // l'instanciation de l'environnement (`agni_array_clone`), pas
        // partagée par poignée avec le parent ; un रूपम् portant une
        // श्रेणî est copié en ligne puis ses poignées clonées en place.
        let ir = ir_of(
            r#"
        rupam Sac { refs: shreni[purnanka], tag: purnanka }
        karyam mukhyam() -> purnanka {
            parivartya tab: shreni[purnanka] = [1, 2, 3] ;
            parivartya s = Sac { refs: [7], tag: 1 } ;
            mana t: pratijna<purnanka> = asamakalika {
                pratigaccha tab.dairghyam() + s.refs.dairghyam() ;
            } ;
            tab.yojaya(4) ;
            mudraya("%ld\n", pratikshasva(t)) ;
            pratigaccha 0 ;
        }
        "#,
        );
        let main = function_body(&ir, "@main(");
        assert!(
            main.contains("call i64* @agni_array_clone(i64*"),
            "la श्रेणी capturée doit être clonée :\n{}",
            main
        );
        // Deux clones : la poignée directe + le champ de la रूपम् copiée en ligne.
        assert_eq!(
            main.matches("call i64* @agni_array_clone(i64*").count(),
            2,
            "poignée directe et champ de रूपम् doivent être clonés :\n{}",
            main
        );
        assert!(ir.contains("declare i64* @agni_array_clone(i64*, i64)"));
        assert_registers_local(&ir);
    }

    #[test]
    fn test_async_captures_idam_in_method() {
        let ir = ir_of_program(&async_program());
        let m = function_body(&ir, "@agni_m.P.prakshepa(");
        let env_ty = "{ i8*, %struct.P }";
        // idam (deux noms) capturé une seule fois dans l'environnement typé { i8*, %struct.P }
        assert_eq!(m.matches("call i8* @agni_env_alloc(").count(), 1, "{}", m);
        assert!(
            m.contains(&format!(
                "getelementptr {}, {}* null, i32 1",
                env_ty, env_ty
            )),
            "idam ne doit pas être dupliqué :\n{}",
            m
        );
        assert_eq!(
            m.matches("load %struct.P, %struct.P* %arg.idam").count(),
            1,
            "copie de *idam :\n{}",
            m
        );
        let task = function_body(&ir, "@agni_task.0(");
        assert!(
            task.contains(&format!("bitcast i8* %env to {}*", env_ty))
                && task.contains("alloca %struct.P"),
            "{}",
            task
        );
        assert!(
            task.contains("call void @agni_nadi_send(i8* %r"),
            "{}",
            task
        );
    }

    #[test]
    fn test_async_empty_and_narrow_capture_env_size() {
        let src = r#"
कार्यम् मुख्यम्() -> पूर्णाङ्कः {
    असमकालिक {
        प्रतिगच्छ ;
    }
    मान b: सत्यम् = सत्यम् ;
    असमकालिक {
        मान c: सत्यम् = b ;
    }
    प्रतिगच्छ ० ;
}
"#;
        let ir = ir_of(src);
        let main = function_body(&ir, "@main(");
        // Sans capture : allocation directe de 8 octets, aucun bitcast de struct
        assert!(main.contains("call i8* @agni_env_alloc(i64 8)"), "{}", main);
        // Capture étroite ({ i1 }) : taille bornée inférieurement à 8 octets via select
        assert!(
            main.contains("getelementptr { i1 }, { i1 }* null, i32 1")
                && main.contains("icmp slt i64")
                && main.contains("select i1"),
            "{}",
            main
        );
        let t0 = function_body(&ir, "@agni_task.0(");
        assert!(t0.contains("call void @agni_env_free(i8* %env)"), "{}", t0);
        assert!(!t0.contains("bitcast i8* %env"), "{}", t0);
        let t1 = function_body(&ir, "@agni_task.1(");
        assert!(t1.contains("bitcast i8* %env to { i1 }*"), "{}", t1);
        assert_registers_local(&ir);
    }

    #[test]
    fn test_async_task_body_has_isolated_state() {
        let ir = ir_of_program(&async_program());
        // pratigaccha dans un क्षेत्र du corps : restauration avec un registre
        // DE LA TÂCHE (jamais celui du क्षेत्र englobant du parent)
        let task = function_body(&ir, "@agni_task.1(");
        assert_eq!(
            task.matches("call i64 @agni_stack_save()").count(),
            1,
            "{}",
            task
        );
        assert!(
            task.contains("call void @agni_stack_restore(i64 %r"),
            "{}",
            task
        );
        assert!(task.contains("ret i8* %r"), "{}", task);
        assert!(!task.contains("ret i64"), "{}", task);
        assert_registers_local(&ir);
        assert_allocas_in_entry(&ir);
    }

    #[test]
    fn test_async_task_handle_and_await() {
        let ir = ir_of_program(&async_program());
        let main = function_body(&ir, "@main(");
        assert!(
            main.contains(" = alloca i8*, align 8"),
            "slot de la प्रतिज्ञा :\n{}",
            main
        );
        let spawn = main
            .lines()
            .find(|l| l.contains("@agni_task_spawn(") && l.contains("@agni_task.2"))
            .expect("spawn de la tâche 2");
        let handle = spawn.trim().split(' ').next().unwrap();
        assert!(
            main.contains(&format!("store i8* {}, i8** %r", handle)),
            "{}",
            main
        );
        assert!(
            main.contains("call void @agni_task_await_into(i8* %r"),
            "{}",
            main
        );
        assert!(
            !main.contains("inttoptr"),
            "await / canaux sans inttoptr :\n{}",
            main
        );
    }

    #[test]
    fn test_async_function_level_join() {
        let ir = ir_of_program(&async_program());
        for name in [
            "@main(",
            "@agni_f.karya(",
            "@agni_m.P.prakshepa(",
            "@agni_task.2(",
        ] {
            let f = function_body(&ir, name);
            assert!(
                f.contains("call i64 @agni_task_mark()"),
                "marque à l'entrée de {} :\n{}",
                name,
                f
            );
            // Chaque ret est précédé de la jointure (fenêtre élargie au
            // dépilage de cadre de trace émis juste avant le ret).
            let lines: Vec<&str> = f.lines().collect();
            for (i, l) in lines.iter().enumerate() {
                if l.trim_start().starts_with("ret ") {
                    let before = lines[..i]
                        .iter()
                        .rev()
                        .take(10)
                        .any(|p| p.contains("@agni_task_join_from(i64 %r"));
                    assert!(
                        before,
                        "jointure avant '{}' dans {} :\n{}",
                        l.trim(),
                        name,
                        f
                    );
                }
            }
        }
        // Une tâche qui ne lance rien ne joint rien
        let inner = function_body(&ir, "@agni_task.3(");
        assert!(!inner.contains("agni_task_mark"), "{}", inner);
        // Jointure AVANT la restauration du क्षेत्र…
        let karya = function_body(&ir, "@agni_f.karya(");
        let join = karya.find("@agni_task_join_from(").unwrap();
        let restore = karya
            .rfind("@agni_stack_restore(")
            .expect("rollback du क्षेत्र");
        assert!(
            join < restore && restore < karya.find("ret i64").unwrap(),
            "{}",
            karya
        );
        // … et avant la promotion au retour
        let suchi = function_body(&ir, "@agni_f.suchi(");
        let join = suchi.find("@agni_task_join_from(").expect("jointure");
        let promote = suchi.find("@agni_array_promote(i64* ").expect("promotion");
        assert!(join < promote, "{}", suchi);
        assert!(ir.contains("declare i64 @agni_task_mark()"));
        assert!(ir.contains("declare void @agni_task_join_from(i64)"));
        let no_async = function_body(&ir_of(CHANNEL_SRC), "@main(").to_string();
        assert!(!no_async.contains("agni_task_mark"), "{}", no_async);
    }

    #[test]
    fn test_async_capture_names_never_collide() {
        // `xक` et `x_u915_` se sanitizaient pareil dans l'ancien schéma `%var.<nom>`.
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana xक = 1;
            mana x_u915_ = 2.5;
            asamakalika { mudraya("%ld %f\n", xक, x_u915_); }
            pratigaccha 0;
        }
        "#;
        let ir = ir_of(code);
        assert!(!ir.contains("%var."), "{}", ir);
        let task = function_body(&ir, "@agni_task.0(");
        // 2 variables capturées + alloca de la tranche du littéral de format.
        assert_eq!(task.matches(" = alloca ").count(), 3, "{}", task);
        assert_registers_local(&ir);
    }

    // --- Point 9 : canaux नाडी en i8* ---
    #[test]
    fn test_channels_are_i8_pointers() {
        let ir = ir_of(CHANNEL_SRC);
        let main = function_body(&ir, "@main(");
        assert!(
            main.contains(" = call i8* @agni_nadi_new(i64 5)"),
            "{}",
            main
        );
        assert!(main.contains("store i8* %r"), "{}", main);
        assert!(
            main.contains("call void @agni_nadi_send(i8* %r") && main.contains(", i64 41)"),
            "{}",
            main
        );
        assert!(
            main.contains(" = call i64 @agni_nadi_recv(i8* %r"),
            "{}",
            main
        );
        assert!(
            !main.contains("ptrtoint") && !main.contains("inttoptr"),
            "{}",
            main
        );
    }

    // --- Point 11 : mangling injectif ---
    #[test]
    fn test_symbol_mangling_is_injective() {
        assert_eq!(mangle("a_b"), "a_5F_b");
        assert_eq!(mangle("क"), "_915_");
        assert_ne!(mangle("xक"), mangle("x_u915_"));
        assert_eq!(function_symbol("main"), "main");
        let code = r#"
        rupam P { x: purnanka }
        P sadhayati { karyam m() -> purnanka { pratigaccha 1; } }
        karyam P_m() -> purnanka { pratigaccha 2; }
        karyam गुणय(क: purnanka) -> purnanka { pratigaccha क; }
        karyam mukhyam() -> purnanka { mana p = P { x: 1 }; pratigaccha p.m() + P_m() + गुणय(3); }
        "#;
        let ir = ir_of(code);
        assert!(
            ir.contains("define i64 @agni_m.P.m(%struct.P* %arg.idam)"),
            "{}",
            ir
        );
        assert!(ir.contains("define i64 @agni_f.P_5F_m()"), "{}", ir);
        assert!(ir.contains("define i64 @agni_f._917_")); // ग = U+0917
        assert!(
            ir.contains("call i64 @agni_f.P_5F_m()")
                && ir.contains("call i64 @agni_m.P.m(%struct.P* %r")
        );
    }

    // --- Point 12 : pas de triple codé en dur ---
    #[test]
    fn test_no_hardcoded_target_triple() {
        assert!(!ir_of(CHANNEL_SRC).contains("target triple"));
    }

    // --- Point 13 : mudraya ---
    #[test]
    fn test_mudraya_argument_types() {
        let code = r#"
        karyam mukhyam() -> purnanka {
            mana b = satyam;
            mudraya("%ld %f %s %ld\n", b, 1.5, "s", 7);
            pratigaccha 0;
        }
        "#;
        let ir = ir_of(code);
        assert!(ir.contains(" = zext i1 %r"), "{}", ir);
        assert!(ir.contains(" to i64\n"), "{}", ir);
        let call = ir
            .lines()
            .find(|l| l.contains("call i32 (i8*, ...) @printf("))
            .unwrap();
        assert!(
            call.contains(", i64 %r")
                && call.contains(", double 1.5, i8* %r")
                && call.contains(", i64 7)"),
            "{}",
            call
        );
        assert!(
            !call.contains("i32 %"),
            "satyam promu en i64, pas en i32 :\n{}",
            call
        );
    }

    // --- Point 14 : joker de pariksha généré une seule fois ---
    #[test]
    fn test_match_wildcard_last_generated_once() {
        let ir = ir_of_program(&match_program_with_wildcard("g"));
        let g = string_global(&ir, "G\\0A").expect("chaîne du joker");
        assert_eq!(
            ir.matches(&format!("{}, i32 0", g)).count(),
            1,
            "corps du joker une seule fois :\n{}",
            ir
        );
        let switch = ir.lines().find(|l| l.contains("switch i64")).unwrap();
        // Deux variantes restantes + le joker comme défaut du switch.
        assert_eq!(switch.matches("label %match.arm").count(), 3, "{}", switch);
        assert!(
            !switch.contains("match.default"),
            "le joker est la cible par défaut, sans bloc par défaut séparé : {}",
            switch
        );
    }

    #[test]
    fn test_for_range_emits_counter_loop() {
        let ir = ir_of(
            r#"
        karyam mukhyam() -> purnanka {
            parivartya t = 0;
            prati i anu 0..=5 { t = t + (i as purnanka); }
            pratigaccha t;
        }
        "#,
        );
        for needle in ["for.cond", "for.body", "for.inc", "for.end"] {
            assert!(ir.contains(needle), "label {} absent :\n{}", needle, ir);
        }
        assert!(ir.contains("icmp sle i64"), "borne inclusive :\n{}", ir);
        let ir = ir_of(
            r#"
        karyam mukhyam() -> purnanka {
            mana xs = [1, 2, 3];
            parivartya t = 0;
            prati x anu xs { t = t + x; }
            pratigaccha t;
        }
        "#,
        );
        assert!(ir.contains("agni_array_len"), "{}", ir);
        assert!(
            ir.contains("getelementptr inbounds i64"),
            "lecture de élément de श्रेणी via GEP :\n{}",
            ir
        );
    }

    #[test]
    fn test_integer_match_emits_range_and_alternative_tests() {
        let ir = ir_of(
            r#"
        karyam f(n: purnanka) -> purnanka {
            pratigaccha pariksha n { 1..10 => 1, 10 | 20 => 2, _ => 0 };
        }
        karyam mukhyam() -> purnanka { pratigaccha f(3); }
        "#,
        );
        assert!(ir.contains("icmp sge i64"), "borne basse :\n{}", ir);
        assert!(
            ir.contains("icmp slt i64"),
            "borne haute exclusive :\n{}",
            ir
        );
        assert!(ir.contains("icmp eq i64"), "alternative :\n{}", ir);
        assert!(ir.contains("or i1"), "alternative :\n{}", ir);
        assert!(ir.contains("match.test"), "{}", ir);
    }

    #[test]
    fn test_enum_match_alternatives_share_an_arm_label() {
        let ir = ir_of(
            r#"
        jati c { r, g, b }
        karyam f(v: c) -> purnanka {
            pratigaccha pariksha v { c::r | c::g => 1, c::b => 2 };
        }
        karyam mukhyam() -> purnanka { pratigaccha f(c::r); }
        "#,
        );
        let switch = ir.lines().find(|l| l.contains("switch i64")).unwrap();
        // Deux variantes pour le premier bras, une pour le second.
        assert_eq!(switch.matches("i64 0, label").count(), 1, "{}", switch);
        assert_eq!(switch.matches("i64 1, label").count(), 1, "{}", switch);
        assert_eq!(switch.matches("i64 2, label").count(), 1, "{}", switch);
        // Le premier `label %` est la cible par défaut (la jonction), puis
        // viennent les cas, dans l'ordre des variantes.
        let labels: Vec<&str> = switch
            .split("label %")
            .skip(2)
            .map(|s| s.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(
            labels[0], labels[1],
            "r et g partagent un bras : {}",
            switch
        );
        assert_ne!(labels[0], labels[2], "{}", switch);
    }

    #[test]
    fn test_multiple_returns_emit_aggregate() {
        let ir = ir_of(
            r#"
        karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
            pratigaccha a / b, a % b;
        }
        karyam mukhyam() -> purnanka {
            mana q, r = divmod(17, 5);
            mudraya("%ld %ld\n", q, r);
            mana _, x = divmod(9, 4);
            mudraya("%ld\n", x);
            pratigaccha 0;
        }
        "#,
        );
        assert!(
            ir.contains("define { i64, i64 } @agni_f.divmod"),
            "signature agrégée :\n{}",
            ir
        );
        assert!(
            ir.contains("insertvalue { i64, i64 }"),
            "construction du retour :\n{}",
            ir
        );
        // q, r puis x : le joker n'extrait rien.
        assert_eq!(
            ir.matches("extractvalue { i64, i64 }").count(),
            3,
            "déconstruction :\n{}",
            ir
        );
        assert!(ir.contains("ret { i64, i64 }"), "retour agrégé :\n{}", ir);
    }

    #[test]
    fn test_multiple_returns_of_struct_and_enum() {
        let ir = ir_of(
            r#"
        rupam bindu { x: purnanka }
        jati fal { asti(purnanka), nasti }
        karyam f() -> bindu, fal {
            pratigaccha bindu { x: 1 }, fal::asti(2);
        }
        karyam mukhyam() -> purnanka {
            mana p, v = f();
            mudraya("%ld %ld\n", p.x, pariksha v { fal::asti(n) => n, fal::nasti => -1 });
            pratigaccha 0;
        }
        "#,
        );
        assert!(
            ir.contains("define { %struct.bindu, %enum.fal } @agni_f.f"),
            "signature :\n{}",
            ir
        );
        assert!(
            ir.contains("insertvalue { %struct.bindu, %enum.fal }"),
            "agrégat de रूपम् / जाति :\n{}",
            ir
        );
        assert!(
            ir.contains("extractvalue { %struct.bindu, %enum.fal }"),
            "déconstruction :\n{}",
            ir
        );
    }

    // --- Point 15 : vérification LLVM de programmes représentatifs ---

    fn find_opt() -> Option<std::path::PathBuf> {
        use std::process::Command;
        if let Ok(o) = Command::new("rustc").args(["--print", "sysroot"]).output() {
            let rustlib =
                std::path::Path::new(String::from_utf8_lossy(&o.stdout).trim()).join("lib/rustlib");
            if let Ok(entries) = std::fs::read_dir(rustlib) {
                for e in entries.flatten() {
                    let p = e.path().join("bin/opt");
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
        let o = Command::new("which").arg("opt").output().ok()?;
        let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
        (o.status.success() && !p.is_empty()).then(|| p.into())
    }

    #[test]
    fn test_representative_programs_pass_llvm_verifier() {
        let Some(opt) = find_opt() else {
            eprintln!("outil 'opt' introuvable : vérification LLVM ignorée");
            return;
        };
        let programs: Vec<(&str, Program)> = vec![
            ("values", parse_only(VALUES_SRC)),
            ("async", async_program()),
            ("channels", parse_only(CHANNEL_SRC)),
            ("match_last", match_program_with_wildcard("g")),
            ("match_mid", match_program_with_wildcard("b")),
            ("default_ret", parse_only(DEFAULT_RET_SRC)),
            ("overflow", parse_only(OVERFLOW_SRC)),
        ];
        for (name, program) in programs {
            for debug in [false, true] {
                let ir = CodeGen::new(debug).generate(&program).unwrap();
                let path = std::env::temp_dir().join(format!(
                    "agni_verify_{}_{}_{}.ll",
                    std::process::id(),
                    name,
                    debug
                ));
                std::fs::write(&path, &ir).unwrap();
                let res = std::process::Command::new(&opt)
                    .args(["-passes=verify", "-disable-output"])
                    .arg(&path)
                    .output()
                    .unwrap();
                let _ = std::fs::remove_file(&path);
                assert!(
                    res.status.success(),
                    "IR invalide pour '{}' (debug={}) :\n{}\n{}",
                    name,
                    debug,
                    String::from_utf8_lossy(&res.stderr),
                    ir
                );
            }
        }
    }

    #[test]
    fn test_sized_integer_ir() {
        let code = r#"
        karyam f(a: u32, c: i32) -> i64 {
            mana x: u8 = 255 ;
            mana d = (a / 3) as i64 ;
            mana s = (a >> 1) as i64 ;
            mana cmp = a < 7 ;
            mana scmp = c < 7 ;
            mana sh = (c << 33) as i64 ;
            mana sx = (c >> 2) as i64 ;
            mana unused = cmp ;
            mana unused2 = scmp ;
            pratigaccha d + s + sh + sx + x as i64 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(7, 3) ; }
        "#;
        let ir = generate_ir(code, false);
        assert!(
            ir.contains("define i64 @agni_f.f(i32 "),
            "paramètres à leur largeur :\n{ir}"
        );
        // Non signé : division logique, décalage logique, comparaison non signée.
        assert!(ir.contains("udiv i32"), "division non signée :\n{ir}");
        assert!(ir.contains("lshr i32"), "décalage logique à droite :\n{ir}");
        assert!(
            ir.contains("icmp ult i32"),
            "comparaison non signée :\n{ir}"
        );
        // Signé : comparaison signée, décalages arithmétiques, masque à la largeur.
        assert!(ir.contains("icmp slt i32"), "comparaison signée :\n{ir}");
        assert!(ir.contains("shl i32"), "décalage à gauche i32 :\n{ir}");
        assert!(ir.contains("ashr i32"), "décalage arithmétique i32 :\n{ir}");
        assert!(
            ir.contains("and i32 ") && ir.contains(", 31"),
            "masque de décalage i32 :\n{ir}"
        );
        assert!(
            !ir.contains(", 63\n") || !ir.contains("and i64 "),
            "pas de masque i64 :\n{ir}"
        );
        // Variable u8 : stockage sur 8 bits, élargissement à la lecture.
        assert!(ir.contains("alloca i8"), "alloca i8 :\n{ir}");
        assert!(
            ir.contains("trunc i64 255 to i8"),
            "constante u8 rétrécie (LLVM la replie) :\n{ir}"
        );
        assert!(ir.contains("zext i8"), "élargissement zext i8 :\n{ir}");
    }

    #[test]
    fn test_sized_integer_debug_checks_per_width() {
        let code = r#"
        karyam f(a: i8, b: u8, c: i32) -> i64 {
            pratigaccha (a + 1) as i64 + (b + 1) as i64 + (c * 2) as i64 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(1, 2, 3) ; }
        "#;
        let debug = generate_ir(code, true);
        assert!(
            debug.contains("call { i8, i1 } @llvm.sadd.with.overflow.i8(i8"),
            "débordement i8 vérifié en debug :\n{debug}"
        );
        assert!(
            debug.contains("declare { i8, i1 } @llvm.sadd.with.overflow.i8(i8, i8)"),
            "intrinsic déclaré pour i8 seulement :\n{debug}"
        );
        assert!(
            debug.contains("call { i32, i1 } @llvm.smul.with.overflow.i32(i32"),
            "débordement i32 vérifié en debug :\n{debug}"
        );
        // Non signé : boucle par définition, jamais vérifié.
        assert!(debug.contains("add i8"), "addition u8 simple :\n{debug}");
        assert!(
            !debug.contains("uadd.with.overflow"),
            "pas de contrôle non signé :\n{debug}"
        );
        // Aucun intrinsic d'une largeur non utilisée.
        assert!(
            !debug.contains("sadd.with.overflow.i32"),
            "pas d'addition i32 :\n{debug}"
        );
        let release = generate_ir(code, false);
        assert!(
            !release.contains("with.overflow"),
            "rien en release :\n{release}"
        );
    }

    #[test]
    fn test_float32_ir() {
        let code = r#"
        karyam f() -> shunyam {
            mana h: f32 = 1.5 ;
            mana w: f64 = h ;
            mana k: f32 = w as f32 ;
            mana q: f32 = 3.0 ;
            mana n: f32 = -2.25 ;
            mudraya("%f %f %f %f\n", h * 2.0, w, q, n) ;
        }
        karyam mukhyam() -> purnanka { f() ; pratigaccha 0 ; }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains("alloca float"), "alloca float :\n{ir}");
        // Littéral flottant destiné à f32 : constante `float` exacte, arrondie
        // une seule fois (1.5 et 3.0 en hexadécimal IEEE).
        assert!(
            ir.contains("store float 0x3FF8000000000000"),
            "1.5 en float :\n{ir}"
        );
        assert!(
            ir.contains("store float 0x4008000000000000"),
            "3.0 en float :\n{ir}"
        );
        // Le signe d'un littéral négatif survit : la constante est relue depuis
        // le texte du littéral, qui doit porter le signe.
        assert!(
            ir.contains("store float 0xC002000000000000"),
            "-2.25 en float :\n{ir}"
        );
        assert!(ir.contains("fmul float"), "arithmétique en float :\n{ir}");
        assert!(ir.contains("fpext float"), "f32 vers f64 :\n{ir}");
        assert!(ir.contains("fptrunc double"), "f64 vers f32 :\n{ir}");
    }

    #[test]
    fn test_cast_ir() {
        let code = r#"
        karyam f(x: i64, y: f64, z: u8) -> i64 {
            mana a = 300 as! u8 ;
            mana b = x as u8 ;
            mana c = y as! i32 ;
            mana d = z as f32 ;
            mana e = y as f32 ;
            mana g = x as f64 ;
            pratigaccha a as i64 + b as i64 + c as i64 + (d as f64 + e as f64 + g) as! i64 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(5, 2.5, 3) ; }
        "#;
        let release = generate_ir(code, false);
        assert!(
            release.contains("trunc i64 300 to i8"),
            "constante repliée :\n{release}"
        );
        assert!(
            release.contains("trunc i64 %"),
            "rétrécissement d'une variable :\n{release}"
        );
        assert!(
            release.contains("fptosi double"),
            "flottant vers signé :\n{release}"
        );
        assert!(
            release.contains("uitofp i8 %"),
            "non signé vers flottant :\n{release}"
        );
        assert!(
            release.contains("sitofp i64 %"),
            "signé vers flottant :\n{release}"
        );
        assert!(
            release.contains("fptrunc double"),
            "f64 vers f32 :\n{release}"
        );
        assert!(
            !release.contains("Conversion `as`"),
            "aucun contrôle en release :\n{release}"
        );

        let debug = generate_ir(code, true);
        // Seul le rétrécissement `x as u8` est vérifié : les conversions vers un
        // flottant ne le sont jamais, et `as!` jamais.
        assert_eq!(
            debug.matches("Conversion `as`").count(),
            1,
            "un seul contrôle en debug :\n{debug}"
        );
        assert!(
            debug.contains("zext i8"),
            "valeur retraduite pour le contrôle :\n{debug}"
        );
    }

    #[test]
    fn test_float_to_int_is_defined_out_of_range() {
        let code = r#"
        karyam f(y: f64) -> i64 {
            pratigaccha (y as! i32) as i64 + (y as i64) as i64 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(1e30) ; }
        "#;
        let ir = generate_ir(code, false);
        // `fptosi` rend poison hors plage : la valeur est saturée avant.
        assert!(ir.contains("fcmp une double"), "NaN :\n{ir}");
        assert!(ir.contains("fcmp olt double"), "borne basse :\n{ir}");
        assert!(ir.contains("fcmp oge double"), "borne haute :\n{ir}");
        assert!(ir.contains("fptosi double"), "conversion :\n{ir}");
        assert!(ir.contains("select i1"), "saturation :\n{ir}");
    }

    #[test]
    fn test_growable_local_uses_own_stack() {
        // Variable locale croissante : pile propre (étape 8).
        let ir = generate_ir(
            r#"
        karyam f() -> i64 {
            mana a: shreni[purnanka] = [1] ;
            a.yojaya(2) ;
            a.yojaya(3) ;
            pratigaccha a[2] ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
            false,
        );
        assert!(
            ir.contains("@agni_array_push_id(i64 1,"),
            "push sur pile propre :\n{ir}"
        );
        assert!(
            ir.contains("@agni_stack_alloc_id(i64 1,"),
            "littéral sur pile propre :\n{ir}"
        );
        assert!(
            ir.contains("@agni_stack_set_top_id(i64 1,"),
            "restauration de pile propre :\n{ir}"
        );
        // Champ de रूपम् : représentation commune (repli par recopie).
        let ir2 = generate_ir(
            r#"
        rupam B { arr: shreni[purnanka] }
        karyam g() -> i64 {
            mana b = B { arr: [5] } ;
            b.arr.yojaya(9) ;
            pratigaccha b.arr[0] ;
        }
        karyam mukhyam() -> purnanka {
            pratigaccha g() ;
        }
        "#,
            false,
        );
        assert!(
            function_body(&ir2, "@agni_f.g(").contains("@agni_array_push(i64*"),
            "push champ sur pile commune :\n{ir2}"
        );
    }

    #[test]
    fn test_growable_stack_ids_reused_across_sibling_scopes() {
        // Réutilisation lexicale (coloration, palier C1) : les piles propres
        // des variables de deux क्षेत्र sœurs — et de la variable suivante —
        // partagent le même identifiant, restauré à chaque sortie de portée.
        let ir = generate_ir(
            r#"
        karyam f() -> i64 {
            parivartya acc: purnanka = 0 ;
            kshetram {
                mana a: shreni[purnanka] = [1] ;
                a.yojaya(2) ;
                acc = acc + a[1] ;
            }
            kshetram {
                mana b: shreni[purnanka] = [3] ;
                b.yojaya(4) ;
                acc = acc + b[1] ;
            }
            mana c: shreni[purnanka] = [5] ;
            c.yojaya(6) ;
            acc = acc + c[1] ;
            pratigaccha acc ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
            false,
        );
        let f = function_body(&ir, "@agni_f.f(");
        assert_eq!(
            f.matches("@agni_array_push_id(i64 1,").count(),
            3,
            "les trois portées partagent l'id 1 :\n{f}"
        );
        assert!(
            !f.contains("@agni_array_push_id(i64 2,"),
            "aucun id 2 inutile :\n{f}"
        );

        // Deux variables simultanées gardent des identifiants distincts.
        let ir2 = generate_ir(
            r#"
        karyam f() -> i64 {
            mana a: shreni[purnanka] = [1] ;
            mana b: shreni[purnanka] = [2] ;
            a.yojaya(3) ;
            b.yojaya(4) ;
            pratigaccha a[1] + b[1] ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
            false,
        );
        let f2 = function_body(&ir2, "@agni_f.f(");
        assert!(
            f2.contains("@agni_array_push_id(i64 1,") && f2.contains("@agni_array_push_id(i64 2,"),
            "variables simultanées : ids distincts :\n{f2}"
        );
    }

    #[test]
    fn test_growable_stack_ids_not_reused_after_loop() {
        // Revue 2.1 : les identifiants déclarés dans une boucle ne sont plus
        // libérés à sa sortie. Une tranche, une référence ou un champ rangé
        // dans une variable extérieure depuis le corps peut encore viser
        // leur pile — la réutiliser écraserait leurs données. Seules les
        // portées `क्षेत्र` libèrent (provenance bornée par le typeur).
        let ir = generate_ir(
            r#"
        karyam f() -> i64 {
            parivartya acc: purnanka = 0 ;
            parivartya i: purnanka = 0 ;
            yavat (i < 2) {
                mana a: shreni[purnanka] = [i] ;
                a.yojaya(9) ;
                acc = acc + a[1] ;
                i = i + 1 ;
            }
            mana c: shreni[purnanka] = [5] ;
            c.yojaya(6) ;
            pratigaccha acc + c[1] ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#,
            false,
        );
        let f = function_body(&ir, "@agni_f.f(");
        assert_eq!(
            f.matches("@agni_array_push_id(i64 1,").count(),
            1,
            "la variable de boucle garde l'id 1 :\n{f}"
        );
        assert_eq!(
            f.matches("@agni_array_push_id(i64 2,").count(),
            1,
            "la variable suivante obtient son propre id 2 (pas de réutilisation) :\n{f}"
        );
    }

    #[test]
    fn test_slice_ir_shape() {
        let ir = generate_ir(
            r#"
        karyam mukhyam() -> purnanka {
            mana a: shreni[purnanka] = [10, 20, 30, 40] ;
            mana s = a[1..3] ;
            s[0] = 99 ;
            pratigaccha a[1] + s.dairghyam() ;
        }
        "#,
            false,
        );
        // Vue { adresse, longueur } en ligne, bornes vérifiées.
        assert!(ir.contains("alloca { i64*, i64 }"), "vue tranche :\n{ir}");
        assert!(
            ir.contains("@agni_bounds_check"),
            "bornes de tranche :\n{ir}"
        );
        assert!(
            ir.contains("getelementptr inbounds { i64*, i64 }"),
            "champs de tranche :\n{ir}"
        );
    }

    #[test]
    fn test_slice_return_is_not_promoted() {
        // Une fonction `-> T[:]` n'a rien à promouvoir : sa valeur se recopie
        // telle quelle. Elle ne doit pas passer par la machinery de promotion
        // (niveau d'entrée, `agni_promote_begin` / `_finish`, helper vide).
        let ir = generate_ir(
            r#"
        karyam milieu(a: shreni[purnanka]) -> purnanka[:] { pratigaccha a[1..3] ; }
        karyam mukhyam() -> purnanka {
            mana a: shreni[purnanka] = [10, 20, 30] ;
            mana s = milieu(a) ;
            pratigaccha s.dairghyam() ;
        }
        "#,
            false,
        );
        // (Les `declare` du runtime sont toujours émis : on regarde les appels.)
        assert!(
            !ir.contains("call i64 @agni_promote_begin("),
            "promotion inutile pour `-> T[:]` :\n{ir}"
        );
        assert!(
            !ir.contains("call void @agni_promote_finish("),
            "promotion inutile pour `-> T[:]` :\n{ir}"
        );
        assert!(
            !ir.contains("define internal void @agni_promote."),
            "helper de promotion inutile :\n{ir}"
        );
    }

    #[test]
    fn test_enum_slice_payload_is_promoted() {
        // Avec les payloads en ligne, une जाति à payload tranche `T[:]` ne
        // copie plus de descripteur sur la Data Stack : aucune promotion
        // n'est émise pour elle.
        let ir = generate_ir(
            r#"
        jati Texte { Contenu(u8[:]) }
        karyam creer() -> Texte { kshetram { pratigaccha Texte::Contenu("abcdef") ; } }
        karyam mukhyam() -> purnanka {
            mana v = creer() ;
            pariksha v {
                Texte::Contenu(s) => mudraya("%ld\n", s.dairghyam()) ,
            }
            pratigaccha 0 ;
        }
        "#,
            false,
        );
        assert!(
            ir.contains("%enum.Texte = type { i64, { i8*, i64 } }"),
            "{ir}"
        );
        assert!(
            !ir.contains("define internal void @agni_promote."),
            "aucune promotion nécessaire pour un payload T[:] en ligne :\n{ir}"
        );
        assert!(
            !ir.contains("@agni_promote_clone_blob"),
            "agni_promote_clone_blob supprimé :\n{ir}"
        );

        // En revanche, une जाति à payload `श्रेणी` reste promue via
        // `@agni_promote_clone_array`, directement sur le champ de la zone.
        let ir_arr = generate_ir(
            r#"
        jati Emballe { Liste(shreni[purnanka]), Vide }
        karyam creer() -> Emballe {
            kshetram {
                mana a: shreni[purnanka] = [1, 2, 3] ;
                pratigaccha Emballe::Liste(a) ;
            }
        }
        karyam mukhyam() -> purnanka {
            mana e = creer() ;
            pariksha e {
                Emballe::Liste(l) => { mudraya("%ld\n", l.dairghyam()); } ,
                Emballe::Vide => {} ,
            }
            pratigaccha 0 ;
        }
        "#,
            false,
        );
        assert!(
            ir_arr.contains("define internal void @agni_promote.")
                && ir_arr.contains("@agni_promote_clone_array("),
            "promotion de payload श्रेणी :\n{ir_arr}"
        );
    }

    #[test]
    fn test_ref_element_and_identity_ir() {
        let ir = generate_ir(
            r#"
        karyam mukhyam() -> purnanka {
            mana a: shreni[purnanka] = [111] ;
            parivartya e = &a[0] ;
            a.yojaya(222) ;
            e = 5 ;
            yadi (e .== &a[0]) { pratigaccha a[0] ; }
            pratigaccha 0 ;
        }
        "#,
            false,
        );
        // Référence d'élément : GEP typé dans le tableau (adresse stable).
        assert!(
            ir.contains("getelementptr inbounds i64, i64*"),
            "GEP élément :\n{ir}"
        );
        // `.==` compare les pointeurs (icmp sur le type pointeur de référence).
        assert!(ir.contains("icmp eq i64*"), "identité :\n{ir}");
    }

    #[test]
    fn test_fixed_array_inline_ir() {
        let ir = generate_ir(
            r#"
        karyam mukhyam() -> purnanka {
            mana t: i32[4] = [10, 20, 30, 40] ;
            t[1] = 25 ;
            mana x: purnanka = t[0] ;
            pratigaccha x + t[3] ;
        }
        "#,
            false,
        );
        // Tableau LLVM en ligne, GEP `0, idx`, bornes contre la constante 4.
        assert!(ir.contains("alloca [4 x i32]"), "alloca fixe :\n{ir}");
        assert!(
            ir.contains("getelementptr inbounds [4 x i32]"),
            "GEP fixe :\n{ir}"
        );
        // BCE (P3) : les index littéraux dans les bornes n'émettent plus de contrôle.
        assert!(
            !ir.contains("call void @agni_bounds_check"),
            "index littéraux prouvés éliminés par BCE :\n{ir}"
        );
    }

    #[test]
    fn test_bce_assert_suppresses_bounds_check() {
        // BCE (P3) : assert(i >= 0 && i < a.dairghyam()) prouve l'indexation.
        let ir = generate_ir(
            r#"
        karyam f(a: shreni[purnanka], i: purnanka) -> purnanka {
            nishchayam(i >= 0 && i < a.dairghyam());
            pratigaccha a[i] ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f([10, 20], 1) ; }
        "#,
            false,
        );
        let f = function_body(&ir, "@agni_f.f(");
        assert!(
            !f.contains("@agni_bounds_check"),
            "contrôle de bornes éliminé après assert :\n{f}"
        );
        // Sans preuve, le contrôle subsiste.
        let ir2 = generate_ir(
            r#"
        karyam f(a: shreni[purnanka], i: purnanka) -> purnanka {
            pratigaccha a[i] ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f([10, 20], 1) ; }
        "#,
            false,
        );
        assert!(
            function_body(&ir2, "@agni_f.f(").contains("@agni_bounds_check"),
            "contrôle conservé sans preuve :\n{ir2}"
        );
    }

    #[test]
    fn test_array_of_narrow_integers_widens_slots() {
        let code = r#"
        karyam f() -> i64 {
            mana a = [1 as u8, 2] ;
            a.yojaya(3) ;
            a[0] = 200 ;
            pratigaccha a[0] as i64 + a[2] as i64 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f() ; }
        "#;
        let ir = generate_ir(code, false);
        // La श्रेणी est allouée avec une taille d'élément de 1 octet (u8).
        assert!(
            ir.contains("call i64* @agni_array_new(i64 2, i64 1)"),
            "allocation avec taille d'élément 1 octet :\n{ir}"
        );
        // Les éléments sont stockés directement en i8 (pas d'élargissement pour le stockage).
        assert!(ir.contains("store i8"), "stockage i8 direct :\n{ir}");
        // Lecture via GEP + load, pas via agni_array_get.
        assert!(
            ir.contains("getelementptr inbounds i8"),
            "lecture via GEP :\n{ir}"
        );
        assert!(
            !ir.contains("call i64 @agni_array_get"),
            "pas d'appel à agni_array_get :\n{ir}"
        );
    }

    #[test]
    fn test_logical_not_is_a_xor_on_i1() {
        let code = r#"
        karyam f(a: satyam, b: satyam) -> i64 {
            yadi (!a || b) { pratigaccha 1 ; }
            pratigaccha 0 ;
        }
        karyam mukhyam() -> purnanka { pratigaccha f(satyam, mithya) ; }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains(" = xor i1 "), "NON logique :\n{ir}");
        assert!(
            !ir.contains("xor i64 "),
            "pas de NON bit à bit sur i64 :\n{ir}"
        );
    }

    #[test]
    fn test_generics_monomorphized_llvm_ir() {
        let code = r#"
        rupam Box<T> { val: T }
        jati Maybe<T> { Just(T), Nothing }
        sadhayati Box<T> {
            karyam get() -> T { pratigaccha idam.val ; }
        }
        karyam id<T>(x: T) -> T { pratigaccha x ; }
        karyam mukhyam() -> purnanka {
            mana a = id<purnanka>(42) ;
            mana s = id("namaste") ;
            mana bx = Box { val: a } ;
            mana m: Maybe<purnanka> = Maybe::Just(bx.get()) ;
            pariksha m {
                Maybe::Just(v) => { pratigaccha v ; },
                Maybe::Nothing => { pratigaccha 0 ; },
            }
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(
            ir.contains("%struct.Box_3C_i64_3E_"),
            "type LLVM struct monomorphisée :\n{ir}"
        );
        assert!(
            ir.contains("%enum.Maybe_3C_i64_3E_"),
            "type LLVM enum monomorphisée :\n{ir}"
        );
        assert!(
            ir.contains("@agni_f.id_3C_i64_3E_("),
            "fonction monomorphisée purnanka :\n{ir}"
        );
        assert!(
            ir.contains("@agni_f.id_3C_u8_5B__3A__5D__3E_("),
            "fonction monomorphisée vakya :\n{ir}"
        );
        assert!(
            ir.contains("@agni_m.Box_3C_i64_3E_.get("),
            "méthode monomorphisée Box<i64>.get :\n{ir}"
        );
    }

    #[test]
    fn test_deep_promotion_emits_two_phase_helpers_and_recursive_types() {
        let code = r#"
        rupam Wrapper { s: vakyam }
        jati Node { Leaf(Wrapper), Branch(Children) }
        rupam Children { items: shreni[Node] }
        karyam make_tree() -> Node {
            kshetram {
                mana w = Wrapper { s: "a" + "b" } ;
                mana c = Children { items: [Node::Leaf(w)] } ;
                pratigaccha Node::Branch(c) ;
            }
        }
        karyam mukhyam() -> purnanka {
            mana t = make_tree() ;
            pratigaccha 0 ;
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains("@agni_promote_begin("), "{ir}");
        assert!(!ir.contains("@agni_promote_clone_blob"), "{ir}");
        assert!(ir.contains("@agni_promote_clone_array("), "{ir}");
        assert!(ir.contains("@agni_promote_finish("), "{ir}");
        assert!(ir.contains("define internal void @agni_promote.0("), "{ir}");
    }

    #[test]
    fn test_inline_enum_ir_layout_and_forward_ref() {
        // Types nommés, absence de zone pour `Rien`, pas d'allocation Data
        // Stack pour un payload `रूपम्`, et `जाति` imbriquée citée avant sa
        // déclaration.
        let code = r#"
        rupam Pt2 { x: purnanka, y: purnanka }
        jati Rien { A, B }
        jati Pt { P(Pt2), Nul }
        jati Ext { Enveloppe(Inner), Autre(i64) }
        jati Inner { Val(Pt2), Vide }

        karyam fabrique() -> Pt {
            pratigaccha Pt::P(Pt2 { x: 3, y: 4 }) ;
        }
        karyam mukhyam() -> purnanka {
            mana r = Rien::A ;
            mana p = fabrique() ;
            mana ex = Ext::Enveloppe(Inner::Val(Pt2 { x: 1, y: 2 })) ;
            pariksha r { Rien::A => {}, Rien::B => {} }
            pariksha ex {
                Ext::Enveloppe(inn) => {
                    pariksha inn {
                        Inner::Val(v) => { mudraya("%ld\n", v.x + v.y); },
                        Inner::Vide => {}
                    }
                }
                Ext::Autre(_) => {}
            }
            pariksha p {
                Pt::P(v) => { pratigaccha v.x + v.y; },
                Pt::Nul => { pratigaccha 0; },
            }
        }
        "#;
        let ir = generate_ir(code, false);
        assert!(ir.contains("%enum.Rien = type { i64 }\n"), "{ir}");
        assert!(
            ir.contains("%enum.Pt = type { i64, %struct.Pt2 }\n"),
            "{ir}"
        );
        assert!(
            ir.contains("%enum.Ext = type { i64, %enum.Inner }\n"),
            "{ir}"
        );
        assert!(
            ir.contains("%enum.Inner = type { i64, %struct.Pt2 }\n"),
            "{ir}"
        );
        assert!(
            !ir.lines()
                .any(|l| l.contains("%enum.Rien,") && l.contains("i32 0, i32 1")),
            "aucun GEP 0,1 sur une जाति sans payload :\n{ir}"
        );
        let fabrique = function_body(&ir, "@agni_f.fabrique(");
        assert!(!fabrique.contains("@agni_stack_alloc"), "{fabrique}");
        if let Some(opt) = find_opt() {
            let ll_path =
                std::env::temp_dir().join(format!("agni_enum_fwd_{}.ll", std::process::id()));
            std::fs::write(&ll_path, &ir).unwrap();
            let out = std::process::Command::new(opt)
                .args(["-passes=verify", "-disable-output"])
                .arg(&ll_path)
                .output()
                .unwrap();
            let _ = std::fs::remove_file(&ll_path);
            assert!(
                out.status.success(),
                "LLVM verifier a refusé l'IR :\n{}\nstderr:\n{}",
                ir,
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }

    #[test]
    fn trace_markers_only_in_debug() {
        // Les marqueurs de trace (un appel externe par instruction et par
        // appel de fonction) ne sont émis qu'en mode debug : en mode
        // optimisé, ils ralentissaient les benchmarks de 1,4× à 2,9×.
        let program = parse_only(
            "karyam boom(x: purnanka) -> purnanka { pratigaccha 10 / x; }\n\
             karyam mukhyam() -> purnanka { pratigaccha boom(0); }\n",
        );
        let release = ir_of_program(&program);
        for marker in [
            "call void @agni_set_loc",
            "call void @agni_frame_push",
            "call void @agni_frame_pop",
        ] {
            assert!(
                !release.contains(marker),
                "{marker} émis en mode optimisé :\n{release}"
            );
        }
        let debug = CodeGen::new(true)
            .generate(&program)
            .unwrap_or_else(|e| panic!("échec de génération : {}", e));
        for (needle, name) in [("@agni_f.boom(", "boom"), ("@main(", "main")] {
            let body = function_body(&debug, needle);
            assert!(
                body.contains("call void @agni_frame_push("),
                "{name} : cadre non empilé :\n{body}"
            );
            assert!(
                body.contains("call void @agni_set_loc("),
                "{name} : position non marquée :\n{body}"
            );
            assert!(
                body.contains("call void @agni_frame_pop()"),
                "{name} : cadre non dépilé :\n{body}"
            );
        }
    }

    // ----- PLAN_CORR_PILE_PAR_APPEL : récupération par itération/épilogue -----

    fn reclaim_calls(ir: &str) -> usize {
        ir.matches("call void @agni_stack_reclaim(").count()
    }

    #[test]
    fn test_reclaim_loop_and_epilogue_ir() {
        // Boucle marquée : récupération en fin de corps et en sortie, plus
        // la déclaration runtime.
        let ir = generate_ir(
            "karyam mukhyam() -> purnanka {
                parivartya i: purnanka = 0;
                yavat (i < 10) { mana s = vakya_sankhya(i); i = i + 1; }
                pratigaccha 0;
            }",
            false,
        );
        assert!(ir.contains("declare void @agni_stack_reclaim(i64)"), "{ir}");
        assert!(
            reclaim_calls(&ir) >= 2,
            "récupérations de boucle absentes :\n{ir}"
        );
        // Boucle non marquée (échappement vers l'extérieur) : aucun appel.
        let ir = generate_ir(
            "karyam mukhyam() -> purnanka {
                parivartya outer: vakyam = [];
                parivartya i: purnanka = 0;
                yavat (i < 10) { outer = vakya_sankhya(i); i = i + 1; }
                pratigaccha 0;
            }",
            false,
        );
        assert_eq!(reclaim_calls(&ir), 0, "récupération fautive :\n{ir}");
        // Épilogue : fonction propre non-DS récupère, fonction qui rend
        // du DS ne récupère pas (promotion).
        let ir = generate_ir(
            "karyam propre() -> purnanka { mana s = vakya_sankhya(1); pratigaccha 0; }
             karyam rend_ds() -> vakyam { pratigaccha vakya_sankhya(2); }
             karyam mukhyam() -> purnanka { mana s = rend_ds(); pratigaccha propre(); }",
            false,
        );
        assert!(
            function_body(&ir, "@agni_f.propre(").contains("call void @agni_stack_reclaim("),
            "épilogue absent de propre :\n{ir}"
        );
        assert!(
            !function_body(&ir, "@agni_f.rend_5F_ds(").contains("call void @agni_stack_reclaim("),
            "récupération fautive dans rend_ds :\n{ir}"
        );
        // Corps de tâche d'une fonction propre : ni sommet d'entrée ni
        // récupération (garde FnKind::Normal, D5).
        let ir = generate_ir(
            "karyam avec_tache() -> purnanka {
                mana t = asamakalika { pratigaccha 1; };
                pratigaccha pratikshasva(t);
            }
            karyam mukhyam() -> purnanka { pratigaccha avec_tache(); }",
            false,
        );
        let task_body = function_body(&ir, "@agni_task.");
        assert!(
            !task_body.contains("agni_stack_reclaim") && !task_body.contains("agni_stack_used"),
            "récupération fautive dans le corps de tâche :\n{task_body}"
        );
    }

    #[test]
    fn test_reclaim_export_reads_entry_top_after_init() {
        // Une fonction `export` lance `agni_init()` (globales du thread
        // appelant) dans son prologue : le sommet d'entrée doit être lu
        // après, sinon l'épilogue libère ces globales. Voir le test
        // `shared_library_export_epilogue_keeps_thread_globals` (cli).
        let ir = generate_ir(
            "export karyam f() -> purnanka { mana s = vakya_sankhya(1); pratigaccha 0; }
             karyam mukhyam() -> purnanka { f(); pratigaccha 0; }",
            false,
        );
        let body = function_body(&ir, "@f(");
        let init = body
            .find("call void @agni_init()")
            .expect("agni_init absent du prologue de l'export");
        let top = body
            .find("call i64 @agni_stack_used()")
            .expect("sommet d'entrée absent de l'export");
        assert!(init < top, "sommet d'entrée lu avant agni_init :\n{body}");
    }
}
