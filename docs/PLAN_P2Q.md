# PLAN_P2Q — Tableaux figés `T[]`

Item P2 du TODO (ligne 171) : tableau **dimensionné à la construction
puis figé**, en-tête `len` inline.

## Décisions

- **D1. Représentation.** `Type::FrozenArray(elem)` : poignée `i64*`
  (même LLVM que `श्रेणी[T]` ≡ `T[>..]`) vers une allocation de pile de
  données dimensionnée exactement à la construction
  (`[len][éléments…]`, préfixe identique à celui d'une `श्रेणी`).
  L'en-tête `len` est un `i64` comme partout dans le runtime
  (`agni_array_len`, promotion, copies) ; la forme `u32` de la ligne
  TODO est écartée en vague 1 — un en-tête `u32` exigerait des helpers
  runtime dédiés sans bénéfice mesuré (la poignée reste 8 octets).
- **D2. Création.** Littéral `[a, b]` et `[val; count]` contre cible
  `T[]` (toute longueur, compte runtime compris) ; conversions par
  copie exacte depuis toute la famille (`श्रेणी`, tranche, `T[k]`,
  `T[..k]`), et vers tranche (vue), `श्रेणी` et `T[..k]` (copies).
  `copy()` d'un `T[]` rend un `T[]`.
- **D3. Opérations.** *Figé = longueur* : `len()` et `cap()` (= la
  longueur), indexation par en-tête (lecture et écriture d'élément —
  le contenu reste mutable), tranches, itération `प्रति`, passage et
  retour par valeur (promotion comme une `श्रेणी`).
  `push`/`pop`/`clear`/`resize` sont **refusés au typage** avec un
  message dédié renvoyant à `श्रेणी`/`T[>..]`.
- **D4. Borne de vague.** Pas de `T[..]` (capacité runtime, ligne 173)
  ni de `T[>..<]` (ligne 175) ; un `T[]` n'est pas une constante
  `नित्यम्` initialisable ; pas d'en-tête `u32`.

## Étapes

- [ ] Plan (ce commit).
- [x] Type `FrozenArray` : layout (`ty.rs`), parseur suffixe `[]`,
  validation, conversions (`compatible`, `holds_ds`, littéraux),
  résolution et monomorphisation.
- [x] Typeur : indexation, itération, méthodes (`len`/`cap`,
  refus dédié de `push`/`pop`/`clear`/`resize`).
- [x] Codegen : poignée `i64*`, création exacte, conversions de
  famille, tranches/itérration/`u8`, promotion, `copy()`.
- [x] Fixtures : `run/frozen_array.ag` (littéral, répétition à compte
  runtime, conversion depuis `श्रेणी`, tranche, itération, écriture
  d'élément), `fail/` (`push` refusé, `pop` refusé), test unitaire
  typeur.
- [x] Docs : § Tableaux, TODO ligne 171, bilan.

## Bilan

> **Bilan T[] (rempli en clôture, commit de base `2e679eb`).**
>
> - **Tests unitaires** : 292 → 293. **Fixtures ajoutées** : `run/frozen_array.ag`, `fail/frozen_push.ag`, `fail/frozen_pop.ag`.
> - **Livré** : type figé `T[]` (poignée `[len][éléments…]` exactement dimensionnée) — littéraux/répétitions contre cible, conversions de famille par copie exacte, indexation et écriture d'élément, tranches, itération, `len`/`cap`, champ/paramètre/retour promus, `copy()` figé, génériques `T[]<T>` (et `T[..k]` génériques réparés au passage).
> - **Inattendus** : `BoundedArray` manquait aux récursions génériques de monomorphisation/résolution (ajouté avec `FrozenArray`) ; `try_shreni_convert` a dû être généralisé en conversions de poignées famille↔famille avec garde anti-identité.
> - **Reste** : `T[..]` capacité runtime (ligne 173), `T[>..<]` (ligne 175), en-tête `u32` éventuel.
