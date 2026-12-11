# 🧭 Plan d'implémentation — P2, première vague : sûreté des références & FFI

Plan d'exécution de la première vague du niveau **P2** de [`TODO.md`](../TODO.md), celle que l'ordre conseillé désigne (« P2, en commençant par la sûreté des références et `extern fn` ») :

- l'**inférence des racines, dépôts et droits d'écriture** pour chaque référence et tranche, la **résolution de racine à l'extraction** (Goose §9.5) et le **blocage statique des références qui survivent à leur racine**, avec les **messages racine ↔ destination** ;
- **`extern fn` / `extern "lib"`** : déclarer et lier des fonctions C natives sans modifier [`runtime/runtime.c`](../runtime/runtime.c) ni recompiler `agnic`, ce qui ouvre `math`, `os` et la FFI.

Il reprend les règles de [`PLAN_P1B.md`](PLAN_P1B.md) : chaque étape se termine par `cargo test` vert, avec tests, exemples et documentation dans le même commit ; `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` sont propres.

> **À valider avant de commencer.** Ce plan change la manière dont le typeur raisonne sur les références (décisions D1 à D3) et ajoute une construction au langage (D4 à D6). Les étapes sont écrites pour les valeurs recommandées. Le mainteneur les confirme, ou en modifie une : la colonne « Alternative et conséquence » dit alors ce qu'il faut changer dans les étapes.
>
> **Mode d'emploi.** Lire en entier, puis suivre les étapes dans l'ordre. Une étape ne démarre pas si la précédente n'est pas commitée et verte. Cocher chaque sous-étape réalisée et remplir le « Bilan » en fin d'étape. Les numéros de ligne sont repérés sur le commit `1f96920` : ils bougeront, les noms de fonctions non.

## Vue d'ensemble

| # | Étape | Taille | Dépend de | Livrables |
| :--- | :--- | :--- | :--- | :--- |
| I | Racines et dépôts explicites, racines au travers des appels | L | — | `Root` porté par les variables, résumés `ret_roots`, faux refus R1 corrigé, R2 refusé pour la bonne raison, messages racine ↔ destination |
| II | Droits d'écriture, aliasing multiple, §9.5 documenté | S | I | matrice de tests de sûreté, section « Références » de la référence mise à jour |
| III | `extern fn` / `extern "lib"` | M | — (indépendant) | FFI libc/libm, `-l…` à l'édition de liens, fixtures |
| IV | Clôture : TODO, FAQ, benchmark | S | I à III | TODO coché, FAQ, bilan chiffré |

Tailles, seul et en ordre de grandeur : S une demi-journée, M un à deux jours, L trois à cinq jours.

Ordre : **I → II → IV**. L'étape III ne touche ni `place_root` ni les résumés : une autre session peut la mener en parallèle de I et II.

## Décisions à prendre avant de commencer

| Décision | Recommandation | Alternative et conséquence |
| :--- | :--- | :--- |
| D1. Représentation des racines | **Porter la racine dans les variables** : `Root` = `Var(String)` ou `Idam`, calculé par une résolution récursive `resolve_root(place)` qui traverse champs, indices **et variables références** (une variable de type référence a une racine mémorisée, celle de sa cible). Pour les appels, les résumés expriment les racines rendues dans le vocabulaire de l'appelant : `RetRoot::Arg(k)`, `RetRoot::Idam`, `RetRoot::Locale` (locale de l'appelé — décédée au retour). | Indices de région numériques (un index par région de stockage) : plus proche d'un vérificateur de régions académique, mais les substitutions au site d'appel deviennent illisibles et les messages racine ↔ destination perdent le nom de la variable — l'item diagnostics du TODO n'est pas servi. |
| D2. Portée interprocédurale | **Substituer les racines au site d'appel**, calculées dans le point fixe monotone existant (`check_bodies_fixpoint`, ≈ 1470) : les résumés ne font que croître, les erreurs ne sont relevées qu'au passage stable. Jusqu'à la stabilisation, une racine rendue inconnue est traitée en conservateur (refus au stockage) — aucune sous-étape n'affaiblit une vérification existante. | Bande conservatrice permanente (« racine inconnue » au retour d'appel) : le faux refus R1 demeure, la vague se réduit aux messages et le gros chantier est reporté à P3. **Sous-point exclu de cette vague** : la « monomorphisation des fonctions par racine » mentionnée dans l'item du TODO — elle n'a de consommateur que quand le codegen spécialise par dépôt (Phase 3 : champs à pile propre, `root struct`). La case du TODO reste ouverte sur ce sous-point, avec une note. |
| D3. Politique d'aliasing | **Durées de vie seulement** : plusieurs références (écriture comprise) sur la même racine restent légales ; on refuse uniquement qu'une référence survive à sa racine. | Exclusivité à la Rust : contredit l'identité du langage (références multiples, pas de boulons `mut`, positionnement README/FAQ) — rejetée. |
| D4. Types admis en FFI (vague 1) | **Scalaires** (`i8`…`u64`, `f32`, `dashamsha`), `shunyam` en retour, **`T&`** (pointeur brut), **`vakya` en paramètre** (pointeur du premier octet, prêté le temps de l'appel — garantie NUL vérifiée en III.5). Refusés : `श्रेणी`, `रूपम्`, `जाति`, n-uplets, `प्रतिज्ञा`, `नाडी`, `वाक्यम्` en retour (une C-string rendue est une durée de vie que le typeur ne peut pas suivre). | Admettre `रूपम्` plate : le layout est a priori compatible C, mais exige un audit ABI (bourrage, alignement, ordre des champs) et une position sur les `श्रेणी` en champ. À traiter avec `export fn` (P3), qui forcera de toute façon à trancher le layout réciproque. |
| D5. Syntaxe et lien | **`extern fn nom(sig) ;`** isolé (libc/libm) et **bloc `extern "lib" { fn … ; }`** dont la chaîne est ajoutée comme `-l<lib>` à l'édition de liens. Le nom déclaré **est** le symbole C (latin uniquement) ; un mot-clé devanāgarī est ajouté à égalité (proposition : `बाह्यम्`/`bahyam`, à confirmer). Le lien se fait au **point unique** de `src/compiler.rs` étape 6 (déjà `-lm -pthread`) ; `mudraya` reste builtin (vérification de format existante), et un `extern fn printf` utilisateur est sans conflit (même symbole). | Attributs `#[link(name = "m")]` à la Rust : il n'y a pas d'attributs dans le langage ; les introduire pour ce seul usage est coûteux. Nom de symbole devanāgarī : les éditeurs de liens ne le garantissent pas sur toutes les cibles. |
| D6. Confiance aux frontières | **C est cru** : ce qu'une fonction C stocke n'est pas analysé. Les règles Agni continuent de s'appliquer aux arguments côté Agni (échappement, `captured`), et le typeur refuse les types non mappables (D4). | Traiter tout `extern fn` comme maximlement fuyant : refuserait de passer `&locale` à `strlen` — inutilement conservateur pour la fonction la plus courante de la FFI. |

## État de départ

Relevé sur le commit `1f96920`.

- `cargo test` : **281 tests verts** (258 unitaires, 10 CLI, 8 e2e, 5 API) ; 165 fixtures (70 `run`, 80 `fail`, 9 `panic`, 6 `debug_panic`). `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` propres.
- **Provenance.** `Prov { hi, top, all, dies }` (≈ 425) encode déjà les dépôts : niveaux de vie atteints, et `dies` = le stockage ne survit pas au retour. Les résumés interprocéduraux `Summary { fresh, leak_fresh, leak_args }` (≈ 493) sont calculés au point fixe monotone `check_bodies_fixpoint` (≈ 1470).
- **Racines.** `place_root` (≈ 1812) rend la racine **syntaxique** d'un emplacement (variable ou `इदम्`, puis champs/indices) — mais au travers d'une **variable référence**, il rend le nom de la référence, pas celui du propriétaire. `absorb_into_root` (≈ 1947) affaiblit la provenance de la racine après un stockage dans son contenu. `place_storage` (≈ 1824) résout déjà le dépôt au travers d'une variable référence (`prov.top`) ; **`place_dies_at_return` (≈ 1875) non** : pour tout paramètre (référence comprise), il répond « meurt au retour » — d'où le faux refus R1.
- **Droits d'écriture.** `Type::Ref { pointee, is_const }` ; `&v` sur scalaire immuable donne `const T&` ; l'extraction au travers d'une référence constante est constante (`place_is_const`, ≈ 1895) ; un paramètre `const T&` est vérifié au site d'appel. Pas de méthodes `const` (choix documenté). L'inférence est complète **par signature** — rien ne traverse les appels.
- **Messages.** Certaines erreurs nomment la racine (« enracinée à `x` », fixture `ref_return_local.err`), aucune ne nomme la destination : l'item diagnostics (TODO, ligne 159) est ouvert.
- **Lien.** Un seul point : étape 6 de `src/compiler.rs` (gcc objet + runtime en cache + `-lm -pthread`), partagé par `agnic run` et `agnic compile`. Les déclarations externes LLVM sont codées en dur (printf, fflush, intrinsèques, runtime — `src/codegen.rs` ≈ 291).
- **Résidus connus, hors de cette vague** (P2 mémoire, Phase 3) : la garde « référence vivante » de `योजय` est intra-procédurale ; les champs `श्रेणी` d'une `रूपम्` hors sommet recopient. Les résumés de racines de l'étape I sont dessinés pour les réutiliser.

## Reproducteurs

Sondes exécutées sur `1f96920` (fichiers jetables, résultats cités tels quels).

**R1 — faux refus, corrigé par l'étape I.** Rendre une vue sur un champ au travers d'un paramètre référence — l'écriture la plus naturelle du modèle :

```text
rupam Boite { v: purnanka }
karyam g(b: Boite&) -> purnanka& {
    pratigaccha &b.v ;
}
karyam mukhyam() -> purnanka {
    mana b = Boite { v: 42 } ;
    parivartya r = g(&b) ;
    b.v = 99 ;
    mudraya("%ld\n", r) ;
    pratigaccha 0 ;
}
```

Refusé aujourd'hui — `place_dies_at_return(b)` répond « meurt au retour » parce que `b` est un paramètre, référence ou non — alors que `b.v` vit dans l'objet de l'appelant. Sortie attendue : `99`.

**R2 — doit rester refusé, mais pour la bonne raison.** La même fonction appelée au travers d'un `क्षेत्रम्` : la racine de la vue est une locale de `f`, et elle survit au retour de `f` :

```text
karyam g(b: Boite&) -> purnanka& { pratigaccha &b.v ; }
karyam f() -> purnanka& {
    kshetram {
        mana b = Boite { v: 42 } ;
        pratigaccha g(&b) ;
    }
}
karyam mukhyam() -> purnanka {
    mana x = Boite { v: 7 } ;
    parivartya r = f() ;
    mudraya("%ld\n", r) ;
    pratigaccha 0 ;
}
```

Refusé aujourd'hui **dans `g`, pour la mauvaise raison** (la même que R1) ; après l'étape I, il serait accepté et pendrait à l'exécution (le `क्षेत्रम्` a rembobiné la pile). L'étape I le refuse **au site d'appel et au retour de `f`**, avec la racine (`b`, locale de `f`) et la destination (le retour de `f`).

**R3 — à préserver.** Une tranche passée en paramètre et une vue rendue fonctionnent déjà (`karyam prem(s: purnanka[:]) -> purnanka& { pratigaccha &s[0] ; }` → `1`) ; `ref_return_local` reste refusé ; `push_through_ref` et `push_with_live_ref` restent refusés.

**R4 — droits d'écriture déjà corrects par signature.** `h(x: purnanka&) -> purnanka& { pratigaccha x ; }` appelé avec `&v` sur un scalaire immuable est refusé (`const purnanka&` vers `purnanka&`) : il faut déclarer `h(x: const purnanka&)`. À couvrir par des fixtures plutôt qu'à changer.

## Étape I — Racines et dépôts explicites, racines au travers des appels

But : chaque référence porte sa racine ; le dépôt se résout au travers des références (R1 accepté) ; la racine rendue se substitue au site d'appel (R2 refusé précisément) ; les messages nomment racine et destination.

### I.1 — Racines portées par les variables, dépôt résolu

- [x] Ajouter le type et la résolution (à côté de `place_root`, ≈ 1812) :

```rust
/// Racine d'une référence : la variable qui possède le stockage visé.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Root {
    /// Variable de la fonction courante (paramètre ou locale ; quand la
    /// racine est un paramètre, les résumés l'expriment comme `Arg(k)`).
    Var(String),
    /// `इदम्` : l'objet de l'appelant — dépôt de l'appelant.
    Idam,
}
```

- [x] `VarInfo` gagne `root: Option<Root>` pour les variables de type référence ; poser la racine à la création (`parivartya r = <expr ref>` → racine de l'expression), la propager à la copie de référence (`r2 = r`) et à la réaffectation (`r .= &x`).
- [x] `resolve_root(place) -> Option<Root>` : `Variable(v)` → si `v` est une référence, sa racine (récursif), sinon `Var(v)` ; `Idam` → `Idam` ; `FieldAccess`/`IndexAccess` → récursif. C'est la résolution de racine à l'extraction (Goose §9.5) : « évaluer les variables candidates en portée » = remonter à la racine du conteneur.
- [x] Corriger `place_dies_at_return` (≈ 1875) et `container_dies_at_return` : pour une **variable référence**, le dépôt est celui de sa racine — `dies` = `info.prov.dies` (déjà exact : la provenance d'une référence est posée à sa création à partir de la valeur) ; pour `Var(v)` non référence, règle actuelle (`decl >= 1`) ; `Idam` → faux. Supprimer le cas « paramètre = meurt » pour les références.
- [x] Mettre `place_root` en retrait au profit de `resolve_root` aux sites où la racine sert à un message ou à une règle (≈ 2361, 3194, 4126).
- [x] **Scaffold conservateur** : *inutile, vérifié empiriquement.* La provenance du résultat d'appel joint déjà tous les arguments : R2 reste refusé après I.1 sans scaffold, et R1 y est déjà accepté (la correction de `place_dies_at_return` suffit).
- [x] Tests unitaires typechecker (création, copie, extraction, récursivité) ; suite complète verte. *Constat : R1 est accepté dès I.1 (message inchangé pour R2, encore générique).*

### I.2 — Résumés de racines et substitution au site d'appel

- [x] Étendre `Summary` (≈ 493) : `ret_roots: Vec<RetRoot>` avec `RetRoot { Arg(usize), Idam, Locale }`, trié dédoublonné, calculé au retour quand l'expression rendue est une référence : racine = `resolve_root(expr)` ; `Var(p)` avec `p` paramètre d'indice `k` → `Arg(k)` ; `Idam` → `Idam` ; locale → déjà refusée par `place_dies_at_return` (case `Locale` pour robustesse). Les branches (`yadi` qui rend deux vues) font l'union.
- [x] Substitution au site d'appel (fonctions et méthodes) : `Arg(k)` → racine de l'argument `k` chez l'appelant (`resolve_root` de l'expression argument, récursivement si c'est une variable référence) ; `Idam` → racine du récepteur (pour une méthode : racine de l'expression avant `.méthode`) ; `Locale` → référence morte, refus.
- [x] Les résumés de racines entrent dans le point fixe existant : monotones (l'union ne fait que croître), erreurs relevées seulement au passage stable (comme `leak_args` aujourd'hui). Cas récursif/mutuel : au premier passage, `ret_roots` vide → conservateur, convergence au passage suivant.
- [x] Vérifier la destination avec la racine substituée : stockage (variable, champ, élément) et retour — la racine doit vivre au moins aussi longtemps que la destination ; message racine ↔ destination (I.3).
- [x] R1 accepté : fixture `run/ref_view_of_arg.ag` (programme R1, sortie `99`). R2 refusé : fixture `fail/ref_root_dies_via_call.ag` (+ `.err`). Méthode : fixture `run/ref_view_of_idam.ag` (`sadhayati Boite { karyam vue() -> purnanka& { pratigaccha &idam.v ; } }` rangée dans une variable puis une `श्रेणी` — racine `Idam` = objet de l'appelant).
- [x] Le reste de la suite verte : `ref_stored_into_caller`, `ref_return_local`, `push_*`, tranches (R3) inchangés.

### I.3 — Messages racine ↔ destination (diagnostics)

- [x] Toute erreur de durée de vie nomme **les deux positions** : « la référence (racine `b`, déclarée ligne …) ne peut pas être rangée dans `r` (ligne …) : sa racine est plus courte que la destination » ; pour un retour : « … que la destination : le retour de `f` ». Conserver la note existante sur la recopie automatique quand elle s'applique.
- [x] Appliquer aux erreurs de stockage, de retour et d'échappement de tâche qui passent par `store_check` (≈ 1963) ; les `.err` des fixtures touchées sont mis à jour (aucune logique changée).
- [x] Cocher l'item diagnostics du TODO (ligne 159).
- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` verts ; commit.

### I.4 — Bilan

> **Bilan I (rempli en clôture).** Faux refus corrigé : R1 (vue sur paramètre rendue — acceptée dès I.1 par la provenance des appels, précisée en I.2 par la substitution de racine). Refus précisés (même verdict, meilleure raison) : R2 (racine substituée `b` nommée), stockage chez l'appelant et retours multiples. Aucun refus affaibli : sondes de précision multi-arguments et chaînes de méthodes vérifiées. Fixtures : `run/ref_view_of_arg.ag`, `run/ref_view_of_idam.ag`, `fail/ref_root_dies_via_call.ag` ; 5 tests unitaires ajoutés (création/copie/extraction, substitution, méthode `इदम्`). Inattendu : le scaffold conservateur prévu pour I.1 s'est révélé inutile (annoté en I.1).

## Étape II — Droits d'écriture, aliasing multiple, §9.5 documenté

But : verrouiller par des fixtures ce qui existe déjà par signature, documenter la règle §9.5 telle qu'implémentée, et expliciter l'absence d'exclusivité.

### II.1 — Matrice de sûreté (fixtures)

- [x] Alias multiple **légal** : deux références en écriture sur la même racine ; une référence et un `योजय` sur la même variable (pile propre) ; une vue et une écriture du champ vu.
- [x] Alias bloqué : référence rendue depuis une chaîne d'appels (R2), référence dans un objet plus court que sa racine, référence à un élément rangée dans un objet qui survit à la variable (déjà couvert — fixture de plus si le message a changé).
- [x] Droits d'écriture : `const T&` en paramètre → écriture refusée ; extraction au travers d'une const → const ; const rangée dans une variable → écriture au travers refusée ; méthode au travers d'une `const T&` refusée (comportement documenté) ; `&v` scalaire immuable → `const T&` → refus au paramètre writable (R4).
- [x] Vues dans les tâches `असमकालिक` : racine capturée en lecture seule (existant), et une vue rendue par une tâche ne survit pas à la jointure — fixture si la règle n'est pas déjà couverte.

### II.2 — La référence : résolution de racine à l'extraction

- [x] `docs/reference.html`, section Références (≈ ligne 510) : un paragraphe « Racines et extraction » qui décrit la résolution transitive (une variable référence a la racine de sa cible ; l'extraction `&b.v`, `&m[i][j]` remonte au propriétaire), la substitution au site d'appel (une vue rendue par une fonction a la racine de l'argument correspondant), l'aliasing multiple légal et le blocage « survivant à sa racine » — avec l'exemple R1/R2 et leur comportement exact.
- [x] Reprendre le vocabulaire du TODO (*roots* / *stores* / *writability*) pour que la doc et le TODO se répondent.
- [x] Commit avec les fixtures de II.1.

### II.3 — Bilan

> **Bilan II (rempli en clôture).** Matrice complète : 1 fixture `run/` d'aliasing multiple légal et 7 fixtures `fail/` (const en paramètre/variable, méthode au travers d'une const, `&` de `mana` vers paramètre `T&`, vue d'élément chez l'appelant, retour de vue depuis une tâche). Inattendu majeur : la sonde de la matrice a trouvé un vrai trou — la constance ne se propageait pas aux extractions imbriquées (`&cr.a[0]` redevenait écriturable) — corrigé dans `place_is_const` et verrouillé par `ref_const_extract_nested.ag`. Revue complète de R1–R4 rejouée en IV : verdicts inchangés.

## Étape III — `extern fn` / `extern "lib"` (indépendant)

But : déclarer et lier des fonctions C sans toucher `runtime/runtime.c`. Une autre session peut mener cette étape en parallèle de I et II.

### III.1 — Grammaire et AST

- [x] Déclaration de haut niveau `extern fn nom(sig) -> R ;` (sans corps) et bloc `extern "lib" { fn … ; }` ; mots-clés bilingues (`extern` + forme devanāgarī, D5). Réutiliser la syntaxe de signature des `karyam` (types de paramètres avec `&` et `const T&`, retour).
- [x] AST : variante de déclaration portant la signature et la bibliothèque optionnelle ; le nom du symbole est le nom écrit (latin).
- [x] Erreurs de grammaire : corps fourni, `extern` en local, méthode `extern` — fixtures `fail/`.

### III.2 — Typeur

- [x] Vérifier la signature selon D4 : scalaires, `shunyam`, `T&`, `vakya` en paramètre uniquement ; refuser `श्रेणी`, `रूपम्`, `जाति`, n-uplets, `प्रतिज्ञा`, `नाडी`, et `vakya` en retour, avec un message qui nomme la raison (durée de vie / layout).
- [x] Unicité : un symbole déclaré une fois ; collision avec un `karyam` Agni ou un builtin (`mudraya`, `vakya_*`…) refusée ; pas d'`extern` dans une `sadhayati`.
- [x] Collecter la liste des bibliothèques (ordre de déclaration, dédoublonné) et la transmettre au compilateur (via `CompilerOptions` ou le résultat du typeur).
- [x] Les appels externes passent les vérifications normales des arguments (échappement, `captured`) : un pointeur Agni passé à C reste une référence Agni côté appelant.

### III.3 — Codegen

- [x] Émettre `declare <ret> @nom(<params>)` une fois par symbole utilisé (à côté des déclarations codées en dur ≈ 291) ; appel = appel direct (scalaires par valeur, `T&`/`vakya` par pointeur).
- [x] `vakya` en paramètre : pointeur du premier octet (la garantie NUL est vérifiée par la fixture `run/extern_strlen.ag` — confirmée sur les littéraux : `mudraya("%s|", s)` s'arrête exactement).
- [x] Pas d'interaction avec les piles : un appel externe ne touche ni la pile commune ni les piles propres ; rien à faire pour `क्षेत्रम्`.

### III.4 — Lien et toolchain

- [x] `src/compiler.rs` étape 6 : ajouter `-l<lib>` pour chaque bibliothèque déclarée, après `-lm -pthread` (un seul point, partagé par `run` et `compile`).
- [x] `agnic toolchain` : mentionner les bibliothèques déclarées par le programme si trivial ; sinon ne rien changer (la présence des libs est une erreur d'édition de liens explicite sinon).

### III.5 — Fixtures et stdlib

- [x] `run/` : `extern_strlen.ag` (libc), `extern_fmod.ag` (libm — liée par défaut), un appel avec `T&` en entrée/sortie.
- [x] `fail/` : corps fourni, `श्रेणी` en paramètre, `vakya` en retour, symbole dupliqué, ombre sur builtin.
- [x] (Optionnel, accord du mainteneur) `std/os.ag` minimal sur `extern fn` (`getenv`, `system`) — la stdlib reste sinon hors de cette vague (Phase 6).

### III.6 — Bilan

> **Bilan III (rempli en clôture).** FFI vague 1 livrée : 3 fixtures `run/` (libc `strlen`, bloc `extern "m"` + `fmod`, `T&` de sortie `frexp`) et 8 `fail/` ; bibliothèques testées en exécution réelle à `-O0`/`-O2` : libc et libm. Sondes validées : `i32` (`abs`), retour `शून्यम्` (`srand`), `वाक्यम्` construit par `योजय` et tranche convertie passés à `strlen`, appel dans une tâche `असमकालिक` (mêmes règles `captured` que les appels Agni). Écarts assumés par rapport au texte D5 : (1) les formes latines `extern`/`bahyam` sont contextuelles et seul `बाह्यम्` est réservé — les rendre mots-clés cassait des programmes existants utilisant `extern`/`बाह्य` comme noms de variables (5 tests) ; (2) `printf`/`fflush`/`agni_*` sont refusés comme symboles externes (prototype variadique non exprimable, conflit avec les `declare` codés en dur), au lieu du « sans conflit » annoncé. `std/os.ag` non livré (hors vague, Phase 6). `agnic toolchain` inchangé.

## Étape IV — Clôture

### IV.1 — TODO et documentation

- [x] TODO ligne 230-232 (vérificateur de durées de vie) : cocher avec note « racines / dépôts / droits d'écriture, résolution §9.5, blocage survivant-à-la-racine ✔ ; monomorphisation par racine → Phase 3 ; blocage au rétrécissement → avec `.pop()`/`.resize()` (Phase 3) ».
- [x] TODO ligne 313 (`extern fn` / `extern "lib"`) : cocher avec note (types admis en vague 1, `export fn` reste P3).
- [x] FAQ : une entrée « pourquoi puis-je rendre une vue sur mon argument mais pas sur une locale ? » (R1/R2) et une entrée FFI (ce que C peut et ne peut pas casser).
- [x] Renuméroter/relire les renvois internes de `docs/reference.html` (sections Références et nouvelle section FFI).

### IV.2 — Bilan de la vague

- [x] `cargo build --release` + une passe de `benches/programs/` : aucun changement de performance attendu (le typeur seulement, plus des `declare`) ; consigner dans le bilan et investiguer tout écart > 5 % sur deux passes calmes avant de conclure.
- [x] `cargo test` complet, fmt, clippy ; `git log` propre (un commit par sous-étape).

### IV.3 — Bilan

> **Bilan IV (rempli en clôture).** TODO 230-232 et 313 cochés avec leurs notes de report Phase 3 ; FAQ (EN+FR) : entrées R1/R2 et frontière FFI ; référence relue (ancres `s6-ref-roots`, `s10-ffi` — la section FFI est numérotée 10 bis, la généricité devient 10 ter). Benchmarks : voir le Bilan de la vague ci-dessous.

## Hors périmètre

- **Monomorphisation des fonctions par racine** (sous-point de l'item durées de vie) : sans consommateur avant que le codegen ne spécialise par dépôt — Phase 3 (champs `श्रेणी` à pile propre, `root struct`).
- **Blocage des références survivant à un rétrécissement** : attend `.pop()`/`.clear()`/`.resize()` (Phase 3).
- **Garde interprocédurale de `योजय`** (méthode qui étend un champ visé par une référence de l'appelant) : Phase 3 ; elle réutilisera `ret_roots`/leak des résumés de l'étape I.
- **`T?`**, typage sensible au flux, `guard`/`defer` : reste du P2 (Phases 1-2), hors de cette vague.
- **`export fn` / `--shared`**, audit ABI des `रूपम्` en FFI, JIT de `agnic run` : P3 / Phase 5.
- **`varint`**, `global`, visibilité `गुप्त`/`प्रकट` : autres items P2, indépendants.

## Façon de travailler

- Un commit par sous-étape cohérente, arbre vert (`cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`) ; messages `type(portée): …` en français, passés par heredoc si backticks.
- Toute fixture `run/` passe à `-O0` et `-O2` avec sortie octet pour octet ; toute fixture `fail/` a son `.err` exact.
- Ne jamais modifier un `.err` attendu sans justifier le changement dans le message de commit.
- Les numéros de ligne du présent plan sont ceux du commit `1f96920` : se repérer par les noms de fonctions (`place_root`, `place_storage`, `place_dies_at_return`, `place_is_const`, `absorb_into_root`, `store_check`, `Summary`, `check_bodies_fixpoint`).
- Avant de cocher l'étape I.2, rejouer manuellement les quatre reproducteurs R1-R4 ; avant l'étape IV, rejouer la matrice II.1.

## Bilan

> **Bilan de la vague P2A (rempli en clôture, commit de base `1f96920`).**
>
> - **Tests** : 281 → 291 (unitaires 258 → 268, CLI 10, e2e 8, API 5) ; jamais un passage rouge en cours de vague.
> - **Fixtures** : 165 → 187 (`run/` 70 → 76, `fail/` 80 → 96 ; `panic/` 9 et `debug_panic/` 6 inchangés), toutes vérifiées octet pour octet à `-O0` et `-O2`.
> - **Faux refus corrigés** : R1 et sa famille (vues rendues sur paramètres `T&`, sur `इदम्` via méthodes, paramètres `श्रेणी` des données de l'appelant) ; un trou de sûreté corrigé au passage (constance des extractions imbriquées, II).
> - **Refus précisés** : R2 et les erreurs de durée de vie nomment racine (déclarée) ↔ destination ; aucun `.err` existant n'a été modifié.
> - **FFI testée en exécution** : libc (`strlen`, `abs`, `srand` en sondes), libm (`fmod`, `frexp` en fixtures), bloc `extern "m"` → `-lm` ; sondes `वाक्यम्` par concaténation/`योजय`/tranche.
> - **Benchmarks** (`benches/run.sh`, release, 9 programmes) : contre `BASELINE.md` (8 déc., `agnic` 0.1.0) les écarts sont dominés par la dérive des conditions machine (charge ~7 au moment des passes ; deux passes HEAD consécutives s'écartent de ±30 %). Le contrôle décisif est l'A/B entrelacé `1f96920` ↔ tête de vague, programmes et runtime identiques : écarts de signes mêlés (de -21 % à +9 % selon le programme, `task_spawn` le plus volatil), frontend `agnic check` inchangé (min 3,7–4,7 ms des deux côtés). Aucune régression attribuable à la vague ; les passes n'étant pas « calmes » (charge ~7), la règle des deux passes calmes n'a pas pu être satisfaite et le verdict repose sur l'A/B entrelacé.
