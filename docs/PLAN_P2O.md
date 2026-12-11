# PLAN_P2O — `format()` et `print()` typés

Reste P2 de la ligne TODO 334 (natives) : formatage typé au-delà du
`printf` vérifié de `mudraya`.

## Décisions

- **D1. `format(fmt, args...) -> वाक्यम्`.** Même validation que
  `mudraya` (format littéral, classes `%ld`/`%f`/`%s` vérifiées contre
  les arguments — le code de validation est factorisé), mais le résultat
  est une chaîne allouée sur la pile commune
  (`agni_format` runtime : `vsnprintf` en deux passes sur l'arène) puis
  convertie en `श्रेणी[u8]` par `agni_cstr_to_shreni`. Provenance fraîche.
- **D2. `print(args...)`.** `print` type chaque argument à l'exécution
  du compilateur (`%ld` entiers/`सत्यम्`, `%f` flottants, `%s` famille
  `u8`), les joint par des espaces et ajoute un saut de ligne ; zéro
  argument imprime juste le saut de ligne. Conversions d'arguments
  partagées avec `mudraya` (factorisation `prepare_print_value`).
  Types non imprimables (structures, tableaux non-`u8`, …) refusés.
- **D3. Noms.** `format` et `print` latins seuls en vague 1 (réservés
  comme les autres builtins pour `extern`).

## Étapes

- [ ] Plan (ce commit).
- [ ] Runtime `agni_format` + déclaration.
- [ ] Typeur : builtins spécialisés (`check_format_like` factorisé avec
  `mudraya`, `check_print`), tables.
- [ ] Codegen : `prepare_print_value` factorisé, `generate_format`,
  `generate_print`.
- [ ] Fixtures : `run/print_format.ag`, `fail/` (spécification fausse,
  type non imprimable) ; tests unitaires.
- [ ] Docs : § Affichage + annexe B, TODO ligne 334 (complétée), bilan.

## Bilan

> À remplir en clôture.
