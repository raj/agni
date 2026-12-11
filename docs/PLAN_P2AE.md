# PLAN_P2AE — Correctif racine : locales croissantes en branche non exécutée

Bug récurrent contourné dans Dictionary (P2X), `format_float`
(P2AA) et `base64_decode` (P2AD) : une variable `श्रेणी`/`T[>..<]`
déclarée dans une branche non exécutée gardait un sommet de pile
propre non initialisé, restauré aveuglément à la sortie de
fonction — panic `Marque de pile de données invalide
(stack_set_top)` à `-O0` (invisible à `-O2` selon l'ordonnancement).

## Cause et correctif

`declare_growable_slot` hissait déjà l'alloca du slot en bloc
d'entrée (`pending_allocas`), mais émettait l'initialisation du
sommet sauvegardé (`agni_stack_top_id` + store) au point de
déclaration — dans la branche. Correctif : émettre aussi
l'initialisation dans `pending_allocas` (bloc d'entrée) ; la valeur
est identique (aucune poussée n'a lieu sur cette pile entre
l'entrée et la déclaration dans le même cadre), et une branche non
exécutée laisse la pile à son sommet d'entrée, restauration sans
effet.

## Étapes

- [x] Correctif dans `declare_growable_slot` (`src/codegen.rs`).
- [x] Fixture de régression `run/branch_growable_restore.ag`
  (panique avant correctif à `-O0`, `0 3` après).
- [x] Suite complète verte (309 unitaires, fmt, clippy).

## Bilan

> **Bilan (rempli dans le même commit).** Correctif racine en un
> point (`declare_growable_slot`) ; les contournements antérieurs
> (déclarations hissées dans `std/dictionnaire.ag`,
> `string_format_float`, `base64_decode`) deviennent sans objet
> mais sont laissés en place (inoffensifs). Aucune régression
> sur la suite complète.
