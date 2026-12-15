# Corrections à faire — revue des commits des 11 et 12 décembre 2026

Revue de code des 102 commits `fc1b6c9..799bf84` (24 heures, 298 fichiers).
Ce fichier est la liste de tout ce qui reste à corriger, par ordre de priorité.
La section 1 liste ce qui est déjà corrigé.

**Statut de vérification** de chaque point :

| Marque | Sens |
| :--- | :--- |
| **[R]** | reproduit par exécution, en `-O0` et en `-O2` |
| **[L]** | vérifié par lecture de code, sans exécution |
| **[?]** | signalé par une revue parallèle, à confirmer avant correction |

Sauf mention contraire, les programmes de preuve sont dans l'[annexe A](#annexe-a--programmes-de-preuve)
et doivent devenir des tests de non-régression (`tests/programs/fail/`, `run/` ou `panic/`)
au moment de la correction.

---

## 0. État au 12 décembre 2026 (corrections §§2–9 + hors fenêtre)

Chaque point ci-dessous a été reproduit avant correction et épinglé par un
test de non-régression (`tests/programs/{run,fail,panic}/`, tests unitaires
ou scripts) sauf mention contraire. `cargo test` est vert.

- **§2 (mémoire)** : corrigé — ids de piles conservés jusqu'au retour de
  fonction (2.1), piles par instance pour les structures racines (2.2),
  files typées sans conteneurs Data Stack (2.3), poignées de tâche à
  provenance mourante (2.4), bornes BCE par `(fonction, span)` (2.5),
  invalidation des faits aux écritures et aux appels (2.6), références
  relatives bornées et intra-hôte (2.7), `align(N)` avec padding terminal
  (2.8), promotions vérifiées (2.9), frontière C fermée (2.10–2.11).
- **§3 (crashs compilateur)** : corrigé — décalages flottants, `offsetof`,
  chaînes constantes et expressions profondes rejetés proprement ; le
  pilote tourne sur un thread à grande pile (512 Mio).
- **§4** : corrigé sauf deux limites maintenues et documentées : les
  retours longue distance > 256 octets sont rejetés au typage (pas de
  transport), et la syntaxe IR typée n'a pas migré vers les pointeurs
  opaques (`ptr`). Le reste (en-tête varint 16 octets, alignements,
  `T[varint]`, `--shared` avec constructeurs globaux, `.dylib`) est fait.
- **§5 (CLI/cache/`fetch`)** : corrigé — clé du cache `run` sur le graphe
  d'imports réel, `fetch` durci (https/git@ seuls, noms assainis, alias
  de packages transitifs). Reste : aucune éviction du cache `run`
  (croissance non bornée des binaires cachés, une entrée par source).
- **§6 (LSP)** : corrigé — bornes de mots (renommage), snapshots de
  sources par document + symboles d'usage des constantes (définition
  inter-fichiers déterministe), `range: null`, documents bibliothèque
  sans `main`, dandas, URI percent-codées, cycle de vie
  `initialize`/`shutdown`, avertissements en sévérité 2, complétion sur
  texte incomplet via le dernier programme vérifié.
- **§7 (stdlib)** : corrigé — `std/mula.ag` n'importe plus SDL3, chaînes
  terminées par NUL à la frontière `extern`, valeurs copiées dans
  `Dictionary`/`SlotPool`/`SlicePool`, JSON en builder unique (formats
  flottants fidèles, `1e999` rejeté, inf/nan → `null`, profondeur 128,
  UTF-8 validé), regex compilée en VM (motifs invalides rejetés, `[a-\d]`,
  `{m,n}`, ordre glouton/paresseux, budgets par départ), singletons NFD,
  casse Unicode étendue sans mapping faux, `string_parse_float` exact,
  substituts UTF-16 rejetés, dictionnaire anti-tombeaux par réhash,
  quaternion identité sur axe nul, `csv_parse` en `Option`, `os_run`
  rend −1 si le programme n'a pas démarré, démos retirées de
  `exception.ag`. **Corrigé** (PLAN_CORR_PILE_PAR_APPEL) : la pile
  commune est rendue par itération (sonde du typeur au niveau + 1,
  `agni_stack_reclaim` sans jointure ni dépilage) et au retour des
  fonctions propres non-DS — `regex_find` à arguments littéraux :
  0 octet pour 5 000 appels (mesuré O0/O2 ; avant : 2,36 Mo), l'appel
  unique en fonction non-DS : 0 (avant : 22 octets). Limite assumée de
  la vague 1 : `regex_find(var, var)` fuit toujours (2,04 Mo mesurés),
  ses résumés `leak_fresh`/`leak_args` restant conservateurs tant que
  la fuite vers `idam` n'est pas distinguée de celle vers un argument.
- **§8** : corrigé sauf le port Windows — playground durci (Content-Type/
  Host/Origin, sorties bornées en mémoire, sémaphore, `AGNI_NO_CACHE=1`,
  timeouts socket) ; actions épinglées par SHA (+ Dependabot) ;
  permissions de release restreintes au job `release` ; Pages publie un
  site minimal avec `index.html` (brouillons exclus) ; Docker non-root et
  `std/` hors étape de build ; `agnic compile -O1+` exécute `opt` avant
  `llc` ; benchmarks honnêtes (conclusion codée supprimée, `run.sh`
  compile bien en `-O2`, chiffres régénérés dans
  `benches/comparative/RESULTS.md`) ; lexer auto-hébergé équivalent au
  lexer Rust sur les 444 fichiers lexables du corpus (445 balayés, 1
  fichier d'erreur lexicale compté à part) via `selfhost/check-lexer.sh`
  (`mktemp`, plus de `/tmp/opencode`) ; extension VS Code ramenée à la
  coloration syntaxique (promesse LSP retirée, LICENSE ajoutée) ;
  `fuzz_frontend` passe par `compile_to_ir` ; grammaire tree-sitter
  corrigée et régénérée (`/* */`, dandas hors identifiants, `->`, `.=`).
  **Reste** : le runtime natif n'est pas porté sous Windows (`runtime.c`
  POSIX) — la CI Windows est en build+lint seulement, aucun binaire
  Windows n'est publié, et `agnic compile`/`run` y rendent une erreur
  explicite (`check` fonctionne).
- **Hors fenêtre** : corrigé — `.=` (réaffectation de référence) accepte
  désormais les places champ/élément (`b.r .= &x`, `tab[i] .= null`) ;
  le refus shared-nothing des tâches ne vise que les références
  réellement capturées (mentionnées dans le corps ou racines d'une
  variable mentionnée).
- **§9 (documentation)** : `TODO.md` (équivalence lexer désormais mesurée
  par script ; les affirmations LSP multi-documents sont devenues vraies
  avec §6), `docs/reference.html` (arrondi `string_format_float`,
  phrase sur les alias devanāgarī, lignes des modules gfx/audio/
  physics/ui/sdl, `csv_parse` en `Option`), commentaire `std/os.ag`
  désormais exact après le correctif `os_run`.

### 0.b Seconde passe (12/12, `docs/REVUE_2026-12-12.md`)

Revue indépendante du commit `e3f4550`, triée et corrigée dans les deux
commits suivants (`2d8c10a`, puis celui-ci).

**Régressions de `e3f4550` qu'elle a révélées, corrigées ici :**
- CI : `test-windows:` était indenté sous `test-macos` (plus de job
  macOS) ; `rust-cache` épinglé sur un objet de tag (irrésoluble) ;
  `dtolnay/rust-toolchain` épinglé hors de `master` (recyclé) et le job
  fuzz perdait `nightly` ; l'étape Windows échouait toujours (`exit
  $LASTEXITCODE` du runner pwsh). Épingles revérifiées contre l'API
  GitHub, `toolchain` passé en entrée, étape Windows explicite.
- **Paniques des `root rupam`** (1.4.1/1.4.2) : les piles propres
  étaient restaurées à chaque sortie d'itération (tronquant le tableau
  d'un littéral transféré à une variable extérieure) et tout accès via
  une référence ou une réaffectation non littérale désynchronisait
  l'entrée. Désormais : jamais restaurées ni libérées (reset par
  exécution), oubli conservateur du slot ou du nom de champ sur chemin
  non enregistré. Épinglé par `run/root_instance_alias.ag`.
- **`copy()` corrompait les structures à champ tableau fixe** (1.4.3) :
  la copie profonde d'une `FixedArray` renvoyait un pointeur
  `agni_array_new` rangé comme agrégat inline. Copie élément par
  élément dans un nouvel agrégat ; `BoundedArray` copié en profondeur
  sur ses éléments vivants. Épinglé par `run/dict_fixed_array_copy.ag`.
  **Reste** : payload des `जाति` copié superficiellement (aliasing si la
  source meurt).
- **Confusion de type sur référence relative** (1.2.1) : `s.r = &s.name`
  (`purnanka&<u32>` vers un champ `vakyam`) compilait et relisait un
  pointeur brut. Le pointé doit désormais correspondre exactement (copie
  de variable, création auto-relative et depuis pool). Épinglé par
  `fail/rel_ref_type_confusion.ag`.
- **`agnic run --jit` avec libm** (2.3) : `lli --dlopen=libm.so` butait
  sur le script d'éditeur de liens glibc. Résolution de l'objet ELF
  effectif (`ldconfig -p`, magie vérifiée) ; sans candidat, `--dlopen`
  est omis. Vérifié : `JIT 1.414214` sur `std/ganita.ag`.

**Mécanique corrigée dans `2d8c10a`** : `agnic toolchain` signale `opt`
; clé de cache run avec `AGNI_OPT` ; `--emit-llvm` publie l'IR post-
`opt` en texte (`-S`) ; garde Windows à l'entrée de `compile` ;
remplacement d'installation `fetch` avec restauration ; lexer
auto-hébergé (`क्षेत्रम्`, `\0`) ; tree-sitter régénéré avec le CLI
déclaré (^0.24.0, LANGUAGE_VERSION 14) ; docs (varint 16 o, pile 1 Gio,
Windows hors CHANGELOG/TODO/releases) ; README playground cohérent.

**Reste (point 3 du plan, défauts antérieurs, non traités ici)** :
offsets des références auto-relatives sur champs imbriqués ou au
travers d'un `Type::Ref` (1.2.2), champ `RelRef` omis dans un littéral
(1.2.3, SIGSEGV), invalidations de flot/BCE manquantes (1.3.1–1.3.3,
`a[b[i]]` reproduit), restauration des growables en boucle hors racines
(1.4.1, tranche échappée reproduite), `copy()` des enums (1.4.3),
shared-nothing contournable par conteneur de références (1.4.4,
reproduit), `longret` + `defer { f(); }` (1.5.1, reproduit),
`align(N)` imbriqué non honoré par LLVM (1.5.2, `matra`=128 contre 72
octets), tranche inclusive négative (1.5.3, reproduit), `mana from`
(2.1, reproduit), croissance Data Stack générale par appel renvoyant
une valeur DS (479 Ko pour 20 000 `vakya_sankhya` en boucle, mesuré
identique au parent) et croissance par appel `regex_find` (2,36 Mo pour
5 000 appels, contre 1,32 Mo avant la réécriture), Dictionnaire :
capacité doublée à chaque saturation de tombeaux (262 144 pour un
dictionnaire vide après 400 000 cycles distincts, mesuré), le
`dictionnaire` gardant une capacité qui ne décroît jamais, LSP §2.6 et
fetch §2.6 (lecture de code, non reproduits).

### 0.c Troisième passe (13/12, `docs/REVUE_CODE_2026-12-13.md`)

Revue complète du commit `8ddfa89` (compilateur, runtime, stdlib, LSP, CLI,
playground, CI). Les points ci-dessous ont été reproduits par exécution
avant correction et épinglés par un test de non-régression
(`tests/programs/{run,fail,panic}/`, tests unitaires, `tests/cli.rs`,
`tests/lib_api.rs`, `tests/lsp_framing.rs`, `tests/fetch_remote.rs`,
`tests/cli_format.rs`, `playground/test_server.py`). `cargo test` est vert.

**Sûreté mémoire (critiques)**
- Type d'index `T in conteneur` (C1) : la borne est prouvée pour
  l'argument réellement passé au paramètre conteneur (`accepts_index_arg`),
  plus pour une homonymie chez l'appelant ; le conteneur doit être un
  paramètre de la même signature, déclaré avant, indexable ; la preuve
  d'un paramètre de type d'index devient un fait de flot (invalidé par un
  appel, une réaffectation, un rétrécissement) au lieu d'une propriété du
  type. Fixtures `index_container_*`, `index_invalidated_by_call`.
- Raffinements de flot après effet de bord (C3) : seuls les atomes
  postérieurs au dernier effet de bord d'une condition sont raffinés
  (`atoms_valid_after_eval`). Fixtures `flow_side_effect_in_condition`
  (panic), `checkfree_side_effect_condition`, `null_after_call_in_condition`.
  Sont couverts du même mouvement deux points « Reste » de §0.b
  (conditions à effets de bord ré-affirmées après coup, `Type::Index` cru).
- Références relatives à pool (C4) : contrôle de longueur à chaque
  déréférencement. Fixtures `rel_ref_pool_reassigned` (panic),
  `rel_ref_pool_follows_content`.
- `align(N)` (C5, et 1.5.2 de « Reste » en §0.b) : le type LLVM porte les
  bourrages du modèle de layout (`layout_struct_types`, indices LLVM par
  champ) ; `sizeof`/`offsetof`/accès/copies coïncident. Alignement plafonné
  à 4096 (M2) ; élément sur-aligné refusé dans `T[..k]`, `T[varint]` et
  les payloads. Fixtures `align_nested_struct*`, `align_*` (fail).
- **C2 non reproduit** (huit variantes d'alias : toutes rejetées à tort
  de traverser l'invalidation, ou protégées) : comportement épinglé par
  `bce_alias_mutation`.

**Robustesse du compilateur**
- Profondeur de syntaxe bornée (C6) : garde unique dans le parseur
  (`MAX_NESTING_DEPTH`), toute passe en aval est bornée par construction.
  La bibliothèque s'exécute sur la pile du compilateur
  (`run_on_compiler_stack`) : un appelant sur un thread ordinaire obtient un
  diagnostic, pas un débordement. Fixtures `depth_*`.
- `match` sur un type d'index (H1), arité des files typées (H2), symbole
  `export` (M3), globales au-delà de la capacité du runtime (B1).
- Génériques (M4) : `is_const` dans la clé de spécialisation ; `RelRef`,
  `Index`, `Vidhi` résolus, substitués, unifiés ; `>>` scindé devant une
  référence relative. Fixtures `generic_relref_*`.

**Frontend**
- NFC (H4) : décomposition complète avant composition, réordonnancement en
  O(n log n) ; runtime et lexer auto-hébergé alignés (ligatures).
  Fixture `unicode_nfc_runtime`.
- Littéraux (B8) : flottant hors `double` refusé ; caractère vide ou à
  saut de ligne brut refusé.
- Diagnostics (B7) : descriptions par `Display`, annotation sur la cible,
  `strip_trailing_position` sans tranche hors bornes, avertissements
  dédupliqués en O(log n), seules les sources annotées rendues.
- Performances (M1) : imports en O(N), expansion d'alias bornée
  (`MAX_ALIAS_EXPANSION_NODES`), chaîne de structures en O(N)
  (`InlineSizeChecker`).

**Runtime**
- Débordement de la pile d'appels (B2) : message Agni et code 1 (pile de
  signal alternative, bornes par thread). Fixtures `deep_recursion_*`
  (Linux).
- `os_run` (B3) : recherche dans le PATH chez le parent, `execve` seul
  dans l'enfant ; panique par `write(2)` puis `_exit`. Fixtures
  `os_run_absolute_path`, `os_run_from_tasks`.
- `--shared` (M6) : `agni_init` à l'entrée des fonctions `export` ; piles
  rendues à la sortie de tout thread. Test
  `shared_library_export_sees_globals_from_foreign_threads`.

**Outils**
- `agnic fetch` (H3) : verrou `agni.lock`, `--update-lock`, avertissement
  sur dépendance distante transitive ; paquet mono-fichier assaini.
- Cache (B4) : versions des outils, cible et empreinte du compilateur dans
  les clés ; `0700` forcé.
- `agnic format` (B6) : écriture atomique, symlinks, cause `io`.
- LSP (B5) : cadrage borné, `-32700` au lieu d'une sortie silencieuse,
  coalescence et recalcul sélectif.
- Playground (M7) : environnement en liste blanche, lecture avant le
  sémaphore, `Origin` complet.
- CI (M8, §7) : Docker, lexer auto-hébergé, playground et `SHA256SUMS` ;
  audit hebdomadaire ; Dependabot `cargo`/`docker` ; harnais fuzz sur la
  pile du pilote.

**Reste (documenté dans `TODO.md`)**
- Libération des canaux et files fermés (M5) : le retrait sûr demande une
  règle de possession côté compilateur (un lecteur peut vider une file
  après `close`) ; bornes `pthread_*_init` vérifiées, limite documentée.
- Point fixe interprocédural quadratique (chaîne d'appels profonde).
- Découpage des monolithes (`check_statement`, `check_expr`,
  `generate_*`) et unification des récursions sur le graphe de types.
- Lexer : source gardée en trois exemplaires.
- NFC : sous-ensemble de tables documenté (U+0345 reste tel quel : `ᾀ`
  écrit `α` + ypogegrammeni ne recompose pas en U+1F80).
- Dockerfile : images épinglées par digest (fait) ; workflows non
  exécutés hors `ubuntu-latest`/`macos-latest` à vérifier par la CI.

## 1. Corrections apportées (commit `81a62ea`)

- **`agnic format`** : le reflow intra-ligne est retiré (il cassait du code valide).
  Retour au formatage par lignes ; les espaces finaux de la ligne d'ouverture
  d'une chaîne multi-lignes sont conservés. Garde-fou ajouté :
  `format_never_changes_compile_verdicts` vérifie sur tout le corpus que formater
  ne change jamais le verdict de compilation.
- **Traces Agni** : les marqueurs ne sont émis qu'en mode debug (`--debug` ou `-O 0`).
  La performance en `-O2` est revenue à parité. Pile fantôme appariée au-delà de
  1024 cadres ; plus de déduplication des marqueurs.
- **`extern fn`** : tout agrégat par valeur est refusé (l'ABI C n'était pas respectée).
  Restent admis les scalaires, `T&` et `वाक्यम्` en paramètre.
- **`lsp/mukhyam.ag`** recompile (cassé par l'interdiction de copie implicite).

---

## 2. Trous de mémoire et compilations fautives — avant toute release

Programmes acceptés par le typeur qui corrompent la mémoire, lisent hors bornes
ou plantent.

### 2.1 Identifiants de pile réutilisés sur des tableaux vivants — **[R]**
- **Origine** : `0f2557a` (coloration C2, `554e316`).
- **Où** : `src/codegen.rs`, `generate_block_expression` (et les boucles) :
  `release_growable_ids_from` puis `truncate` de `ctx.growables` **sans**
  `emit_growable_restores`.
- **Effet** : preuves P1 (panique « tableau absent du sommet de sa pile propre »)
  et P2 (une tranche montre le contenu d'un autre tableau).
- **Correction** : toujours émettre `emit_growable_restores` avant de libérer un
  identifiant ; ne libérer que si aucune tranche, référence ou champ issue du bloc
  ne survit (même règle que `क्षेत्र`), sinon conserver l'identifiant jusqu'au retour.

### 2.2 `root rupam` : une pile par type, pas par instance — **[R]**
- **Origine** : `554e316`.
- **Où** : `src/codegen.rs`, `FnCtx::root_field_stacks` (clé `(struct, champ)`),
  lue par `generate_shreni_push`, non purgée à la libération d'un identifiant.
- **Effet** : preuve P3 (la première instance reçoit le contenu de la seconde),
  et panique hors bornes quand l'identifiant est recyclé.
- **Correction** : clé par `alloca` de la variable racine, purge à la libération,
  et router la réaffectation du champ vers la pile propre.

### 2.3 Files typées transportant une valeur Data Stack — **[R]**
- **Origine** : `cf55741` (`queue<T>`).
- **Où** : `src/typechecker.rs`, `queue_new<T>` n'exige pas `!holds_ds(elem)`
  (contrairement à `pratijna<T>`) ; `runtime/runtime.c`, `agni_tqueue_send` ne
  recopie que `elem_size` octets, donc un pointeur brut.
- **Effet** : preuve P4 (SIGSEGV : la pile de la tâche émettrice est libérée).
- **Correction** : refuser `holds_ds(elem)` et `contains_pratijna(elem)`.

### 2.4 Poignée de tâche qui s'échappe d'un `क्षेत्र` — **[R]**
- **Origine** : `799bf84` (`pratijna` en conteneurs).
- **Où** : `src/typechecker.rs`, bras `StatementKind::Async` : la variable de
  tâche est insérée avec `prov: Prov::NONE`, donc invisible à l'analyse d'échappement.
- **Effet** : preuve P5 (SIGSEGV sur `pratikshasva` après la sortie du bloc, la
  tâche y étant jointe et libérée). Même effet par réaffectation entière `s = s2`.
- **Correction** : `Prov::fresh(env.level)` pour la poignée ; en défense, ne
  libérer la tâche qu'en fin de fonction.

### 2.5 Élimination de bornes (BCE) qui supprime des contrôles nécessaires — **[R]**
- **Origine** : `5436409`, `f8d5e18`.
- **Où et effets** :
  - `proven_bounds` est un `HashSet<Span>` global : les instances monomorphisées
    partagent leurs spans. Preuve P6 : la preuve établie pour `T[5]` retire le
    contrôle pour une `श्रेणी` de 1 élément.
  - Le typeur ajoute `index.span` aux bornes prouvées : dans `a[b[i]]`, prouver
    l'accès externe supprime le contrôle interne. Preuve P7.
  - Un fait de borne survit à la modification de l'indice au travers d'une
    référence. Preuve P8 (lecture hors bornes sans panique).
- **Correction** : clé `(fonction, span)` établie après monomorphisation ; ne pas
  insérer `index.span` ; invalider les faits dont l'indice mentionne une variable
  modifiée par référence.

### 2.6 Typage de flot : preuves de non-nullité périmées — **[R]**
- **Origine** : `799bf84` pour les lieux avec indice ; `7199347` (antérieur) pour
  les lieux de champs.
- **Où** : `src/typechecker.rs`, `refine_place` et `invalidate_root`, qui ne
  connaissent que la racine syntaxique.
- **Effet** : SIGSEGV dans quatre cas, preuves P9 à P12.
- **Correction** : à toute écriture au travers d'une référence, invalider la
  racine du référent ; à tout appel (Agni ou externe), invalider les lieux dont
  l'indice mentionne une variable passée à l'appel.

### 2.7 Références relatives : quatre défauts — **[R]**
- **Origine** : `f8d5e18` (pool), `0f2557a` (auto-relatif).
- **Où** : `src/codegen.rs`, `relref_to_ptr`, création `&pool[i]`, `FieldAssign`.
- **Effets** :
  - P13 : écrire via un champ `T&<u32 in pool>` écrase le champ voisin
    (la base utilisée est l'adresse de la structure, pas le pool).
  - P14 : `&pool[65537]` en `u16` devient `pool[1]`, `&pool[-1]` lit l'en-tête ;
    ni bornes ni troncature ne sont contrôlées.
  - P15 : `s.ref = &s.arr[0]` sur une `श्रेणी` rend un pointeur brut.
  - P16 : `s.r = &big.c` (autre structure) est accepté et lit hors de `s`.
- **Correction** : résoudre le pool dans `FieldAssign` ; contrôle de bornes et de
  plage avant troncature ; refuser les conteneurs indirects et les cibles hors de
  l'hôte.

### 2.8 `align(N)` : le layout LLVM ignore l'alignement déclaré — **[R]**
- **Origine** : `f8d5e18`.
- **Où** : `src/codegen.rs`, type LLVM de la structure et `alloca` (taille
  naturelle), alors que `layout_size_and_align` rend la taille arrondie.
- **Effet** : preuve P17 — les `memcpy` dimensionnés par le layout (`queue_send`,
  `pratikshasva`, `longret`) débordent de l'alloca.
- **Correction** : champ de bourrage final dans `%struct.X`, et alignement du
  layout dans `alloca`, `load` et `store`.

### 2.9 Promotions au retour — **[R]** sauf (b)
- **Origine** : `b23a620`, `0f2557a`, `ac99799`.
- **Effets** :
  - (a) `emit_promote_varint_body` soustrait le delta sans la garde `icmp ne`
    présente ailleurs : retour d'un paramètre `T[varint]` après allocation sur la
    pile commune → pointeur décalé (P18).
  - (b) **[?]** les éléments composites d'un `T[varint]` ne sont pas promus.
  - (c) `emit_promote_bounded_body` itère sur la capacité au lieu de la longueur (P19, SIGSEGV).
  - (d) `resize` sur des éléments `T[]` ou `T[..]` range l'adresse d'un `alloca` (P20).
- **Correction** : garde `icmp ne` ; promotion récursive ; lire `len` en champ 0 ;
  retirer `FrozenArray` et `DynBoundedArray` du bras qui crée un `alloca`.

### 2.10 Erreurs internes du compilateur sur du code accepté — **[R]**
- `export karyam` avec un paramètre `satyam` : attribut `zeroext` mal placé (P21).
- Retour de `T[..k]` : `emit_call` omet `BoundedArray` (P22).
- `yojaya` d'un tableau fixe, d'une tranche ou d'un `T[..k]` : `generate_shreni_push`
  n'appelle `emit_copy` que pour `Custom` (P23).
- Conversion `T[..]` → `T[]` : bras manquant dans `try_shreni_convert` (P24).
- Méthode de structure nommée `push` ou `clear` sur `idam` ou `Struct&` (P25).
- `export karyam printf()` : collision avec le runtime détectée par `llc` seulement (P26).
- **[?]** `return … from` dans certains contextes : cible « inconnue » en codegen.
- **[?]** Structure vide : `load %struct.Empty, %struct.Empty* zeroinitializer`.

### 2.11 Retour longue distance ignoré après méthode, UFCS ou `vidhi` — **[R]**
- **Origine** : `bcab828`.
- **Où** : `emit_longret_check` n'est émis que par `generate_call`.
- **Effet** : preuve P27 — l'appelant continue avec `0` ; le drapeau reste armé.
- **Correction** : émettre le contrôle après `generate_method_call`, les appels
  UFCS et `generate_indirect_call` ; parcourir toutes les variantes d'instruction
  dans `collect_longret_targets`.

---

## 3. Plantages du compilateur (préexistants)

`const_eval.rs` et `ty.rs` sont quasi inchangés dans la fenêtre, mais ces entrées
font planter `agnic` (code 101 ou 134) au lieu de produire un diagnostic.

- **[R]** `nityam X = 1 << 2.0;` → `unreachable!` (`const_eval.rs`, `as_int`).
  Corriger `ty::common_type` pour exiger deux entiers sur `Shl`/`Shr`.
- **[R]** `offsetof` sur une structure géante, en présence d'un générique →
  « attempt to add with overflow » (`ty.rs`, `layout_field_offset`). Passer en
  `checked_mul` / `checked_add`.
- **[R]** 3 000 constantes en ordre inverse, ou une expression constante de
  5 000 termes → débordement de pile. Borner la profondeur de récursion.
- **[R]** `sizeof` au-delà de `i64::MAX` est accepté et rend une valeur fausse :
  `matra(u8[10000000000000000000])` affiche `-8446744073709551616`.
  Vérifier `IntKind::I64::fits` dans `const_eval` (branche `SizeOf`).
- **[?]** `1e500` accepté en `f32` ; `i64::MIN % -1` évalué à 0.

---

## 4. Compilateur : autres défauts

- **[R]** `dairghyam(a)` (builtin libre) est faux sur `T[varint]` dès 128 éléments
  (456 au lieu de 200) : cas `VarintArray` manquant (`codegen.rs`, builtin `dairghyam`).
- **[?]** Alignements LLVM invalides : accès `T[varint]` à l'offset +10 émis avec
  `align 8` ; `llvm_align` rend 8 pour `RelRef` 16/32 bits, `Index` et petites
  structures.
- **[?]** `--shared` : les globales ne sont jamais initialisées (pas de
  constructeur) ; `.so` au lieu de `.dylib` sur macOS ; `-rdynamic` inutile.
- **[?]** Retour longue distance d'un agrégat plat de plus de 256 octets :
  accepté au typage, panique à l'exécution (`agni_longret_buf`).
- **[?]** Types de pointeurs incohérents dans l'IR (masqués par les pointeurs
  opaques) ; appels `@agni_array_len` morts quand la borne est supprimée.
- **[L]** Mode debug seulement : `line_col` et `emit_line_marker` clonent le
  source entier deux fois par instruction.
- **[L]** Code mort : déclaration `@agni_array_promote_dyn` ; `Type::Pratijna`
  dans `ty_holds_ds_rec` sans helper de promotion ; commentaires encore
  limités à `u8[varint]`.

---

## 5. Outils en ligne de commande

### `agnic run` et son cache
- **[R]** Parcours récursif de tout le dossier parent à chaque appel, sans limite
  de profondeur et en suivant les liens symboliques (`compiler.rs`, `collect_ag`).
  Un fichier absent sous `/usr` ne rend jamais d'erreur. Hacher les fichiers
  réellement importés, et vérifier l'existence du fichier d'abord.
- **[R]** Clé de cache incomplète : un import `../lib.ag`, absolu ou issu de
  `.agni-packages` n'entre pas dans la clé. Après modification, l'ancien binaire
  est réexécuté (P28). Manquent aussi `AGNI_KEYWORDS_FILE` et `AGNI_LLC`.
- **[L]** Répertoire de cache créé avec l'umask, binaire en cache exécuté sans
  vérification, aucune éviction.
- **[R]** Un drapeau placé après le fichier (`agnic run prog.ag --debug`) est
  transmis au programme au lieu d'être appliqué. `run` n'a d'ailleurs pas
  d'option `-O`.
- **[L]** `run --jit` force les contrôles debug et ignore `extern "lib"`.
- **[R]** Les avertissements (code mort) ne sortent qu'avec `agnic check` :
  `frontend_info` ne lit pas `diag::take_warnings()`.
- **[R]** `agnic toolchain` n'affiche pas la version LLVM (première ligne de
  `llc --version` seulement) et rend 0 même si `AGNI_STD_DIR` est invalide.
- **[L]** `compile --shared` sans `-o` écrit à côté de la source et court-circuite
  `ensure_not_input`.
- **[?]** `OptLevel::parse` accepte `-2` comme `-O2`.

### `agnic fetch` — **[L]**
- `git clone` hérite de la configuration utilisateur (pas de
  `GIT_CONFIG_NOSYSTEM`, sous-modules, filtres, réécritures `insteadOf`).
- `http://` en clair accepté ; `git@nom` sans `:` est interprété par git comme un
  chemin local ; `.` et `.ag` acceptés comme noms locaux.
- L'installation existante est supprimée avant une copie qui peut échouer : perte
  de l'ancienne version, installation partielle considérée comme valide, dossier
  `.tmp` non nettoyé.
- Dépendances transitives non suivies ; collisions de noms assainis.

---

## 6. Serveur LSP (`agnic lsp`)

- **[R]** `rename` sur une variable dont le nom est un suffixe d'un mot-clé
  (`mana a = 1;`) réécrit le mot-clé : `word_occurrences` ne vérifie pas la
  frontière gauche.
- **[R]** La définition inter-fichiers rend `null` dès que deux documents sont
  ouverts : les symboles en cache référencent un registre de sources
  thread-local écrasé par la dernière compilation. La cascade de
  `refresh_all_diagnostics` recompile en outre tous les documents à chaque
  frappe sans régler le fond.
- **[R]** `didChange` avec `"range": null` duplique le document au lieu de le
  remplacer.
- **[R]** Un fichier bibliothèque sans `main` reçoit un diagnostic d'erreur.
- **[R]** Danda collé à un identifiant (`प्रतिगच्छ योग॥`) : `hover` et `rename`
  rendent `null`. `is_word_char` inclut `।`/`॥` et exclut les marques tamoules
  et bengalies ; `rename` accepte `॥` ou un mot-clé comme nouveau nom.
- **[L]** URI non décodés (`%20`), chemins Windows.
- **[?]** Complétion : membres après `p.` et `ns::` inopérants, locales hors
  portée proposées ; `parse_only` accumule une copie du document par `hover`.
- **[?]** Cycle de vie : requêtes acceptées après `shutdown`, taille d'en-tête
  non bornée, avertissements jamais publiés, colonne coupée entre `\r` et `\n`.

---

## 7. Bibliothèque standard

- **[R]** `std/mula.ag` importe `std/sdl.ag` : tout programme qui l'importe exige
  `libSDL3` à l'édition de liens. Elle est absente du `Dockerfile` et des runners
  CI. Retirer cet import.
- **[R]** Un `वाक्यम्` construit dynamiquement passé à un `extern fn` n'est pas
  terminé par NUL : lecture hors bornes côté C. `os_exists("/tmp")` rend 0 alors
  que `os_is_dir` rend 1. Terminer à la frontière (`generate_extern_call`) ou
  passer par des builtins.
- **[R]** `Dictionary`, `DictionaryStr`, `SlotPool`, `SlicePool` de `वाक्यम्` :
  la valeur est rangée sans `copy()` ; toutes les entrées montrent la dernière
  valeur (P29). La même cause tient à l'échappement interprocédural non suivi.
- **[R]** `json_stringify` et `json_stringify_pretty` : concaténation quadratique,
  débordement de pile dès ~15 000 éléments (P30). Écrire dans un builder unique.
- **[R]** `regex` : faux négatifs dès ~500 octets (budget global) et fuite de la
  pile de données par appel (P31).
- **[R]** `unicode_nfd` ignore les 1 035 singletons canoniques (U+212B, U+212A,
  U+2126, formes grecques à oxia, idéogrammes de compatibilité) : la passe des
  singletons est limitée au mode NFC. Aucun test ne confronte les implémentations
  Rust et C.
- **[R]** Casse de `vakya.ag` : `lower('Ÿ')` → `Ź` ; `upper('Ź')` → `Ÿ`,
  `upper('Ż')` → `ź`, `upper('Ž')` → `ż`. Manquent Ĳ Ĵ Ķ, `ź ż ž` en majuscule,
  les capitales grecques accentuées.
- **[?]** `json` : `1e999` accepté, `inf`/`nan` sérialisés (JSON invalide),
  six décimales fixes ; profondeur limite à 129 au lieu de 128.
- **[?]** `dictionnaire` : après des cycles insertion/suppression, toutes les
  cases sont des tombeaux et chaque recherche parcourt toute la table.
- **[?]** `regex` : motifs invalides qui matchent, `[a-\d]` mal lu, ordre
  glouton faux sur `(ab|a)*`, `{m,n}` non supporté.
- **[?]** `string_parse_float` : débordement sur mantisse longue compensée,
  perte d'ULP ; `vakya_decode_at` accepte les substituts UTF-16.
- **[?]** `quaternion_from_axis_angle` non unitaire sur axe nul ; `csv_parse`
  rend `[]` sur entrée malformée ; `os_run` rend 127 et non -1.
- **[L]** `std/exception.ag` exporte trois fonctions de démonstration codées
  en dur.

---

## 8. Playground, CI/CD, Docker, benchmarks, éditeurs

- **[L]** Playground : `POST /compile` ne vérifie ni `Content-Type`, ni `Origin`,
  ni `Host`. Une page web peut lancer du code natif via `127.0.0.1`. La sortie
  est stockée en RAM avant troncature, le cache de `agnic run` fuit un binaire
  par requête, aucun semaphore ni délai de socket.
- **[L]** Le job CI Windows et le binaire Windows de release ne peuvent pas
  fonctionner : `runtime.c` est POSIX pur (`sys/mman.h`, `fork`, `execvp`) et les
  outils sont cherchés sans `.exe`.
- **[L]** Actions tierces épinglées par tag et non par SHA ; `release.yml` donne
  `contents: write` à tous ses jobs ; Pages publie `docs/` sans `index.html`
  et expose les brouillons de lancement ; le conteneur tourne en `root`.
- **[L]** `agnic compile -O2` n'exécute jamais `opt` : aucune passe d'IR
  (inlining, SROA, vectorisation). `benches/compare.sh` affiche une conclusion
  codée en dur, périmée, et compare des boucles non équivalentes.
- **[R]** Le lexer auto-hébergé diverge du lexer Rust dès `examples/namaste.ag`,
  alors que `TODO.md` coche l'équivalence sur tout le corpus ;
  `selfhost/check-lexer.sh` dépend de `/tmp/opencode`.
- **[L]** L'extension VS Code annonce un client LSP qui n'existe pas ;
  `fuzz_frontend` passe au codegen un AST non monomorphisé.
- **[?]** Grammaire Tree-sitter : commentaires `/* */` absents, dandas et
  chiffres devanāgarī dans les identifiants, `->` et `.=` manquants.

---

## 9. Documentation à remettre en cohérence

- **[R]** `TODO.md` : équivalence du lexer auto-hébergé sur tout le corpus
  (faux), LSP multi-documents « livré » (définition inter-fichiers cassée).
- **[?]** `docs/reference.html` : arrondi de `string_format_float`, « chaque
  fonction existe en devanāgarī et en latin », modules P3 absents.
- **[L]** `std/os.ag` : `-1 si non démarré` (127 en réalité).

---

## 10. Ordre conseillé

1. **Section 2**, dans l'ordre : 2.4 (une ligne), 2.3 (une garde), 2.1 et 2.2
   (restaurations et clé par instance), 2.5 et 2.6 (clés et invalidations),
   puis 2.7 à 2.11.
2. **Section 7**, points marqués **[R]** : ils sont courts et isolés.
3. **Section 5** : parcours récursif et clé de cache de `agnic run`.
4. **Section 3** et les erreurs internes de 2.10.
5. Le reste, après avoir confirmé les points **[?]**.

Après chaque correction, relancer `cargo test` puis
`benches/run.sh --compare benches/BASELINE.md`.

---

## Hors fenêtre, rencontrés pendant la revue

- **[R]** Un champ ou un élément de type `T?` ne peut pas être réaffecté après
  construction (`b.r = null` refusé comme « écriture au travers »).
- **[R]** Toute référence ou tranche visible au point de lancement interdit les
  tâches, même si le corps ne la capture pas (`typechecker.rs`, contrôle
  shared-nothing du bras `Async`, `5436409`).

---

## Non reproduits

- Retour longue distance de plus de 256 octets (**[?]**, section 4) :
  non reproduit comme corruption, mais la limite est désormais appliquée
  au typage (rejet propre au-delà de 256 octets).
- Définition inter-fichiers renvoyant vers un **autre** fichier que le bon :
  seule la variante `null` a été reproduite.
- Courses dans le gestionnaire `SIGSEGV` et dans le redimensionnement de
  `agni_stacks` (**[?]**).

---

## Annexe A — programmes de preuve

Chaque programme passe `agnic check`, sauf P32 (refusé à tort) et P33 (entrées
de `const_eval`). Le commentaire indique le résultat observé. Tous ont été
rejoués sur le commit `81a62ea`.

### P1 à P2 — identifiants de pile (2.1)

```text
// P1 : panique « योजय (push) : erreur interne du compilateur »
karyam helper() -> purnanka {
    yadi (satyam) {
        mana tmp: shreni[purnanka] = [10, 20, 30];
        mudraya("tmp=%ld\n", tmp[0]);
    }
    pratigaccha 0;
}
karyam mukhyam() -> purnanka {
    mana a: shreni[purnanka] = [1, 2];
    helper();
    a.yojaya(3);
    pratigaccha 0;
}
```

```text
// P2 : affiche 999 888 777
karyam mukhyam() -> purnanka {
    parivartya s: purnanka[:] = [0];
    yadi (satyam) {
        mana a: shreni[purnanka] = [10, 20, 30];
        s = a[:];
    }
    mana b: shreni[purnanka] = [999, 888, 777];
    mudraya("%ld %ld %ld\n", s[0], s[1], s[2]);
    pratigaccha 0;
}
```

### P3 — `root rupam` (2.2)

```text
// affiche 999 888
root rupam Boite { items: shreni[purnanka] }
karyam mukhyam() -> purnanka {
    mana b1 = Boite { items: [10, 20] };
    mana b2 = Boite { items: [999, 888] };
    mudraya("%ld %ld\n", b1.items[0], b1.items[1]);
    pratigaccha 0;
}
```

### P4 — file typée (2.3), P5 — poignée qui s'échappe (2.4)

```text
// P4 : SIGSEGV
karyam mukhyam() -> purnanka {
    mana q = queue_new<shreni[purnanka]>(4);
    mana t: pratijna<purnanka> = asamakalika {
        mana s: shreni[purnanka] = [10, 20, 30];
        queue_send(q, s);
        pratigaccha 0;
    };
    mana done = pratikshasva(t);
    mana def: shreni[purnanka] = [];
    mana got = queue_recv(q, def);
    mudraya("%ld\n", got[0]);
    pratigaccha 0;
}
```

```text
// P5 : SIGSEGV
rupam Slot { t: pratijna<purnanka>, tag: purnanka }
karyam mukhyam() -> purnanka {
    mana t0: pratijna<purnanka> = asamakalika { pratigaccha 1; };
    parivartya s = Slot { t: t0, tag: 0 };
    kshetram {
        mana t1: pratijna<purnanka> = asamakalika { pratigaccha 2; };
        s.t = t1;
    }
    mudraya("%ld\n", pratikshasva(s.t));
    pratigaccha 0;
}
```

### P6 à P8 — élimination de bornes (2.5)

```text
// P6 : affiche bad=0 (lecture hors bornes, aucun contrôle)
karyam get2<T>(a: T) -> purnanka { pratigaccha a[2]; }
karyam mukhyam() -> purnanka {
    mana ok: purnanka[5] = [10, 20, 30, 40, 50];
    mana bad: shreni[purnanka] = [1];
    mudraya("ok=%ld\nbad=%ld\n", get2(ok), get2(bad));
    pratigaccha 0;
}
```

```text
// P7 : affiche OOB=100 (b[50] lu sur un tableau de 1 élément)
karyam mukhyam() -> purnanka {
    mana a: shreni[purnanka] = [100, 200, 300];
    mana b: shreni[purnanka] = [1];
    parivartya i: purnanka = 0;
    yadi (b[i] >= 0 && b[i] < a.dairghyam()) {
        i = 50;
        mudraya("OOB=%ld\n", a[b[i]]);
    }
    pratigaccha 0;
}
```

```text
// P8 : affiche 0 au lieu de paniquer
karyam mukhyam() -> purnanka {
    mana a: shreni[purnanka] = [10, 20];
    parivartya e = 0;
    yadi (e >= 0 && e < a.dairghyam()) {
        parivartya re = &e;
        re = 5;
        mudraya("%ld\n", a[e]);
    }
    pratigaccha 0;
}
```

### P9 à P12 — typage de flot (2.6)

```text
// P9 : SIGSEGV (indice modifié au travers d'une référence)
rupam Pt { v: purnanka }
karyam mukhyam() -> purnanka {
    mana x = Pt { v: 41 };
    mana a: shreni[Pt?] = [&x, null];
    parivartya i = 0;
    yadi (a[i] != null) {
        parivartya ri = &i;
        ri = 1;
        mudraya("%ld\n", a[i].v);
    }
    pratigaccha 0;
}
```

```text
// P10 : SIGSEGV (indice modifié par une fonction Agni)
karyam modifie(p: purnanka&) -> shunyam { p = 1; }
rupam Pt { v: purnanka }
karyam mukhyam() -> purnanka {
    mana x = Pt { v: 41 };
    mana a: shreni[Pt?] = [&x, null];
    parivartya i = 0;
    yadi (a[i] != null) {
        modifie(&i);
        mudraya("%ld\n", a[i].v);
    }
    pratigaccha 0;
}
```

```text
// P11 : SIGSEGV (indice écrit par un appel externe C)
extern fn frexp(x: dashamsha, exp: purnanka&) -> dashamsha;
rupam Pt { v: purnanka }
karyam mukhyam() -> purnanka {
    mana x = Pt { v: 41 };
    mana a: shreni[Pt?] = [&x, &x, &x, &x, null];
    parivartya i = 0;
    yadi (a[i] != null) {
        mana m = frexp(8.0, &i);
        mudraya("%f %ld\n", m, a[i].v);
    }
    pratigaccha 0;
}
```

```text
// P12 : SIGSEGV (défaut antérieur à la fenêtre : lieu de champ)
rupam Pt { v: purnanka }
rupam Boite { r: Pt? }
karyam mukhyam() -> purnanka {
    mana x = Pt { v: 41 };
    parivartya b = Boite { r: &x };
    yadi (b.r != null) {
        parivartya rb = &b;
        rb = Boite { r: null };
        mudraya("%ld\n", b.r.v);
    }
    pratigaccha 0;
}
```

### P13 à P16 — références relatives (2.7)

```text
// P13 : affiche x=777
rupam Holder { x: purnanka, r: purnanka&<u32 in pool> }
karyam mukhyam() -> purnanka {
    mana pool: shreni[purnanka] = [10, 20, 30];
    parivartya h = Holder { x: 111, r: &pool[0] };
    h.r = 777;
    mudraya("x=%ld pool0=%ld\n", h.x, pool[0]);
    pratigaccha 0;
}
```

```text
// P14 : affiche 20 puis 3, sans paniquer
karyam mukhyam() -> purnanka {
    mana pool: shreni[purnanka] = [10, 20, 30];
    parivartya grand: purnanka = 65537;
    mana r: purnanka&<u16 in pool> = &pool[grand];
    parivartya neg: purnanka = -1;
    mana r2: purnanka&<i16 in pool> = &pool[neg];
    mudraya("%ld %ld\n", r, r2);
    pratigaccha 0;
}
```

```text
// P15 : affiche un pointeur brut au lieu de 100
rupam S { pad: purnanka, arr: shreni[purnanka], ref: purnanka&<u32> }
karyam mukhyam() -> purnanka {
    parivartya s = S { pad: 42, arr: [100, 200, 300] };
    s.ref = &s.arr[0];
    mudraya("%ld\n", s.ref);
    pratigaccha 0;
}
```

```text
// P16 : lit hors de Small
rupam Big { a: purnanka, b: purnanka, c: purnanka }
rupam Small { x: u8, r: purnanka&<u16> }
karyam mukhyam() -> purnanka {
    mana big = Big { a: 1, b: 2, c: 3 };
    parivartya s = Small { x: 7 };
    s.r = &big.c;
    mudraya("%ld\n", s.r);
    pratigaccha 0;
}
```

### P17 à P20 — `align(N)` et promotions (2.8, 2.9)

```text
// P17 : les canaris valent 42 0 0 en -O2
rupam align(64) Aligned { x: purnanka }
karyam mukhyam() -> purnanka {
    mana q = queue_new<Aligned>(4);
    parivartya c1: purnanka = 11111111;
    parivartya c2: purnanka = 22222222;
    parivartya c3: purnanka = 33333333;
    queue_send(q, Aligned { x: 42 });
    mana r = queue_recv(q, Aligned { x: 0 });
    mudraya("%ld %ld %ld\n", c1, c2, c3);
    pratigaccha 0;
}
```

```text
// P18 : panique « page de garde »
karyam identite(a: u8[varint]) -> u8[varint] {
    mana s: vakyam = "abc";
    mana t = s + "def";
    mana n = t.dairghyam();
    pratigaccha a;
}
karyam mukhyam() -> purnanka {
    mana a: u8[varint] = [104, 105];
    mana b = identite(a);
    mudraya("%ld\n", b[0] as purnanka);
    pratigaccha 0;
}
```

```text
// P19 : SIGSEGV
rupam Wrap { b: shreni[purnanka][..4] }
karyam dirty_stack() -> purnanka {
    mana junk: purnanka[32] = [1; 32];
    pratigaccha junk[31];
}
karyam make_wrap() -> Wrap {
    mana b: shreni[purnanka][..4] = [[42, 43]];
    pratigaccha Wrap { b: b };
}
karyam mukhyam() -> purnanka {
    mana d = dirty_stack();
    mana w = make_wrap();
    mudraya("%ld\n", w.b[0][0]);
    pratigaccha 0;
}
```

```text
// P20 : panique « Dépassement de capacité de la pile de données »
karyam make() -> purnanka[..][..] {
    mana inner: purnanka[..] = [1, 2];
    mana b: purnanka[..][..4] = [inner];
    parivartya d: purnanka[..][..] = b;
    d.resize(3);
    pratigaccha d;
}
karyam mukhyam() -> purnanka {
    mana d = make();
    mudraya("%ld\n", d.dairghyam());
    pratigaccha 0;
}
```

### P21 à P26 — erreurs internes (2.10)

```text
// P21 : llc refuse (zeroext i1 %arg.0)
export karyam agni_bool(b: satyam) -> satyam { pratigaccha b; }
karyam mukhyam() -> purnanka { pratigaccha 0; }
```

```text
// P22 : llc refuse (agrégat T[..k] renvoyé tel quel)
karyam mk() -> purnanka[..4] {
    mana b: purnanka[..4] = [1, 2];
    pratigaccha b;
}
karyam mukhyam() -> purnanka { mana x = mk(); mudraya("%ld\n", x[0]); pratigaccha 0; }
```

```text
// P23 : llc refuse (push d'un tableau fixe)
karyam mukhyam() -> purnanka {
    mana a: shreni[purnanka[2]] = [];
    mana f: purnanka[2] = [10, 20];
    a.yojaya(f);
    mudraya("%ld\n", a[0][1]);
    pratigaccha 0;
}
```

```text
// P24 : « Erreur interne : pas de conversion »
karyam mukhyam() -> purnanka {
    mana d: purnanka[..] = [1, 2, 3];
    mana f: purnanka[] = d;
    mudraya("%ld\n", f[0]);
    pratigaccha 0;
}
```

```text
// P25 : « cible de 'clear' non supportée : Idam »
rupam Stack { n: purnanka }
sadhayati Stack {
    karyam clear() -> shunyam { idam.n = 0; }
    karyam reset() -> shunyam { idam.clear(); }
}
karyam mukhyam() -> purnanka { parivartya s = Stack { n: 10 }; s.reset(); pratigaccha 0; }
```

```text
// P26 : llc refuse (redefinition de printf)
export karyam printf() -> purnanka { pratigaccha 1; }
karyam mukhyam() -> purnanka { pratigaccha 0; }
```

### P27 — retour longue distance (2.11)

```text
// affiche « BUG: outer continued after method longret! r=0 »
rupam S { v: purnanka }
karyam inner() -> purnanka { pratigaccha 99 from outer; }
sadhayati S {
    karyam call_inner() -> purnanka {
        mana x = inner();
        pratigaccha x + 1;
    }
}
karyam outer() -> purnanka {
    mana s = S { v: 1 };
    mana r = s.call_inner();
    mudraya("BUG: outer continued after method longret! r=%ld\n", r);
    pratigaccha r + 10;
}
karyam mukhyam() -> purnanka { mudraya("outer=%ld\n", outer()); pratigaccha 0; }
```

### P28 — cache de `agnic run` (section 5)

Deux fichiers, puis modifier `lib.ag` après le premier `agnic run` : le second
exécute encore l'ancien binaire.

```text
// prog/main.ag
aayaata "../lib.ag";
karyam mukhyam() -> purnanka { mudraya("valeur=%ld\n", valeur()); pratigaccha 0; }

// lib.ag  (premier passage : pratigaccha 1; second : pratigaccha 2)
karyam valeur() -> purnanka { pratigaccha 1; }
```

### P29 à P31 — bibliothèque standard (section 7)

```text
// P29 : les cinq entrées valent 'val_4'
aayaata "std/dictionnaire.ag";
karyam mukhyam() -> purnanka {
    parivartya d: Dictionary<vakyam> = dictionary_new<vakyam>();
    parivartya i: purnanka = 0;
    yavat (i < 5) {
        mana v = "val_" + vakya_sankhya(i);
        d.update(i, v);
        i = i + 1;
    }
    mana clobber = "CLOBBERED";
    i = 0;
    yavat (i < 5) { mudraya("%s\n", d.lookup(i).unwrap_or("?")); i = i + 1; }
    pratigaccha 0;
}
```

```text
// P30 : « Data Stack Overflow » (15 000 éléments, ~360 Ko de JSON)
aayaata "std/json.ag";
karyam mukhyam() -> purnanka {
    mana items: shreni[Json] = [];
    parivartya i: purnanka = 0;
    yavat (i < 15000) { items.yojaya(Json::str("0123456789abcdefghij")); i = i + 1; }
    mana out = json_stringify(Json::arr(items));
    mudraya("%ld\n", out.dairghyam());
    pratigaccha 0;
}
```

```text
// P31a : affiche -1 (attendu 502)
aayaata "std/regex.ag";
karyam mukhyam() -> purnanka {
    mana s: shreni[u8] = [];
    parivartya i: purnanka = 0;
    yavat (i < 500) { s.yojaya(97 as u8); i = i + 1; }
    s.yojaya(10 as u8); s.yojaya(120 as u8); s.yojaya(97 as u8);
    s.yojaya(10 as u8); s.yojaya(102 as u8); s.yojaya(111 as u8); s.yojaya(111 as u8);
    mudraya("%ld\n", regex_find("a.*\nfoo", s));
    pratigaccha 0;
}

// P31b : 5 000 appels ne laissent plus rien (0 octet, PLAN_CORR_PILE_PAR_APPEL)
aayaata "std/regex.ag";
karyam mukhyam() -> purnanka {
    mana m0 = smriti_upayogah();
    parivartya i: purnanka = 0;
    yavat (i < 5000) { mana pos = regex_find("xyz", "abcdefghijklmnopqrstuvwxyz0123456789"); i = i + 1; }
    mudraya("%ld\n", smriti_upayogah() - m0);
    pratigaccha 0;
}
```

### P32 — toute référence visible interdit les tâches (hors fenêtre)

```text
// refusé : « la référence 'r' ne peut pas être capturée par une tâche »
karyam mukhyam() -> purnanka {
    parivartya x = 1;
    mana r = &x;
    mana t: pratijna<purnanka> = asamakalika { pratigaccha 41; };
    mudraya("%ld\n", pratikshasva(t));
    pratigaccha 0;
}
```

### P33 — plantages de `const_eval` (section 3)

```text
// P33 : entrées de const_eval
// nityam X = 1 << 2.0;
//     -> panique du compilateur (code 101), au lieu d'un diagnostic
// nityam X = matra(u8[10000000000000000000]);
//     -> accepté ; X vaut -8446744073709551616
```
