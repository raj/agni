# PLAN_P2AG — Modules `json` et `csv` stdlib

Item P3 du TODO (ligne 346) : **`json`** (parseur/sérialiseur sans
tas sur enums variables) & **`csv`**. Implémentation en Agni pur
dans `std/json.ag` et `std/csv.ag`.

## Décisions

- **D1. Type JSON.** `जाति Json` récursive par poignées :
  `nul`, `bool(satyam)`, `int(purnanka)`, `float(dashamsha)`,
  `str(vakyam)`, `arr(shreni[Json])`, `obj(shreni[JsonPair])` avec
  `रूपम् JsonPair { key: vakyam, value: Json }` — aucun payload
  par valeur récursif direct (les collections sont des poignées
  `T[>..]`, la disposition reste fixe).
- **D2. Parseur.** Descente récursive à index explicite :
  `(Json, prochain_index)` ou `Option` d'échec propagé ;
  blancs JSON ignorés, chaînes avec échappements `\" \\ \/ \b \f
  \n \r \t \uXXXX` (paires de substitution combinées, UTF-8
  produit, substitution solitaire rejetée), nombres validés par
  les parseurs non-paniquants de la vague 19 (variante `int` si
  la forme est entière et tient i64, sinon `float`), profondeur
  bornée à 128. `json_parse(s) -> Option<Json>` : `शून्यम्` sur
  toute entrée invalide ou suffixe non blanc restant.
- **D3. Sérialiseur.** `json_stringify(v) -> vakyam` compact
  (sans espaces) : entiers via `vakya_sankhya`, flottants via
  `string_format_float(v, 6)`, chaînes échappées (`"`, `\`,
  contrôles en `\u00XX` sauf `\n`/`\r`/`\t` courts).
  Accès : `json_get(obj, key) -> Option<Json>`, `json_as_int/
  float/str/bool -> Option<…>` (copies de poignées partagées,
  documentées).
- **D4. CSV.** `csv_parse(s) -> shreni[shreni[vakyam]]` : champs
  entre guillemets avec `""` échappé, fins de ligne LF ou CRLF,
  dernière ligne sans saut prise en charge (saut final ne crée
  pas de ligne vide) ; `csv_write(rows) -> vakyam` : guillemets
  si le champ contient `,`, `"`, `\n` ou `\r` (doublement des
  guillemets internes), `\n` après chaque ligne.
- **D5. Borne de vague.** Pas de flux/lecture incrémentale, pas
  de pretty-print JSON, pas de validation de schéma, pas de
  CSV à séparateur paramétrable (virgule fixe).

## Étapes

- [ ] Plan (ce commit).
- [x] `std/json.ag` : type, parseur complet, sérialiseur, accès.
- [x] `std/csv.ag` : parseur CSV cité/échappé, sérialiseur.
- [x] Imports dans `std/mula.ag`.
- [x] Fixtures `run/json_module.ag` (aller-retour complet, accès,
  rejets invalides) et `run/csv_module.ag` (citations, CRLF,
  champs vides, aller-retour).
- [x] Docs : § stdlib, TODO ligne 346 cochée, bilan.

## Bilan

> **Bilan json/csv (rempli en clôture, commit de base `0f07056`).**
> - **Tests unitaires** : 309 inchangé (Agni pur) ; suite e2e/cli/API verte. **Fixtures ajoutées** : `run/json_module.ag`, `run/csv_module.ag`.
> - **Livré** : Json récursif par poignées, parseur complet à rejets propres (profondeur 128, \uXXXX+substitution, zéros initiaux rejetés), sérialiseur compact, accès typés ; CSV cité/échappé dans les deux sens.
> - **Inattendus** : (1) les retours multiples refusent les éléments `श्रेणi` — le parseur a été refactorisé en état explicite `JsonParser&` à retour unique `Option` ; (2) pousser la poignée d'une locale croissante dans un tableau puis réassigner la locale corrompt les éléments rangés (même allocation de pile propre réécrite) — `csv_parse` pousse des `copy()` profonds.
> - **Reste** : pretty-print, flux incrémentaux, formats exotiques (ligne 346 cochée au périmètre D5 du plan).
