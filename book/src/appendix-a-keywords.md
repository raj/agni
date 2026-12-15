# Annexe A. Mots-clés

Chaque mot-clé existe en devanāgarī et en latin ; certains acceptent des
alias occidentaux. Les deux écritures se mélangent librement dans un même
fichier. (Table complète, source de vérité :
`docs/reference.html`, annexe A.)

| Devanāgarī | Latin | Alias | Rôle |
| :--- | :--- | :--- | :--- |
| `कार्यम्` | `karyam` | — | Déclaration de fonction |
| `मुख्यम्` | `mukhyam` | — | Point d'entrée |
| `पूर्णाङ्कः` | `purnanka` | `i64`, `int`, `ankah` | Entier 64 bits |
| `दशांशः` | `dashamsha` | `f64`, `float`, `double` | Flottant double |
| `वाक्यम्` | `vakyam` | `string`, `str` | Chaîne UTF-8 |
| `शून्यम्` | `shunyam` | `void` | Type vide |
| `सत्यम्` | `satyam` | `bool`, `boolean` | Booléen |
| `मिथ्या` | `mithya` | — | Faux |
| `मान` | `mana` | — | Variable immuable |
| `परिवर्त्य` | `parivartya` | — | Variable réassignable |
| — | `i8`, `i16`, `i32`, `u8`, `u16`, `u32`, `u64` | — | Entiers dimensionnés |
| — | `f32` | — | Flottant simple précision |
| — | `as`, `as!` | — | Conversion explicite (vérifiée / jamais vérifiée) |
| `यदि` | `yadi` | — | Condition |
| `तर्हि` | `tarhi` | — | Alors (optionnel) |
| `अन्यथा` | `anyatha` | — | Sinon / motif générique |
| `यावत्` | `yavat` | — | Boucle tant que |
| `प्रति` | `prati` | — | Boucle sur intervalle / collection |
| `अनु` | `anu` | — | « dans » : itérable d'une boucle `प्रति` |
| `त्यज` | `tyaj` | `break` | Sortie de boucle |
| `पुनः` | `punah` | `continue` | Itération suivante |
| `प्रतिगच्छ` | `pratigaccha` | — | Retour de valeur |
| `मुद्रय` | `mudraya` | — | Affichage |
| `रूपम्` | `rupam` | — | Structure |
| `धर्म` | `dharma` | `dharmah` | Trait / interface |
| `साधयति` | `sadhayati` | — | Implémentation |
| `इदम्` | `idam` | — | Instance courante (self) |
| `बाह्यम्` | `extern` | `bahyam` | Fonction C externe (FFI) |
| `रिक्तम्` | `null` | — | Littéral de référence optionnelle nulle (`T?`) |
| `रक्षा` | `guard` | `raksha` | Garde à sortie abrupte |
| `स्थगितम्` | `defer` | `sthagitam` | Bloc exécuté à toute sortie de portée |
| `गुप्त` | `gupta` | — | Déclaration privée au fichier |
| `प्रकट` | `prakata` | `pub` | Déclaration publique explicite |
| `विधिः` | `vidhi` | — | Type fonction (`vidhi[T] -> R`) |
| `जाति` | `jati` | — | Enum / type algébrique |
| `परीक्ष` | `pariksha` | — | Filtrage par motif |
| `क्षेत्रम्` | `kshetram` | `kshetra` | Scope mémoire |
| `श्रेणी` | `shreni` | — | Tableau |
| `असमकालिक` | `asamakalika` | `async` | Tâche asynchrone |
| `प्रतीक्षस्व` | `pratikshasva` | `await` | Await |
| `नाडी` | `nadi` | — | Type canal |
| `प्रतिज्ञा` | `pratijna` | `task` | Type poignée de tâche (nom de type) |
| `प्रेषय` | `preshaya` | — | Envoi de canal |
| `स्वीकुरु` | `svikuru` | — | Réception de canal |
| `समर्पण` | `samarpana` | — | Céder la main |
| `आयात` | `aayaata` | `import` | Import de module |
| `वैश्विकम्` | `vaishvikam` | `global` | Variable globale par thread |
| `नामस्थानम्` | `namespace` | — | Espace de noms (en tête de fichier) |
| `नित्यम्` | `nityam` | — | Constante globale |
| `प्रकार` | `prakara` | — | Alias de type |
| `निश्चयम्` | `nishchayam` | `assert` | Assertion à l'exécution |
| `मात्रा` | `matra` | `sizeof` | Taille d'un type en octets (constante) |
| `विस्थापनम्` | `visthapanam` | `offsetof` | Décalage d'un champ (constante) |
| `_` | `_` | — | Joker d'un bras de `परीक्ष` |
| `। ॥` | `;` | — | Fin d'instruction (danda) |
