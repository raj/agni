# PLAN_P2AT — Tutoriel pas-à-pas (« The Agni Book », volet débutant)

Item P2 du TODO (ligne 386) : **Tutoriel pas à pas pour les
débutants** (dans l'esprit du *Tutorial* Goose). La spécification
formelle (ligne 387) reste hors vague.

## Décisions

- **D1. Forme.** `docs/tutoriel.md` en français (langue des docs
  du projet), chapitres courts suivant un fil conducteur :
  bonjour → variables/types → fonctions → flux → tableaux →
  structures → enums/Option/Result → références → modules/stdlib
  → concurrence → erreurs/debug.
- **D2. Extraits vérifiés.** Chaque programme du tutoriel est un
  fichier réel dans `docs/tutoriel/exemples/*.ag`, exécuté avec
  `agnic run` pendant l'écriture ; les sorties affichées dans le
  tutoriel sont celles relevées (générées depuis les fichiers
  pour éviter toute transcription fautive).
- **D3. Bilinguisme.** Les extraits montrent le latin en corps et
  le devanāgarī aux points de bascule (mots-clés, `मुख्यम्`),
  sans dupliquer chaque programme en deux scripts.
- **D4. Borne.** Pas de relecture/traduction anglaise (le README
  anglais est un autre item P0), pas d'outils interactifs.

## Étapes

- [ ] Plan (ce commit).
- [x] `docs/tutoriel/exemples/*.ag` : les programmes des chapitres.
- [x] `docs/tutoriel.md` : texte + extraits/sorties générés depuis
  les fichiers, tous exécutés pour validation.
- [x] Référence § Compilation : lien vers le tutoriel ; TODO
  ligne 386 annotée, bilan.

## Bilan

> **Bilan tutoriel (rempli en clôture, commit de base `9088a04`).**
>
> - **Livré** : `docs/tutoriel.md` (10 chapitres) + 9 programmes dans `docs/tutoriel/exemples/`, tous exécutés avec `agnic run` pendant l'écriture ; le document est généré depuis les fichiers et leurs sorties réelles.
> - **Tests unitaires** : 311 inchangé (documentation seule) ; suite e2e/cli/API verte.
> - **Inattendus** : l'inférence `Result<…, vakyam>` depuis un littéral tranche impose une variable `vakyam` explicite dans l'exemple du chapitre 7 (même limite qu'en P2AK) — laissée telle quelle, elle est représentative du langage actuel.
> - **Reste** : spécification formelle « Agni Book » (ligne 387, P3), traduction anglaise (item README P0).
