# 5. Structures

## 5.1. Déclarer et instancier

Une structure se déclare avec `रूपम्` / `rupam` et s'instancie
littéralement, champ par champ :

```agni
rupam bindu {
    x: purnanka,
    y: purnanka
}

karyam mukhyam() -> purnanka {
    mana p: bindu = bindu { x: 10, y: 20 };
    mudraya("%ld %ld\n", p.x, p.y);
    p.x = 30;                          // mutation de champ
    pratigaccha 0;
}
```

```text
10 20
```

Un champ peut déclarer une valeur par défaut (`= expr`) : aux
instanciations qui l'omettent, l'expression est évaluée et vérifiée
contre le type du champ. Omettre un champ sans défaut reste une erreur.

```agni
nityam base: purnanka = 100;
rupam Pt { x: purnanka = 7, s: vakyam = "defaut", y: purnanka = base + 1 }

karyam mukhyam() -> purnanka {
    mana a = Pt { x: 1 };              // s = "defaut", y = 101
    mudraya("%s %ld\n", a.s, a.y);
    pratigaccha 0;
}
```

```text
defaut 101
```

## 5.2. Sémantique par valeur

Une `रूपम्` (comme une `जाति`) **possède** sa valeur — c'est la différence
centrale avec un pointeur :

- `mana q = p;` et `q = p;` **copient** tous les champs ; modifier `q`
  ne touche pas `p` ;
- un paramètre reçoit une **copie** : ses modifications ne sont pas
  visibles chez l'appelant — sauf `idam` dans une méthode (chapitre 7) ;
- le retour rend une copie valide indépendamment des locales de l'appelé ;
- un champ `रूपम्` est **embarqué par valeur** dans la structure
  englobante (pas de pointeur caché), et stocker une structure dans une
  `श्रेणी` l'embarque en ligne à sa taille réelle.

```agni
rupam antah { b: purnanka }
rupam bahya { i: antah, n: purnanka }

karyam nirmaya(v: purnanka) -> bahya {
    pratigaccha bahya { i: antah { b: v }, n: 1 };
}

karyam mukhyam() -> purnanka {
    mana o = nirmaya(5);
    mana copie = o;                    // copie par valeur
    o.i.b = 6;
    mudraya("%ld %ld\n", o.i.b, copie.i.b);
    pratigaccha 0;
}
```

```text
6 5
```

Conséquence immédiate : un type récursif par valeur (une structure qui se
contient elle-même, directement ou via une autre) n'a pas de taille
finie et est rejeté. Pour une structure de données arborescente,
rangez les nœuds dans une `श्रेणी` et désignez-les par index — ou par
référence relative (section 4.4).
