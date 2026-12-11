# PLAN_P2AS — `agnic format` (formateur v1 par indentation)

Item P3 du TODO (ligne 366) : **Formateur officiel (`agnic format`)**
— formater les fichiers `.ag` selon un style canonique
(Devanāgarī, Latin, dandas / `;`), en respectant les sauts de
ligne intentionnels de l'auteur.

## Décisions

- **D1. Périmètre v1 (honnête).** Formatage **par lignes** qui
  préserve le découpage de l'auteur : indentation de 2 espaces
  par profondeur d'accolades (les accolades dans les chaînes, les
  caractères et les commentaires ne comptent pas), trim des
  espaces terminaux, tabs d'indentation remplacés, lignes blanches
  multiples réduites à une, CRLF converti en LF, newline final
  garanti. Aucune reflowing de tokens dans la ligne (le contenu
  intra-ligne est inchangé hors indentation) — les règles
  d'espacement fines (opérateurs, virgules) viendront avec les
  passes lexicales complètes.
- **D2. CLI.** `agnic format <fichier>` réécrit le fichier en
  place (silencieux) ; `--check` ne touche à rien et sort 1 en
  listant le fichier si le formatage diffère (usage CI).
- **D3. Commentaires.** Les commentaires de ligne sont conservés
  (leur ligne est indentée comme du code) ; les blocs de
  commentaires multi-lignes sont laissés tels quels hors trim
  terminal.

## Étapes

- [ ] Plan (ce commit).
- [x] `src/format.rs` : `format_source` + tests unitaires
  (indentation, accolades en chaînes/commentaires, idempotence).
- [x] CLI : sous-commande `format` (+ `--check`) dans `main.rs` ;
  test CLI (réécriture puis `--check` vert, `--check` rouge avant).
- [x] Docs : § Compilation de la référence, TODO ligne 366
  annotée, bilan.

## Bilan

> **Bilan agnic format (rempli en clôture, commit de base `9088a04`).**
>
> - **Tests unitaires** : 311 → 316 (+5 format) ; CLI 11 → 12. Suite e2e/API verte.
> - **Livré** : `agnic format` (sur place) et `--check` — indentation 2/profondeur d'accolades hors chaînes/commentaires, préservation des blocs et littéraux multi-lignes, CRLF/blancs/newline final normalisés, idempotent.
> - **Inattendus** : aucun écart ; le formatage ne touche pas au contenu intra-ligne (D1 assumé) — les espacements fins attendront une passe lexicale.
> - **Reste** : reflow intra-ligne (espaces opérateurs/virgules), formatage des longues chaînes multilignes construites à la main.
