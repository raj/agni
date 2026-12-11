# PLAN_P2AO — Imports versionnés locaux

Item P3 du TODO (ligne 189) : **`aayaata gfx from "repo@v1"`** —
syntaxe `aayaata <nom> from "<source>@<version>"` pour les imports
de paquets. Périmètre de cette vague : résolution **locale**
(aucun réseau ni registre — le futur `agnic fetch` reste P3).

## Décisions

- **D1. Syntaxe.** Deux formes : l'héritée
  `aayaata "chemin";` (inchangée) et la versionnée
  `aayaata <nom> from "<source>@<version>";` où `<nom>` est un
  identifiant. La version après `@` doit valoir
  `v?<chiffres>(.<chiffres>)*` — sinon erreur de syntaxe dédiée ;
  elle est validée puis ignorée par la résolution en vague 1.
- **D2. Résolution.** Source sans `@version` lue comme un
  **répertoire de paquet** relatif au fichier important (ou sous
  `std/` si préfixe `std/`) : le fichier importé est
  `<source>/<nom>.ag`. Si la source se termine par `.ag`, elle est
  résolue comme fichier direct. Déduplication et détection de
  cycles existantes s'appliquent sur le chemin canonique résolu.
- **D3. Borne.** Pas de téléchargement ni de registre, pas de
  résolution sémantique de la version (plages `^1.2`), pas de
  fichier manifeste de paquet.

## Étapes

- [ ] Plan (ce commit).
- [x] Parseur : forme `nom from "source@version"`, validation de
  la version, résolution dédiée testable unitairement.
- [x] Fixtures : `run/versioned_import.ag` (+ `verlib/gfx.ag`),
  `run/fail/versioned_import_bad.ag` (version invalide).
- [x] Docs : § Modules de la référence, TODO ligne 189 annotée,
  bilan.

## Bilan

> **Bilan imports versionnés (rempli en clôture, commit de base `a0b0dda`).**
>
> - **Tests unitaires** : 310 → 311. **Fixtures ajoutées** : `run/versioned_import.ag` (+ `verlib/gfx.ag`), `fail/versioned_import_bad.ag`.
> - **Livré** : forme `nom from "source@version"` validée et résolue localement (`<source>/<nom>.ag`), déduplication/cycles inchangés.
> - **Inattendus** : le `Err` de `diag` masque le prélude dans `parser.rs` — les erreurs du helper de résolution sont qualifiées `std::result::Result::Err`.
> - **Reste** : `agnic fetch`, registre, résolution de plages de versions (ligne 189 annotée, non cochée).
