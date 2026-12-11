# 🧭 Plan d'implémentation — fin de P1

Plan d'exécution de ce qui reste ouvert au niveau **P1** de [`TODO.md`](../TODO.md) : les tâches 4 et 5 de « P1 — socle du langage » et les cases P1 de la Phase 9. Il prend la suite de [`PLAN_P1.md`](PLAN_P1.md) (étapes 1 à 13, faites) et reprend ses règles : chaque étape se termine par `cargo test` vert, avec tests, exemples et documentation dans le même commit ; `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` sont propres.

> **À valider avant de commencer.** Ce plan change le langage en quatre endroits (décisions C1 à C4 ci-dessous). Les étapes sont écrites pour les valeurs recommandées. Le mainteneur les confirme, ou en modifie une : la colonne « Alternative et conséquence » dit alors ce qu'il faut changer dans les étapes.
>
> **Mode d'emploi.** Lire en entier, puis suivre les étapes dans l'ordre. Une étape ne démarre pas si la précédente n'est pas commitée et verte. Cocher chaque sous-étape réalisée et remplir le « Bilan » en fin d'étape. Les numéros de ligne sont repérés sur le commit `a4b5409` : ils bougeront, les noms de fonctions non.

## Vue d'ensemble

| # | Étape | Taille | Dépend de | Livrables |
| :--- | :--- | :--- | :--- | :--- |
| I | `योजय` sans recopie, adresses stables | M | — | règle du typeur, replis du runtime supprimés |
| II | Payloads de `जाति` en ligne, à leur taille réelle | L | — | `%enum.E = type { i64, P }`, layout, promotion |
| III | Captures de tâche à taille réelle | S | II | environnement typé, fin de `emit_to_slot` |
| IV | Clôture : benchmarks, fuzz, documentation, TODO | S | I à III | bilan chiffré, docs à jour |
| V | Dépôt et documentation (Phase 9, cases P1) | M | — (voir les dépendances P0) | `CONTRIBUTING.md`, FAQ, guide de saisie, Pages, plans rangés |

Tailles, seul et en ordre de grandeur : S une demi-journée, M un à deux jours, L trois à cinq jours.

Ordre : **I → II → III → IV**. L'étape V est indépendante du compilateur : une autre session peut la mener en parallèle.

## Décisions à prendre avant de commencer

| Décision | Recommandation | Alternative et conséquence |
| :--- | :--- | :--- |
| C1. `जाति` récursive par valeur | **Refuser**, comme les `रूपम्` récursives. Un payload devient inline, donc `jati L { Nil, Cons(L) }` et `rupam Noeud { suivant: Option<Noeud> }` n'ont plus de taille finie. Message : ranger les nœuds dans une `श्रेणी` et les désigner par index (style arène, déjà retenu pour l'auto-hébergement). Aucun programme du dépôt n'utilise ces formes. | **Conserver l'indirection** pour les seuls payloads qui créent un cycle : suivre la « variante R2 » de l'étape II et passer la sous-étape II.3. Rien ne casse, mais deux représentations coexistent, et `copy_to_data_stack` et le clonage de blob restent : la tâche « supprimer les pointeurs cachés » ne peut pas être cochée. |
| C2. Largeur du tag d'une `जाति` | **Garder `i64`**. Aucun changement d'ABI pour le tag ; `Option<i64>` reste à 16 octets ; alignement naturel (décision N9 de `PLAN_P1.md`). | Un tag compact (`i8`…`i32`) : `Option<u8>` passerait de 16 à 2 octets, au prix de règles de bourrage et d'un accès au tag moins direct. Non décrit dans ce plan. À traiter à part, avec « enums en mode variable » (P3). |
| C3. Formes de `योजय` refusées | **Refuser à la compilation** les cibles qui ne peuvent pas grandir en place : un paramètre, une référence, un élément de tableau ou de tranche, une valeur temporaire. | Laisser en l'état : la recopie silencieuse continue, et une référence prise avant lit une valeur périmée (reproducteurs ci-dessous). C'est la limite « vue figée » de l'annexe C de la référence. L'étape I se réduit alors à la garde de C4 (sous-étape I.3) et la ligne « Invariant strict » du `TODO.md` reste ouverte. |
| C4. `योजय` sur un champ de `रूपम्` (pile commune) | **Conserver** la croissance en place quand le champ est au sommet de la pile commune, la recopie sinon, et **interdire** à la compilation un `योजय` sur un champ dont un élément est visé par une référence ou une tranche dans la même fonction (garde conservatrice, insensible à l'ordre des instructions). | Ne rien changer : la lecture périmée reste possible sur les champs (reproducteur 3). À inscrire alors au TODO en P2. Sans la garde, passer la sous-étape I.3. Autre option, une panique à l'exécution à la place de la recopie : elle est sûre mais casse des écritures naturelles (`b.s = b.s + "!" ; b.arr.yojaya(2)`). |

## État de départ

Relevé sur le commit `a4b5409`.

- `cargo test` : **276 tests verts** (253 unitaires, 10 CLI, 8 e2e, 5 API), plus 156 programmes dans `tests/programs/` (69 `run`, 72 `fail`, 9 `panic`, 6 `debug_panic`). `cargo clippy --all-targets -- -D warnings` et `cargo fmt --check` propres.
- **`योजय` et recopie.** Une variable `श्रेणी` locale possède sa pile propre et grandit en O(1). Tout le reste vit sur la pile commune : `agni_array_push` étend en place si le tableau est au sommet, **recopie** sinon (`runtime/runtime.c`). `agni_array_push_id` recopie aussi quand le tableau a quitté sa pile propre. Sur toute la suite et les exemples, trois programmes recopient : `tests/programs/run/growable_ref_push.ag`, `examples/shreni.ag` et `examples/shreni_latin.ag`.
- **Conséquence sur les références.** Après une recopie, une référence prise avant lit une valeur périmée. Trois reproducteurs, tous acceptés aujourd'hui ; chacun affiche `1` alors que l'élément vaut `99` :

```text
// 1. au travers d'un paramètre référence : le tableau quitte sa pile propre
karyam ajoute(a: shreni[purnanka]&) { a.yojaya(7) ; }
karyam mukhyam() -> purnanka {
    parivartya s: shreni[purnanka] = [1, 2, 3] ;
    parivartya r = &s[0] ;
    ajoute(&s) ;
    s[0] = 99 ;
    mudraya("%ld\n", r) ;
    pratigaccha 0 ;
}

// 2. sur un élément imbriqué
karyam mukhyam() -> purnanka {
    mana m: shreni[shreni[purnanka]] = [[1, 2], [3]] ;
    parivartya r = &m[0][0] ;
    m[1].yojaya(8) ;
    m[0].yojaya(9) ;
    m[0][0] = 99 ;
    mudraya("%ld\n", r) ;
    pratigaccha 0 ;
}

// 3. sur un champ de रूपम् (une allocation passe entre la référence et le push)
rupam Boite { items: shreni[purnanka] }
karyam mukhyam() -> purnanka {
    mana b = Boite { items: [1, 2, 3] } ;
    parivartya r = &b.items[0] ;
    mana x: vakyam = "a" + "b" ;
    b.items.yojaya(4) ;
    b.items[0] = 99 ;
    mudraya("%ld\n", r) ;
    pratigaccha 0 ;
}
```

- **Inventaire des `योजय` du dépôt.** Dans le code Agni (`std/`, `examples/`, `lsp/`, `benches/`, `tests/`) : 34 sur une variable locale, 1 sur un paramètre (`growable_ref_push.ag`), 2 sur un élément (`shreni.ag` et sa version latine, ligne 39), aucun sur un champ. Dans les tests Rust du typeur : `b.arr`, `lb.arr` (champs) et `m[0]` (élément).
- **Payloads de `जाति`.** Toute `जाति` est `%enum.E = type { i64, i64 }` : un tag et un créneau. Un payload scalaire y est élargi ; un payload agrégat (`रूपम्`, `जाति`, `T[k]`, `T[:]`) est une **copie sur la Data Stack** dont le créneau garde le pointeur. `matra(E)` vaut 16 pour toute `जाति`. Ranger 1 000 `जाति` à payload `रूपम्` de 16 octets dans une `श्रेणी` occupe 16 000 octets de pile commune (mesuré par `smriti_upayogah()`). Une `जाति` récursive est acceptée et fonctionne (`jati Opt { Some(Noeud), None }` avec `rupam Noeud { suivant: Opt }`) : le créneau sert d'indirection, et le dit explicitement (`check_recursive_structs`, `src/typechecker.rs`).
- **Captures de tâche.** L'environnement d'une `असमकालिक` est une suite de créneaux `i64` sur le tas (`agni_env_alloc`). Une `रूपम्` / `जाति` capturée est copiée sur la Data Stack du parent, et le créneau garde le pointeur de cette copie (`generate_async`, `src/codegen.rs`).
- **Fonctions restantes des créneaux** : `emit_to_slot`, `emit_from_slot`, `copy_to_data_stack` (`src/codegen.rs`), appelées depuis la construction d'une `जाति`, la liaison d'un payload au filtrage et les captures de tâche.

---

## Étape I — `योजय` sans recopie, adresses stables

**Objectif.** Un `योजय` ne déplace plus jamais un tableau qu'une référence peut viser, et ne recopie plus jamais sur une variable locale. La règle tient en une ligne : *`योजय` étend une variable `श्रेणी` locale, ou un champ `श्रेणी` d'une `रूपम्` ; tout le reste est refusé à la compilation.*

**Conception.**

1. **Typeur** (`check_method_call`, `src/typechecker.rs`, branche `is_push_method`). Après la vérification de l'argument, classer l'objet de l'appel :

   | Objet `object.kind()` | Décision |
   | :--- | :--- |
   | `Variable(v)` avec `env.vars[v].growable` | permis (chemin actuel, inchangé) |
   | `FieldAccess { .. }` (`b.items`, `idam.items`, `x.a.liste`) | permis (chemin actuel), soumis à la garde du point 3 |
   | `Variable(v)` non croissante : paramètre `श्रेणी`, variable de type `T&`, variable de boucle | **refusé** |
   | `IndexAccess { .. }` : élément d'un tableau ou d'une tranche | **refusé** |
   | autre (résultat d'appel, littéral, parenthèses) | **refusé** |

   Les trois bras `ExprKind::Variable`, `FieldAccess`, `IndexAccess` du `match` actuel se réduisent donc à deux, et les refus arrivent avant le calcul de provenance. La règle vaut en position d'instruction (`a.yojaya(x) ;`) et d'expression (`a.yojaya(x)`), pour les trois noms `yojaya` / `योजय` / `push`.

2. **Codegen et runtime.**
   - `generate_shreni_push` (`src/codegen.rs`) : le chemin « sans pile propre » reste émis pour les champs seulement. `generate_push_statement` : supprimer les bras `Variable` de type référence et `IndexAccess`, devenus inaccessibles.
   - `agni_array_push_id` (`runtime/runtime.c`) : ses deux chemins de recopie (tableau hors de sa pile propre ; tableau qui n'y est plus au sommet) deviennent des `agni_panic` d'invariant interne, avec le message « erreur interne du compilateur ». Ils sont inaccessibles une fois la règle du typeur en place.
   - `agni_array_push` : le repli par recopie **reste** (champs de `रूपम्`, pile commune). Réécrire son commentaire et celui de `agni_array_push_id`, qui annoncent encore l'étape 8.3.

3. **Garde « référence vivante » (décision C4).** Dans une même fonction ou méthode, deux ensembles sont calculés par un parcours syntaxique du corps, insensible à l'ordre :
   - *poussées* : les chemins de champ `श्रेणी` cibles d'un `योजय` ;
   - *vues* : les chemins de champ `श्रेणी` dont un élément est visé par `&…[…]` ou découpé en tranche (`…[a..b]`, `…[..]`).

   Un chemin est la suite des segments depuis la racine (`Champ(nom)` ou `Indice`), par exemple `b.items` → `[Champ("items")]`, `tab[i].liste` → `[Indice, Champ("liste")]`. Deux chemins correspondent s'ils ont même longueur et mêmes segments (`Indice` correspond à `Indice`). Seuls les chemins passant par un champ sont retenus : une variable locale croissante est stable par construction. Un `योजय` dont le chemin appartient aux vues est refusé. Calculer les ensembles au début du traitement de chaque corps (`check_bodies_fixpoint`) et les rendre disponibles dans `FnCtx`. Les corps de tâches imbriqués comptent dans la fonction hôte.

   Messages, dans le style du fichier :

   ```text
   Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est un paramètre (ou une variable non croissante) : le tableau serait recopié et les références à ses éléments deviendraient fausses. Copiez-le dans une variable locale et étendez celle-ci
   Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; '{}' est une référence : le tableau quitterait sa pile propre. Étendez la variable visée depuis la fonction où elle est déclarée
   Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; un élément de tableau ou de tranche serait recopié. Construisez le tableau complet dans une variable locale avant de le ranger
   Erreur de typage : `योजय` (push) étend seulement une variable श्रेणी locale ou un champ de रूपम् ; une valeur temporaire ne peut pas être étendue. Affectez-la d'abord à une variable
   Incohérence d'échappement : `योजय` (push) étend le champ '{}', dont un élément est visé par une référence ou une tranche dans cette fonction ; ce champ vit sur la pile commune et son extension peut recopier le tableau. Copiez l'élément avant d'étendre, ou passez la श्रेणी dans une variable locale
   ```

**Étapes**

1. [x] Typeur : les quatre refus et leurs messages. Tests unitaires : un `err` par forme, un `ok` pour `idam.items.yojaya(n)` dans une méthode et pour `b.items.yojaya(n)` sur une `रूपम्` locale.
2. [x] Codegen : bras morts supprimés. Runtime : `agni_array_push_id` sans recopie, commentaires réécrits.
3. [x] Garde « référence vivante » : extraction des chemins et correspondance en fonctions pures testées, puis branchement dans le typeur. Tests : refus du reproducteur 3 ; acceptation de `idam.items` quand aucune vue n'existe ; refus quand une vue et une poussée portent sur le même chemin dans deux blocs frères.
4. [x] Migration du dépôt :
   - `tests/programs/run/growable_ref_push.ag` disparaît ; `tests/programs/fail/push_through_ref.ag` (l'appel `ajoute(&s) ;` du reproducteur 1, sans la variable `r`) le remplace avec son `.err`.
   - `examples/shreni.ag` et `examples/shreni_latin.ag`, section 5 : étendre `antah_shreni` **avant** de la ranger dans `bahya_shreni`, et corriger le commentaire. La ligne de sortie ne change pas.
   - Le test du typeur qui pousse sur `m[0]` devient un `err`.
5. [x] Fixtures `fail` : `push_param`, `push_element`, `push_slice_element`, `push_temporary`, `push_with_live_ref`. Fixture `run` : `push_fields` (champ d'une `रूपम्` locale et `idam.items`, sorties vérifiées).
6. [x] Documentation : `docs/reference.html`, section « Push dynamique (योजय) » (cibles permises), paragraphe des piles propres et annexe C.

**Pièges**

- L'objet d'un push au travers d'une référence est déjà déréférencé de façon transparente : `obj_ty` est `Shreni`, mais `object.kind()` est `Variable(r)`. C'est le refus « référence », pas le cas d'une variable.
- `idam.champ.yojaya(n)` doit rester permis : c'est le mode d'ajout naturel d'une méthode.
- Une variable de boucle `प्रति` n'est pas `growable`. Le refus doit le dire.
- Les captures de tâche sont déjà en lecture seule. Ne pas régresser.
- Ne pas toucher à `growable_copy_to_own` ni à `agni_array_reset_to_stack` : ils maintiennent l'invariant « le tableau d'une variable croissante est au sommet de sa pile propre ».
- Pour contrôler qu'aucun programme de la suite ne recopie plus : ajouter temporairement un `fprintf(stderr, …)` dans le repli de `agni_array_push` et dans les deux chemins de `agni_array_push_id`, lancer `cargo test --test e2e`, puis retirer la trace avant de commiter.
- Si une panique d'invariant interne se déclenche, un chemin a échappé à l'analyse : le comprendre et le traiter. Ne pas rétablir une recopie en silence.

**Critères d'acceptation**

- Aucune fixture ni aucun exemple ne passe par un chemin de recopie de `agni_array_push` (contrôle ci-dessus).
- `agni_array_push_id` ne contient plus aucun `memcpy`.
- Les trois reproducteurs sont refusés à la compilation ; `run/ref_element_stable` passe toujours.
- `cargo test` vert ; les lignes de contrôle de `array_push`, `array_push_two` et `struct_array` inchangées, temps planchers à ±5 %.

---

## Étape II — Payloads de `जाति` en ligne

**Objectif.** Fin du créneau de 8 octets : `%enum.E = type { i64, P }`, où `P` est le type LLVM du plus grand payload. Plus de copie sur la Data Stack à la construction d'une `जाति` ; sa promotion au retour devient celle des `रूपम्`.

**Conception.**

1. **Layout** (`src/ty.rs`, seule source de vérité, partagée par le typeur, le codegen et `const_eval`).
   - Tag : `i64` en tête (décision C2).
   - Zone : le type LLVM du payload de plus grande taille ; premier en cas d'égalité ; pas de zone si aucun payload n'a de taille positive (`{ i64 }`).
   - Taille : `arrondi_sup(8 + taille_zone, 8)` ; alignement 8. L'alignement d'un payload ne dépasse jamais 8 et la zone commence à l'offset 8 : tout payload y est aligné.
   - Un payload de taille nulle n'écrit rien.
2. **API de layout.** `CustomResolver` ne sait dire que « champs d'une `रूपम्` » ou « rien ». La remplacer :

   ```rust
   pub enum CustomDef<'a> {
       Struct(&'a [(String, Type)]),
       /// Type du payload de chaque variante, dans l'ordre ; `None` sans payload.
       Enum(Vec<Option<Type>>),
   }
   pub type CustomResolver<'a> = dyn Fn(&str) -> Option<CustomDef<'a>> + 'a;
   ```

   La signature de `layout_size_and_align`, `check_inline_size`, `layout_struct` et `layout_field_offset` ne change pas ; seuls les corps des fermetures changent : `register_consts` et la fermeture de `check_inline_size` dans `validate_type` (`src/typechecker.rs`), `layout_size_and_align` et `layout_field_offset` du codegen, `ConstTypes` et les fermetures de test de `src/const_eval.rs`, les tests de `src/ty.rs`. Ajouter `enum_payload_zone(payloads, custom) -> Result<EnumZone, String>` (type, taille, alignement de la zone) et faire calculer la taille d'une `जाति` par `layout_size_and_align` et par `check_inline_size`, qui la compte aujourd'hui pour 16.
3. **Récursivité** (décision C1). `check_recursive_structs` devient `check_recursive_types` : même parcours à trois couleurs, sur les `रूपम्` **et** les `जाति`. Arêtes : champs de `रूपम्`, payloads de `जाति`, éléments de `T[k]` et de n-uplets. Un cycle passant par une `जाति` est refusé avec le chemin. Corriger le message des `रूपम्` (« utilisez une श्रेणी ou une जाति ») et le commentaire de la fonction, qui présente la `जाति` comme une indirection. Les fonctions de `src/ty.rs` restent défensives : un cycle y devient une `Err`, pas une boucle.
4. **Codegen** (`src/codegen.rs`).
   - *Types nommés* : `{ i64, P }` ou `{ i64 }`. `llc` accepte qu'une `जाति` en cite une autre définie plus tard (vérifié) : garder l'ordre d'émission et couvrir le cas par un test.
   - *Construction* (`ExprKind::EnumVariant`) : tag dans le champ 0 ; `zone = getelementptr inbounds %enum.E, …, i32 0, i32 1`, puis `bitcast` en pointeur du type du payload. Toujours passer par ce `bitcast` : la zone a le type du plus grand payload, pas celui de la variante. Le `llc` du toolchain (LLVM 22, pointeurs opaques) accepterait de s'en passer, l'IR n'en serait pas cohérent. Agrégats (`रूपम्`, `जाति`, `T[k]`, `T[:]` : la valeur est un pointeur) → `emit_copy` ; scalaires → `store` aligné. La zone n'a pas à être initialisée pour une variante sans payload.
   - *Liaison d'un payload au filtrage* : `zone` de la valeur filtrée, `bitcast`, puis copie vers l'alloca de la liaison comme aujourd'hui. La liaison reste une copie.
   - *Promotion au retour* (`emit_promote_enum_body`) : `switch` sur le tag, puis pour chaque variante à payload un appel au helper du payload sur sa zone (`getelementptr … 0, 1`, `bitcast`), comme `emit_promote_member` le fait pour un champ ; rien si le payload ne tient pas de Data Stack. Le clonage de blob et la correction du pointeur de créneau disparaissent. `agni_promote_clone_blob` n'a plus d'appelant : le retirer de `RUNTIME_DECLS` et de `runtime/runtime.c`.
   - *`ty_holds_ds_rec`*, branche `जाति` : un payload impose la promotion s'il tient lui-même de la Data Stack. Le « toujours vrai » pour les agrégats n'a plus de raison d'être, puisque le créneau-pointeur disparaît. Même simplification pour la sélection des bras.
5. **`sizeof` et `offsetof`** suivent `src/ty.rs` : rien d'autre à faire.

**Variante R2 (si C1 choisit de conserver l'indirection).** Un payload est *indirect* s'il contient la `जाति` par valeur (fonction `contient_par_valeur(type, जाति, custom)` dans `src/ty.rs`, qui supporte les cycles). La zone devient `[N x i8]`, `N = arrondi_sup(max(8 si une variante est indirecte, plus grand payload en ligne), 8)`. Construction, liaison et promotion gardent le chemin actuel (copie Data Stack, pointeur, clonage de blob) pour une variante indirecte et prennent le chemin en ligne sinon. `check_recursive_structs` reste inchangé. `copy_to_data_stack` et `agni_promote_clone_blob` restent.

**Étapes**

1. [x] Avant toute modification : ajouter `benches/programs/enum_payload.ag` et son `.expected` (construire et filtrer un grand nombre de `जाति` à payload `रूपम्`), mesurer avec le compilateur actuel (`cargo build --release && benches/run.sh`).
2. [x] `src/ty.rs` : nouvelle API de layout, `enum_payload_zone`, taille des `जाति` ; mise à jour des fermetures des quatre fichiers.
3. [x] Typeur : `check_recursive_types` et ses messages.
4. [x] Codegen : types nommés, construction, liaison.
5. [x] Codegen : promotion simplifiée ; suppression de `agni_promote_clone_blob` ; `ty_holds_ds_rec`.
6. [x] Tests et fixtures (voir ci-dessous), puis `docs/reference.html` : section 9 (disposition d'une `जाति`), annexe C, et le paragraphe de l'étape 7 de `PLAN_P1.md` qui renvoie sur les payloads.

**Pièges**

- Ne pas changer la sémantique « lier un payload le copie ».
- `zeroinitializer` reste valide quelle que soit la taille.
- Une `जाति` sans payload n'a pas de zone : n'émettre aucun `getelementptr … i32 0, i32 1` sur elle.
- Tous les types de payload ont un `llvm_type` : pointeur (`श्रेणी`, `T&`, `नाडी`, `प्रतिज्ञा`) ou agrégat. `शून्यम्` et les n-uplets restent refusés en position de payload.
- `check_inline_size` doit compter les payloads : une variante portant un `T[k]` de 100 Mo doit être refusée.
- Les `जाति` génériques spécialisées (`Option<i64>`) sont des `EnumDef` concrets : rien de spécial.
- Une `जाति` à payload `T[:]` construite dans un `क्षेत्र` n'a plus besoin d'être promue (la tranche ne vit pas sur la Data Stack). `kshetram_promote_slice_payload` doit continuer à passer.
- Les canaux transportent des `i64` et le LSP ne dépend pas du layout : rien à y toucher.

**Tests à réécrire** (ils figent l'ancien format) : `test_struct_in_array_inline_enum_payload_in_slot`, `test_enum_returned_by_value`, `test_multiple_returns_of_struct_and_enum`, `test_enum_slice_payload_is_promoted` (`src/codegen.rs`) ; tests de layout de `src/ty.rs`.

**Tests et fixtures à ajouter**

- IR : `%enum.<Pt> = type { i64, %struct.<Pt2> }` ; aucune instruction `inttoptr` / `ptrtoint` pour un payload ; aucun `agni_stack_alloc` dans une fonction qui ne construit que des `जाति` à payload `रूपम्` ; une `जाति` imbriquée dans une `जाति`.
- Layout : `matra(Rien)` = 8, `matra(Un)` = 16, `matra(Pt)` = 24 pour `jati Pt { P(Pt2) }` avec `rupam Pt2 { x: purnanka, y: purnanka }`.
- Typeur : `jati L { Nil, Cons(L) }`, `rupam Noeud { suivant: Opt }` avec `jati Opt { Some(Noeud), None }`, et le même à travers `Option<Noeud>` : refusés.
- `run/enum_payload_inline` : tailles, valeurs lues après filtrage, et `smriti_upayogah()` avant puis après 1 000 `Pt::P(…)` rangés dans une `श्रेणी`. `fail/enum_recursive`, `fail/enum_recursive_via_struct`.

**Critères d'acceptation**

- Ranger 1 000 `जाति` à payload `रूपम्` de 16 octets n'alloue **rien** sur la pile commune (16 000 octets avant).
- Les sorties de `enum_payload_struct`, `enum_param_by_value`, `enum_return_by_value`, `expr_match_value`, `std_option_result`, `kshetram_promote_composite`, `generics_basic` et des exemples `sarva_jatayah`, `jati_pariksha`, `prayogah` sont inchangées. `sizeof_offsetof` affiche toujours `sizeof e = 16`.
- `cargo test` vert. Lignes de contrôle des benchmarks inchangées ; écart des temps noté dans le bilan.

---

## Étape III — Captures de tâche à taille réelle

**Objectif.** L'environnement d'une `असमकालिक` devient un agrégat typé `{ T1, T2, … }`. Une `रूपम्` / `जाति` capturée n'est plus copiée sur la Data Stack. `emit_to_slot`, `emit_from_slot` et `copy_to_data_stack` sont supprimés.

**Conception** (`generate_async`, `src/codegen.rs`).

- *Parent* : taille de l'environnement par le procédé de `copy_to_data_stack` (`getelementptr T, T* null, i32 1` puis `ptrtoint` ; `layout_size_and_align` refuse un n-uplet), `agni_env_alloc(max(taille, 8))`, puis `bitcast` de `i8*` vers un pointeur de la structure littérale `{ … }`. Pour chaque capture `i` : champ `getelementptr inbounds { … }, i32 0, i32 i` ; agrégat → `emit_copy` ; scalaire → `store`. `agni_env_alloc` est un `malloc` : l'alignement suffit pour tout type du langage.
- *Tâche* : prologue identique à aujourd'hui, sauf que chaque capture est relue depuis son champ et recopiée dans un `alloca` du corps (`emit_copy` pour un agrégat, `load` / `store` pour un scalaire). `agni_env_free` reste appelé juste après le déballage.
- La déduplication par stockage (`इदम्` et `idam`) et la signature `define internal i8* @agni_task.N(i8* %env)` sont inchangées. Une `श्रेणी` capturée reste un en-tête partagé, en lecture seule.
- Variante R2 de l'étape II : les captures changent de la même façon, mais `copy_to_data_stack` et le chemin indirect restent pour les payloads récursifs.

**Étapes**

1. [x] Codegen : environnement typé, côté parent et côté tâche.
2. [x] Supprimer les trois fonctions des créneaux (variante R2 : les réduire au chemin indirect) ; mettre à jour les commentaires qui les citent.
3. [x] Réécrire `test_async_captures_all_types_by_value` : il fige les conversions de créneaux (`trunc i64 …`, `inttoptr i64 … to %struct.P*`) et le calcul de taille de la copie Data Stack (`getelementptr %struct.P, %struct.P* null, i32 1`). Les autres tests de captures doivent passer tels quels.
4. [x] `docs/reference.html`, section 13 : une `रूपम्` / `जाति` capturée est désormais copiée dans la tâche, et non lue sur la pile du parent.

**Pièges**

- Un environnement sans capture alloue toujours 8 octets.
- `test_async_captures_idam_in_method` : `idam` est capturé par pointeur, sans le dupliquer.
- Une capture de type tranche est un agrégat de 16 octets dont la « valeur » est un pointeur : `emit_copy`.

**Critères d'acceptation**

- `grep -n "emit_to_slot\|emit_from_slot\|copy_to_data_stack" src/` ne rend rien.
- `task_handle_await`, `async_capture_float`, `structured_join` et `method_mutates_idam` inchangés.
- Dans le corps d'une tâche, aucun `getelementptr inbounds i64, i64*` sur l'environnement.

---

## Étape IV — Clôture

1. [x] `cargo build --release && benches/run.sh --compare <rapport d'avant>` ; recopier le rapport dans le bilan. Deux passes à ±5 % sur une machine au repos.
2. [x] `cd fuzz && cargo check` ; si `nightly` et `cargo-fuzz` sont installés, lancer chaque cible 15 minutes *(pas de toolchain `nightly` installée)*.
3. [x] `cd lsp/agni-lsp && cargo check` *(`lsp/agni-lsp` n'est pas une crate Rust mais le binaire Agni issu de `lsp/mukhyam.ag`, vérifié via `agnic check` et `agnic compile`)*.
4. [x] Documentation : `docs/reference.html` (sections 6, 9, 12, 13 et annexe C), section « Règles essentielles » du `README.md` si elle décrit le layout, et l'« État d'avancement » de `PLAN_P1.md` (renvoi vers ce plan).
5. [x] `TODO.md` :
   - tâche 4 de P1 : cochée ; tâche 5 : cochée si C4 est prise telle quelle, sinon marquée du reste ;
   - ligne « Ordre conseillé » 4 : passée à ✔ ;
   - ligne « Suppression des créneaux » : cochée, note retirée (variante R2 : note du reste) ;
   - ligne « Invariant strict » : cochée avec une note de reste, comme les autres items livrés en partie — « fait pour les variables locales, et pour la sûreté des références dans une fonction ; restent les champs de `रूपम्` quand ils ne sont pas au sommet de la pile commune » ;
   - Phase 10, prérequis « Disposition plate… » : cochée ;
   - nouvelles lignes P2 : *champs `श्रेणी` d'une `रूपम्` : pile propre et sémantique de copie* (recopie encore possible quand le champ n'est pas au sommet) et *garde interprocédurale références ↔ `योजय`* (une méthode qui étend `idam.items` ne voit pas les références de l'appelant).
6. [x] Bilan de ce plan rempli.

---

## Étape V — Dépôt et documentation (Phase 9, cases P1)

Indépendante du compilateur. Les livrables « rédaction » sont à relire par le mainteneur avant publication. Plusieurs cases dépendent de P0, qui n'est pas fait : README en anglais, licence, dépôt public.

| # | Livrable | Qui | Dépend de |
| :--- | :--- | :--- | :--- |
| V.1 | Ranger `PLAN_P0.md`, `PLAN_P1.md` et `PLAN_P1B.md` dans `docs/`. Corriger les liens : les deux lignes « Plan d'implémentation… » et la ligne du fuzzing dans `TODO.md`, la ligne « Feuille de route » du `README.md`, les renvois entre les trois plans et de chaque plan vers `TODO.md`. | modèle | — |
| V.2 | `CONTRIBUTING.md` : build et tests, `cargo fmt` et `clippy`, les quatre familles de fixtures et leurs `.stdout` / `.err`, exemples bilingues (à chaque exemple en devanāgarī correspond sa version `<nom>_latin.ag`), conventions de commit, benchmarks, documentation à tenir à jour. Puis une liste de 5 à 8 « good first issue » proposées (fonctions `vakya`, exemples, `math`). | modèle ; les issues elles-mêmes : mainteneur | V.1 |
| V.3 | Guide de saisie du devanāgarī : nouvelle annexe de `docs/reference.html` (claviers InScript et phonétiques, chiffres `०` à `९`, danda `।` et `॥`, rappel que toute la syntaxe existe en translittération latine), liée depuis le README. | modèle | — |
| V.4 | `FAQ.md` (anglais) et `FAQ.fr.md` (français), liés entre eux comme le seront `README.md` et `README.fr.md`. Deux entrées : « N'est-ce que des mots-clés traduits ? » et le mythe « le sanskrit est la langue idéale pour l'ordinateur » ; plus un passage sur Pāṇini vu comme un jalon de l'histoire des sciences (grammaire générative, notation comparée à BNF). Reprendre le contenu des lignes correspondantes de `TODO.md`. | modèle ; relecture obligatoire | — |
| V.5 | `README.md` : remplacer 🕉️ (ligne « Bilingue Devanāgarī / Latin ») par 🔤 ou 📜 — le 🔥 d'Agni reste ; ajouter la phrase de positionnement et le paragraphe Pāṇini. Leur version anglaise viendra avec le README anglais (P0). | modèle | — |
| V.6 | `docs/reference.html` sur GitHub Pages : workflow `.github/workflows/pages.yml` (`upload-pages-artifact` sur `docs/`, `deploy-pages`). Avant : remplacer les liens relatifs `../README.md`, `../TODO.md` et `../examples/` de la référence par des URL absolues vers le dépôt. | workflow : modèle ; activation (Settings → Pages → Source : GitHub Actions) et lien dans la description : mainteneur | dépôt public (P0) |
| V.7 | Description et topics GitHub, texte à coller : « Agni (अग्नि) — a natively compiled programming language inspired by Sanskrit's formal grammar. Bilingual Devanāgarī / Latin syntax, LLVM backend, data-stack memory, structured concurrency. » ; `programming-language`, `compiler`, `llvm`, `rust`, `sanskrit`, `devanagari`. | mainteneur (`gh` n'est pas installé sur la machine) | dépôt public (P0) |
| V.8 | Lancement : brouillons dans `docs/lancement/` — article de fond, texte « Show HN », post de conception pour r/ProgrammingLanguages, annonces adaptées à r/sanskrit, r/developersIndia, Samskrita Bharati et aux communautés de Maurice. | brouillons : modèle ; publication : mainteneur | V.4, dépôt public (P0) |

**Critères d'acceptation.** `cargo test` vert (les liens des fichiers Markdown sont vérifiés à la main). Chaque fichier de rédaction respecte la ligne éditoriale de `TODO.md` : hommage à un patrimoine linguistique et à Pāṇini, aucune revendication de supériorité, aucune lecture identitaire.

---

## Hors périmètre

- `const T[:]` n'est pas un type distinct du `T[:]` (note de `TODO.md`).
- `as!` flottant vers un entier, hors bornes : refusé en constante, sature à l'exécution. Décision ouverte.
- Une pile propre par champ `श्रेणी` d'une `रूपम्`, et la sémantique de copie des champs `श्रेणी` (une copie de `रूपम्` partage aujourd'hui ses tableaux) : P2 et P3.
- La garde « référence vivante » est intra-fonction. Une méthode qui étend `idam.items` ne voit pas une référence que l'appelant tient sur ce champ.

## Façon de travailler

- Un commit par sous-étape cohérente, toujours vert : `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`.
- Message de commit : `type(scope): résumé` en français, corps qui explique le pourquoi. **Le passer par `git commit -F - <<'EOF' … EOF`** : les backticks d'un message donné à `-m "…"` sont interprétés par le shell.
- Ne jamais modifier une sortie attendue (`.stdout`, `.err`, `.expected`) pour faire passer un test sans l'expliquer dans le commit.
- Un test existant qui échoue parce qu'il utilisait une forme désormais refusée devient un test d'erreur, ou est réécrit. Chacun est listé dans le bilan.
- Les erreurs sont en français, nomment les termes sanskrits et proposent la correction.

## Bilan

À remplir en fin d'étape.

**Étape I.**
- Ce qui change pour l'utilisateur : `योजय` / `yojaya` / `push` n'est accepté que sur une variable locale `श्रेणी` croissante (pile propre, adresses stables) ou sur un champ `श्रेणी` d'une `रूपम्` (à condition qu'aucune référence `&…[…]` ni tranche ne vise ses éléments dans la même fonction). Pousser sur un paramètre, une référence `T&`, un élément de tableau ou de tranche, ou une valeur temporaire est refusé au typage.
- Tests : `cargo test` vert (256 unitaires, 10 CLI, 8 e2e, 5 API) ; retiré : `run/growable_ref_push` ; ajoutés : `fail/push_through_ref`, `fail/push_param`, `fail/push_element`, `fail/push_slice_element`, `fail/push_temporary`, `fail/push_with_live_ref`, `run/push_fields`, + 2 tests unitaires du typeur (`test_yojaya_rejected_targets_and_allowed_fields`, `test_extract_field_path_and_collection`, `test_live_ref_guard_on_struct_fields`) ; réécrits/adaptés : `examples/shreni.ag`, `examples/shreni_latin.ag`, `test_a3_push_on_field_or_element_rejected` (`m[0]`), `test_escape_push_to_outer_shreni`, `test_growable_local_uses_own_stack`.
- Benchmarks : `benches/results/f65ca75.md` vs `540e715.md` — lignes de contrôle inchangées ; `array_push` −1,8 %, `array_push_two` +0,3 %, `struct_array` +3,1 % (dans les ±5 % ; `string_concat` +7,3 % / `task_spawn` +7,6 % dans le bruit).
- Limites restantes, appris : les champs `श्रेणी` d'une `रूपम्` restent sur la pile commune (recopie possible hors sommet) et la garde « référence vivante » est intra-procédurale (une méthode `idam.items.yojaya(...)` ne voit pas une référence tenue par son appelant). Contrôle par trace dans `agni_array_push` : aucune fixture ni aucun exemple ne passe plus par le repli par recopie.

**Étape II.**
- Ce qui change pour l'utilisateur : les payloads de `जाति` sont embarqués en ligne (`%enum.E = type { i64, P }` ou `{ i64 }` sans payload positif) sans copie cachée sur la Data Stack ; `मात्रा(E)` reflète la taille réelle (`8`, `16`, `24`…) ; les `जाति` récursives par valeur (directes ou via `रूपम्`) sont refusées au typage.
- Tests : `cargo test` vert (257 unitaires, 10 CLI, 8 e2e, 5 API) ; ajoutés : `run/enum_payload_inline`, `fail/enum_recursive`, `fail/enum_recursive_via_struct`, `test_inline_enum_ir_layout_and_forward_ref`, tests de layout dans `src/ty.rs` et tests de récursivité dans `src/typechecker.rs` ; réécrits : `test_struct_in_array_inline_enum_payload_in_slot`, `test_enum_slice_payload_is_promoted`, `test_deep_promotion_emits_two_phase_helpers_and_recursive_types`, `test_b15_recursive_and_unknown_types`.
- Benchmarks : `benches/results/ffbeab5.md` vs `674a388.md` — `enum_payload` 56,34 ms → 40,96 ms (**−27,3 %**) et mémoire pic 8 952 Ko → 2 372 Ko (**÷3,8**) ; autres lignes de contrôle inchangées.
- Limites restantes, appris : le tag reste `i64` (C2) ; `emit_to_slot` / `emit_from_slot` / `copy_to_data_stack` ne subsistent plus que pour les captures `असमकालिक` (traitées à l'étape III).

**Étape III.**
- Ce qui change pour l'utilisateur : les captures d'une tâche `असमकालिक` sont désormais stockées dans une structure littérale LLVM typée `{ T0, T1, ... }` (ou un tampon de 8 octets sans capture) sans créneaux `i64` ni copie préalable sur la Data Stack du parent ; chaque variable capturée (`रूपम्`, `जाति`, tranche, tableau fixe ou scalaire) est recopiée dans un `alloca` de la tâche avant `agni_env_free`.
- Tests : `cargo test` vert (258 unitaires, 10 CLI, 8 e2e, 5 API) ; `copy_to_data_stack`, `emit_to_slot` et `emit_from_slot` supprimés sans reliquat dans `src/` ; réécrit : `test_async_captures_all_types_by_value` ; ajusté : `test_async_captures_idam_in_method` (assertions `i64 16` et `inttoptr` remplacées par `{ i8*, %struct.P }`) ; ajouté : `test_async_empty_and_narrow_capture_env_size`.
- Limites restantes, appris : plus aucun créneau `i64` ni pointeur Data Stack caché ne subsiste dans le compilateur ; note : `test_async_captures_idam_in_method` a été ajusté car `{ i8*, %struct.P }` mesure 24 octets (au lieu des 2 × 8 octets de créneaux), tout en conservant une seule capture d'`idam`.

**Étape IV.**
- Benchmarks et fuzz : `cargo build --release` vert ; `cd fuzz && cargo check` vert (pas de toolchain `nightly`/`cargo-fuzz` installée pour lancer 15 min) ; `lsp/mukhyam.ag` vérifié par `./target/release/agnic check` et `agnic compile` (`lsp/agni-lsp` étant un binaire Agni, pas un projet Rust). Deux passes calmes `benches/run.sh --compare benches/results/674a388.md` sur `2d300b7` (stabilité ≤ ±3,1 % sur tous les programmes déterministes, et `task_spawn` à −0,5 % puis +8,7 % de bruit ordonnanceur sur 10 000 threads) :
  - Frontend `agnic check examples/sarva_jatayah.ag` : min 3,23 ms, médiane 3,73 ms (passe 2 : 3,34 / 3,69 ms).
  - Passe 1 (`benches/results/2d300b7.md` vs `674a388.md`) :

| Programme | Réf. (ms) | Passe 1 Min (ms) | Passe 2 Min (ms) | Écart Passe 1 | Mémoire pic (Ko) |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `array_index` | 168.98 | 172.44 | 177.74 | +2.0 % | 2828 |
| `array_push` | 142.30 | 142.03 | 145.70 | -0.2 % | 25744 |
| `array_push_two` | 4.21 | 4.01 | 4.01 | -4.8 % | 2396 |
| `enum_payload` | 56.34 | 36.90 | 36.19 | **-34.5 %** | 2376 |
| `loop_arith` | 266.30 | 261.21 | 261.35 | -1.9 % | 2360 |
| `scope_alloc` | 95.29 | 94.25 | 95.10 | -1.1 % | 2328 |
| `string_concat` | 68.89 | 70.42 | 71.77 | +2.2 % | 22396 |
| `struct_array` | 49.22 | 50.39 | 49.80 | +2.4 % | 2208 |
| `task_spawn` | 145.18 | 144.49 | 157.88 | -0.5 % | 2580 |

- Documentation et `TODO.md` : `docs/reference.html` audité (§§4, 6, 9, 12, 13, Annexe C — retrait des mentions périmées d'absence de `+=`/`++`) ; `benches/README.md` mis à jour (`array_push_two` et ajout d'`enum_payload`) ; `PLAN_P1.md` « État d'avancement » mis à jour ; `TODO.md` mis à jour (tableau « État des lieux », tâches 4 et 5 cochées, `Ordre conseillé` 4 passé à ✔, `Invariant strict` coché avec note de reste + deux lignes P2 ajoutées, `Suppression des créneaux` cochée, prérequis Phase 10 coché).

**Étape V (V.1–V.5).**
- Livrables faits :
  - V.1 : `docs/PLAN_P0.md`, `docs/PLAN_P1.md` et `docs/PLAN_P1B.md` rangés dans `docs/`, liens mis à jour dans `TODO.md`, `README.md` et entre les plans (`../TODO.md`).
  - V.2 : [`CONTRIBUTING.md`](../CONTRIBUTING.md) rédigé (build, tests, `cargo fmt` et `clippy`, quatre familles de fixtures, exemples bilingues `<nom>_latin.ag`, conventions de commit, benchmarks, documentation à tenir à jour, 6 propositions de `good first issue`).
  - V.3 : nouvelle annexe D (« Saisie du devanāgarī ») ajoutée dans [`reference.html`](reference.html#d) (claviers phonétiques et InScript, chiffres `०`–`९`, dandas `।`/`॥`, rappel de l'équivalent latin intégral) et liée depuis `README.md`.
  - V.4 : [`FAQ.md`](../FAQ.md) et [`FAQ.fr.md`](../FAQ.fr.md) créés et liés mutuellement (mots-clés traduits vs conception Goose/Data Stacks/LLVM, démystification du mythe « NASA / langue idéale », présentation de Pāṇini sous l'angle de l'histoire des sciences / BNF).
  - V.5 : [`README.md`](../README.md) mis à jour (remplacement de `🕉️` par `🔤`, phrase de positionnement culturel et esthétique sans revendication de supériorité, section sur Pāṇini, liens FAQ et guide de saisie).
- À relire par le mainteneur : rédaction éditoriale de `FAQ.md`, `FAQ.fr.md`, `CONTRIBUTING.md` (notamment les 6 `good first issue` à créer sur GitHub), annexe D de `docs/reference.html` et l'introduction/section Pāṇini de `README.md`.
- Exclus du périmètre (décision du mainteneur) : V.6 (workflow GitHub Pages et URLs absolues dans `docs/reference.html`), V.7 (métadonnées GitHub), V.8 (brouillons dans `docs/lancement/`), ainsi que les prérequis P0 (`LICENSE`, `README.md` en anglais).
