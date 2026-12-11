# PLAN_P2AU — Benchmarks comparatifs Agni / C / Rust

Reste de l'item TODO ligne 381 : la base Agni-contre-Agni existe
(`benches/run.sh`) ; il manque la comparaison avec C, Rust et
Goose. Goose (le langage) est absent de cette machine (le binaire
`goose` présent est l'outil de migrations SQL, sans rapport) —
la comparaison couvre donc Agni, C et Rust, Goose étant documenté
comme étape manuelle.

## Décisions

- **D1. Kernels miroirs.** Deux noyaux partagés avec la base
  existante, traduits à l'identique : `loop_arith` (boucle +
  appels + division/modulo) et `array_index` (parcours borné
  répété). Même ligne de contrôle `.expected` pour les trois
  langages. `string_concat` reste Agni-seul (sémantique
  d'allocation sur pile de données incomparable en C/Rust bruts).
- **D2. Script.** `benches/compare.sh` : compile Agni `-O2`,
  C `-O2`, Rust `-C opt-level=2` ; vérifie les lignes de contrôle
  des trois binaires, puis mesure comme `run.sh` (échauffement,
  min de 5, RSS pic GNU time) et imprime un tableau Markdown
  (Agni / C / Rust par noyau + ratios).
- **D3. Résultats versionnés.** `benches/comparative/RESULTS.md`
  : mesure du commit courant sur cette machine (date, versions
  gcc/rustc/agnic, sha), régénérable par le script. Goose noté
  absent.

## Étapes

- [ ] Plan (ce commit).
- [ ] `benches/comparative/` : `loop_arith.c/.rs`, `array_index.c/.rs`.
- [ ] `benches/compare.sh` + exécution complète, `RESULTS.md` généré.
- [ ] Docs : `benches/README.md` (section comparaison), TODO
  ligne 381 annotée, bilan.

## Bilan

> À remplir en clôture.
