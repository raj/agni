# PLAN_P2AP — Helpers `expect`/`ok_or`/`unwrap_or_else` (volet exception)

Reste de la ligne TODO 347 (volet `exception`, helpers pour
`return ... from` P3) : les helpers de propagation d'erreur
classiques sur `Option<T>`/`Result<T, E>` dans `std/vikalpa.ag`,
en attendant le retour longue distance du langage.

## Décisions

- **D1. `expect`.** `Option::expect(msg) -> T` et
  `Result::expect(msg) -> T` : sur l'absence/l'erreur, affiche
  `msg` (`mudraya`) puis `nishchayam(mithya)` — panic runtime
  identifié par l'assertion, jamais de valeur fabriquée.
- **D2. Conversions.** `Option::ok_or(err) -> Result<T, E>`
  (paramètre valeur, pas de lambda sans paramètre) ;
  `Result::ok() -> Option<T>`, `Result::err() -> Option<E>`,
  `Result::unwrap_or_else(f: vidhi[E] -> T) -> T`.
- **D3. Borne.** Pas de `expect` avec formatage du contenu de
  l'erreur (le message est l'unique diagnostic), pas de type
  `Error` dédié — les erreurs restent des valeurs `E` libres.

## Étapes

- [ ] Plan (ce commit).
- [x] `std/vikalpa.ag` : les cinq méthodes.
- [x] Fixtures `run/expect_helpers.ag` (chemins heureux) et
  `panic/expect_none.ag` (`échec de l'assertion`).
- [x] Docs : § stdlib (lignes Option/Result), TODO ligne 347
  annotée, bilan.

## Bilan

> **Bilan helpers exception (rempli en clôture, commit de base `fa31f6d`).**
>
> - **Tests unitaires** : 311 inchangé (Agni pur) ; suite e2e/cli/API verte. **Fixtures ajoutées** : `run/expect_helpers.ag`, `panic/expect_none.ag`.
> - **Livré** : `expect` (message + assertion), `ok_or`, `unwrap_or_else`, conversions `ok`/`err` — chemins heureux et panic propre vérifiés.
> - **Inattendus** : le bras d'erreur d'`expect` doit rendre un `T` au compilateur : le `nishchayam(mithya)` panique avant le retour récursif qui satisfait le typage (jamais atteint à l'exécution).
> - **Reste** : `return ... from` du langage (P3, ligne 185) ; la ligne 347 reste annotée et non cochée.
