# PLAN_CORR_PILE_PAR_APPEL — rendre la Data Stack par appel et par itération

> **Périmètre.** Le reste de sûreté mémoire prioritaire de la revue :
> la fuite de Data Stack par appel, décrite dans
> [`docs/CORRECTIONS.md`](CORRECTIONS.md) §7 (lignes 62-69) et pointée par
> [`TODO.md`](../TODO.md) ligne 141. Le reproducteur de référence est
> `regex_find` (2,36 Mo pour 5 000 appels), mais le mécanisme est général :
> toute allocation de pile commune faite dans un callee reste au-dessus de
> la marque du cadre racine jusqu'à la prochaine sortie de `क्षेत्र` ou la
> fin du processus.
>
> **À valider avant de commencer.** Les décisions D1 à D5 changent le
> codegen et le typeur ; les étapes sont écrites pour les valeurs
> recommandées. La colonne « Alternative et conséquence » dit quoi changer
> si le mainteneur en modifie une.
>
> **Repères.** Numéros de ligne relevés sur `a8a22ff` ; ils bougeront, les
> noms de fonctions non.

## Décisions à prendre avant de commencer

| Décision | Recommandation | Alternative et conséquence |
| :--- | :--- | :--- |
| **D1. Frontière** | Récupérer à la **fin de chaque itération** (marque à l'entrée de la boucle) et à la **sortie des fonctions non-DS**. Pas de récupération par instruction. | Par instruction : une marque prise au début d'une instruction ne libère jamais l'instruction précédente (la marque suivante est au-dessus), et une instruction sautée ou finale (`त्यज`) ne rend jamais sa marque ; la pile croît d'au moins une allocation par tour. Une valeur allouée par une instruction peut de plus être lue par la suivante. |
| **D2. Runtime** | `agni_stack_reclaim(mark)` : ramène le sommet commun à `mark`, sans dépiler les marques de `क्षेत्र` ni joindre les tâches. | `agni_stack_restore` dépile les marques et joint les tâches (`runtime/runtime.c:546-575`), ce qui change la concurrence à chaque tour. `agni_stack_set_top_id(0, mark)` est correct mais son contrat est celui des piles croissantes ; un helper nommé est plus lisible. |
| **D3. Sûreté** | Sonde statique : re-vérifier le corps à `env.level + 1` dans un `Env` cloné et un `FnCtx` jetable, comme `क्षेत्र` (`typechecker.rs:6938-6945`). Si elle passe, marquer ; sinon, ignorer **silencieusement**. | Analyse instruction par instruction, ou annotation source. La sonde réutilise l'échappement existant, ne change aucun diagnostic et peut refuser des boucles sûres, jamais accepter une boucle dangereuse. |
| **D4. Boucles** | `यावत्` : marque avant la première condition. `प्रति` : marque après l'itérable (évalué une fois), avant le premier test. Récupérer au retour au test (`पुनः`, fin de corps) et dans le bloc de sortie (condition fausse, `त्यज`). | Seulement en fin de corps : la dernière condition et `त्यज` gardent leurs allocations. Le mark unique par boucle couvre tous les chemins ; `end_lbl` rend l'appel idempotent. |
| **D5. Épilogue** | Mémoriser le sommet d'entrée des fonctions **`FnKind::Normal` uniquement** (`ctx.reclaim_top`, lu **après** le prologue — une fonction `export` y lance `agni_init()` et les globales du thread), puis récupérer avant chaque `ret` si `!ty_holds_ds(ret)` et si le résumé est propre : `!fresh && !leak_fresh && !leak_args && !unknown_mut`, ni `push_fields` ni `shrink_fields` (un appelé qui étend un conteneur de l'appelant range un backing neuf dans son objet), et `may_allocate` (une fonction scalaire pure ne paie aucun appel). Exclure `FnKind::Task` (corps généré au milieu de la fonction parente, `current_fn_key` hérité de l'enclosing — un lookup de hint y matcherait à tort) et `FnKind::Main` (le processus sort, aucun gain). | Sans condition, une fonction qui rend une `श्रेणी` ou range une allocation fraîche dans un argument de l'appelant libérerait une valeur vivante. La promotion DS (`codegen.rs:3810-3873`) ramène déjà le résultat à `entry_top` et tronque le reste : ne jamais récupérer dans ces chemins. |
| **D6. `regex_find(var, var)`** | Vague 1 : ne pas toucher aux résumés. La boucle avec `pat`/`txt` locaux reste non récupérée (2,04 Mo), car `regex_find` a `leak_fresh` et `leak_args` à vrai. Consigner la limite dans `CORRECTIONS.md`. | Raffiner `Summary` en distinguant fuite vers `इदम्` et fuite vers un argument : bon correctif de fond, mais il touche tous les sites de `store_check` et les diagnostics. À ouvrir dans un plan séparé. |
| **D7. `TODO.md`** | Ne pas ajouter ni supprimer de ligne : les plans `docs/PLAN_P2*.md` citent ses numéros. Clore dans `CORRECTIONS.md` §7 et le « Bilan ». | Ajouter une case décale les lignes 246/247/270/272/306/316/317/384-387 citées ailleurs. Si indispensable, modifier le texte d'une ligne existante sans changer le nombre de lignes. |

## Vue d'ensemble

| # | Étape | Taille | Dépend de | Livrables |
| :--- | :--- | :--- | :--- | :--- |
| 1 | Helper runtime sans jointure | S | — | `agni_stack_reclaim`, déclaration LLVM, test IR |
| 2 | Sonde et canal de hints | M | 1 | `ReclaimHints`, `probe_loop`, `FrontendInfo` étendu |
| 3 | Récupération des boucles | M | 2 | marques et récupération sur tous les chemins |
| 4 | Épilogue non-DS non-fuyant | S | 2 | `ctx.reclaim_top` (`FnKind::Normal` seulement), appel dans `emit_return` |
| 5 | Tests de preuve et de sûreté | M | 3, 4 | programmes `run/`, tests IR et unitaires, benchmarks |
| 6 | Documentation et clôture | S | 5 | `CORRECTIONS.md` §7, P31b, « Bilan » |

## État de départ

Relevé sur `a8a22ff` : `cargo test` vert, `cargo fmt --check` et
`cargo clippy --all-targets -- -D warnings` propres.

- **La pile commune ne redescend qu'aux frontières explicites.**
  `agni_stack_used` lit le sommet (`runtime/runtime.c:626-628`) ;
  `agni_stack_restore` ramène le sommet mais dépile les marques et joint
  les tâches (`runtime/runtime.c:555-575`) ; `agni_stack_set_top_id` ne
  fait que poser le sommet (`runtime/runtime.c:652-660`), utilisé par le
  codegen pour les piles propres des variables croissantes seulement.
- **Le retour d'une fonction ne rend pas la pile commune.** `emit_return`
  restaure les `क्षेत्र`, les piles propres et le cadre de trace, puis
  exécute `ret` (`codegen.rs:3876-3884`) : aucune remise au sommet
  d'entrée. La marque d'entrée n'est mémorisée que si le retour porte de
  la Data Stack (`codegen.rs:3478-3486`), pour la promotion ; une
  fonction qui rend un `पूर्णाङ्कः` ne la mémorise pas.
- **Une boucle ne rend que les piles propres.** `यावत्` appelle
  `emit_growable_restores(growable0)` avant de revenir au test
  (`codegen.rs:4814-4816`) ; `प्रति` fait de même (`codegen.rs:6213-6215`).
  La pile commune n'est pas touchée. Mesures : `once.ag` (un appel dans
  une fonction non-DS) 22 octets ; `vakya.ag` (20 000 appels) 479 998 ;
  `regex.ag` (5 000 appels) 2 360 000.
- **`क्षेत्र` sait déjà le faire.** `StatementKind::Scope` clone l'`Env`,
  incrémente `level`, vérifie le bloc et joint les provenances
  (`typechecker.rs:6938-6945`) ; le codegen sauvegarde une marque
  (`codegen.rs:4989-5011`) et la restaure à la sortie. La sonde reprend
  ce niveau + 1, sans le mark runtime.
- **Les résumés existent.** `Summary` porte `fresh`, `leak_fresh`,
  `leak_args` (`typechecker.rs:755-803`) ; `store_check` les pose
  (`typechecker.rs:5134-5222`) et `check_leaky_call` les consomme
  (`typechecker.rs:5228-5288`). `regex_find` ressort avec
  `leak_fresh: true, leak_args: true` (dump temporaire des résumés, non
  conservé) : c'est D6.

## Preuves de référence

Les programmes affichent `smriti_upayogah() - m0`, l'écart du sommet de
la pile commune en octets. Les deux premiers sont les reproducteurs de
`CORRECTIONS.md` §P31b ; `once.ag` isole l'épilogue.

```text
// vakya.ag : 20 000 appels à un builtin qui alloue
karyam mukhyam() -> purnanka {
    mana m0 = smriti_upayogah();
    parivartya i: purnanka = 0;
    yavat (i < 20000) { mana s = vakya_sankhya(i); i = i + 1; }
    mudraya("%ld\n", smriti_upayogah() - m0);
    pratigaccha 0;
}

// regex.ag : 5 000 appels à regex_find, arguments littéraux
aayaata "std/regex.ag";
karyam mukhyam() -> purnanka {
    mana m0 = smriti_upayogah();
    parivartya i: purnanka = 0;
    yavat (i < 5000) { mana pos = regex_find("xyz", "abcdefghijklmnopqrstuvwxyz0123456789"); i = i + 1; }
    mudraya("%ld\n", smriti_upayogah() - m0);
    pratigaccha 0;
}

// once.ag : un seul appel, dans une fonction qui rend un entier
karyam f() -> purnanka { mana s = vakya_sankhya(12345); pratigaccha 0; }
karyam mukhyam() -> purnanka {
    mana m0 = smriti_upayogah();
    f();
    mudraya("%ld\n", smriti_upayogah() - m0);
    pratigaccha 0;
}
```

| Programme | Avant (mesuré) | Après attendu |
| :--- | ---: | ---: |
| `vakya.ag` | 479 998 | 0 |
| `regex.ag` | 2 360 000 | 0 |
| `once.ag` | 22 | 0 (épilogue) |
| `vakya_kshetra.ag` / `regex_kshetra.ag` (témoins) | 0 | 0 |
| `regex_var.ag` (D6, `pat`/`txt` locaux) | 2 040 000 | 2 040 000 en vague 1 ; 0 si les résumés sont affinés |
| `regex_var_kshetra.ag` | refus d'échappement | refus inchangé |

Les témoins s'obtiennent en enveloppant le corps de la boucle dans
`kshetram { … }` ; ils mesurent déjà 0 et doivent le rester. Le refus de
`regex_var_kshetra.ag` (« peut stocker une valeur allouée dans le
क्षेत्र dans un argument… ») prouve que le correctif ne peut pas être
« mettre un `क्षेत्र` autour de l'appel ».

## Étape 1 — Helper runtime sans jointure

- [x] Ajouter dans `runtime/runtime.c`, près de `agni_stack_used` et
  `agni_stack_set_top_id` (lignes 626 et 654) :

```c
// Récupère la pile commune jusqu'à `mark` : ni dépilage des marques de
// क्षेत्र, ni jointure de tâches. `mark` est un sommet, pas un indice de
// marque. Utilisé à la fin d'une itération et au retour d'une fonction
// non-fuyante.
void agni_stack_reclaim(uint64_t mark) {
    AgniStack* st = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (mark > st->top) {
        agni_panic("Marque de récupération invalide (stack_reclaim)");
    }
    st->top = mark;
}
```

- [x] Déclarer `declare void @agni_stack_reclaim(i64)` dans
  `RUNTIME_DECLS` (`codegen.rs:10166-10209`), après `agni_stack_restore`.
- [x] Commenter qu'il ne touche ni à `scope_depth` ni aux tâches : c'est
  la différence avec `agni_stack_restore_on` (`runtime/runtime.c:555-575`).

**Critère d'acceptation.** Un test IR vérifie la déclaration.
`grep -n "agni_stack_reclaim" runtime/runtime.c src/codegen.rs` donne les
deux occurrences. `cargo test` reste vert.

## Étape 2 — Sonde de récupération et canal de hints

La sonde répond statiquement à : « si je rends la pile à la marque de
l'itération, une valeur allouée dans le corps peut-elle être lue après
l'itération ? ». Elle re-vérifie le corps comme un `क्षेत्र` (niveau + 1)
dans un contexte jetable.

- [x] Ajouter `#[derive(Clone)]` à `FnCtx` (`typechecker.rs:1583-1616` ;
  `CtxKind` est déjà `Clone`, `typechecker.rs:974`) et un champ
  `probing: bool` ; le `FnCtx` de sonde reprend les champs réels avec
  `summary: Summary::default()` et `probing: true`. Poser
  `probing: false` aux trois constructeurs existants
  (`typechecker.rs:2879`, `:3289`, `:7028`).
- [x] Ajouter `reclaim_loops: RefCell<HashSet<(String, Span)>>` au
  `TypeChecker`, sur le modèle de `proven_bounds`
  (`typechecker.rs:1692`, `(fn_key, span)` comme les bornes BCE), et
  `ReclaimHints { loops, functions }`. **Vider `reclaim_loops` à chaque
  tour du point fixe**, à côté des `clear()` de `symbols` et
  `proven_bounds` (`typechecker.rs:3074-3075`) : les résumés croissent
  de tour en tour, une sonde passée au tour 1 avec des drapeaux encore
  incomplets ne doit pas survivre au tour stable.
- [x] Dans `While` (`typechecker.rs:6715-6757`) et `For`
  (`typechecker.rs:6758-6863`), capturer l'`Env` **avant** le point fixe,
  faire la vérification réelle, puis sonder ce clone :
  - `While` : `check_condition` à `level + 1`, `refine_null`/
    `refine_bounds`, `check_block(body, …)` — miroir de
    `typechecker.rs:6736-6740` ;
  - `For` : ne pas re-vérifier l'itérable (évalué une fois, sous la
    marque). Réutiliser `loop_ty`/`loop_prov` de la vérification réelle,
    lier `var` dans l'`Env` de sonde avec `decl = probe_env.level`, puis
    `check_block(body, …)` — miroir de `typechecker.rs:6827-6857`.
- [x] Ne pas sonder si `cx.probing` (la boucle interne aura sa propre
  sonde lors de la vérification réelle), si `cx.is_task()`, ou si
  `expr_has_task_launch` (`typechecker.rs:1294-1370`) détecte
  `असमकालिक` dans la condition ou le corps. Les captures DS d'une tâche
  sont jointes au retour de la fonction, pas à l'itération. **Tout
  enregistrement de hint est conditionné à `!cx.probing`.**
- [x] Effets de bord : mémoriser `symbols.borrow().len()` et cloner
  `proven_bounds` avant la sonde, puis tronquer/restaurer après. La
  sonde rend un `bool` : `Ok(())` = récupérable, `Err(_)` = on ne marque
  pas, sans émettre le diagnostic. **À vérifier :** qu'aucun warning ne
  s'échappe de la sonde — aujourd'hui le seul `warn_at` du typeur est
  dans `check_dead_code` (`typechecker.rs:3343`, passe séparée à
  `:1795`, hors `check_block`), mais si un futur `warn_at` devient
  atteignable depuis `check_block`/`check_condition`, drainer/supprimer
  les warnings émis pendant la sonde (file globale `diag.rs:58-66`).
- [x] Filtre de coût : ne pas marquer une boucle qui n'alloue pas sur la
  pile commune au-dessus d'une marque. Une boucle arithmétique chaude ne
  doit pas payer un appel par tour. Implémenté par un balayage unique par
  corps (`AllocScan`) qui relève les allocations directes (builtin
  allouant, littéral composé, concaténation `+` dont un opérande est une
  chaîne — littéral, ou variable/champ/élément typé quand l'`Env` est
  disponible, déclaration DS) et les bords du graphe d'appels (fonctions
  par nom résolu, méthodes par nom : la table des méthodes builtin est
  fermée), puis une worklist « peut allouer » (`may_allocate`), linéaire.
  Une boucle dont toutes les allocations sont enfermées dans des
  `क्षेत्र` n'est pas marquée : leur sortie ramène déjà le sommet.
- [x] Après le point fixe (`typechecker.rs:3059-3153`), collecter les
  fonctions dont le résumé vérifie `!fresh && !leak_fresh &&
  !leak_args`, avec la clé codegen (`fn_key` ou
  `"Structure::méthode"`). **Itérer `program.functions` et
  `program.impls`** et lire `summary_of(Callee::Func(key) /
  Callee::Method(s_key, nom))` (`typechecker.rs:3155-3157`) : les
  résumés propres ne sont **pas** dans `self.summaries` — ils n'y sont
  rangés que si `s != Summary::default()` (`typechecker.rs:3098`,
  `:3126`), et `summary_of` rend le défaut pour une clé absente. Les
  clés sont celles du programme monomorphisé (le point fixe tourne
  après `monomorphize`, `compiler.rs:1029-1034`), donc les noms
  spécialisés concordent avec `current_fn_key` du codegen
  (`codegen.rs:3539`, `:3571`).
- [x] Étendre `CheckedInfo` (`typechecker.rs:845`) et `FrontendInfo`
  (`compiler.rs:980-984`) avec `ReclaimHints` ; mettre à jour
  `compiler.rs:411`, `:975`, `:1063`, `:1094-1114`, `:1132`,
  `lsp.rs:1681` (le LSP ignore les hints) et le helper de test
  `codegen.rs:10706` (`check_concrete_with_info`). Ajouter
  `CodeGen::set_reclaim_hints`, sur le modèle de `set_proven_bounds`
  (`codegen.rs:223-228`), et l'appeler aux trois sites de génération
  (`compiler.rs:414`, `:1070`, `:1141`).

**Critère d'acceptation.** Un test unitaire vérifie que :
`yavat (i < n) { mana s = vakya_sankhya(i); }` est marquée ;
`yavat (i < n) { outer = vakya_sankhya(i); }` ne l'est pas ;
`yavat (i < n) { kshetram { … } }` reste marquée si le corps passe ;
une boucle avec `असमकालिक` ne l'est pas. `regex_find` garde ses drapeaux
(D6) et `regex_var.ag` n'est pas marquée (argument DS extérieur) ;
`vakya.ag` et `regex.ag` (arguments littéraux) le sont. Les tests
`escape_*` et `test_a4_*` restent verts.

## Étape 3 — Récupération des boucles `यावत्` / `प्रति`

- [x] Ajouter `reclaim_mark: Option<String>` à `LoopLabels`
  (`codegen.rs:53-67`). Le registre est créé une fois, dans le bloc
  courant avant la boucle : `%m = call i64 @agni_stack_used()`. Il n'est
  rempli que si le hint `(current_fn_key, stmt.span)` est présent.
- [x] `While` (`codegen.rs:4786-4827`) : émettre la marque **avant** le
  premier `br label %while.cond` (`codegen.rs:4791`), pour couvrir les
  allocations de la condition à chaque tour. Attention au séquencement
  LLVM : `LoopLabels` n'est poussé qu'à l'entrée du corps
  (`codegen.rs:4804-4810`), après le test — garder le registre dans une
  variable locale du handler et le verser dans `LoopLabels` au push.
- [x] `For` (`codegen.rs:5948-6269`) : émettre la marque **après**
  l'évaluation de l'itérable/`Range` et l'installation compteur/borne
  (`codegen.rs:6108-6116`), juste avant le premier
  `br label %for.cond` (`codegen.rs:6118`) ; les allocations de
  l'itérable restent sous la marque. `generate_for(var, iter, body, …)`
  ne reçoit pas le `stmt` (`codegen.rs:4829`, `:5948`) : lui passer
  `stmt.span` (paramètre supplémentaire) pour le lookup du hint —
  c'est le même span que le typeur enregistre (`typechecker.rs:6833`).
- [x] Fin de corps (`!body_term`, `codegen.rs:4814-4816` /
  `:6213-6215`) : après `emit_growable_restores(growable0, out)`,
  appeler `agni_stack_reclaim(mark)`, puis brancher vers le test
  (`cond_lbl` pour `यावत्`, `inc_lbl` pour `प्रति`).
- [x] `पुनः` (`codegen.rs:4846-4871`) : après `emit_stack_restores` et
  `emit_growable_restores`, appeler `agni_stack_reclaim(mark)`, puis
  brancher vers `loop_info.cond_label`. Pour un `प्रति`,
  `cond_label` est `inc_lbl` (`codegen.rs:6204`), pas `for.cond` :
  récupérer avant le branchement à `inc_lbl` est donc correct tel quel.
- [x] `त्यज` : après les mêmes restaurations, brancher vers `end_lbl`
  sans appel explicite ; le bloc `end_lbl` récupère une fois, ce qui
  couvre la condition fausse (`codegen.rs:6155-6157`), le dernier tour
  inclusif (`codegen.rs:6252-6254`) et `त्यज`. L'appel y est idempotent
  (`mark == top` possible).
- [x] Ne pas changer les commentaires de `codegen.rs:4818-4823` et
  `:6216-6218` : la récupération ne libère pas les identifiants de piles
  propres, elle ne touche qu'au sommet commun.
- [x] Vérifier l'imbrication : chaque boucle a sa marque ; l'interne
  récupère au-dessus de l'externe. Un `क्षेत्र` du corps est refermé par
  `emit_stack_restores` avant l'appel.

**Critère d'acceptation.** `vakya.ag` et `regex.ag` affichent `0` en
`-O0` et `-O2` ; les témoins `क्षेत्र` restent à `0` ; `once.ag` reste à
`22` tant que l'étape 4 n'est pas faite. Un test IR vérifie l'appel dans
le bloc de sortie et sur le chemin `पुनः`, et son absence dans une
boucle non marquée ou avec `असमकालिक`. Une boucle avec `त्यज`/`पुनः` et
une allocation par tour affiche `0`.

## Étape 4 — Épilogue des fonctions non-DS et non-fuyantes

- [x] Ajouter `reclaim_top: Option<String>` au `FnCtx` codegen
  (`codegen.rs:95-135`, init. `None` dans `FnCtx::new`, `:146`). Dans
  `emit_function_in_ctx` (`codegen.rs:3458-3510`), **seulement si
  `self.ctx.kind == FnKind::Normal`**, mémoriser le sommet d'entrée
  après l'initialisation de `main` (`agni_init`/`agni_set_args`,
  `codegen.rs:3470-3476`) et avant `contains_async`/`prologue` :
  `%entry.top = call i64 @agni_stack_used()`, rangé dans
  `ctx.reclaim_top` ; si le retour porte du DS, réutiliser ce registre
  pour `ctx.fn_entry` (avec `marks0`), comme aujourd'hui
  (`codegen.rs:3480-3486`). Ne rien émettre pour `FnKind::Main` ni
  `FnKind::Task`.
- [x] Calculer, sous la même garde `FnKind::Normal`,
  `ctx.reclaim_epilogue = hints.functions.contains(current_fn_key) && !ty_holds_ds(ret_type)`.
  `current_fn_key` est déjà posé pour les fonctions (`codegen.rs:3571`)
  et les méthodes (`codegen.rs:3539`), mais **pas** réinitialisé pour
  un corps de tâche : `emit_function(FnKind::Task, …)` est appelé au
  milieu de la fonction parente (`codegen.rs:6546-6550`) et hérite de
  sa clé — sans la garde `kind`, un corps de tâche d'une fonction
  propre récupérerait à tort. `main` est en outre déjà hors périmètre
  : le processus sort après son `ret`.
- [x] Dans `emit_return` (`codegen.rs:3705-3885`), insérer l'appel dans le
  chemin final, après `emit_stack_restores(0)`,
  `emit_growable_restores(0)` et `emit_frame_pop`, juste avant `ret` :

```text
  call void @agni_stack_reclaim(i64 %entry.top)
```

  Ne pas l'insérer dans les chemins de promotion DS
  (`codegen.rs:3810-3873`) : la promotion a déjà ramené le résultat à
  `entry_top` et tronqué le reste ; récupérer à `entry_top` libérerait le
  résultat promu.
- [x] Vérifier `Shunyam`, méthodes et `export` : `FnKind::Normal`, ils
  passent par `emit_return` ou la promotion. `main` (`FnKind::Main`) et
  les tâches (`FnKind::Task`) n'ont ni `reclaim_top` ni épilogue. Le
  retour long non-DS passe par le chemin final (la valeur rendue est
  copiée dans le tampon de transport, `codegen.rs:3648 sqq.`) ; vérifier
  qu'un déroulage longue distance depuis une fonction propre ne laisse
  pas de valeur vivante au-dessus de `entry_top`.

**Critère d'acceptation.** `once.ag` affiche `0` en `-O0` et `-O2`. Une
fonction qui rend une `वाक्यम्` et l'affiche garde sa sortie intacte
(aucun appel dans la fonction DS). Un callee qui range une allocation
fraîche dans une `श्रेणी` reçue
(`remplir(a: shreni[vakyam]) { a[0] = "x" + "y"; }`) garde `"xy"` après
le retour : `leak_fresh` interdit l'épilogue. Un test IR vérifie la
présence de l'appel dans une fonction propre non-DS et son absence dans
une fonction qui rend un `vakyam`.

## Étape 5 — Tests de preuve, de sûreté et de non-régression

- [x] Programmes `tests/programs/run/` (format : `tests/e2e.rs:1-20`) :
  `reclaim_loop_vakya.ag` (0), `reclaim_loop_regex.ag` (0),
  `reclaim_loop_kshetra.ag` (0), `reclaim_epilogue_once.ag` (0),
  `reclaim_loop_jumps.ag` (0, avec `त्यज`/`पुनः`), `reclaim_return_ds.ag`
  (sortie textuelle intacte), `reclaim_leaky_arg.ag` (`xy`).
- [x] Tests unitaires codegen : présence/absence de
  `@agni_stack_reclaim` selon les hints ; `%entry.top` dans les
  fonctions `FnKind::Normal` et son absence dans `main` et dans un corps
  de tâche d'une fonction propre (garde `kind`, D5) ; absence dans les
  chemins de promotion DS.
- [x] Tests unitaires typeur : marquage des boucles ; non-marquage avec
  `Async`, argument DS extérieur, store dans un objet extérieur ;
  non-régression des tests d'échappement.
- [x] Mesurer `benches/` avant/après. Si une boucle arithmétique chaude
  régresse, renforcer le filtre de coût de l'étape 2 ; documenter toute
  régression acceptée.
- [x] Vérifier qu'aucun chemin nouveau n'appelle `agni_stack_restore` :
  il ne doit apparaître que dans les `क्षेत्र` et les restaurations de
  sortie existantes.

**Critère d'acceptation.** Toutes les sorties du tableau « Preuves » sont
conformes en `-O0` et `-O2` ; `regex_var.ag` reste à 2 040 000 et son
refus `kshetra` est inchangé. `cargo test`, `cargo fmt --check` et
`cargo clippy --all-targets -- -D warnings` sont verts. Les programmes
`panic/` et `fail/` existants ne changent pas.

## Étape 6 — Documentation et clôture

- [x] `docs/CORRECTIONS.md` §7 (lignes 62-69) : remplacer « **Reste** »
  par le résultat mesuré (trois programmes à 0, limite `regex_var`
  explicitée), sans réécrire l'historique.
- [x] `docs/CORRECTIONS.md` P31b (lignes 1057-1065) : le commentaire
  « 5 000 appels laissent 1,3 Mo » devient « 0 » ; garder le programme
  comme test de non-régression.
- [x] `TODO.md` : ne pas changer le nombre de lignes. Pour un pointeur
  vers ce plan, modifier seulement le texte d'une ligne existante (141
  ou autre) sans ajouter de ligne.
- [x] Remplir le « Bilan » avec le commit de clôture, les mesures, les
  tests et les points restants.

**Critère d'acceptation.** `wc -l TODO.md` vaut toujours 468 ;
`CORRECTIONS.md` ne contient plus « Reste : fuite de pile de données par
appel » ; le « Bilan » est rempli ; `git status` ne montre que les
fichiers attendus.

## Alternatives écartées

- **Récupération par instruction.** Une marque par instruction ne peut
  pas fonctionner sans analyse de vie : la valeur de `mana s = f();` est
  lue par l'instruction suivante. Si on rend à la marque suivante, les
  allocations précédentes sont en dessous et ne sont jamais libérées ;
  si on rend à la marque de boucle, on libère des valeurs encore lues.
  Une instruction sautée ou finale ne rend jamais sa marque.
- **`agni_stack_restore`.** Il dépile les marques et joint les tâches
  (`runtime/runtime.c:555-575`) : jointure implicite à chaque tour et
  fermeture de `क्षेत्र` encore actifs. `agni_stack_reclaim` ne touche
  qu'au sommet.
- **`क्षेत्र` imposé au source.** Les témoins mesurent 0, mais le
  `क्षेत्र` explicite est refusé dès qu'une méthode reçoit le motif
  (`regex_var_kshetra.ag`) et oblige l'utilisateur à connaître la
  frontière de vie. `CORRECTIONS.md:67-69` l'écarte déjà.
- **Programme global réutilisé.** Écarté par `CORRECTIONS.md:68-69` :
  course entre tâches, pas de règle de possession.

## Risques et points à vérifier

- **Résumés conservateurs (D6).** `regex_find` est marqué
  `leak_fresh`/`leak_args`, probablement à cause des appels de méthodes
  sur un `इदम्` local (`idam.tmp_lo = []`, `std/regex.ag:491-492`) et de
  la propagation des drapeaux, pas parce qu'il range réellement dans un
  argument. La sonde refuse donc `regex_var.ag`. La cause exacte reste
  **à vérifier** ; le raffinement `इदम्`/arguments est un plan séparé.
  Vérifier aussi la sonde minimale `rupam P { … }` +
  `idam.champ.yojaya(v)` refusée dans un `क्षेत्र` : `v` porte-t-il du DS
  (refus correct) ou le drapeau est-il trop grossier ?
- **`entry_top` et le prologue.** La marque n'est prise que pour
  `FnKind::Normal`, après `agni_init`/`agni_set_args` (cas `main`
  historique du bloc, `codegen.rs:3470-3476`), avant `prologue`.
  Vérifier en IR qu'elle domine tous les `ret` et qu'aucune allocation
  de paramètre utilisée après le retour n'est libérée. Les paramètres
  sont des vues de l'appelant ou des copies locales ; aucun stockage de
  l'appelant ne doit être au-dessus de la marque. Point critique :
  `current_fn_key` n'est pas réinitialisé pour un corps de tâche
  (`codegen.rs:6546`) — la garde `kind == FnKind::Normal` est la seule
  protection, la couvrir par un test IR explicite.
- **Double récupération.** `त्यज` branche vers `end_lbl`, qui récupère ;
  ne pas récupérer aussi explicitement dans `त्यज`. `end_lbl` peut être
  atteint avec `top == mark` : le helper refuse seulement `mark > top`.
- **Sonde et effets de bord.** `check_block` remplit `symbols` et
  `proven_bounds` via `RefCell` ; tronquer/restaurer avant de rendre la
  main, sinon le LSP voit des symboles en double et le codegen des bornes
  fictives. Un test du nombre de symboles le vérifie. **À vérifier :**
  la sonde ne doit pas non plus laisser de warning dans la file globale
  (`diag.rs:58-66`) ; aujourd'hui `check_dead_code`
  (`typechecker.rs:1795`, `:3343`) est la seule source de `warn_at` et
  elle est hors sonde, mais un test doit le verrouiller.
- **Point fixe et hints.** Vider `reclaim_loops` à chaque tour
  (`typechecker.rs:3074-3075`) : sinon un hint passé avec des résumés
  encore incomplets (drapeaux `leak_*` pas encore levés) survivrait au
  tour stable et rendrait une boucle que le tour final refuse.
- **Tâches.** Une boucle avec `असमकालिक` est exclue ; une boucle dans une
  tâche (`cx.is_task()`) aussi (la pile de la tâche est libérée à sa fin,
  les captures DS sont `EXTERN`). Vérifier que les tests de tâches ne
  changent pas.
- **Coût.** Un `agni_stack_reclaim` par tour et un `agni_stack_used` par
  boucle. Le filtre de coût doit éviter les boucles purement
  arithmétiques ; mesurer `benches/` et les benchmarks Agni-contre-Agni.
- **Extern et builtins.** L'épilogue suppose qu'un appel externe ne range
  pas une allocation DS dans un objet global ou un argument sans règle
  d'échappement. C'est le contrat actuel des `extern fn`
  (`TODO.md:316-317`) ; le plan ne le change pas, mais le noter si un cas
  concret apparaît.
- **Conservatisme assumé (récupérations perdues, jamais un danger).**
  La sonde refuse : (1) toute valeur DS rangée dans un emplacement
  extérieur à l'itération, même quand elle pointe déjà dehors
  (`outer = param`) — faute de distinguer son stockage de la conversion
  tranche→`vakyam` au stockage ; (2) tout appel à un appelé aux
  `push_fields`/`shrink_fields` non vides ou `unknown_mut` (appel
  indirect), même quand le receveur et les arguments sont locaux à
  l'itération ; (3) toute boucle contenant `असमकालिक` ou un
  `yojaya`/`resize` direct sur une racine extérieure. Au niveau
  fonction, la concaténation `variable + variable` n'est vue que pour
  les boucles (l'`Env` y est disponible) : une fonction dont c'est la
  seule allocation n'a pas d'épilogue.

## Critères de clôture

- [x] `vakya.ag` = 0, `regex.ag` = 0, `once.ag` = 0, témoins `क्षेत्र` = 0,
  en `-O0` et `-O2`.
- [x] `regex_var.ag` = 2 040 000 (vague 1), refus `क्षेत्र` inchangé ;
  limite écrite dans `CORRECTIONS.md`.
- [x] Aucun `agni_stack_restore` ajouté ; `agni_stack_reclaim` est le seul
  nouvel appel runtime.
- [x] Une boucle avec `असमकालिक` n'émet aucune récupération.
- [x] Une fonction qui rend un DS et une fonction qui range une allocation
  fraîche dans un argument gardent leurs valeurs (tests de sûreté).
- [x] `cargo test`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` verts.
- [x] `TODO.md` fait toujours 468 lignes ; `CORRECTIONS.md` §7 est à jour.
- [x] Le « Bilan » est rempli.

## Bilan

> **Bilan (base `a8a22ff`, clôture sur l'arbre de travail).**
>
> - **Livré** : `agni_stack_reclaim` (runtime + déclaration LLVM) ;
>   sonde du typeur à `level + 1` avec hints `(fn_key, span)` vidés à
>   chaque tour du point fixe, canal `CheckedInfo`/`FrontendInfo`
>   étendu (`ReclaimHints`) jusqu'aux trois sites de génération ;
>   récupération en fin de corps, sur `पुनः` et en sortie de boucle
>   (`यावत्`/`प्रति`, `stmt.span` passé à `generate_for`) ; épilogue
>   des seules fonctions `FnKind::Normal` propres (`ctx.reclaim_top`),
>   jamais dans les promotions DS ni dans les corps de tâche.
> - **Mesures** : `vakya.ag` 479 998 → 0 ; `regex.ag` 2 360 000 → 0 ;
>   `once.ag` 22 → 0 (O0 et O2) ; témoins `क्षेत्र` toujours 0 ;
>   `regex_var.ag` 2 040 000 inchangé (D6), refus `क्षेत्र` inchangé.
>   A/B `benches/` (binaire release, min de 9 lancements entrelacés,
>   après revue) : `loop_arith` 288 → 275 ms, `string_concat` 80 → 27 ms,
>   `array_push` 143 → 144 ms, `scope_alloc` 96 → 98 ms ; motif
>   « fonction scalaire appelant une méthode triviale » : 246 → 251 ms
>   (le commit initial régressait à 617 ms, voir Revue).
> - **Tests ajoutés** : 9 programmes `tests/programs/run/reclaim_*.ag`
>   (+ `.stdout`, O0 et O2 via e2e) ; 2 tests typeur
>   (`test_reclaim_probe_marks_safe_loop_only`,
>   `test_reclaim_function_hints_follow_summaries`) ; 2 tests codegen
>   (`test_reclaim_loop_and_epilogue_ir` : boucle marquée/non marquée,
>   épilogue propre vs retour DS, corps de tâche sans récupération ;
>   `test_reclaim_export_reads_entry_top_after_init`) ; 1 test CLI
>   (`shared_library_export_epilogue_keeps_thread_globals`).
>   `cargo test` vert (382 tests unitaires + 23 CLI + e2e),
>   `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings`
>   propres.
> - **Inattendus** : deux trous de sûreté trouvés par les tests
>   existants (`dictionary`, `dictionary_str` en O2) et couverts dans
>   la sonde : (1) la conversion tranche→`vakyam` au moment d'un
>   stockage dans un conteneur extérieur alloue au-dessus de la
>   marque avec une provenance externe — la sonde refuse donc tout
>   stockage DS vers un emplacement survivant (`store_check`, mode
>   sonde) ; (2) `yojaya`/`resize` (directs ou via un appelé aux
>   `push_fields`/`shrink_fields` non vides, `unknown_mut` inclus)
>   peuvent ranger un backing neuf de pile commune dans l'objet de
>   l'appelant — refusés par la sonde (`check_leaky_call` + garde AST
>   sur les racines extérieures) et exclus des épilogues. Filtre fin
>   « peut allouer » transitif (point fixe `may_allocate`) : sinon
>   `loop_arith` payait un épilogue par appel scalaire (+130 %) et
>   `regex_find` (retour scalaire, temporaires internes) n'était plus
>   récupérée.
> - **Revue des quatre commits initiaux** (`f899f51`…`ed96bf9`), corrigée
>   dans un cinquième : (1) **régression de sûreté** — le sommet d'entrée
>   d'une fonction `export` était lu avant son prologue, donc avant
>   `agni_init()` et les initialiseurs de globales du thread hôte : sur
>   un thread C neuf, l'épilogue libérait la globale au premier retour
>   (mesuré : `11033 1033 1033` au lieu de `11033 ×3`) ; lu maintenant
>   après le prologue, test CLI de non-régression. (2) **Régression de
>   performance** — toute méthode utilisateur hors de la liste des
>   accesseurs était supposée allouer, donc un épilogue (deux appels
>   runtime) sur toute fonction scalaire en appelant une, inliné dans
>   les boucles chaudes : +150 % sur le motif ; les méthodes se résolvent
>   maintenant par nom dans le graphe d'appels. (3) **Précision** — la
>   concaténation avec une variable n'était pas reconnue comme
>   allocation (640 001 octets pour 40 000 tours) ; reconnue via le type
>   des opérandes. (4) Récupération redondante quand toutes les
>   allocations du corps sont dans des `क्षेत्र` (`scope_alloc` +19 %
>   → neutre). (5) `compute_may_allocate` en worklist linéaire, plus de
>   clone du corps pour détecter `असमकालिक`, `CheckedInfo`/
>   `FrontendInfo` en structs nommées, docs rattachées à la bonne
>   fonction.
> - **Reste** : raffinement des résumés `इदम्`/arguments pour
>   `regex_var.ag` (plan séparé, D6) ; cas `rupam` + `yojaya` à
>   vérifier ; conservatisme listé ci-dessus (« Risques »).
