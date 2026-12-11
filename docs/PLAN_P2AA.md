# PLAN_P2AA — Parsing non-paniquant, formatage, div_euclid/rem, sort

Item P2 du TODO (ligne 337) : parsing non-paniquant
(`parse_int`/`parse_float` retournant valeur + succès), formatage
(`format_int`, `format_float`), `div_euclid`, `rem`, `sort`.
Implémentation en Agni pur (aucun builtin nouveau) dans
`std/vakya.ag` (parsing/formatage), `std/ganita.ag`
(division euclidienne) et un nouveau `std/algo.ag` (`sort`).

## Décisions

- **D1. Parsing.** `string_parse_int(s) -> (purnanka, satyam)` :
  signe optionnel, chiffres seuls (aucun trim), accumulation
  `u64` avec contrôle de dépassement avant multiplication —
  `(0, mithya)` sur vide, caractère invalide ou dépassement
  (bornes i64 incluses : `-9223372036854775808` valide,
  `9223372036854775808` refusé). `string_parse_float(s) ->
  (dashamsha, satyam)` : grammaire décimale `[+-]d+[.d*] |
  [+-].d+` avec exposant optionnel, calcul en boucle f64
  (exposant borné à ±400 pour la boucle ; au-delà la valeur sature
  vers ±inf/0 comme f64). Les builtins historiques `parse_int`/
  `parse_float` (paniquants) sont inchangés.
- **D2. Formatage.** `string_format_int(n)` délègue à
  `vakya_sankhya`. `string_format_float(x, decimales)` :
  arrondi au demi supérieur sur la valeur absolue, partie
  entière par troncature du produit mis à l'échelle (domaine
  vague 1 : `|x| × 10^decimales` tient dans i64), fraction
  zéro-remplie à `decimales` chiffres, signe en tête.
- **D3. Division euclidienne.** `ganita_div_euclid(a, b) ->
  (purnanka, purnanka)` et `ganita_rem_euclid` : reste dans
  `[0, |b|)`, ajustement unique depuis `/` et `%` tronqués ;
  `b == 0` reste le panic runtime habituel de `/`.
- **D4. Tri.** `sort<T>(a: shreni[T])` sélection en place sur les
  éléments (comparaisons `<` de `T` monomorphisé — scalaires
  ordonnés en vague 1), plus `binary_search<T>(a, key)` sur
  tableau trié (−1 si absent). Module `std/algo.ag`, importé par
  `mula.ag`.
- **D5. Borne de vague.** Pas de parsing hexadécimal ni d'`inf`/
  `nan` littéraux, pas de tri décroissant ni de comparateur
  personnalisé, pas de `format_float` en notation exposant.

## Étapes

- [ ] Plan (ce commit).
- [x] `std/vakya.ag` : `string_parse_int`, `string_parse_float`,
  `string_format_int`, `string_format_float`.
- [x] `std/ganita.ag` : `ganita_div_euclid`, `ganita_rem_euclid` ;
  `std/algo.ag` : `sort`, `binary_search` ; import dans `mula.ag`.
- [x] Fixture `run/algo_parse.ag` (bornes de parsing, formatage,
  table euclidienne, tris i64/f64, recherche) vérifiée par e2e.
- [x] Docs : § stdlib, TODO ligne 337 cochée, bilan.

## Bilan

> **Bilan parsing/euclid/sort (rempli en clôture, commit de base `688f4c9`).**
>
> - **Tests unitaires** : 309 inchangé (Agni pur) ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/algo_parse.ag` (vérifiée -O0 et -O2).
> - **Livré** : parsing non-paniquant borné (i64 exact, rejets propres), float décimal avec exposant, formatage int/float, division euclidienne des deux signes, tri par sélection générique et recherche binaire.
> - **Inattendus** : (1) le cast vérifié `as` flottant→entier exige l'exactitude (toute troncature panique en debug) — `string_format_float` utilise `as!` documenté ; (2) une locale `shreni` déclarée dans une branche non exécutée (`decimales == 0`) cassait la restauration de pile de données à la sortie de fonction à -O0 — déclaration hissée avant le bloc (même classe que le piège contourné dans Dictionary).
> - **Reste** : ligne 341 (modules `math`/`os` complets, `binary`/`base64`) inchangée.
