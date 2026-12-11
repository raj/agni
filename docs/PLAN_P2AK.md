# PLAN_P2AK — Combinateurs `Option`/`Result` dans `vikalpa.ag`

Complément stdlib (ligne 347, volet `exception` : les helpers de
propagation d'erreur en attendant `return ... from` P3) : les
combinateurs fonctionnels sur `Option<T>`/`Result<T, E>` existants,
via les fonctions d'ordre supérieur `vidhi` (P2 vague M).

## Décisions

- **D1. Option.** `map<U>(f: vidhi[T] -> U) -> Option<U>`,
  `filter(pred: vidhi[T] -> satyam) -> Option<T>`,
  `and_then<U>(f: vidhi[T] -> Option<U>) -> Option<U>`,
  `or_else(f: vidhi[] -> Option<T>) -> Option<T>` — méthodes
  génériques monomorphisées comme le reste de `vikalpa.ag`.
- **D2. Result.** `map<U>`, `map_err<F>`, `and_then<U>`,
  `or_else<F>` symétriques (succès et erreur transformés
  séparément, court-circuit sur l'autre branche).
- **D3. Borne.** Pas de `zip`/`flatten`/`expect` (panic propre
  impossible en Agni pur — `assert` couvre le besoin), pas de
  `try` syntaxique.

## Étapes

- [ ] Plan (ce commit).
- [x] `std/vikalpa.ag` : les huit méthodes dans les blocs
  `sadhayati` existants.
- [x] Fixture `run/option_combinators.ag` (map/filter/and_then/
  or_else sur présents et absents, lambdas et fonctions nommées,
  chaînes Result Ok/Err).
- [ ] Docs : § stdlib (lignes Option/Result du tableau), TODO
  ligne 347 annotée, bilan.

## Bilan

> À remplir en clôture.
