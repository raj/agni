# PLAN_P2N — Globales par contexte de thread

Item P2 du TODO (ligne 224) : `global` (variables globales par contexte
de thread).

## Décisions

- **D1. Syntaxe.** `global mana|parivartya nom [: Type] = expr;` au
  niveau supérieur (mot-clés `global` / `वैश्विकम्` / `vaishvikam`),
  préfixe de visibilité admis devant. Sans annotation, le type est déduit
  de l'initialisateur (vérifié dans l'ordre, les globales antérieures
  et les constantes sont visibles).
- **D2. Stockage.** Une globale occupe un slot par thread
  (`agni_global_slot(id, taille)`, TLS du runtime, alloué zéro à la
  première demande). L'initialisateur est évalué **par thread** : le
  codegen émet une fonction d'init par globale, enregistrée avant tout
  lancement (`agni_register_globals` appelé en tête de `main`), et
  `agni_init` les exécute une fois par thread — donc aussi dans les
  tâches `असमकालिक` (point d'accroche : l'entrée du worker).
- **D3. Accès.** Résolution comme les constantes (espace courant puis
  global, `::nom` forcé), après les locales (masquage normal). Les
  assignations exigent `parivartya` ; une globale `mana` est une
  constante déguisée — refus d'assignation comme pour les locales.
  Une globale n'est pas « capturée » par les tâches : chaque thread
  voit **sa** copie (isolation par construction).
- **D4. Limites vague 1.** Pas d'assignation composée/`push` sur une
  globale `श्रेणी` directement (éligibilité `push` inchangée : locales
  croissantes et champs) ; pas de globale générique.

## Étapes

- [x] Plan (ce commit).
- [x] Runtime : `agni_global_slot`, table d'initialisation,
  `agni_run_global_inits` dans `agni_init` + entrée du worker de tâche.
- [x] AST/parseur/résolution/monomorphisation (`Program.globals`).
- [x] Typeur : registre des globales, accès/assignations (`Assign`,
  `RefAssign`, `AssignOp` par VarInfo synthétique).
- [x] Codegen : slots typés, fonctions d'init générées, enregistrement
  en tête de `main`, replis d'accès.
- [x] Fixtures : `run/global_basic.ag` (init par thread, tâche isolée :
  la globale de la tâche vaut 42, celle du main reste 10), `fail/`
  (assignation d'une `mana` globale).
- [x] Docs : § Variables, TODO ligne 224, bilan ci-dessous.

## Bilan

> **Bilan des globales (rempli en clôture, commit de base `b891dde`).**
>
> - **Tests unitaires** : 289 → 290. **Fixtures ajoutées** : `run/global_basic.ag`, `fail/global_mana_assign.ag`.
> - **Livré** : `global mana|parivartya` (type inféré ou annoté, visibilité par fichier), slots TLS évalués par thread (`agni_global_slot` + table d'initialisation exécutée par `agni_init`, donc aussi à l'entrée du worker de tâche), accès/assignations/op= par replis typeur+codegen.
> - **Inattendus** : les fonctions d'initialisation générées doivent se terminer par un `ret void` explicite (llc refuse un bloc sans terminateur) — corrigé après le premier échec llc ; les fonctions d'init sont générées avant les corps pour inférer les types non annotés.
> - **Reste** : `push`/agrandissement direct d'une globale `श्रेणी` (éligibilité inchangée), globales génériques.
