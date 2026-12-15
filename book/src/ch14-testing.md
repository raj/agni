# 14. Tester, déboguer, mesurer

## 14.1. Vérifier avant d'exécuter

`agnic check fichier.ag` fait le frontend complet — lexing, parsing,
typage, analyse d'échappement — sans produire de binaire. C'est l'outil
de la boucle d'édition : rapide, avec les diagnostics soulignés en
français (fichier, ligne, colonne, extrait de code, annotations
secondaires quand deux endroits sont en cause).

```text
❌ error: Incohérence de type pour l'opérateur Add : 'u32 (entier 32 bits, non signé)' et 'i32 (entier 32 bits, signé)' n'ont pas de type commun ; un cast explicite (`as` ou `as!`) est requis
  ┌─ exemple.ag:3:14
  │
3 │ mana c = g + i ;
  │              ^^^^^
  │              │   │
  │              │   opérande droit : 'i32 (entier 32 bits, signé)'
  │              opérande gauche : 'u32 (entier 32 bits, non signé)'
```

Sur un terminal, le message est en couleur ; `NO_COLOR=1` ou une sortie
redirigée donnent le texte brut. Une erreur dans un module importé
désigne son propre fichier.

Le langage est petit et strict, ce qui rend le typage très satisfaisant :
les erreurs de durée de vie (références orphelines, échappements en
`क्षेत्र`), d'arité, de bornes de motifs, de captures de tâches sont
toutes statiques. Ce qui reste à l'exécution — indices, divisions —
panique avec la position source.

## 14.2. Tests de bout en bout

Le dépôt teste le compilateur avec des programmes Agni réels, dans
`tests/programs/` :

- `run/<nom>.ag` (+ `<nom>.stdout` optionnel) : compilé en `-O0` **et**
  `-O2`, exécuté, sortie comparée exactement (code de sortie par défaut 0,
  surchargé par `<nom>.exit`) ;
- `fail/<nom>.ag` (+ `<nom>.err`) : `agnic check` doit échouer, stderr
  contenant l'une des sous-chaînes de `.err` ;
- `panic/<nom>.ag` : compile, s'exécute, sort avec le code 1 et le message
  attendu ;
- `debug_panic/<nom>.ag` : idem mais seulement en `--debug` (overflow,
  conversions avec perte) — le même programme doit finir normalement sans
  `--debug`.

C'est le format à copier pour vos propres suites : un programme nommé,
sa sortie attendue à côté, et le harnais s'occupe du reste. Pour mesurer
un mécanisme (par exemple la récupération de pile du chapitre 8), le
programme affiche `smriti_upayogah() - m0` et le `.stdout` attendu vaut
`0` — un test qui échoue si le mécanisme régresse.

```shell
cargo test            # tout : unitaires Rust + e2e Agni
agnic run tests/programs/run/reclaim_loop_vakya.ag   # 0
```

## 14.3. Mode debug et benchmarks

- `--debug` (implicite à `-O0`) : les débordements d'entiers signés
  (`+`, `-`, `*`, négation) et les conversions `as` avec perte
  paniquent ; les marqueurs de position alimentent les traces par cadre
  des paniques. En optimisé, ces opérations bouclent (wrap) — les
  divisions par zéro paniquent **dans tous les modes**.
- `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings`
  sont les portes de qualité du compilateur lui-même.
- Les benchmarks vivent dans `benches/` : chaque programme imprime une
  ligne de contrôle (dont la valeur ne doit pas changer), compilé en
  `-O2` et mesuré au temps plancher ; `benches/run.sh --compare
  benches/BASELINE.md` donne l'écart par rapport à la base. Protocole :
  deux passes à ±5 % — au-delà, la machine est bruitée, pas le code.
