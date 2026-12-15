# PLAN_SELFHOST_PARSER — le parseur d'`agnic` écrit en Agni

> **Périmètre.** Deuxième passe du compilateur portée en Agni
> (auto-hébergement, `TODO.md` phase 10, ligne 457), après le lexer
> (`selfhost/lexer.ag`, équivalence prouvée). Objectif : un parseur écrit
> en Agni qui produit, fichier par fichier, le **même AST** que
> `src/parser.rs` et rend le **même premier diagnostic** — prouvé par un
> script d'équivalence sur tout le corpus du dépôt, comme
> `selfhost/check-lexer.sh`.
>
> Hors périmètre : le typeur, la monomorphisation et la génération de
> code (plans séparés) ; le LSP, qui reste branché sur le frontend Rust.
>
> **Repères.** Lignes relevées sur `3cdd5f0` ; les noms de fonctions ne
> bougent pas. Toutes les mesures d'Agni citées ici ont été exécutées
> avec le compilateur de ce commit (binaire `-O 2`).

## Décisions à prendre avant de commencer

| Décision | Recommandation | Alternative et conséquence |
| :--- | :--- | :--- |
| **D1. Périmètre du jalon** | Un fichier seul, **sans** suivre les imports : `parse_program_unresolved` sur le texte du fichier. Les imports (I/O, dédoublonnage) et la résolution de noms (`src/resolve.rs`) sont l'étape 8, après l'équivalence sur les fichiers sans import. | Tout d'un coup : l'I/O et la résolution s'ajoutent avant que la grammaire soit validée, et un écart devient illisible (grammaire ? résolution ? fichiers ?). |
| **D2. Arène** | Tables **préallouées de scalaires** (une `rupam` de poignées + compteurs, passée par référence), écrites **par indice** depuis les fonctions récursives. Mesuré : 2 M de nœuds en 77 ms ; validé sur un vrai parseur dès l'étape 1. | Champ de `रूपम्` poussé par `yojaya` : recopie à chaque poussée dès qu'une allocation s'intercale — **quadratique** : 16 000 éléments passent, 32 000 débordent la pile de données (mesuré). `root rupam` poussé directement : O(1), mais seulement depuis la fonction propriétaire — impossible depuis un auxiliaire. Faire évoluer le langage (pousser à travers `T[>..]&`) : possible mais sorts de l'objectif « utiliser le langage tel quel ». |
| **D3. Jetons** | Le lexer devient une fonction qui **construit une table de jetons** (piles propres) et la **rend** (promotion), au lieu d'imprimer un flux. Les parseurs la lisent par référence. | Garder le flux : le parseur aurait besoin de retour en arrière (`try_parse_generic_args`, `try_parse_lambda`) → il faudrait garder les jetons en mémoire de toute façon. |
| **D4. Chaînes** | L'arène ne contient **aucune allocation faite par un auxiliaire** : identifiants et littéraux numériques sont des **offsets** `(début, fin)` dans la source ; seuls les littéraux de chaîne **décodés** (`\n`, `\xNN`) vivent dans une table construite par le lexer et rendue avec les jetons. | Une table de chaînes alimentée par les auxiliaires : refusé par l'analyse d'échappement (« la valeur rangée dans un élément de la श्रेणी référence un stockage local à la fonction »), à juste titre — le stockage mourrait au retour. |
| **D5. Format canonique** | Un texte propre aux deux outils : une **S-expression par nœud**, une par ligne, chaînes brutes **préfixées par leur longueur** (`{5:hello}`), `nil` pour l'absence. Deux modes : structure seule, puis structure + **spans** (offsets d'octets). | Le `{:?}` de Rust : il faudrait répliquer à la main ses échappements (`\"`, `\u{…}`), ses `Box` et son format de flottants — une source d'écarts sans intérêt. |
| **D6. Erreurs** | Premier diagnostic seulement, comme le parseur Rust : `erreur <ligne>:<colonne>: <message>` sur la sortie standard. Les noms de jetons dans les messages viennent d'une table **affichage** portée de `impl Display for TokenKind`. | Comparer un préfixe ou les `.err` de `tests/programs/fail/` (sous-chaînes) : trop lâche — un message faux mais ressemblant passerait. |
| **D7. Capacité** | Estimée à partir du nombre de jetons (× 4 pour les expressions, × 2 pour les instructions), et **reprise au double** si un compteur déborde : le pilote relance l'analyse. | Croissance : impossible depuis un auxiliaire (D2) ; une reprise coûte une analyse de plus, pas plus. |
| **D8. Erreurs en interne** | Un drapeau dans le contexte (`err`, `err_msg`, `err_pos`) ; chaque fonction rend l'index sentinelle `-1` et l'appelant vérifie le drapeau après chaque sous-analyse. | `Result` partout : 98 fonctions, un `?` par ligne en Rust — sans capture de lambda ni `?`, chaque site deviendrait un `pariksha`. |
| **D9. `TODO.md`** | Ne pas ajouter ni supprimer de ligne : cocher la ligne 457 en place à la clôture. | Un décalage de lignes casse les renvois des plans existants. |

## Vue d'ensemble

| # | Étape | Taille | Dépend de | Livrables |
| :--- | :--- | :--- | :--- | :--- |
| 0 | Outils Rust de comparaison | S | — | `agnic parse --dump-ast`, `src/ast_dump.rs`, `selfhost/check-parser.sh` |
| 1 | Prototype fondateur : expressions arithmétiques | S | 0 | arène, contexte, propagation d'erreur ; équivalence prouvée sur un sous-ensemble |
| 2 | Jetons en table | M | 0 | `tokens.ag` (kinds, affichage), `lexer.ag` rendant une table ; `check-lexer.sh` toujours vert |
| 3 | Types et motifs | M | 1, 2 | `types.ag`, `patterns.ag` |
| 4 | Expressions | L | 3 | `exprs.ag` : précédence, postfixes, lambdas, initialisations, retour en arrière |
| 5 | Instructions et blocs | L | 4 | `stmts.ag` : 23 formes |
| 6 | Déclarations et programme | L | 5 | `decls.ag`, `parser.ag` (pilote, capacité, reprise) |
| 7 | Équivalence et performance | M | 6 | corpus sans import : AST, spans, erreurs ; budget de temps tenu |
| 8 | Imports et résolution de noms | M | 7 | `resolve.rs` porté ; corpus complet |
| 9 | CI, documentation, clôture | S | 8 | job CI, ligne 457, Bilan |

## État de départ

Relevé sur `3cdd5f0`.

**Le lexer Agni existe et est prouvé.** `selfhost/lexer.ag` (646 lignes)
imprime un jeton par ligne — même rendu que `agnic lex`
(`src/main.rs:221`, `format_token_kind` à `:123`). `selfhost/check-lexer.sh`
balaie `examples/`, `std/`, `lsp/`, `tests/programs/` et `tests/selfhost/` :
**491 fichiers, équivalence OK**, les deux fichiers rejetés par le lexer Rust
comptés à part. Le script tourne en CI (`.github/workflows/ci.yml:67`). Il
est **15× plus lent** que le lexer Rust (0,21 s contre 0,014 s sur 1,8 Mo).

**Le parseur Rust.** `src/parser.rs` : 5 914 lignes, 98 fonctions hors
tests (les tests commencent à `:4223`). Descente récursive :

- `parse_program` (`:591`) = `parse_program_unresolved` (`:604`) puis
  `resolve_program` (`src/resolve.rs:76`) ;
- les imports sont **lus pendant l'analyse** et leurs déclarations
  **inlinées** dans les sections du programme (`parse_import_inner` à
  `:994`) : l'AST non résolu ne contient aucun nœud d'import ;
- **premier diagnostic seulement** (`Result<_, Diag>`, `?` partout), aucune
  reprise ;
- retour en arrière par remise de `self.pos` (`try_parse_generic_args` à
  `:1809`, `try_parse_lambda`), prédicats d'anticipation
  (`looks_like_struct_init`, `looks_like_impl_after_ident`) ;
- profondeur d'imbrication bornée à `MAX_NESTING_DEPTH = 1024` (`:321`),
  comptée par `nested` (`:445`) ;
- les messages d'erreur **incorporent l'affichage du jeton**
  (`impl Display for TokenKind`, `src/token.rs:177` : « `'; / । / ॥'` »,
  « `identifiant 'x'` »…) et parfois sa position `ligne:colonne` ;
- la colonne compte les **caractères**, pas les octets
  (`src/lexer.rs:88-90`, `src/diag.rs:83`).

**L'AST** (`src/ast.rs`, 801 lignes, dérive `Debug`) : `Type` 23 variantes,
`ExprKind` 32, `StatementKind` 23, `Pattern` 7, `BinOp` 20, `UnOp` 3 ; plus
les déclarations (`StructDef`, `EnumDef`, `TraitDef`, `ImplBlock`,
`Function`, `ExternDef`, `GlobalDef`, `ConstDef`, `TypeAlias`,
`MethodSignature`, `MatchArm`, `Param`).

**Le corpus** : 200 programmes dans `tests/programs/run/` (154 sans
import), 185 dans `tests/programs/fail/`.

## Ce qu'Agni impose à un parseur — mesuré

Ces expériences fondent D2, D3 et D4. Chacune est à rejouer à l'étape 1.

| Construction | Résultat |
| :--- | :--- |
| 200 000 `yojaya` sur une **variable locale** | 18 ms — pile propre, O(1) |
| 200 000 `yojaya` sur un **champ de `रूपम्`**, une allocation intercalée à chaque tour | **Data Stack Overflow** (recopie quadratique), par méthode ou depuis le propriétaire |
| 200 000 `yojaya` sur un champ de `root rupam`, **directement** depuis le propriétaire | 10 ms — O(1) |
| idem **via une méthode** (`idam.nodes.yojaya`) | **Data Stack Overflow** |
| 2 M de nœuds écrits **par indice** dans des tables préallouées, depuis une fonction récursive, à travers `Arena&` | 77 ms (initialisation des tables comprise) |
| 3 M de jetons construits dans **une** fonction (piles propres), rendus, puis lus par référence | 118 ms |
| récursion : 3 cadres par niveau | plus de **500 000 niveaux** — la limite de 1024 du parseur Rust est très loin |
| ranger dans une table de l'appelant une chaîne allouée dans l'appelé | **refusé** (échappement) — d'où D4 |

Trois règles d'écriture en découlent, à respecter dans tout le port :

1. **Aucun `yojaya` hors de la fonction propriétaire.** Les tables
   naissent préallouées dans le pilote (`[Noeud { … }; n]`), passent par
   référence, et s'écrivent par indice.
2. **Aucune allocation ne remonte d'un auxiliaire vers une table.** Une
   auxiliaire ne rend que des scalaires ; ce qu'elle alloue meurt avec
   elle (et son épilogue rend la pile).
3. **Les références sont explicites.** Un paramètre `T&` s'appelle avec
   `&x` ; une référence ne sert pas directement d'indice (`mana c = a.ne + 0;`
   puis `t[c]`).

## Format canonique

Une ligne par nœud, préfixe, enfants entre parenthèses. Les noms de
variantes sont ceux du Rust (`IntLit`, `VarDecl`, `GrowShrinkArray`…).

```text
(Function f (Params (Param x Int/I64)) (Ret Int/I64)
  (Block (Return (Binary Add (Variable x) (IntLit 1)))))
(VarDecl x (ArrayLit (IntLit 1) (IntLit 2)))
(StructInit Pt (Field x (IntLit 1)) (Field y (Variable z)))
```

- chaînes brutes, préfixées par leur longueur en octets : `{5:hello}`,
  `{34:नमस्ते अग्नि}` — aucun échappement à répliquer ;
- `nil` pour une `Option` absente (type de retour, branche `else`, payload) ;
- entiers en décimal ; littéraux flottants par leur **texte source**
  (`FloatLit { value, text }` : le texte suffit à l'identité) ;
- sections du programme dans un ordre fixe : structs, enums, traits,
  impls, fonctions, extern_fns, globales, consts, alias de types ;
- mode `--spans` : `@début.fin` sur chaque nœud et chaque jeton porteur
  (offsets d'octets, `file` omis en fichier seul).

**Erreurs.** En cas de refus, une seule ligne sur la sortie standard :
`erreur <ligne>:<colonne>: <message du diagnostic Rust, sans sa position
finale>` — les positions du Rust sont reprises telles quelles
(`strip_trailing_position`, `src/diag.rs:279`). L'outil sort en code 1.

## Étape 0 — Outils Rust de comparaison

- [x] `src/ast_dump.rs` : `dump_program(&Program, spans: bool) -> String`,
  parcours récursif de l'AST non résolu, format ci-dessus. Aucun changement
  à l'AST.
- [x] `src/parser.rs` : un mode **fichier seul** — champ `follow_imports`
  sur `Parser` (défaut : vrai), et dans `parse_import_inner` (`:994`) un
  retour en erreur dédié (« import non suivi en mode fichier seul ») quand
  il est faux. Nécessaire : sans `base_dir`, le parseur **suit quand
  même** les imports (`resolve_import_path(&path_str, None)` puis lecture
  du fichier). Aucun autre comportement ne change.
- [x] `src/main.rs` : sous-commande `agnic parse <FILE> [--spans]` sur le
  modèle de `Lex` (`:221`) : `Lexer::named` → `Parser` en mode fichier
  seul → `parse_program_unresolved` → `dump_program`. Un fichier qui
  importe rend l'erreur dédiée ; le script le compte à part (D1).
- [x] `selfhost/check-parser.sh`, calqué sur `check-lexer.sh` : compile une
  fois le parseur Agni, balaie le même corpus, `diff` les sorties, liste
  trois catégories — équivalence, erreurs des deux côtés (comparées),
  fichiers écartés (imports, erreurs lexicales).
- [x] Tests unitaires Rust : le dump d'un petit programme est stable
  (fixture texte), et la chaîne `{n:…}` ne dépend d'aucun échappement.

**Critère d'acceptation.** `agnic parse --dump-ast` affiche l'AST de tout
fichier sans import du corpus ; sur `tests/programs/fail/`, la ligne
`erreur l:c: …`. Le script existe et rend 1 sur toute divergence —
vérifié en l'appelant avec un faux parseur Agni (un `cat`).

## Étape 1 — Prototype fondateur : les expressions arithmétiques

Tout ce qui est risqué dans ce plan l'est déjà dans `1 + 2 * (x - 3)` :
arène, contexte par référence, propagation d'erreur, sortie canonique.
On le valide sur un sous-ensemble avant de porter la grammaire.

- [x] `selfhost/parser/arena.ag` : les `rupam` de poignées et de compteurs
  (`kind`, `a`, `b`, `start`, `end` par table ; `pos`, `err`), les codes
  de nœuds (une constante `nityam` par variante), les constructeurs
  scalaires.
- [x] `selfhost/parser/parser.ag` (pilote) : lit le fichier, alloue les
  tables, appelle l'analyse, affiche ou rend l'erreur ; **reprise au
  double** quand un compteur atteint la capacité (D7).
- [x] Expressions : littéraux, variables, appel de fonction, binaire avec
  précédence et associativité (`parse_binary_expr`,
  `parse_binary_chain`), parenthèses, unaire `-`.
- [x] Dump canonique : parcours de l'arène, mêmes lignes que le Rust.
- [x] Le script compare **un corpus restreint** défini par une liste de
  fichiers d'expressions (`selfhost/parser/corpus-etape1.txt`).

**Critère d'acceptation.** Équivalence à 100 % sur le corpus restreint,
en structure **et** en spans. Rejouer les mesures de la section
« mesuré » dans ce contexte réel : temps linéaire dans la taille du
fichier, aucune panique de pile de données sur le plus gros fichier du
corpus (`tests/programs/run/depth_within_limit.ag`, 2 031 jetons avec 500
niveaux de parenthèses).

## Étape 2 — Jetons en table

- [x] `selfhost/parser/tokens.ag` : codes de jetons (un par variante de
  `TokenKind`), table **affichage** portée de `src/token.rs:177`
  (`tok_affiche(kind, texte) -> vakyam`), et le rendu canonique de
  `format_token_kind` (`src/main.rs:123`) pour le test du lexer.
- [x] `selfhost/lexer.ag` devient `karyam lex(src: u8[]) -> Jetons` : une
  boucle, trois piles propres (`kind`, `début`, `fin`) plus la table des
  littéraux de chaîne décodés, **rendues** à la fin (D3). Les positions
  ligne/colonne sont **précalculées** par jeton (colonne en caractères).
- [x] `selfhost/lexer.ag` garde un mode « flux » qui rend la même table
  puis l'imprime : `check-lexer.sh` doit rester vert **sans changement**.
- [x] Mots-clés : table `DictionaryStr<purnanka>` construite une fois dans
  `lex` — remplace la chaîne de 165 `yadi` de `lx_keyword`. Hypothèse à
  mesurer : une bonne part des 15× de lenteur du lexer vient de là.

**Critère d'acceptation.** `AGNIC=… selfhost/check-lexer.sh` : 491
fichiers, équivalence OK. Le lexer en table n'est pas plus lent que le
lexer à flux sur le corpus agrégé (1,8 Mo ; référence 0,21 s).

## Étape 3 — Types et motifs

- [x] `types.ag` : `parse_type`, `parse_type_suffixes`,
  `parse_primary_type` (`src/parser.rs:1917-2290`), les 23 variantes,
  les suffixes répétés (`i32[2][3]`), `const`, `vidhi[…] -> R`,
  `pratijna<T>`, les arguments génériques.
- [x] `patterns.ag` : `parse_pattern`, `parse_pattern_atom`,
  `parse_pattern_fields`, `parse_pattern_range_tail` ; les 7 variantes ;
  alternatives `A | B` sans liaison.
- [x] La borne `MAX_NESTING_DEPTH = 1024` et le **message** exact
  (« imbrication trop profonde (plus de 1024 niveaux…) »), comptée comme
  `nested` (`:445`) — à un près.

**Critère d'acceptation.** Équivalence des spans et des types sur tout
fichier du corpus sans import dont un type ou un motif apparaît, plus
quatre programmes d'essai écrits pour les cas limites (`>>` imbriqué,
`T&<u32 in pool>`, `const T?`, 1024 et 1025 niveaux).

## Étape 4 — Expressions

- [x] `parse_expr`, `parse_expr_inner`, `parse_binary_expr` /
  `parse_binary_chain` (20 opérateurs, non-associativité des
  comparaisons), `parse_unary`, `parse_unary_casts`, `parse_primary`,
  `parse_primary_postfixes`, `parse_base_primary`.
- [x] Retour en arrière : `try_parse_lambda`,
  `try_parse_method_generic_args`, `try_parse_generic_args`,
  `looks_like_struct_init` — sauvegarder `pos` **et** le compteur de
  nœuds ; annuler = restaurer les deux.
- [x] Formes : `परीक्ष` en expression, `यदि` en expression, bloc en
  expression, `StructInit`, `EnumVariant`, intervalles, tranche,
  `vidhi`, `इदम्`, `प्रतीक्षस्व`, réception de canal.

**Critère d'acceptation.** Équivalence structure + spans sur le corpus
sans import. Les programmes d'essai couvrent chaque variante de
`ExprKind` et chaque retour en arrière.

## Étape 5 — Instructions et blocs

- [x] `stmts.ag` : les 23 formes de `StatementKind` — `yadi`,
  `yavat`, `prati`, `pariksha` et ses bras, `kshetram`, `defer`, `guard`,
  `asamakalika`, `preshaya`, `const yadi`, `const prati`, déclarations,
  affectations (y compris composées, cibles champ/élément/référence),
  `return`, `return … from`, `assert`, `tyaj`, `punah`.
- [x] `parse_statement` distingue l'expression-seule de l'affectation
  (`parse_expr_or_assign`) et l'erreur « ni l'un ni l'autre ».
- [x] Listes de longueur inconnue (bras, corps de bloc) : enfants
  ajoutés à une table `kids` par indice, puis `(début, longueur)` rangé
  dans le nœud.

**Critère d'acceptation.** Équivalence structure + spans sur le corpus
sans import ; chaque forme a un programme d'essai avec et sans erreur.

## Étape 6 — Déclarations et programme

- [x] `decls.ag` : `rupam`, `jati`, `dharma`, `sadhayati` (avec et sans
  trait, générique), `karyam` (paramètres polymorphes, retours multiples),
  `extern` (isolé, en bloc `extern "m"`), `global`, `nityam`, `prakara`,
  en-tête `namespace`, préfixes `gupta`/`prakata`.
- [x] L'**énoncé d'import** est reconnu, mais son traitement est reporté
  à l'étape 8 : en attendant il rend la même erreur dédiée que le Rust
  (et le script l'écarte).
- [x] Pilote : estimation de capacité, reprise au double, sortie.

**Critère d'acceptation.** Équivalence structure + spans sur **les 154
programmes de `tests/programs/run/` sans import**, plus tous les fichiers
sans import de `examples/`, `std/` et `lsp/`.

## Étape 7 — Équivalence et performance

- [x] Erreurs : les 185 programmes de `tests/programs/fail/` rendent la
  même sortie que le Rust — une ligne `erreur l:c: message` pour ceux que
  le **parseur** refuse (c'est là que la table d'affichage des jetons se
  prouve), l'AST pour les autres, que le typeur Rust rejette plus tard.
- [x] Aucune régression du parseur Rust : `cargo test` vert, et
  `agnic check` rend les mêmes verdicts sur les 200 programmes de
  `tests/programs/run/` (le seul changement Rust est le mode fichier
  seul de l'étape 0, inactif hors `agnic parse`).
- [x] Performance, mesurée au temps plancher sur 5 lancements en `-O 2` :
  le plus gros fichier du corpus sous **1 s**, le corpus entier (491
  fichiers) sous **60 s**. Si le budget est dépassé, profiler avant de
  continuer : le typeur sera plus gourmand.
- [x] Modes d'optimisation : compiler `selfhost/parser/parser.ag` en
  `-O 0` et en `-O 2` et comparer les sorties (un écart dénoncerait un UB ou un ordre
  d'évaluation).

**Critère d'acceptation.** `selfhost/check-parser.sh` : zéro divergence,
budget de temps tenu, sorties identiques en `-O 0` et `-O 2`.

## Étape 8 — Imports et résolution de noms

- [x] Imports : lire le fichier importé (`os_read_bytes`), résoudre le
  chemin comme `parse_import_inner` (`src/parser.rs:994`) — relatif au
  fichier courant, `std/` via `AGNI_STD_DIR` sinon le `std/` des sources,
  absolu —, dédoublonner par chemin canonique, détecter les cycles,
  inliner les déclarations dans l'ordre du Rust. Les spans portent alors
  un **identifiant de fichier** : le mode `--spans` l'affiche.
- [x] `selfhost/parser/resolve.ag` : port de `src/resolve.rs` (1 149
  lignes, `resolve_program` à `:76`) — alias, qualification par l'espace
  de noms, `::nom`. Transformateur pur : arène vers arène, aucune I/O.
- [x] Le script balaie alors le corpus **entier** (les 200 programmes
  `run/`), AST résolu contre AST résolu.

**Critère d'acceptation.** Équivalence sur les 491 fichiers, y compris
ceux qui importent `std/`. Un programme en espace de noms avec `::nom`
rend l'AST résolu attendu.

## Étape 9 — CI, documentation, clôture

- [x] `.github/workflows/ci.yml` : job `check-parser.sh` à côté de
  `check-lexer.sh` (`:67`).
- [x] Règle de double maintenance : toute **rupture de syntaxe** modifie
  les deux parseurs dans le même commit ; le job CI est le garde-fou.
- [x] `TODO.md` ligne 457 cochée en place (D9) ; ce plan : cases cochées
  et Bilan rempli.

**Critère d'acceptation.** CI verte avec le nouveau job ;
`wc -l TODO.md` inchangé ; Bilan rempli.

## Risques et points à vérifier

- **Performance des comparaisons de chaînes.** Le parseur compare des
  identifiants en permanence (`from`, `else`, champs de structure…).
  `vakya_tulana` sur des tranches de la source, sans allocation, doit
  rester O(longueur) ; à profilier à l'étape 4 si le budget de l'étape 7
  est en vue d'être dépassé.
- **Table d'affichage des jetons.** Plus de 100 entrées, dont certaines à
  deux ou trois orthographes (`'कार्यम् / karyam'`). Une entrée fausse
  ne se voit que sur un message d'erreur précis : d'où la comparaison
  **exacte** des messages à l'étape 7.
- **Positions.** Colonne en caractères (pas en octets), lignes à partir
  de 1, offsets de span en octets avec recul sur la frontière de
  caractère (`src/diag.rs:75-83`). Vérifier sur un fichier en devanāgarī
  dès l'étape 1.
- **`pending_tok` et le découpage `>>`.** Le parseur Rust garde un jeton
  en attente pour `>>` → `>` `>` ; l'état agni doit le reproduire à
  l'identique, sinon les types génériques imbriqués divergent.
- **Capacité.** L'estimation « jetons × 4 » est une hypothèse : mesurer
  le ratio réel (nœuds / jetons) sur le corpus à l'étape 1 et ajuster ;
  la reprise au double reste le filet.
- **Syntaxe non figée.** Tant que le langage évolue, chaque rupture de
  syntaxe coûte deux mises à jour. Le portage doit suivre
  `reference.html`, pas l'inverse.
- **Ce que ce plan ne prouve pas.** L'équivalence de l'AST non résolu ne
  dit rien du typeur ; elle ne garantit pas que les diagnostics
  *ultérieurs* (typage, échappement) tomberont identiques en Agni — leurs
  messages dépendent des mêmes spans, d'où le mode `--spans`.

## Alternatives écartées

- **Le `{:?}` de Rust comme format canonique** : échappements, `Box`,
  flottants — trop de détails à répliquer pour rien.
- **Arène par champs poussés** : quadratique, déborde (mesuré).
- **`Result` à chaque appel** : sans `?` ni capture, illisible.
- **Un unique méga-fonction** (les tables en variables locales, pushes
  O(1)) : la récursion est le principe même de la descente ; et 98
  fonctions en une, ingérable.
- **Faire évoluer le langage d'abord** (pousser à travers une référence) :
  séduisant, mais l'objectif est de prouver qu'Agni suffit — et un
  manquement constaté sera plus crédible une fois le parseur écrit.

## Critères de clôture

- [x] `selfhost/check-parser.sh` : équivalence AST (structure + spans) et
  erreurs sur le corpus entier, zéro divergence.
- [x] Budget de temps tenu : plus gros fichier < 1 s, corpus < 60 s.
- [x] Sorties identiques en `-O 0` et `-O 2`.
- [x] Job CI vert ; `selfhost/check-lexer.sh` toujours vert.
- [x] `TODO.md` à 468 lignes, ligne 457 cochée.
- [x] Le Bilan est rempli.

## Bilan

> **Bilan rempli à la clôture (plan ouvert sur la base `3cdd5f0`).**
>
> - **Livré** : `src/ast_dump.rs` et `agnic parse [--spans] [--resolve]`
>   (mono-fichier non résolu, puis programme complet résolu avec imports) ;
>   lexer en table (`lx_lex_table`, le mode flux historique reste le filet
>   de `check-lexer.sh`) ; parseur Agni complet en arène de scalaires
>   (`selfhost/parser/parser.ag`, un seul fichier autonome) : grammaire
>   entière, imports suivis (`std/`, versionnés, déduplication, cycles),
>   résolution de noms portée de `src/resolve.rs`. `selfhost/check-parser.sh`
>   compare les deux parseurs sur les 491 fichiers du corpus en mode
>   résolu (structure, spans `@fichier:début.fin` multi-fichiers, premier
>   diagnostic) ; job CI ajouté à côté du lexer.
> - **Mesures** : mono-fichier 425/425 fichiers comparables identiques,
>   corpus en 3,5 s (parseur seul) ; résolu 491/491, corpus en 22 s en
>   structure (parseur seul), script complet 48 s ; plus gros importateur
>   (`examples/mula_test*.ag`) 0,82 s (plancher sur 5 lancements) ;
>   sorties `-O0`/`-O2` identiques en mono-fichier comme en résolu.
> - **Manquements du langage constatés** (candidats pour la feuille de
>   route) : restauration des piles propres de boucle — une allocation
>   rangée dans une pile propre locale pendant une boucle est réclamée au
>   tour suivant (reproduit en isolé sur l'ancienne base, contourné par
>   des offsets dans la source et des tables d'arène) ; l'analyse
>   d'échappement impose aussi des contournements d'écriture (valeurs
>   rendues par des auxiliaires à composer en ligne, chemins d'import
>   désignés par jetons plutôt que par des chaînes locales).
> - **Limites du portage** : la déduplication d'imports canonise
>   lexicalement (pas de résolution de liens symboliques comme
>   `fs::canonicalize`) ; le repli `std/` figé au build côté Rust n'est
>   pas reproduit (`AGNI_STD_DIR` et les emplacements relatifs à
>   l'exécutable sont couverts) ; les erreurs lexicales reproduites sont
>   celles du corpus (`_` mal placé, flottant hors limites).
> - **Inattendus** : les identifiants de fichiers du dump Rust croissent
>   à l'encontre des imports (internement global, numéros troués) — le
>   préfixe `@fichier:` ne s'affiche donc que hors fichier principal ; le
>   dernier écart de corpus a été une fuite du drapeau « valeur » des
>   blocs en expression depuis les blocs imbriqués.
> - **Reste** : typeur, monomorphisation, génération de code.
