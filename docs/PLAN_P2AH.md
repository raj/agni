# PLAN_P2AH — Module `regex` stdlib (moteur à retour-arrière)

Tâche stdlib (TODO ligne 347, volet regex) : recherche de motifs
dans les chaînes `u8` par un moteur à retour-arrière écrit en
Agni pur dans `std/regex.ag`.

## Décisions

- **D1. API.** `regex_find(pattern, text) -> purnanka` (indice du
  premier départ qui matche, −1 sinon), `regex_is_match(pattern,
  text) -> satyam`. Recherche **non ancrée** (tout départ tenté,
  `^`/`$` disponibles pour ancrer).
- **D2. Syntaxe du motif.** Littéraux, `.` (sauf `\n`), classes
  `[a-z]`, `[^…]`, échappements `\d \w \s \D \W \S` et littéraux
  échappés, groupes `(…)`, alternation `|`, quantificateurs
  gloutons `*` `+` `?` (suffixe paresseux `?` accepté et traité
  en glouton : même existence, fin gloutonne), ancres `^` (début
  du texte) et `$` (fin du texte). Motif invalide (parenthèse ou
  classe non fermée, échappement final) = aucun match (−1).
- **D3. Moteur.** Interpréteur récursif à retour-arrière sur
  plages d'indices du motif : `regex_seq` rejoue la séquence avec
  les positions candidates du quantificateur répétées (positions
  collectées puis essayées de la plus longue à la plus courte) ;
  les groupes essaient chaque branche d'alternation du haut
  niveau. Pas de compilation intermédiaire, pas de mémoïsation
  (les motifs pathologiques exponentiels sont hors garantie).
- **D4. Borne de vague.** Pas de captures/groupes numérotés
  exposés, pas de `is_match` ancré séparé, pas d'Unicode
  (classes sur octets, `\w` ASCII), pas de possessif ni de
  `\b` frontières de mot.

## Étapes

- [ ] Plan (ce commit).
- [ ] `std/regex.ag` : constantes d'analyse (classe, échappement,
  groupe fermant), `regex_atom`, `regex_seq`, `regex_alt`,
  `regex_find`, `regex_is_match`.
- [ ] Fixture `run/regex_module.ag` (littéraux, classes, quantificateurs
  avec retour-arrière, alternation/groupes, ancres, échappements,
  motifs invalides).
- [ ] Docs : § stdlib, TODO ligne 347 annotée volet regex, bilan.

## Bilan

> À remplir en clôture.
