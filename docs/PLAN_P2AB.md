# PLAN_P2AB — Module `math` complet (stdlib)

Item P2 du TODO (ligne 342, volet math) : trigonométrie `sin`, `cos`,
`tan`, `atan2`, `log`, `exp`, `floor`, `ceil`, `round`, `min`,
`max`, `clamp`, constantes (`PI`, `E`, `TAU`), PRNG.

## Décisions

- **D1. Mécanisme.** Déclarations `extern "m"` (libm) dans
  `std/ganita.ag` pour `sin`/`cos`/`tan`/`asin`/`acos`/`atan`/
  `atan2`/`sinh`/`cosh`/`tanh`/`exp`/`log`/`log2`/`log10`/`floor`/
  `ceil`/`round`/`fmod`, enveloppées par des fonctions Agni
  `ganita_*` (sqrt/pow via les builtins existants). Aucun code
  Rust/C nouveau hors l'existant.
- **D2. Constantes.** `const PI`, `const E`, `const TAU` en
  `dashamsha` dans `ganita.ag`.
- **D3. Entiers.** `ganita_min_i64`/`max_i64`/`clamp_i64` et
  variantes `f64`, en Agni pur (pas de généricité sur le type).
- **D4. PRNG.** État global par thread (`global`, vague P2N) ;
  algorithme splitmix64 déterministe : `ganita_prng_seed(n)`,
  `ganita_prng_next() -> u64`, `ganita_random_float() -> dashamsha`
  dans [0, 1), `ganita_random_int(bound: purnanka) -> purnanka`
  dans [0, bound) (bound ≤ 0 : panic division par zéro du modulo).
- **D5. Borne de vague.** Pas de matrices/vecteurs (ligne `vec`
  séparée), pas de nombres complexes, pas de PRNG cryptographique
  ni d'état par instance (une graine par thread, assumée).

## Étapes

- [ ] Plan (ce commit).
- [x] `std/ganita.ag` : bloc extern libm, wrappers `ganita_*`,
  constantes, min/max/clamp i64+f64, PRNG splitmix64 global.
- [x] Fixture `run/ganita_math.ag` (valeurs trig/log exactes à
  l'affichage `%f`, floor/ceil/round des négatifs, constantes,
  clamp, séquence PRNG déterministe vérifiée indépendamment).
- [x] Docs : § stdlib (lignes du tableau ganita), TODO ligne 342
  annotée volet math fait (volet `os` restant), bilan.

## Bilan

> **Bilan module math (rempli en clôture, commit de base `418161d`).**
>
> - **Tests unitaires** : 309 inchangé (Agni pur + extern existant) ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/ganita_math.ag`.
> - **Livré** : 18 wrappers libm, constantes `nityam` PI/E/TAU, min/max/clamp i64+f64, PRNG splitmix64 (séquence graine 42 : 13, 91, 58 — recalculée indépendamment en Python).
> - **Inattendus** : la syntaxe constante n'admet pas d'annotation de type (`nityam PI = …`) ; les littéraux flottants y sont acceptés par l'évaluateur constant.
> - **Reste** : volet `os` de la ligne 342, `vec`, `binary`/`base64`, `json`/`csv` (lignes suivantes, inchangées).
