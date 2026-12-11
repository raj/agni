# PLAN_P2AV — `agnic fetch` local (registre de paquets sur disque)

Reste des lignes TODO 189/368 : imports versionnés livrés en
résolution locale (P2AO) ; **Gestionnaire de paquets
(`agnic fetch`)** — résoudre et télécharger les dépendances
externes versionnées. Périmètre de cette vague : registre
**local** (aucun réseau).

## Décisions

- **D1. Registre.** Répertoire racine `AGNI_PACKAGES_DIR` (défaut :
  `<dir du fichier>/packages`) contenant un répertoire par paquet
  (`<registre>/<source>/`, ex. `verlib/gfx.ag`).
- **D2. Installation.** `agnic fetch <fichier.ag>` scanne les
  imports versionnés (`nom from "source@version"`), puis copie
  chaque paquet du registre vers `<dir du fichier>/.agni-packages/
  <source>@<version>/` (récursif, hors `.git`). Déjà installé =
  ignoré, sauf `--force` (remplacement). Paquet absent du registre
  = erreur nommant le paquet et le registre cherché.
- **D3. Résolution.** `resolve_versioned_import_in` préfère le
  chemin direct `<base>/<source>/<nom>.ag` s'il existe, sinon
  `<base>/.agni-packages/<source>@<version>/<nom>.ag` s'il existe,
  sinon le chemin direct (erreur de lecture existante ensuite).
- **D4. Borne.** Pas de réseau, pas de résolution de plages de
  versions (la version de l'import est la version installée),
  pas de fichier de verrouillage.

## Étapes

- [ ] Plan (ce commit).
- [x] `src/fetch.rs` : scan des imports versionnés dans les tokens,
  copie récursive, installation ; tests unitaires du scan.
- [x] Résolution : repli `.agni-packages` dans
  `resolve_versioned_import_in`.
- [x] CLI : sous-commande `fetch [--force]` ; test CLI registre
  temporaire → fetch → `agnic run` résout le paquet installé.
- [x] Docs : § Modules, TODO lignes 189/368 annotées, bilan.

## Bilan

> **Bilan agnic fetch (rempli en clôture, commit de base `175b0a3`).**
>
> - **Tests unitaires** : 316 → 318 (+2 scan) ; CLI 12 → 13. Suite e2e/API verte.
> - **Livré** : registre local + installation `.agni-packages` + repli de résolution, `--force`, erreurs paquet absent explicites.
> - **Inattendus** : `resolve_versioned_import_in` teste l'existence (`Path::exists`) pour le repli — les tests purs existants restent verts car ni le chemin direct ni le installé n'existent alors.
> - **Reste** : registre distant/réseau, fichier de verrouillage, résolution de plages (lignes 189/368 annotées, non cochées).
