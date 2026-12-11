# Tutoriel Agni — pas à pas

Bienvenue dans Agni (अग्नि), un langage compilé bilingue devanāgarī/latin, inspiré de la grammaire de Pāṇini et du modèle de Goose (piles de données, références transparentes, concurrence structurée). Chaque chapitre est un programme réel de `docs/tutoriel/exemples/` : lancez-le avec `agnic run <fichier>` et comparez avec la sortie affichée.

## 1. Bonjour

Le point d'entrée est `karyam mukhyam()` (कार्यम् मुख्यम्). `mudraya` est le `printf` typé, `print` affiche ses arguments séparés par des espaces :

```agni
// Chapitre 1 : compilez et lancez avec `agnic run 01_bonjour.ag`
karyam mukhyam() -> purnanka {
    mudraya("नमस्ते, अग्नि !\n");
    print("age:", 20 + 22);
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/01_bonjour.ag` affiche :

```text
नमस्ते, अग्नि !
age: 42
```

## 2. Variables et types

`mana` déclare une variable immuable, `parivartya` une variable mutable. Les entiers ont des largeurs réelles (`u8` boucle modulo 256 même ici), `satyam` est le booléen strict :

```agni
// Chapitre 2 : मान (immuable) / परिवर्त्य (mutable), types et casts.
// En latin translitéré, les mêmes mots-clés s'écrivent mana/parivartya.
karyam mukhyam() -> purnanka {
    mana age: purnanka = 42;
    parivartya compteur: u8 = 250;
    compteur = compteur + 10;
    mana grand: satyam = age > 40 && compteur == 4;
    mudraya("%ld %ld %ld\n", age, compteur, grand);
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/02_variables.ag` affiche :

```text
42 4 1
```

## 3. Fonctions

Les fonctions sont typées (`-> retour`), peuvent rendre plusieurs valeurs déstructurées par `mana q, r = ...`, et les lambdas typées `(x: purnanka) => expr` sont des fonctions d'ordre supérieur :

```agni
// Chapitre 3 : fonctions, retours multiples, fonctions d'ordre supérieur.
karyam double(x: purnanka) -> purnanka { pratigaccha x * 2; }
karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
    pratigaccha a / b, a % b;
}
karyam mukhyam() -> purnanka {
    mana q, r = divmod(17, 5);
    mana dix = double(5);
    mana fois_trois = ((x: purnanka) => x * 3)(dix);
    mudraya("%ld %ld %ld %ld\n", q, r, dix, fois_trois);
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/03_fonctions.ag` affiche :

```text
3 2 10 30
```

## 4. Contrôle de flux

Agni est orienté expressions : `yadi … anyatha …` et `pariksha` rendent une valeur. `prati i anu 0..5` parcourt l'intervalle [0, 5) :

```agni
// Chapitre 4 : expressions conditionnelles, boucles, filtrage.
jati Couleur { rouge, verte, bleue }
karyam mukhyam() -> purnanka {
    mana n: purnanka = 7;
    mana mot: vakyam = yadi n > 5 { "grand" } anyatha { "petit" };
    parivartya somme: purnanka = 0;
    prati i anu 0..5 { somme = somme + i; }
    mana code = pariksha Couleur::verte {
        Couleur::rouge => 1,
        Couleur::verte => 2,
        Couleur::bleue => 3,
    };
    mudraya("%s %ld %ld\n", mot, somme, code);
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/04_flux.ag` affiche :

```text
grand 10 2
```

## 5. Tableaux

La famille complète : `shreni[T]` ≡ `T[>..]` (croissant, `yojaya`), `T[k]` (fixe), `T[..k]` (borné, longueur variable), plus les tranches zéro-copie `t[a..b]` :

```agni
// Chapitre 5 : la famille de tableaux — croissant, fixe, borné, tranches.
karyam mukhyam() -> purnanka {
    parivartya tas: shreni[purnanka] = [10, 20];
    tas.yojaya(30);
    mana fixe: purnanka[3] = [1, 2, 3];
    parivartya borne: purnanka[..4] = [7, 8];
    borne.yojaya(9);
    mana dernier = borne.pop();
    mana vue = tas[0..2];
    parivartya somme: purnanka = 0;
    prati v anu vue { somme = somme + v; }
    mudraya("%ld %ld %ld %ld %ld\n", tas.dairghyam(), fixe[2], borne.dairghyam(), dernier, somme);
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/05_tableaux.ag` affiche :

```text
3 3 2 9 30
```

## 6. Structures et méthodes

`rupam` déclare une structure à disposition plate ; un champ peut avoir une valeur par défaut utilisée quand on l'omet. Les méthodes (`sadhayati`) lisent et mutent `idam` (इदम्, le récepteur) :

```agni
// Chapitre 6 : structures (रूपम्), méthodes, valeurs par défaut de champs.
rupam Pt {
    x: purnanka,
    y: purnanka = 100,
}
sadhayati Pt {
    karyam va2() -> purnanka { pratigaccha idam.x * idam.x + idam.y * idam.y; }
    karyam translate(dx: purnanka, dy: purnanka) -> shunyam {
        idam.x = idam.x + dx;
        idam.y = idam.y + dy;
    }
}
karyam mukhyam() -> purnanka {
    mana p = Pt { x: 3 };
    p.translate(3, 4);
    mudraya("%ld %ld %ld\n", p.x, p.y, p.va2());
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/06_structures.ag` affiche :

```text
6 104 10852
```

## 7. Option, Result et dictionnaire

`Option<T>` et `Result<T, E>` de `std/vikalpa.ag` remplacent les pointeurs nuls et les exceptions. Le dictionnaire `Dictionary<V>` (clés `purnanka`) se combine avec eux par `lookup(...).unwrap_or(...)` et `ok_or(...)` :

```agni
// Chapitre 7 : Option/Result et dictionnaire de la bibliothèque standard.
aayaata "std/mula.ag";
karyam mukhyam() -> purnanka {
    mana d = dictionary_new<purnanka>();
    d.update(1, 100);
    d.update(2, 200);
    mana total = d.lookup(1).unwrap_or(0) + d.lookup(2).unwrap_or(0) + d.lookup(3).unwrap_or(0);
    mana msg: vakyam = "absent";
    mana r: Result<purnanka, vakyam> = d.lookup(9).ok_or(msg);
    mudraya("%ld %s\n", total, r.unwrap_err_or("?"));
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/07_options.ag` affiche :

```text
300 absent
```

## 8. Concurrence structurée

`asamakalika { … }` lance une tâche jointe à la sortie de portée ; `प्रतीक्षस्व` / `pratikshasva` attend son résultat. Les files typées `queue[T]` transportent n'importe quelle valeur plate entre tâches :

```agni
// Chapitre 8 : tâche productrice et file typée consommée par le main.
karyam mukhyam() -> purnanka {
    mana q = queue_new<purnanka>(4);
    mana t = asamakalika {
        parivartya i: purnanka = 1;
        yavat (i <= 3) {
            queue_send(q, i * 10);
            i = i + 1;
        }
        queue_close(q);
        pratigaccha 0;
    };
    parivartya somme: purnanka = 0;
    parivartya done: satyam = mithya;
    yavat (!done) {
        mana v: purnanka = queue_recv(q, -1);
        yadi (v < 0) {
            done = satyam;
        }
        anyatha {
            somme = somme + v;
        }
    }
    mana attente: purnanka = pratikshasva(t);
    mudraya("somme=%ld attente=%ld\n", somme, attente);
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/08_concurrence.ag` affiche :

```text
somme=60 attente=0
```

## 9. JSON sans tas

`std/json.ag` parse en une énumération récursive `Json` dont les collections sont des poignées ; l'échec de parsing rend `Option::शून्यम्` :

```agni
// Chapitre 9 : JSON sans tas — parser, accéder, resérialiser.
aayaata "std/json.ag";
karyam mukhyam() -> purnanka {
    mana v = json_parse("{\"nom\": \"agni\", \"vals\": [1, 2, 3]}").unwrap_or(Json::nul);
    mana vals = json_get(v, "vals").unwrap_or(Json::nul);
    print(json_stringify(vals));
    mudraya("%s %ld\n", json_as_str(json_get(v, "nom").unwrap_or(Json::nul)).unwrap_or("?"), json_parse("[1,").is_some());
    pratigaccha 0;
}
```

`agnic run docs/tutoriel/exemples/09_json.ag` affiche :

```text
[1,2,3]
agni 0
```

## 10. Erreurs, vérification et outillage

- `agnic check <fichier>` : syntaxe + typage + échappement, sans binaire.
- `agnic format <fichier>` : indentation canonique (sur place) ; `--check` pour la CI.
- `agnic toolchain` : diagnostic `llc`/`gcc`/stdlib.
- `agnic lsp` : serveur de langage (diagnostics réels, hover, références, complétion) pour les éditeurs compatibles LSP.
- Les accès hors bornes, divisions par zéro et débordements en mode debug (`--debug` ou `-O0`) arrêtent le programme avec un diagnostic `🔥 [अग्नि-प्रमाद / Agni Panic]` localisé et un code de sortie 1 — jamais de déréférencement sauvage silencieux.

## Et ensuite ?

- La référence complète du langage : [`docs/reference.html`](reference.html).
- La feuille de route : [`TODO.md`](../TODO.md) — les vagues P2 livrées y sont détaillées (`docs/PLAN_P2*.md`).
- Les exemples bilingues du dépôt : [`examples/`](../examples/).
