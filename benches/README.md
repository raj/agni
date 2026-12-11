# 📊 Benchmarks

Des mesures d'Agni **contre Agni**, prises avant les travaux de performance du
plan (disposition plate, piles multiples, élimination des vérifications de
bornes), pour prouver leurs gains. La comparaison avec C et Rust est dans
[`comparative/RESULTS.md`](comparative/RESULTS.md) (`benches/compare.sh`) ;
celle avec Goose reste à mesurer quand le langage sera disponible ici.

## Lancer

```bash
cargo build --release
benches/run.sh                                  # mesure et affiche le rapport
benches/run.sh --compare benches/BASELINE.md    # écart par rapport à la base
benches/compare.sh --out benches/comparative/RESULTS.md  # Agni vs C vs Rust
```

Le script compile chaque programme de `programs/` en `-O2`, vérifie sa ligne de
contrôle (`<nom>.expected`), puis le mesure. Le rapport va dans
`results/<sha>.md` (non versionné). [`BASELINE.md`](BASELINE.md) est la mesure
de référence, à prendre sur le commit qui précède tout travail de performance.

Besoin : `bash` et GNU `time` sous Linux. `AGNIC=/chemin/vers/agnic` remplace
le compilateur, `--runs N` change le nombre de mesures.

## Protocole

- **Temps plancher** comme estimateur : sur `N` lancements, le plus rapide est
  le moins perturbé par le système. La médiane est donnée en second indice.
- **Itérations fixes** : les comptes d'itérations sont dans les programmes. Ne
  pas les changer entre deux mesures, sous peine de comparer autre chose.
- **Mémoire résidente pic** relevée par `/usr/bin/time -f %M`. Elle ne compte
  que les pages touchées de la pile de données.
- **Deux passes à ±5 %** : sur une machine au repos, deux lancements donnent
  des temps planchers à moins de 5 % d'écart. Au-delà, la machine est bruitée.
- **`task_spawn` est le plus bruité** (±10 %) : le lancement de threads dépend de
  l'ordonnanceur. N'en lire que les ordres de grandeur.
- **Ligne de contrôle** : chaque programme imprime un résultat qui dépend de
  tout son calcul. Un refactor doit laisser cette ligne inchangée.

## Programmes

| Programme | Ce qu'il mesure | Travail concerné |
| :--- | :--- | :--- |
| `loop_arith` | Boucle entière, appels de fonction, division et modulo | Référence brute |
| `scope_alloc` | Entrées et sorties de `क्षेत्र` avec un tableau de 9 éléments | Zéro `malloc`, réservations virtuelles |
| `array_push` | Une `श्रेणी` étendue 3 millions de fois, seule au sommet de la pile | `T[>..]` |
| `array_push_two` | Deux `श्रेणी` locales étendues en alternance sans recopie | Piles propres |
| `enum_payload` | Construction et filtrage de `जाति` à payload `रूपम्` en ligne | Payloads en ligne |
| `array_index` | Parcours par index, vérification de bornes à chaque accès | Élimination des vérifications de bornes |
| `struct_array` | Tableau de `रूपम्` : lectures d'éléments puis de champs | Disposition plate |
| `string_concat` | Concaténation de 4 Ko et comparaison de chaînes | Chaînes `u8`, builders |
| `task_spawn` | Lancement, jointure et résultat de tâches `असमकालिक` | Contextes travailleurs |

La section « Frontend » du rapport mesure `agnic check` sur le plus gros
exemple : lexage, parse et typage, sans `llc` ni `gcc`.

Les programmes sont vérifiés par `agnic check` dans la suite de tests
(`benchmarks_still_typecheck`), mais pas exécutés : ils sont trop lents.
