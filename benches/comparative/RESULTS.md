# Benchmarks comparatifs Agni / C / Rust

- date : 2026-12-11T13:16:23Z
- machine : Linux 7.0.0-48-generic x86_64, 14 cœurs, Intel(R) Core(TM) Ultra 7 255U
- commit : d22f4e0
- versions : agnic agnic 0.2.0, gcc 15.2.0, rustc 1.98.1
- protocole : comme benches/run.sh (échauffement, plancher de 5 lancements, -O2), ligne de contrôle .expected vérifiée pour les trois langages
- Goose (le langage) : absent de cette machine (le binaire goose présent est l'outil de migrations SQL) — non mesuré

| Kernel | Agni (ms) | C (ms) | Rust (ms) | Agni/C | Agni/Rust | RSS Agni/C/Rust (Ko) |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| loop_arith | 262.88 | 281.01 | 283.38 | 0.94 | 0.93 | 2324 / 1808 / 2232 |
| array_index | 203.34 | 27.92 | 17.34 | 7.28 | 11.73 | 2868 / 2188 / 2572 |

Temps plancher en millisecondes ; ratios > 1 : Agni plus lent que la référence.

Lecture : parité sur loop_arith (boucle scalaire et appels). Sur
array_index, l'écart vient du contrat de sûreté actuel : vérification
de bornes à chaque accès, sans élimination (BCE/checkfree = TODO ligne 256),
là où C et Rust parallelisent/vectorisent la somme.
