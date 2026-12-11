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
- [x] `benches/comparative/` : `loop_arith.c/.rs`, `array_index.c/.rs`.
- [x] `benches/compare.sh` + exécution complète, `RESULTS.md` généré.
- [x] Docs : `benches/README.md` (section comparaison), TODO
  ligne 381 annotée, bilan.

## Bilan

> **Bilan benchmarks comparatifs (rempli en clôture, commit de base `175b0a3`).**
>
> - **Livré** : kernels miroirs C/Rust (lignes de contrôle identiques vérifiées), `benches/compare.sh`, `RESULTS.md` mesuré deux fois sur cette machine (parité loop_arith ×0.93-1.04 ; array_index ×7-12, bornes par accès).
> - **Tests unitaires** : 316 inchangé (benches hors cargo test) ; suite e2e/cli/API verte.
> - **Inattendus** : le `goose` du PATH est l'outil de migrations SQL (homonyme sans rapport) — Goose le langage est absent, documenté dans les résultats plutôt que simulé.
> - **Reste** : mesure Goose quand disponible, benchmarks mémoire comparés plus larges, BCE (ligne 256) qui devrait résorber l'écart array_index.
