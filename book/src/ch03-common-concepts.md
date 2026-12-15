# 3. Concepts communs

## 3.1. Variables : immuables par défaut

Une variable se déclare avec `मान` / `mana`, avec inférence ou annotation :

```agni
karyam mukhyam() -> purnanka {
    mana age = 42;                    // inféré : purnanka
    mana nom: vakyam = "agni";        // annoté
    mana ville = "Paris";
    // mudraya vérifie chaque spécificateur contre son argument :
    // un mauvais appariement est une erreur de compilation.
    mudraya("%ld %s %s\n", age, nom, ville);
    pratigaccha 0;
}
```

```text
42 agni Paris
```

Une variable `mana` est **immuable** : on ne peut pas la réaffecter.
Pour une variable que l'on modifie, `परिवर्त्य` / `parivartya` :

```agni
parivartya compteur = 10;
compteur = compteur + 5;              // compteur = 15
compteur += 1;                        // 16 (assignation composée)
// compteur = "x";                    // erreur : type et immuabilité sont vérifiés
```

L'immuabilité est **superficielle** : `para` fige le lien, pas le
contenu. Écrire dans un champ (`p.x = 30`) ou un élément (`t[0] = 99`)
d'une variable immuable reste légal — ce sont les mutations du lien
lui-même qui sont refusées. Les paramètres, eux, restent réassignables
dans le corps.

Chaque déclaration doit initialiser ; un littéral vide `[]` n'est accepté
qu'avec une annotation `shreni[T]`.

**Globales par thread.** `global parivartya compteur: purnanka = 0;`
déclare une globale dont chaque thread — `main` comme chaque tâche —
possède sa propre copie, initialisée une fois au premier usage du thread.
Une globale `mana` ne peut pas être réassignée.

## 3.2. Types et largeurs réelles

Les types scalaires d'Agni ont la largeur qu'ils annoncent :

| Type | Écriture | Représentation |
| :--- | :--- | :--- |
| Entier 64 bits | `पूर्णाङ्कः` / `purnanka` (`i64`, `int`) | `i64` |
| Entiers dimensionnés | `i8`, `i16`, `i32`, `u8`, `u16`, `u32`, `u64` | leur largeur |
| Flottant double | `दशांशः` / `dashamsha` (`f64`) | `double` |
| Flottant simple | `f32` | `float` |
| Booléen | `सत्यम्` / `satyam` (`bool`) | `i1` |
| Chaîne | `वाक्यम्` / `vakyam` | alias de `shreni[u8]` (section 3.4) |
| Vide (retour seul) | `शून्यम्` / `shunyam` (`void`) | — |

Il n'y a pas de `char` — un caractère littéral (`'A'`, `'\n'`) est un
entier — et pas de tuples stockables : les retours multiples sont des
agrégats internes (section 7.1).

```agni
parivartya v: u8 = 250;
v = v + 10;                           // 4 : les non signés bouclent modulo 256
mana s: i32 = -8;
mana k = s << 28 >> 1;                // -1073741824 : >> arithmétique
mana l = (s as! u32) >> 28;           // 15 : même valeur, lue sans signe
mudraya("%ld %ld %ld\n", v, k, l);
```

```text
4 -1073741824 15
```

L'arithmétique se fait à la **largeur des opérandes**. Les signés
débordent en mode debug (abort explicite) et bouclent en release ; les
non signés bouclent toujours. La division entière tronque vers zéro
(sémantique C) et panique toujours sur division par zéro ou
`i64::MIN / -1`, même optimisé.

## 3.3. Scalaires, opérateurs, conversions

Les opérateurs binaires ont la précédence de Rust — les opérateurs bit à
bit lient plus fort que les comparaisons :

```agni
mana drapeaux = 1 | 4 | 8;            // 13
mana test = drapeaux & 4 != 0;        // (drapeaux & 4) != 0 → satyam
mana champ = (492 >> 4) & 15;         // 14
mana signe = -8 >> 1;                 // -4 : décalage arithmétique
mana inverse = ~21;                   // -22 : complément à deux
mudraya("%ld %ld %ld %ld %ld\n", drapeaux, test, champ, signe, inverse);
```

```text
13 1 14 -4 -22
```

Les comparaisons ne s'enchaînent pas (`a < b < c` est une erreur) ; les
unaire lient plus fort que tout (`-a * b` = `(-a) * b`, `-p.x` =
`-(p.x)`).

**Type commun.** Un opérateur binaire travaille à un seul type : types
égaux, ou un littéral qui prend le type de l'autre opérande, ou un
élargissement implicite unique (entier ou non signé vers plus large de
même famille, `f32 → f64`, entier → flottant). Tout le reste exige un
cast explicite — il n'y a **aucune** conversion numérique implicite autre
que ces élargissements.

**Conversions.** `x as T` convertit ; en mode debug, elle avorte si la
valeur change. `x as! T` tronque sans jamais vérifier. Vers un flottant,
jamais vérifié ; d'un flottant vers un entier : troncature vers zéro,
saturation aux bornes, `NaN → 0` — toujours défini, jamais indéfini.
`परिवर्तय` / `parivartaya(x)` est la conversion directionnelle entre
`purnanka` et `dashamsha` :

```agni
mana a = parivartaya(22) / parivartaya(7);   // dashamsha : 3.142857…
mana b = parivartaya(3.99);                  // purnanka : 3
mudraya("%f %ld\n", a, b);
```

```text
3.142857 3
```

## 3.4. Chaînes de caractères

Une chaîne est un **tableau d'octets** : `वाक्यम्` / `vakyam` est un alias
exact de `श्रेणी[u8]`. Toute la famille `u8` (`u8[>..]`, `u8[k]`,
`const u8[:]`, …) est acceptée là où une chaîne est attendue, avec copie
vers le tableau quand la destination est une `shreni[u8]`. Les littéraux
sont des `const u8[:]` statiques — vus sans copie. `+` concatène deux
valeurs de la famille ; `==`/`!=` comparent les octets, longueur comprise.

```agni
mana s1: vakyam = "नमस्ते ";
mana s2: vakyam = "अग्नि !";
mana sandesha = s1 + s2;
mudraya("%s\n", sandesha);
mudraya("%ld\n", vakya_dairghyam(sandesha));   // longueur en octets
```

```text
नमस्ते अग्नि !
36
```

(« नमस्ते अग्नि ! » en UTF-8 fait 36 octets.) Les natives de chaînes
(`vakya_sankhya`, `vakya_tulana`, `anka_patha`, `dashamsha_patha`,
`patha_pankti`) sont détaillées en annexe B ; le parsing strict (`"12x"`
panique dans `anka_patha`) et les utilitaires de la stdlib (casse,
découpage, recherche) au chapitre 10.
