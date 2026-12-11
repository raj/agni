# Lancement d'Agni — diffusion ciblée et calendrier (brouillon)

> **Brouillon** — liste de diffusion et de calendrier pour la Phase 9 du
> `TODO.md`. À relire et personnaliser. Ce document ne se publie pas : c'est
> une feuille de route interne. Prérequis : les tâches `[P0]` de la Phase 9
> (licence, README anglais, binaires, dépôt public) doivent être terminées
> avant toute publication.

---

## 1. Prérequis bloquants (Phase 9, `[P0]`)

- [ ] `LICENSE` (MIT et/ou Apache-2.0) + champ `license` dans `Cargo.toml`.
- [ ] `README.md` en anglais, version française déplacée dans `README.fr.md`.
- [ ] README réorganisé (accroche, `namaste` en haut, installation).
- [ ] Binaires précompilés Linux via GitHub Releases (`cargo-dist` ou équivalent) ;
      dépendance à `llc` + `gcc` documentée.
- [ ] Dépôt public.

## 2. Canaux et ordre conseillé

1. **GitHub Pages** : publier `docs/reference.html` (workflow `pages.yml` en
   place ; activer Settings → Pages → Source : GitHub Actions), mettre le lien
   dans la description du dépôt.
2. **Show HN** : voir `show-hn.md` (titre imposé par `TODO.md`). Un mardi ou
   mercredi, matin US. Préparer les réponses listées en fin de fichier.
3. **Blog / dev.to** : l'article de fond (`article.md`, en anglais) le même
   jour ; version française éventuelle une semaine plus tard.
4. **Reddit** : r/ProgrammingLanguages (post de conception, `reddit.md`) à
   J+1/J+2 ; r/sanskrit et r/developersIndia la semaine suivante.
5. **Diffusion ciblée** (voir §3) : après la première vague, avec un message
   personnalisé par communauté — pas de copier-coller généralisé.

## 3. Diffusion ciblée

- **Samskrita Bharati** (branches locales, Maurice et Inde) : proposer un
  article ou une démonstration montrant le devanāgarī utilisé comme écriture
  de programmation au quotidien. Ton : patrimoine linguistique, pédagogie,
  hommage à Pāṇini — aucune revendication technique de supériorité. Contacter
  d'abord les responsables de la branche Maurice (cercles locaux, écoles
  sanskrites) avec une démonstration en direct (`namaste.ag`, concurrence
  structurée).
- **Communautés tech de Maurice** : meetups locaux, groupes developers
  (Mauritius Software Craftsmanship Community, devMauritius), universités
  (UoM — département informatique) : proposer une session « construire un
  compilateur » qui utilise Agni comme fil rouge.
- **Communautés indiennes** (r/developersIndia, groupes d'alumni IIT/NIT,
  comptes tech qui partagent des projets) : message court en anglais, lien vers
  la documentation, insister sur l'aspect pédagogique du projet (un compilateur
  complet, lisible, de bout en bout).
- **Enseignants de sanskrit** : montrer les exemples bilingues et le guide de
  saisie (annexe D de la référence) — le devanāgarī se tape avec les claviers
  standards.

## 4. À préparer avant la première publication

- [ ] FAQ relue et traduite (déjà en place : `FAQ.md` / `FAQ.fr.md`).
- [ ] Une démo enregistrée de 60 secondes (P2, mais utile dès le Show HN).
- [ ] Les réponses aux questions prévisibles (voir `show-hn.md`, § premier
      commentaire) : pourquoi le sanskrit, GC vs borrow checker, auto-hébergement.
- [ ] Vérifier que `docs/reference.html` s'affiche correctement sur Pages et
      que tous les liens (README, TODO, exemples) répondent.
- [ ] Relire les brouillons `article.md`, `show-hn.md`, `reddit.md` avec un
      regard externe (une personne qui ne connaît pas le projet).

## 5. Mesurer et suivre

- Étoiles et forks du dépôt, referrers de Pages, retours des issues.
- Relire les threads HN/Reddit sous 24 h : les questions sans réponse le
  premier jour sont celles qui marquent le plus le lancement.
- Ne pas annoncer « Agni se compile lui-même » avant la Phase 10 : c'est le
  second temps fort, après le premier lancement.

## 6. Rappels de positionnement

- Agni rend hommage au sanskrit comme **patrimoine linguistique** et à
  **Pāṇini** comme pionnier des grammaires formelles ; aucune revendication de
  supériorité technique ou culturelle.
- Le mythe « NASA / langue idéale pour l'ordinateur » est désamorcé dans la
  FAQ (l'origine réelle : Rick Briggs, *AI Magazine*, 1985 — recherche en
  représentation des connaissances, pas un choix de la NASA).
- Le langage se juge sur son système de types, sa sémantique mémoire, ses
  diagnostics et son codegen — pas sur la langue de ses mots-clés.
