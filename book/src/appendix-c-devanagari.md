# Annexe C. Saisie du devanāgarī

**Aucune obligation d'utiliser un clavier devanāgarī.** Toute la syntaxe
d'Agni — mots-clés, types, fonctions natives, chiffres (`0`–`9`) et
terminateurs d'instructions (`;`) — dispose d'une translittération
latine ASCII exacte, et les deux écritures sont strictement équivalentes
dans un même fichier source (annexe A).

**Normalisation NFC.** Les identifiants et les littéraux de chaînes sont
normalisés en NFC au lexing (composition latin/grec/cyrillique/
devanāgarī + hangul) : une lettre accentuée ou un matra combiné écrit en
forme décomposée désigne le même nom et la même chaîne que sa forme
composée. La décomposition canonique est complète avant composition :
une lettre à nukta du devanāgarī (क़, U+0958, dont la composition est
exclue par Unicode) donne le même jeton que क suivi du nukta, les deux
sous la forme décomposée que la norme prescrit. Les diagnostics gardent
le texte source d'origine.

## Dispositions de clavier

- **Claviers phonétiques (recommandés pour débuter).** Les frappes
  suivent la prononciation latine (`ka` → `क`, `m` final + virāma →
  `म्`). Sous Linux : `ibus-m17n` ou `fcitx5-m17n` (`hi-itrans`,
  `sa-itrans`, `hi-phonetic`, ou XKB *Indian — Hindi (Bolnagri)*). Sous
  macOS : *Devanāgarī — QWERTY*. Sous Windows : disposition *Phonetic*
  pour l'hindi ou le sanskrit.
- **Clavier InScript.** Disposition standard normalisée sous Linux
  (`in`), Windows et macOS : voyelles à gauche, consonnes groupées par
  point d'articulation à droite, touche dédiée pour le virāma (`्`).

## Chiffres, dandas et diacritiques utiles

| Catégorie | Caractères | Équivalent Agni / saisie |
| :--- | :--- | :--- |
| Chiffres devanāgarī | `० १ २ ३ ४ ५ ६ ७ ८ ९` (U+0966–U+096F) | Identiques à `0 1 2 3 4 5 6 7 8 9` |
| Danda / double danda | `।` (U+0964) · `॥` (U+0965) | Identiques à `;` en fin d'instruction |
| Virāma / halant | `्` (U+094D) | Supprime la voyelle inhérente *a* : ex. `य` + `्` + `म` + `्` dans `कार्यम्` |
| Anusvāra / visarga | `ं` (U+0902) · `ः` (U+0903) | Ex. : `पूर्णाङ्कः` (`purnanka`), `दशांशः` (`dashamsha`) |

Notez que les dandas, bien qu'appartenant au bloc Unicode devanāgarī, ne
font jamais partie d'un identifiant : `क॥` se lit `क` suivi d'un danda.

**Astuce d'édition.** Sous Linux (GTK/terminal), saisissez n'importe quel
caractère par son code Unicode via `Ctrl`+`Shift`+`U`, le code, puis
`Entrée` (par exemple `0964` pour `।`). L'extension VS Code
`editors/vscode-agni` assure la coloration syntaxique pour les deux
écritures.
