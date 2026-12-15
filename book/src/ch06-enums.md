# 6. Énumérations et filtrage

## 6.1. Variantes et `परीक्ष`

Une `जाति` / `jati` est un type algébrique : des variantes unitaires ou
porteuses d'une valeur. On construit avec `::`, on filtre avec `परीक्ष` /
`pariksha` :

```agni
jati vikalpah {
    asti(purnanka),
    shunyam
}

karyam mukhyam() -> purnanka {
    mana v1: vikalpah = vikalpah::asti(42);
    mana v2: vikalpah = vikalpah::shunyam;
    pariksha v1 {
        vikalpah::asti(mulyam) => {
            mudraya("valeur : %ld\n", mulyam);
        },
        vikalpah::shunyam => {
            mudraya("vide\n");
        }
    }
    pariksha v2 {
        vikalpah::asti(mulyam) => { mudraya("valeur : %ld\n", mulyam); },
        vikalpah::shunyam => { mudraya("vide\n"); }
    }
    pratigaccha 0;
}
```

```text
valeur : 42
vide
```

Les variantes unitaires s'écrivent sans parenthèses ; le joker `_` (ou
`अन्यथा`) capture tout le reste. Plusieurs variantes peuvent partager un
bras (`A::x | A::y => …`), sans liaison de payload dans les alternatives.
Comme les structures, les `जाति` ont une sémantique par valeur. En
mémoire : un discriminant `i64` suivi de la zone du plus grand payload —
un payload porteur de Data Stack y est rangé par pointeur.

`परीक्ष` est aussi une **expression** : un bras peut être une expression
seule (`=> x + 1`), et le filtrage rend la valeur du premier bras qui en
produit une — un bras terminé par `प्रतिगच्छ`/`त्यज`/`पुनः` ne rend pas de
valeur et ne participe pas au type du résultat.

## 6.2. Motifs sur les scalaires et les structures

`परीक्ष` filtre aussi directement un entier : littéraux, intervalles
`a..b` / `a..=b`, alternatives. Sur un entier, le joker est obligatoire
(exhaustivité non prouvable) et doit rester le dernier bras.

```agni
karyam classe(n: purnanka) -> vakyam {
    pratigaccha pariksha n {
        0 => "zéro",
        1..10 => "petit",
        10..=99 => "moyen",
        100 | 200 => "rond",
        _ => "grand"
    };
}

karyam mukhyam() -> purnanka {
    mudraya("%s %s %s\n", classe(0), classe(42), classe(100));
    pratigaccha 0;
}
```

```text
zéro moyen rond
```

Les **déconstructions de structures** lient les champs nommés (les autres
sont ignorés) et les sous-motifs récurrsent librement — le filtrage doit
alors contenir un bras total. Sur un scrutinee `T&`/`T?`, un motif peut
traverser la référence avec `&` (ou `const &`) ; les liaisons copient les
valeurs, et le cas `null` d'une optionnelle exige le joker.

```agni
rupam Pt { x: purnanka, y: purnanka }

karyam somme(p: Pt) -> purnanka {
    pratigaccha pariksha p {
        Pt { x: 0, y: v } => v,
        Pt { x: a, y: b } => a + b
    };
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %ld\n", somme(Pt { x: 0, y: 7 }), somme(Pt { x: 3, y: 4 }));
    pratigaccha 0;
}
```

```text
7 7
```
