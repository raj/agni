# PLAN_CORR_PILE_PAR_APPEL — récupération de la Data Stack par itération et par appel

> **Statut.** Document de référence de l'implémentation livrée
> (commits `f899f51`…`01431bf` sur la base `a8a22ff`). Il décrit le
> mécanisme tel qu'il est dans le code aujourd'hui, pas un plan à venir.
> Les numéros de ligne sont ceux de `01431bf` ; les noms de fonctions ne
> bougent pas.
>
> **Origine.** La fuite de Data Stack par appel décrite dans
> [`docs/CORRECTIONS.md`](CORRECTIONS.md) §7 et pointée par
> [`TODO.md`](../TODO.md) ligne 141 : toute allocation de pile commune
> faite dans un *callee* restait au-dessus de la marque du cadre racine
> jusqu'à la prochaine sortie de `क्षेत्र` ou la fin du processus —
> `regex_find` laissait 2,36 Mo pour 5 000 appels, et le mécanisme est
> général (reproducteur minimal : 20 000 appels à `vakya_sankhya` =
> 479 998 octets).

## Principe

La pile commune est un arène (*bump allocator*) : on ne « libère » qu'en
ramenant le sommet à une marque antérieure. Deux frontières rendent la
pile, et seulement deux :

1. **La fin de chaque itération** d'une boucle prouvée récupérable par la
   sonde du typeur (marque prise à l'entrée de la boucle) ;
2. **Le retour** d'une fonction « propre » qui ne rend pas de valeur de
   Data Stack (sommet d'entrée mémorisé dans le cadre).

Pas de récupération par instruction : une marque prise au début d'une
instruction ne libère jamais l'instruction précédente (la marque suivante
est au-dessus), une instruction sautée ou finale (`त्यज`) ne rend jamais
sa marque, et une valeur allouée par une instruction peut être lue par la
suivante. La pile croîtrait d'au moins une allocation par tour.

## Runtime — `agni_stack_reclaim`

`runtime/runtime.c:610` :

```c
void agni_stack_reclaim(uint64_t mark) {
    AgniStack* st = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (mark > st->top) {
        agni_panic("Marque de récupération invalide (stack_reclaim)");
    }
    st->top = mark;
}
```

`mark` est un **sommet** (valeur de `agni_stack_used()`), pas un indice de
marque de `क्षेत्र`. Contrairement à `agni_stack_restore`
(`runtime/runtime.c:599`, sur `agni_stack_restore_on:555`), il ne dépile
**ni** les marques de portée (`scope_depth` intact) **ni** ne joint les
tâches — indispensable à chaque tour de boucle, où une jointure implicite
changerait la concurrence. L'appel est idempotent (`mark == top`
autorisé), ce qui permet un point de récupération unique en sortie de
boucle. Déclaration LLVM dans `RUNTIME_DECLS` (`src/codegen.rs:10306`).

## Sonde du typeur

La question est statique : « si je rends la pile à la marque de
l'itération, une valeur allouée dans le corps peut-elle être lue après
l'itération ? » La réponse réutilise l'analyse d'échappement existante en
la rejouant un niveau plus haut, comme un `क्षेत्र`
(`typechecker.rs`, `StatementKind::Scope`).

### Mécanisme

`run_reclaim_probe` (`src/typechecker.rs:6081`), appelé après la
vérification réelle des boucles `यावत्` (`:7500`) et `प्रति` (`:7568`),
sur un clone de l'environnement **d'avant** la boucle relevé d'un niveau
(`probe_env.level += 1`) et un `FnCtx` cloné, jetable :
`summary = Summary::default()`, `probing = true`. Au niveau + 1, toute
allocation fraîche du corps porte `hi = level + 1` ; la ranger quelque
part qui survit à l'itération échoue alors dans les contrôles existants —
la sonde rend un `bool`, un échec signifie simplement « pas de marque »,
sans aucun diagnostic émis.

Effets de bord restaurés avant le retour de la sonde : la longueur de
`symbols` (tronquée) et le contenu de `proven_bounds` (recopié). Aucun
`warn_at` n'est atteignable depuis `check_block`/`check_condition` (seul
`check_dead_code` en émet, passe séparée). Le `FnCtx` réel et l'`Env` réel
ne sont jamais touchés.

Le résultat est rangé dans `TypeChecker.reclaim_loops`
(`RefCell<HashSet<(fn_key, Span)>>`), **vidé à chaque tour** du point fixe
des résumés, à côté de `symbols`/`proven_bounds` : un tour précoce, avec
des drapeaux `leak_*` encore incomplets, peut sonder à tort, et seul le
dernier tour stable compte.

### Conditions de refus

La sonde ne tourne pas, ou échoue, dans les cas suivants — tous
conservateurs (récupération perdue, jamais un danger) :

- **Tâches.** Boucle en cours de sonde (`cx.probing`), corps de tâche
  (`cx.is_task()`), ou lancement `असमकालिक` dans la condition, l'itérable
  ou le corps (`expr_has_task_launch` / `stmts_have_task_launch`) : les
  captures sont jointes au retour de la fonction, pas à l'itération.
- **Stockage DS vers l'extérieur** (`store_check`, `typechecker.rs:5308`,
  branche `cx.probing`) : ranger une valeur porteuse de Data Stack dans
  un emplacement de niveau inférieur au niveau courant est refusé. Les
  contrôles `hi`/`all` seuls ne suffisent pas : la conversion d'une
  tranche externe en `vakyam` au moment du stockage
  (`idam.cles[j] = cur_k`, `std/dictionnaire.ag`) alloue au-dessus de la
  marque avec une provenance externe (`all == 0`). Les scalaires
  (`Prov::NONE`) restent libres : ce sont les compteurs et accumulateurs.
  Assumé : une valeur qui pointe déjà dehors (`outer = param`) est
  refusée aussi.
- **Appels qui étendent l'appelant** (`check_leaky_call`,
  `typechecker.rs:5423`, branche `cx.probing`) : un appelé aux
  `push_fields`/`shrink_fields` non vides, ou `unknown_mut` (appel
  indirect), est refusé même sans drapeau `leak_*` — étendre un champ
  croissant de l'appelant range un backing neuf, alloué sur la pile
  commune, dans son objet, même pour des valeurs scalaires
  (`Dictionary.update`). Refusé même quand receveur et arguments sont
  locaux à l'itération.
- **`yojaya`/`pop`/`clear`/`resize` directs** sur une racine visible
  avant la boucle (locale extérieure, paramètre, `idam`, globale) :
  garde AST (`reclaim_outside_growable_op_*`,
  `typechecker.rs:5900`), racine lue par `reclaim_root_name`. Une racine
  déclarée dans le corps est morte en fin de tour : sans danger.

### Filtre « peut allouer »

Pour ne ni sonder ni payer un appel par tour quand rien ne peut fuiter,
un balayage unique (`AllocScan`, `reclaim_scan_expr`/`_stmts`) relève pour
chaque expression/corps :

- les **allocations directes** : builtin `allocates` (dont `copy`),
  littéraux composés (`ArrayLit`, `RepeatLit`, `StructInit`,
  `EnumVariant` avec payload), appel indirect, `Await`, cast vers un
  type porteur de DS, déclaration annotée DS, et concaténation `+` dont
  un opérande est une chaîne — littéral, ou variable/champ/élément typé
  quand l'`Env` est disponible (boucles ; au niveau fonction, seule la
  forme littérale est vue) ;
- les **bords du graphe d'appels** : fonctions utilisateur par nom
  résolu (`reclaim_call_keys` : nom nu, puis qualifié par l'espace de
  noms courant), méthodes utilisateur par nom (`methods_by_name` ; la
  table des méthodes builtin est fermée — `len`/`dairghyam`, `cap`,
  `is_some` purs, `push`/`resize` allouants).

`compute_may_allocate` (`typechecker.rs:3173`, avant les corps) propage
ceci aux appelants par une worklist (linéaire) : `regex_find` compte
(rend un scalaire, a des temporaires internes), une fonction scalaire
pure (`calc`) non. Un résumé `fresh` ou un retour DS comptent aussi, par
prudence.

Enfin, une boucle dont **toutes** les allocations sont enfermées dans des
`क्षेत्र` n'est pas marquée (`reclaim_body_needs_mark`,
`typechecker.rs:5868`) : la sortie du `क्षेत्र` ramène déjà le sommet.

### Canal des hints

`ReclaimHints` (`typechecker.rs:849`) : `loops` — `(clé de fonction
concrète, span du stmt de boucle)` récupérables ; `functions` — clés des
fonctions/méthodes à épilogue récupérant : résumé propre (`!fresh`,
`!leak_fresh`, `!leak_args`, `!unknown_mut`, ni `push_fields` ni
`shrink_fields`) **et** `may_allocate`. Les résumés propres sont absents
de `summaries` (rangés seulement si `!= défaut`) : la collecte itère
`program.functions` et `program.impls` et lit `summary_of`, qui rend le
défaut pour une clé absente — c'est le cas propre. Les clés sont celles
du programme monomorphisé, donc les noms spécialisés concordent avec
`current_fn_key` du codegen.

Le canal est `CheckedInfo` (`typechecker.rs:864`) puis `FrontendInfo`
(`src/compiler.rs`) — deux structs nommées — jusqu'aux trois sites de
génération (`build`, `compile_to_ir_inner`, `run_jit_inner`), qui
appellent `CodeGen::set_reclaim_hints` à côté de `set_proven_bounds`. Le
LSP ignore les hints.

## Codegen — boucles

`loop_reclaimable(span)` (`src/codegen.rs:259`) teste
`(current_fn_key, stmt.span)` dans `hints.loops`.

- **`यावत्`** (`src/codegen.rs:4862`) : la marque est prise **avant** le
  premier `br %while.cond`, pour couvrir aussi les allocations de la
  condition à chaque tour. `LoopLabels` n'est poussé qu'à l'entrée du
  corps : le registre est gardé dans une variable locale du handler et
  versé dans `LoopLabels.reclaim_mark` au push.
- **`प्रति`** (`generate_for`, `src/codegen.rs:6060`, reçoit `stmt.span`
  en paramètre) : marque après l'évaluation de l'itérable/`Range` et
  l'installation compteur/borne, juste avant le premier `br %for.cond` ;
  les allocations de l'itérable restent sous la marque.
- **Fin de corps** (`!body_term`) : après `emit_growable_restores`,
  `agni_stack_reclaim(mark)`, puis branchement au test — `cond_lbl` pour
  `यावत्`, `inc_lbl` pour `प्रति`.
- **`पुनः`** : après `emit_defers_from`, `emit_stack_restores` et
  `emit_growable_restores`, récupération puis branchement à
  `loop_info.cond_label` (qui vaut `inc_lbl` pour un `प्रति`).
- **`त्यज`** : aucun appel explicite — branche vers `end_label`, dont le
  bloc récupère une fois pour tous les chemins (condition fausse,
  dernier tour inclusif d'un `प्रति`, `त्यज`).

La récupération ne libère pas les identifiants de piles propres : elle ne
touche qu'au sommet commun, les entrées `growables` restent jusqu'au
retour de fonction comme avant.

## Codegen — épilogue des fonctions propres

`emit_function_in_ctx` (`src/codegen.rs:3495`) :

- **Garde `FnKind::Normal` uniquement.** `main` est exclu (le processus
  sort) ; un corps de tâche est exclu parce que `emit_function(Task)` est
  appelé au milieu de sa fonction parente, qui lui lègue son
  `current_fn_key` — un lookup de hint y matcherait à tort.
- **Sommet d'entrée lu après le prologue** (`src/codegen.rs:3526`…`:3560`).
  Une fonction `export` lance `agni_init()` dans son prologue, donc les
  initialiseurs de globales du thread appelant : lus avant, ces
  allocations passeraient au-dessus du sommet et l'épilogue les
  libérerait. Le prologue n'alloue par ailleurs rien sur la pile commune.
- Le sommet n'est lu que si la promotion au retour en a besoin (retour
  porteur de DS, registre alors partagé avec `fn_entry`/`marks0`) ou si
  l'épilogue est actif (`reclaim_epilogue = !ds_ret && hints.functions
  contient la clé`) : une fonction scalaire pure ne paie aucun appel.

`emit_return` (`src/codegen.rs:3769`) insère l'appel dans le **seul chemin
final**, après les restaurations de `क्षेत्र`/piles propres et le cadre de
trace, juste avant `ret` — la valeur de retour est déjà chargée, les
`defer` ont tourné, les tâches sont jointes. Jamais dans les chemins de
promotion DS (`agni_array_promote`, `agni_promote_begin`/`_finish`) : la
promotion a déjà ramené le résultat vivant au sommet d'entrée et tronqué
le reste ; récupérer là libérerait le résultat.

## Preuves et mesures

Les programmes affichent `smriti_upayogah() - m0`. Avant/après mesurés
(O0 et O2) :

| Programme | Avant | Après |
| :--- | ---: | ---: |
| `vakya.ag` (20 000 × `vakya_sankhya`, boucle) | 479 998 | **0** |
| `regex.ag` (5 000 × `regex_find`, littéraux, boucle) | 2 360 000 | **0** |
| `once.ag` (1 appel, fonction non-DS) | 22 | **0** |
| témoins `क्षेत्र` explicites | 0 | 0 |
| `regex_var.ag` (arguments locaux, voir Limites) | 2 040 000 | 2 040 000 |
| concaténation `variable + variable` en boucle | 640 001 | **0** |

Couverture : 9 programmes `tests/programs/run/reclaim_*.ag` (e2e O0/O2) —
boucle `vakya`, boucle `regex`, témoin `क्षेत्र`, épilogue unique, sauts
(`त्यज`/`पुनः`), boucle `प्रति`, retour DS intact, argument fuyant
(`xy` préservé), échappement refusé (`outer` garde sa valeur) ; tests
unitaires typeur (`test_reclaim_probe_marks_safe_loop_only`,
`test_reclaim_function_hints_follow_summaries`) et codegen
(`test_reclaim_loop_and_epilogue_ir`,
`test_reclaim_export_reads_entry_top_after_init`) ; test CLI sur thread C
neuf (`shared_library_export_epilogue_keeps_thread_globals`).

Performances (binaire release, min de 9 lancements entrelacés, avant →
après) : `loop_arith` 288 → 275 ms, `string_concat` 80 → 27 ms,
`array_push` 143 → 144 ms, `scope_alloc` 96 → 98 ms ; motif « fonction
scalaire appelant une méthode triviale » 246 → 251 ms (l'avant-dernier
commit régressait à 617 ms avant la résolution des méthodes par nom).

## Limites connues

- **`regex_find(var, var)` reste à 2 040 000 octets.** Ses résumés
  `leak_fresh`/`leak_args` sont conservateurs (appels de méthodes sur un
  `इदम्` local, `idam.tmp_lo = []` dans `std/regex.ag`) : la sonde refuse
  donc la boucle à arguments locaux, alors qu'elle passe avec des
  littéraux (`Prov::NONE`). Raffiner `Summary` en distinguant une fuite
  vers `idam` d'une fuite vers un argument est un plan séparé — il touche
  tous les sites de `store_check` et les diagnostics. Le `क्षेत्र` explicite
  reste refusé dans ce cas (« peut stocker une valeur allouée dans le
  क्षेत्र dans un argument… »), inchangé.
- **Conservatisme de la sonde** (récupérations perdues, jamais un danger) :
  refus des trois hooks listés plus haut, même quand ils seraient sûrs
  dans le cas particulier.
- **Résolution des méthodes par nom** : deux structures ayant une méthode
  du même nom dont une seule alloue comptent toutes les deux comme
  allouantes (épilogues/sondes en trop, sans danger).
- **Fonctions `extern`** : l'épilogue suppose qu'un appel externe ne range
  pas d'allocation DS dans un objet global ou un argument sans règle
  d'échappement — le contrat actuel des `extern fn` (`TODO.md:316-317`),
  inchangé par ce mécanisme.

## Alternatives écartées

- **Récupération par instruction** : la marque suivante est au-dessus de
  l'allocation précédente, qui n'est jamais libérée ; `त्यज` ne rend
  jamais sa marque. Voir « Principe ».
- **`agni_stack_restore`** : dépile les marques et joint les tâches à
  chaque tour (`runtime/runtime.c:555`) — jointure implicite par
  itération et fermeture de `क्षेत्र` encore actifs.
- **`क्षेत्र` imposé au source** : refusé dès qu'une méthode reçoit le
  motif (`CORRECTIONS.md` §7) et oblige l'utilisateur à connaître la
  frontière de vie.
- **Programme global réutilisé** : course entre tâches, pas de règle de
  possession (`CORRECTIONS.md` §7).

## Carte du code

| Fichier | Élément |
| :--- | :--- |
| `runtime/runtime.c:610` | `agni_stack_reclaim` |
| `src/typechecker.rs:849` | `ReclaimHints`, `CheckedInfo` |
| `src/typechecker.rs:3173` | `compute_may_allocate` (worklist) |
| `src/typechecker.rs:5308` | `store_check` — refus sonde (stockage DS vers l'extérieur) |
| `src/typechecker.rs:5423` | `check_leaky_call` — refus sonde (push/shrink/`unknown_mut`) |
| `src/typechecker.rs:5773`…`:5868` | balayage `AllocScan`, filtre « peut allouer », `reclaim_body_needs_mark` |
| `src/typechecker.rs:5900` | garde anti-extension directe (`reclaim_outside_growable_op_*`) |
| `src/typechecker.rs:6081` | `run_reclaim_probe` |
| `src/typechecker.rs:7500`, `:7568` | admission de la sonde (`यावत्`, `प्रति`) |
| `src/compiler.rs` | `FrontendInfo`, propagation des hints (3 sites) |
| `src/codegen.rs:259` | `loop_reclaimable`, `set_reclaim_hints` |
| `src/codegen.rs:3495` | `emit_function_in_ctx` — sommet d'entrée après prologue |
| `src/codegen.rs:3769` | `emit_return` — épilogue (chemin final seul) |
| `src/codegen.rs:4862`, `:6060` | boucles `यावत्` / `generate_for` (`प्रति`) |
| `src/codegen.rs:10306` | déclaration `agni_stack_reclaim` (`RUNTIME_DECLS`) |

Historique : plan initial `f899f51`, implémentation `595a14d`, preuves
`7eb0e7b`, clôture documentaire `ed96bf9`, correction `export` `8973b7f`,
filtre précis `11a3b2a`.
