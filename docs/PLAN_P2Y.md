# PLAN_P2Y — LSP vague 2 : sync incrémentale, références, hover variable, complétion de champs

Suite de l'item P2 du TODO (lignes 207/361-363) après la vague 1
(`docs/PLAN_P2R.md`) : synchronisation incrémentale des documents,
`textDocument/references`, hover des variables déclarées et
complétion contextuelle des champs après `.`.

## Décisions

- **D1. Sync incrémentale.** Capacité `textDocumentSync: 2`.
  Chaque `contentChanges[]` peut porter un `range` (positions
  LSP/UTF-16 converties en offsets, bornes clampées) appliqué
  dans l'ordre, les positions de chaque changement visant le texte
  produit par le précédent (spécification LSP) ; l'absence de
  `range` reste un remplacement complet. Diagnostics republiés
  après chaque `didChange` comme en vague 1.
- **D2. Références.** `textDocument/references` : toutes les
  occurrences complètes du mot sous le curseur dans le document
  (`context.includeDeclaration` exclut l'occurrence de déclaration
  identifiée par le motif de la vague 1). Pas d'analyse de portée :
  occurrences textuelles du document ouvert uniquement.
- **D3. Hover variable.** Si le mot désigne une déclaration
  `mana`/`parivartya` (Devanāgarī inclus) du document, le hover
  rend `variable \`nom\` : Type` quand une annotation est écrite,
  sinon `variable \`nom\``. Motivé par les déclarations, pas par
  le curseur sur un usage typé inféré.
- **D4. Complétion de champs.** Après `.`, si le receveur est une
  variable déclarée avec un type de structure du document
  (`mana r: Nom` ou `mana r = Nom { … }`), proposer les champs de
  la structure (kind 5) et ses méthodes (kind 2) ; sinon repli
  sur les méthodes de tableau de la vague 1.
- **D5. Borne de vague.** Pas de types/racines exportés du
  typeur, pas de rename/refactoring, pas de références
  inter-fichiers (imports non suivis pour references/hover).

## Étapes

- [ ] Plan (ce commit).
- [x] `src/lsp.rs` : application des changements incrémentaux,
  handler references, hover variable, complétion de champs ;
  capacités mises à jour (sync 2, referencesProvider).
- [x] Tests unitaires : édition incrémentale multi-lignes +
  changements séquentiels, références avec/sans déclaration,
  hover de variable annotée, complétion de champs après `.` sur
  receveur typé ; session CLI inchangée verte.
- [x] Docs : § LSP de la référence, TODO lignes 207/361 annotées
  vague 2, bilan.

## Bilan

> **Bilan LSP vague 2 (rempli en clôture, commit de base `77de0b1`).**
>
> - **Tests unitaires** : 305 → 309 (+4 dans `lsp`). Session CLI vague 1 inchangée et verte.
> - **Livré** : sync incrémentale (ranges appliqués séquentiellement, clampés, repli complet), `textDocument/references` textuel avec exclusion de déclaration, hover des variables annotées, complétion champs/méthodes d'une structure déclarée pour un receveur typé.
> - **Inattendus** : aucun écart de périmètre ; deux bugs de tests (positions au centre du mot) corrigés sans toucher au handler.
> - **Reste** : export des types/racines inférés du typeur pour hover références exactes, refactoring/rename, références inter-fichiers.
