# 4. Tableaux et piles propres

## 4.1. `श्रेणी` : le tableau dynamique

Une `श्रेणी` / `shreni[T]` est un tableau dynamique alloué sur la pile de
données : un bloc contigu `[taille | élément 0 | élément 1 | …]`, chaque
élément à sa taille réelle selon son type.

```agni
karyam mukhyam() -> purnanka {
    mana ankani = [1, 2, 3, 4, 5];       // littéral, type inféré
    mana x = ankani[2];                  // lecture : 3
    ankani[0] = 100;                     // écriture
    mudraya("%ld %ld %ld\n", x, ankani[0], ankani.dairghyam());
    pratigaccha 0;
}
```

```text
3 100 5
```

Les éléments sont homogènes (`[1, 2.5]` est une erreur), de n'importe quel
type — y compris des tableaux imbriqués (`shreni[shreni[purnanka]]`) et
des structures (chapitre 5). Tout accès hors bornes panique à
l'exécution avec la position :

```text
🔥 [अग्नि-प्रमाद / Agni Panic] : Index hors limites : index 7 pour une taille de 3
```

Le littéral vide `[]` a besoin d'une annotation (`shreni[T]`) : sans
élément, le type vient de l'annotation.

## 4.2. Pousser sans recopier (`योजय`)

`योजय` / `yojaya` / `push` ajoute un élément en fin de tableau. Sur une
**variable locale croissante**, c'est un simple avancement du sommet de
*sa propre pile* : O(1), jamais de recopie, même en alternance avec
d'autres tableaux — et l'adresse des éléments est stable jusqu'à la
sortie de portée de la variable.

```agni
karyam mukhyam() -> purnanka {
    mana carres: shreni[purnanka] = [];
    parivartya i = 1;
    yavat (i <= 5) {
        carres.yojaya(i * i);
        i = i + 1;
    }
    mudraya("%ld %ld\n", carres.dairghyam(), carres[4]);   // 5 25
    pratigaccha 0;
}
```

La cible d'un `योजय` doit être une variable locale croissante ou un
champ `श्रेणी` d'une structure. Pousser sur un paramètre, une référence
(`T&`), un élément de tableau ou une valeur temporaire est refusé à la
compilation — sinon le tableau devrait être recopié et les références à
ses éléments deviendraient fausses. Les champs de structure vivent sur
la pile commune : leur `योजय` peut recopier (repli par recopie si le
champ n'est pas au sommet), et il est refusé si une vue (`&…[…]`, tranche)
vise ses éléments dans la même fonction.

Le pendant lecture-modification : `pop()` retire et rend le dernier
élément (panic sur vide), `clear()` vide, `resize(n)` fixe la longueur
(complétée par des valeurs par défaut), `cap()` lit la capacité. Ces
trois opérations appartiennent au type `T[>..<]` (croissant *et*
rétrécissant) ; un `T[>..]` les refuse au typage. Même blocage des vues
actives que pour toutes les familles (section 4.3).

**Copies explicites.** Déclarer ou réaffecter une variable croissante
depuis un lieu du même type (`mana b = a;`) est refusé — copie implicite
O(n) : utilisez `copy(a)` pour une copie profonde explicite. Les
littéraux, les appels et les paramètres (poignées partagées) ne sont pas
des copies.

## 4.3. Familles de tableaux

Au-delà de la `श्रेणी` (`T[>..]`, croissante), Agni distingue la longueur
et la capacité comme deux choses séparées :

- **`T[k]` — tableau fixe.**_exactement_ `k` éléments en ligne, dans la
  variable ou le champ. Indice vérifié contre `k`. Pas de `योजय`.
- **`T[..k]` — borné.** `k` éléments en ligne précédés d'une longueur
  courante : `push` borné par la capacité (panic si pleine),
  `pop`/`clear`/`resize` en place, `cap()` vaut `k`.
- **`T[..]` — capacité runtime.** Alloué à la construction pour sa
  capacité exacte ; la longueur varie en dessous sans jamais déplacer
  l'adresse.
- **`T[]` — figé.** Dimensionné à la construction, longueur fixe :
  `push`/`pop`/`clear`/`resize` refusés, éléments mutables.
- **`u8[varint]`** (et `T[varint]` en général) : le nombre d'éléments est
  encodé en LEB128 devant les données — 1 octet d'en-tête pour les
  petites longueurs au lieu de 8. Longueur figée à la construction.

```agni
karyam mukhyam() -> purnanka {
    parivartya b: purnanka[..4] = [10, 20];
    b.yojaya(30);                 // longueur 3, stockage fixe
    mana x = b.pop();             // 30
    b.resize(4);                  // [10, 20, 0, 0]
    mudraya("%ld %ld %ld\n", b.dairghyam(), b.cap(), x);
    pratigaccha 0;
}
```

```text
4 4 30
```

Toutes les familles partagent le même blocage : `pop`/`clear`/`resize`
sont refusés sur un conteneur dont un élément est visé par une référence
ou une tranche créé *avant* l'opération dans la même fonction — une vue
créée après vise le nouveau contenu et reste valable.

## 4.4. Références et tranches

Une référence `T&` (ou `const T&`) est un pointeur vers le stockage
désigné, avec **accès transparent** : champs, indices, méthodes et
opérandes voient le désigné. `&emplacement` (variable, champ ou élément
— jamais une valeur temporaire) la crée ; `r = v` écrit **au travers** ;
`r .= &x` réaffecte la référence elle-même ; `.==`/`.!=` comparent les
identités.

```agni
karyam mukhyam() -> purnanka {
    parivartya x: purnanka = 10;
    parivartya r = &x;
    r = 32;                       // x vaut 32
    mana v = r + 8;               // 40 : accès transparent
    mudraya("%ld %ld\n", x, v);
    pratigaccha 0;
}
```

```text
32 40
```

Une tranche `T[:]` est une **vue** `(adresse, longueur)` sur une
`shreni`, un fixe ou une autre tranche : indexation et écritures passent
au travers, pas de `योजय`, bornes vérifiées à la création
(`a[1..4]`, `a[..2]`, `a[2..]`, `a[:]`, forme inclusive `a[1..=2]`).

Références et tranches sont **enracinées** : chacune désigne le stockage
d'une variable racine, et ne peut pas lui survivre. Ranger (variable,
retour) une référence dans un emplacement de portée plus courte que sa
racine est une erreur de compilation qui nomme les deux positions ;
rendre une vue vers une variable locale d'une fonction est refusé.
Le chapitre 8 donne les règles de racines complètes.

Les références peuvent aussi être **optionnelles** (`T?`, littéral
`null`/`रिक्तम्`) ou **relatives compactes** (`T&<u32 in pool>` : un offset
d'éléments au lieu d'un pointeur) — voir la section 6 de la
référence du langage.
