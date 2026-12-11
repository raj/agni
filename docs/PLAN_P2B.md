# PLAN_P2B — Références optionnelles `T?`

Vague suivante du niveau **P2** ([`TODO.md`](../TODO.md) ligne 228) : les
références optionnelles nullables à coût nul, « inutilisables sans
rétrécissement statique préalable ». Elle fait suite à
[`PLAN_P2A.md`](PLAN_P2A.md) (racines, §9.5, `extern fn`) et reprend ses
règles de travail : chaque étape se termine par `cargo test`,
`cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` verts ;
fixtures `run/` vérifiées à `-O0` et `-O2` octet pour octet ; fixtures
`fail/` avec `.err` exact ; un commit par sous-étape, messages
`type(portée): …` en français.

## Décisions

- **D1. Représentation.** `Type::Ref` gagne un champ `optional: bool`.
  `T?` est une référence ordinaire dont la valeur peut être l'adresse 0 :
  même type LLVM (pointeur), même layout, même provenance/racine
  (`null` a une provenance vide et aucune racine). Affichage : `T?`,
  `const T?`.
- **D2. Syntaxe.** Suffixe `?` dans la grammaire des types, composable
  avec `&` : `T?`, `T&?` et `const T?` ont le même sens. Littéral `null`
  (mot-clé `null` / `रिक्तम्`) : valeur d'une référence optionnelle,
  sans type propre — il ne se type que contre un type attendu.
- **D3. Rétrécissement (vague 1).** Un état de flot `nonnull` est porté
  par `VarInfo` : vrai après une initialisation ou un `.=` certainement
  non nul (`&place`, variable déjà rétrécie, appel rendant un `T&`), et
  dans les branches raffinées par une condition `x == null` /
  `x != null` (branche `तर्हि`/`अन्यथा`, corps de `यावत्`, et sortie
  abrupte : après `si (x == null) { … return … }`, `x` est rétréci).
  Les jointures de flot font le ET des états (conservateur). Hors vague 1 :
  rétrécissement sur les champs (`b.r != null`), dans `परीक्ष`, et le
  typage sensible au flux général (TODO ligne 255, item distinct).
- **D4. Usages.** Sans rétrécissement, une `T?` peut être comparée à
  `null` (`.==` / `!=`), rangée, passée ou rendue *comme* `T?`, et
  réassignée par `.=`. Tout déréférencement transparent est refusé sans
  preuve `nonnull` : accès champ/indice, écriture au travers (`=`,
  op=), méthode, opérande arithmétique. Passer/rendre/ranger une `T?`
  dans un emplacement `T&` non optionnel exige la même preuve.
- **D5. Frontières.** À la frontière C (`extern fn`), le drapeau
  optionnel est ignoré en vague 1 : le pointeur est transmis tel quel
  (il peut donc valoir NULL côté C, assumé et documenté).

## Étapes

### I — Syntaxe, type et littéral `null`

- [x] Jeton `?` ; suffixe optionnel dans `parse_type` (`T?`, `T&?`,
  `const T?`) ; `Type::Ref.optional` propagé à tous les sites
  (`optional: false` partout où le type n'est pas écrit avec `?`).
- [x] Mot-clé `null` / `रिक्तम्`, `ExprKind::Null` ; parseur en position
  d'expression primaire.
- [x] Typeur : `null` accepté seulement contre un type attendu `T?`
  (`check_expr_as` et sites d'affectation) ; erreur dédiée contre `T&`
  ou un type non-référence ; validation des types `T?` (pointeur de
  pointeur toujours refusé, `T?&` refusé par la même règle).
- [x] Codegen : `null` émis comme pointeur nul au type attendu.
- [x] Tests parseur/typeur ; commit.

### II — Usages de base et codegen

- [x] Déclarer, ranger, passer et rendre des `T?` (variables, champs,
  paramètres, retours, éléments) ; `.=` avec `null` et réciproquement.
- [x] Fixtures `run/` : stockage de `null`, retour conditionnel de `T?`,
  comparaison à `null` ; socket `T?` depuis une fonction externe
  (sonde seulement, D5).
- [x] Suite verte ; commit.

### III — Rétrécissement statique

- [x] `VarInfo.nonnull` : initialisation/`.=` certainement non nuls,
  refinements de condition (`== null` / `!= null`, des deux côtés de
  l'opérateur, variable seule en vague 1), propagations par jointure
  (ET), sortie abrupte (`if (x == null) { return … }`).
- [x] Refus des déréférencements non prouvés (champ, indice, écriture
  au travers, op=, méthode, binaire) avec diagnostic nommant la variable
  et le test manquant ; refus `T?` vers `T&` sans preuve.
- [x] Fixtures : matrice `run/` (branche positive, sortie abrupte,
  `.=` non nul, boucle) et `fail/` (usage nu, branche négative, `T?`
  passé à un paramètre `T&`, jointure perdant la preuve, champ non
  rétréci en vague 1).
- [x] Suite verte ; commit.

### IV — Clôture

- [x] `docs/reference.html` : section « Références optionnelles `T?` »
  (syntaxe, `null`, rétrécissement vague 1, limites) + annexe mots-clés.
- [x] TODO ligne 228 cochée (note : rétrécissement de flot général et
  champs → item typage sensible au flux) ; FAQ si utile.
- [x] Suite complète finale ; bilans remplis.

## Hors périmètre

- Typage sensible au flux général (TODO 255) : propagation par
  affectations, `assert`, `guard`, propositions composées.
- Rétrécissement sur champs/éléments et dans `परीक्ष`.
- `T?` comme type de tâche/canal, `extern` dédié `T?` (D5).

## Bilan

> **Bilan de la vague P2B (rempli en clôture, commit de base `6bb406f`).**
>
> - **Tests** : 291 → 294 (unitaires 268 → 271 : +2 à l'étape I, +1 à l'étape III). **Fixtures** : 187 → 193 (`run/` 76 → 79, `fail/` 96 → 101).
> - **Livré** : `T?`/`T&?`/`const T?`, littéral `null`/`रिक्तम्` typé par contexte, comparaisons à `null` (`.==` et `==`), rétrécissement de flot vague 1 (variables, deux sens de test, sortie abrupte, jointure en ET), matrice complète de refus.
> - **Inattendus** : (1) un segfault de `r == null` — le codegen déréférençait le désigné pour `==` ordinaire ; corrigé (comparaison de pointeurs) et verrouillé par la fixture ; (2) `.=` sur un champ reste refusé (« variable attendue ») — limitation préexistante de l'étape 9, hors vague ; (3) la garde provisoire de l'étape I (tout déréférencement refusé) a permis de committer du code sain à chaque sous-étape.
> - **Reste** : typage sensible au flux général (TODO ligne suivante), rétrécissement sur champs et dans `परीक्ष`, `.=` sur champs.
