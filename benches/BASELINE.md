# Base de référence des benchmarks

Mesure de départ, prise avant tout travail de performance, sur le commit indiqué
ci-dessous. Le protocole est dans [README.md](README.md). Pour mesurer un
changement :

```bash
benches/run.sh --compare benches/BASELINE.md
```

Sur cette machine, deux passages donnent des temps planchers à moins de 3 %
d'écart, sauf `task_spawn` (±10 %) : le lancement de threads dépend de
l'ordonnanceur. Ne lire de ce programme que les ordres de grandeur.

---


- date : 2026-12-08T12:27:30Z
- machine : Linux 7.0.0-44-generic x86_64, 14 cœurs, Intel(R) Core(TM) Ultra 7 255U
- agnic 0.1.0, rustc 1.98.1 (48a229cea 2026-09-01), gcc 15.2.0
- LLVM (http://llvm.org/): LLVM version 22.1.8-rust-1.98.1-stable Optimized build. Default target: x86_64-unknown-linux-gnu 
- compilation en -O2 ; 5 mesures par programme après un échauffement ;
  la ligne de contrôle de chaque programme est vérifiée avant la mesure

## Programmes

| Programme | Min (ms) | Médiane (ms) | Mémoire pic (Ko) |
| :--- | ---: | ---: | ---: |
| array_index | 203.04 | 205.36 | 2776 |
| array_push | 128.17 | 131.29 | 25612 |
| array_push_two | 85.06 | 85.61 | 33408 |
| loop_arith | 260.03 | 265.14 | 2116 |
| scope_alloc | 131.46 | 134.55 | 2224 |
| string_concat | 66.91 | 69.05 | 22144 |
| struct_array | 65.86 | 66.20 | 10976 |
| task_spawn | 166.88 | 176.00 | 2668 |

## Frontend

`agnic check examples/sarva_jatayah.ag`, 20 lancements : min 3.08 ms, médiane 3.69 ms.

## Comparaison avec benches/results/532932a.md

| Programme | Référence (ms) | Actuel (ms) | Écart |
| :--- | ---: | ---: | ---: |
| array_index | 200.56 | 203.04 | +1.2 % |
| array_push | 126.00 | 128.17 | +1.7 % |
| array_push_two | 85.53 | 85.06 | -0.5 % |
| loop_arith | 259.64 | 260.03 | +0.2 % |
| scope_alloc | 134.28 | 131.46 | -2.1 % |
| string_concat | 66.15 | 66.91 | +1.1 % |
| struct_array | 64.63 | 65.86 | +1.9 % |
| task_spawn | 151.61 | 166.88 | +10.1 % |

Écart calculé sur les temps planchers ; il est bruité en dessous de ±5 %.

