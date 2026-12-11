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
- [ ] `std/vikalpa.ag` : les cinq méthodes.
- [ ] Fixtures `run/expect_helpers.ag` (chemins heureux) et
  `panic/expect_none.ag` (`échec de l'assertion`).
- [ ] Docs : § stdlib (lignes Option/Result), TODO ligne 347
  annotée, bilan.

## Bilan

> À remplir en clôture.
