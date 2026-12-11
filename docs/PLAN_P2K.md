# PLAN_P2K — `परीक्ष` avancé : motifs par référence et déconstruction

Reste P2 de l'item TODO ligne 248 : matching par référence
(`&` / `const &`) et déconstruction directe de champs dans les motifs.

## Décisions

- **D1. Syntaxe.** `&motif` et `const &motif` (préfixes d'atome de
  motif) ; `Nom { champ: motif, … }` pour la déconstruction de
  structure (nom éventuellement qualifié ou générique `Boite<T> { … }`).
  Nouveaux motifs AST : `Ref { inner, is_const }`,
  `Struct { name, type_args, fields }`.
- **D2. Sémantique (vague 1).** Les scrutinees `T&`/`T?` sont
  **déréférencés automatiquement** (ergonomie comme ailleurs) : un motif
  sans `&` sur une référence voit le désigné ; `&motif` explicite la
  traversée (une couche par `&`, au plus le nombre de couches du
  scrutinee). Les liaisons sont des **copies par valeur** (payloads et
  champs copiés dans le bras, comme la liaison de variante existante) —
  la constance du `&` est documentaire en vague 1. Un motif `&` sur une
  valeur non-référence est une erreur.
- **D3. Optionnelles.** Sur un scrutinee `T?`, les bras ne correspondent
  que si la valeur est non nulle (test `null` en tête, avant tout
  déréférencement) ; l'exhaustivité exige donc un joker (le cas `null`
  n'a pas de motif dédié en vague 1).
- **D4. Structures.** Un bras structure est **total** si tous ses
  sous-motifs de champs le sont (champs omis = joker) ; le `परीक्ष`
  structurel exige un bras total. Liaisons interdites dans les
  alternatives `|` (même règle que les variantes). La déconstruction
  imbriquée (champ variante/structure) passe par la même récursion de
  liaison.

## Étapes

- [ ] Plan (ce commit).
- [ ] AST/parseur/résolution/monomorphisation pour les deux motifs.
- [ ] Typeur : normalisation du scrutinee (couches `Ref`), motifs `Ref`
  dans les branches enum/entiers existantes, branche structure
  (récursion de liaison, totalité), exhaustivité `T?`.
- [ ] Codegen : enum sur pointeur (+ test null), entiers sur référence
  optionnelle, branche structure en chaîne de tests avec liaisons.
- [ ] Fixtures : `run/pariksha_ref.ag` (`&`/`const &`, enum par référence,
  optionnelle + joker), `run/pariksha_struct.ag` (déconstruction,
  littéraux de champs, imbriqué) ; `fail/` : `&` sur non-référence,
  structure non exhaustive, `T?` sans joker.
- [ ] Tests unitaires parseur/typeur ; docs (§9, TODO 248) ; bilan.

## Bilan

> À remplir en clôture.
