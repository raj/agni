# 7. Fonctions, méthodes et traits

## 7.1. Fonctions et retours multiples

Une fonction se déclare avec `कार्यम्` / `karyam`, des paramètres nommés
et typés, et un type de retour après `->` (sans type de retour : elle
rend `शून्यम्`). Une fonction qui rend une valeur doit le faire sur tous
les chemins ; les appels et la récursivité sont vérifiés statiquement
(arité, types, existence).

Les paramètres sans annotation sont **polymorphes** (monomorphisés) —
voir le chapitre 11. Dans une signature de trait (`धर्म`), en revanche,
le type explicite est obligatoire.

**Retours multiples.** Plusieurs valeurs après `->`, déstructurées par
`mana q, r = f();` (le joker `_` ignore une valeur) :

```agni
karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
    pratigaccha a / b, a % b;
}

karyam mukhyam() -> purnanka {
    mana q, r = divmod(17, 5);        // q = 3, r = 2
    mana _, reste = divmod(9, 4);     // reste = 1
    mudraya("%ld %ld %ld\n", q, r, reste);
    pratigaccha 0;
}
```

```text
3 2 1
```

Un agrégat de retour multiple n'est pas une valeur stockable : il se
déstructure à la déclaration, ne se passe ni en opérande ni en argument.
Les types rendus sont des scalaires, des `रूपम्` et des `जाति` — une
`श्रेणी`/`वाक्यम्` se rend **seule** (elle est promue au retour, chapitre
8).

Le point d'entrée est `mukhyam`/`main`, de retour `purnanka` (le code de
sortie).

## 7.2. Méthodes, `इदम्` et UFCS

Dans un bloc `साधयति` / `sadhayati`, une méthode reçoit implicitement
`इदम्` / `idam` : l'instance de l'appelant, par référence (comme
`&mut self`). `idam.x = 5;` modifie bien l'objet ; un paramètre ordinaire,
lui, est une copie (section 5.2).

```agni
rupam bindu { x: purnanka, y: purnanka }

sadhayati bindu {
    karyam somme() -> purnanka { pratigaccha idam.x + idam.y; }
    karyam translate(d: purnanka) -> shunyam { idam.x = idam.x + d; }
}

karyam mukhyam() -> purnanka {
    mana p = bindu { x: 1, y: 2 };
    p.translate(10);
    mudraya("%ld %ld\n", p.x, p.somme());
    pratigaccha 0;
}
```

```text
11 13
```

**UFCS.** Si le type du receveur n'a pas de méthode `f`, `x.f(a)` se
résout vers la fonction `f(x, a)` de l'espace de noms du type receveur —
une vraie méthode reste prioritaire. Le receveur devient le premier
argument : copié pour un paramètre valeur, emprunté (comme `idam`) pour
un `T&`. C'est le mécanisme qui permet d'écrire `p.somme()` pour une
fonction libre `somme(p: Pt)` rangée dans le module du type.

## 7.3. Traits (`धर्म`/`साधयति`)

Un trait — une interface — se déclare avec `धर्म` / `dharma`, signatures
sans corps :

```agni
dharma pradarshaka {
    karyam darshaya() -> shunyam;
}

bindu sadhayati pradarshaka {
    karyam darshaya() -> shunyam {
        mudraya("bindu(%ld, %ld)\n", idam.x, idam.y);
    }
}
```

`bindu sadhayati pradarshaka { … }` lie la structure au trait : le
compilateur vérifie que toutes les méthodes du trait sont implémentées,
avec les bonnes signatures. Il n'y a pas d'objets-traits dynamiques :
les traits servent de contrats vérifiés à la compilation et de
documentation — l'appel reste toujours statique (`p.darshaya()`).

## 7.4. Fonctions comme valeurs (`vidhi`)

Le type `विधिः` / `vidhi[T1, …] -> R` désigne une fonction : une fonction
nommée s'y convertit implicitement, et une lambda `(params) => expr` la
produit. Les valeurs sont des pointeurs de fonctions **sans capture** en
vague 1 : une lambda ne voit que ses paramètres (et les constantes
globales).

```agni
karyam double(x: purnanka) -> purnanka { pratigaccha x * 2; }
karyam applique(f: vidhi[purnanka] -> purnanka, v: purnanka) -> purnanka {
    pratigaccha f(v) + f(v + 1);
}

karyam mukhyam() -> purnanka {
    mana g: vidhi[purnanka] -> purnanka = double;
    mana i = applique((x) => x + 100, 1);      // lambda inférée
    mana j = ((x: purnanka) => x * 3)(5);      // appel immédiat : 15
    mudraya("%ld %ld %ld\n", g(21), i, j);
    pratigaccha 0;
}
```

```text
42 203 15
```

Une variable `vidhi` s'appelle comme une fonction, vérifiée contre son
type ; les fonctions génériques acceptent des paramètres `vidhi`.
