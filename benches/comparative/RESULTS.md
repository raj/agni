# Benchmarks comparatifs Agni / C / Rust

- date : 2026-12-12T14:48:18Z
- machine : Linux 7.0.0-48-generic x86_64, 14 cœurs, Intel(R) Core(TM) Ultra 7 255U
- commit : 6c7f269
- versions : agnic agnic 0.2.0, gcc 15.2.0, rustc 1.98.1
- protocole : comme benches/run.sh (échauffement, plancher de 3 lancements, -O2), ligne de contrôle .expected vérifiée pour les trois langages
- Goose (le langage) : absent de cette machine (le binaire goose présent est l'outil de migrations SQL) — non mesuré

| Kernel | Agni (ms) | C (ms) | Rust (ms) | Agni/C | Agni/Rust | RSS Agni/C/Rust (Ko) |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| loop_arith | 272.10 | 251.15 | 265.20 | 1.08 | 1.03 | 2300 / 1808 / 2224 |
| array_index | 137.71 | 19.03 | 13.50 | 7.24 | 10.20 | 2752 / 2188 / 2588 |

Temps plancher en millisecondes ; ratios > 1 : Agni plus lent que la référence.

Protocole : mêmes algorithmes et mêmes nombres d'itérations dans les
trois langages (ligne de contrôle vérifiée). Différences de modèle à
garder en tête en lisant les ratios : Agni vérifie les bornes à chaque
accès tableau et construit ses tableaux par ajouts successifs
(croissance), là où le C alloue une fois et le Rust itère sur une
tranche. Aucune conclusion n'est tirée ici : interpréter les ratios
au vu de ces écarts de modèle.
