# PLAN_P2AN — Normalisation Unicode NFC dans le lexer

Item P3 du TODO (ligne 160) : **gestion avancée de l'Unicode** —
normalisation NFC/NFD. Périmètre de cette vague : les identifiants
et les littéraux de chaînes/caractères du source sont normalisés
en **NFC** par le lexer, pour qu'un nom ou un texte écrit en forme
décomposée (paratextes, copier-coller malades) désigne la même
chose que sa forme composée.

## Décisions

- **D1. Algorithme (sous-ensemble documenté).** Réordonnancement
  canonique des marques combinantes par classe de combinaison,
  puis composition primaire (starter + marque) via une table
  générée depuis les données Unicode (blocs latin, grec,
  cyrillique, devanāgarī) ; composition hangul L/V/T
  algorithmique. Hors périmètre : décompositions complètes
  (NFD), formes de compatibilité (NFKC), reordonnancements
  exotiques au-delà des classes usuelles.
- **D2. Sites.** Valeur des tokens identifiant, chaîne et
  caractère, avant la reconnaissance des mots-clés (un mot-clé
  décomposé reste un mot-clé). Les commentaires et l'affichage
  des diagnostics gardent le texte source d'origine.
- **D3. Borne.** Pas de normalisation à l'exécution (les chaînes
  construites à chaud ne sont pas renormalisées), pas de
  pliage insensible à la casse.

## Étapes

- [ ] Plan (ce commit).
- [x] `src/lexer.rs` : `normalize_nfc` (réordonnancement par
  classe, composition par table générée + hangul), appliquée aux
  identifiants et littéraux.
- [x] Tests unitaires lexer : identifiant décomposé ≡ composé,
  chaîne `e`+U+0301 ≡ `é`, jamos hangul, paire devanāgarī.
- [x] Fixture `run/nfc_source.ag` (source en décomposé, sortie en
  octets composés attendue).
- [x] Docs : annexe D de la référence (mention NFC), TODO ligne
  160 annotée, bilan.

## Bilan

> **Bilan NFC (rempli en clôture, commit de base `39ce4b1`).**
>
> - **Tests unitaires** : 309 → 310. **Fixture ajoutée** : `run/nfc_source.ag` (identifiant et littéral décomposés, sortie composée de 5 octets).
> - **Livré** : `normalize_nfc` dans le lexer (réordonnancement canonique par classe + composition primaire par table générée et hangul L/V/T), appliquée aux identifiants (avant les mots-clés) et aux littéraux de chaînes ; marques combinantes admises dans les identifiants.
> - **Inattendus** : (1) les marques combinantes n'étaient pas admises en continuation d'identifiant (`is_alphanumeric` faux pour U+0301) — le lexer les rejetait avant toute normalisation ; (2) la paire devanāgarī क+ nukta est une composition *exclue* en Unicode : NFC la laisse décomposée, la table générée est fidèle et le test l'épingle.
> - **Reste** : NFD, renormalisation des chaînes construites à l'exécution, ligatures/conjointes (ligne 161).
