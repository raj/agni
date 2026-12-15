# 8. Le modèle mémoire

C'est le chapitre qui fait d'Agni autre chose qu'un C avec des mots
sanskrits. Tout y est mesurable avec une seule fonction native :
`smriti_upayogah()` rend les octets utilisés de la pile commune.

## 8.1. La Data Stack

Chaque thread possède une **pile de données** réservée (1 Gio d'espace
virtuel, pages attribuées à la demande, page de garde), isolée par TLS.
Allouer une `श्रेणी` ou une chaîne construite, c'est avancer le sommet
d'un pointeur (*pointer bump*) ; les variables elles-mêmes vivent sur la
pile d'appels (allocas). Il n'y a ni ramasse-miettes, ni destructeurs,
ni `free` manuel : libérer, c'est reculer le sommet à une marque
antérieure.

Plusieurs piles coexistent par thread :

- la **pile commune** (id 0) : les allocations des fonctions appelées, les
  champs de structures, les chaînes construites (locales, concaténations
  par valeur) ;
- une **pile propre par variable locale croissante** (`T[>..]` /
  `T[>..<]`) et par champ croissant de structure racine : le `योजय` y est
  un avancement du sommet, en O(1) sans recopie, et les adresses sont
  stables.

Le dépassement de capacité panique explicitement — la page de garde
n'est qu'un filet, jamais le mécanisme nominal.

## 8.2. `क्षेत्र` : libérer en une instruction

Un bloc `क्षेत्र` / `kshetram` sauvegarde le sommet à l'entrée et le
restaure à la sortie, y compris par `त्यज`/`पुनः`/`प्रतिगच्छ` (avec
jointure des tâches lancées dedans et exécution des `defer`) :

```agni
karyam mukhyam() -> purnanka {
    mana m0 = smriti_upayogah();
    kshetram {
        mana t: shreni[purnanka] = [10, 20, 30];
        mana s: vakyam = "bonjour" + " monde";
        mudraya("%s %ld\n", s, smriti_upayogah() - m0);   // > 0
    }
    mudraya("%ld\n", smriti_upayogah() - m0);             // 0
    pratigaccha 0;
}
```

Les variables déclarées dans le bloc disparaissent à la sortie, à
l'image du rollback de la pile. C'est l'outil explicite ; les deux
frontières automatiques des sections 8.3–8.4 couvrent la plupart des cas
sans l'écrire.

## 8.3. Échappement statique et promotion

Le compilateur garantit l'absence de pointeurs pendants par une analyse
d'échappement interprocédurale (résumés calculés par point fixe : une
fonction peut être *fraîche* — elle rend une allocation — ou *fuyante* —
elle range une allocation ou un argument dans un objet de l'appelant).

**Promotion au retour.** Une fonction peut construire une `श्रेणी`, un
`वाक्यम्`, une `रूपम्`, une `जाति` ou un tableau fixe contenant des
allocations, puis les retourner : au `प्रतिगच्छ`, la valeur et toutes ses
sous-allocations accessibles sont **copiées récursivement** au niveau de
la pile appelante avant le rollback des `क्षेत्र`. Elles survivent donc
à tous les `क्षेत्र` de la fonction *et* de l'appelant — rendre est la
manière légale de sortir une allocation d'une portée :

```agni
karyam rachaya() -> shreni[purnanka] {
    kshetram {
        mana t: shreni[purnanka] = [1, 2, 3];
        t.yojaya(4);
        pratigaccha t;            // promu : copie au niveau appelant
    }
}

karyam mukhyam() -> purnanka {
    mana t = rachaya();
    mudraya("%ld %ld\n", t.dairghyam(), t[3]);
    pratigaccha 0;
}
```

```text
4 4
```

**Échappements latéraux : refusés.** Assigner une allocation fraîche à
une variable déclarée hors du `क्षेत्र`, la pousser dans un tableau
externe depuis le bloc, ou la ranger dans un argument qui survit au
bloc, est une erreur de compilation qui nomme la destination et la
déclaration de la racine : la fraîcheur étant interprocédurale, appeler
une fonction « fraîche » compte comme allocation au niveau courant,
tandis qu'une fonction « emprunteuse » (qui retransmet son paramètre)
reste libre d'emploi.

## 8.4. Récupération automatique par itération et au retour

Deux frontières supplémentaires rendent la pile sans que vous écriviez
de `क्षेत्र` — à condition que le compilateur puisse le prouver :

- **Fin de chaque tour de boucle** (et sur `पुनः`, et à la sortie) : la
  marque est prise avant la première condition (`यावत्`) ou après
  l'itérable (`प्रति`). Une boucle qui alloue par tour et ne range rien
  hors du tour ne laisse plus de résidu — 20 000 tours de
  `vakya_sankhya` passent de 479 998 octets à **0** ; 5 000 appels à
  `regex_find` à arguments littéraux, de 2,36 Mo à **0** ;
- **Retour d'une fonction propre** qui ne rend pas de valeur de Data
  Stack : la pile est rendue au sommet d'entrée — un appel isolé ne
  laisse plus de résidu, même hors boucle.

La preuve est une **sonde** : le compilateur rejoue la vérification du
corps un niveau de portée plus haut, comme s'il était dans un `क्षेत्र`
virtuel. Toute allocation fraîche qui atteindrait un stockage survivant
y est refusée, la boucle n'est alors simplement pas récupérée — sans
diagnostic, sans changement de sémantique visible autre que la mémoire
consommée. Les corps entièrement enfermés dans des `क्षेत्र` explicites
n'ont pas besoin de la marque : la sortie du scope s'en charge déjà.

Ne sont pas récupérées (et fuient donc par tour, jusqu'à la prochaine
frontière) : les boucles qui rangent dans une variable extérieure, qui
poussent dans un conteneur extérieur (directement ou via un appelé qui
étend l'appelant), qui lancent une tâche, ou qui passent à un appelé
« fuyant » un argument dont le stockage n'appartient pas à l'itération —
un paramètre, une variable construite par `yojaya` ou par concaténation.
C'est le cas le plus surprenant, parce qu'il ne dépend pas de ce que
fait la boucle mais de la *provenance* de ses arguments ; la section
10.3 le mesure sur `regex_find`. Mesurez avec `smriti_upayogah()` plutôt
que de supposer.

Le mécanisme complet (runtime `agni_stack_reclaim`, canal de hints,
conditions de refus) est documenté dans
`docs/PLAN_CORR_PILE_PAR_APPEL.md`.

## 8.5. Racines et références

Chaque référence et chaque tranche a une **racine** : la variable qui
possède le stockage visé, résolue transitivement (une variable `T&` a la
racine de sa cible ; `&b.v`, `&m[i][j]`, `&idam.v` remontent au
propriétaire). Une fonction rendant une vue exprime sa racine dans le
vocabulaire de l'appelant (« argument k », `idam`, « locale »), substituée
au site d'appel, récursivement.

La règle unique : **une référence ne survit pas à sa racine**. La ranger
dans un emplacement de portée plus courte que sa racine, ou la rendre où
sa racine meurt avant la destination, est refusé avec les deux positions
nommées. Il n'y a en revanche **aucune** vérification d'exclusivité façon
Rust : deux `T&` en écriture sur la même racine sont légales, une vue
peut coexister avec l'écriture du champ vu, et une référence vers un
élément d'une variable locale croissante survit à tout nombre de
`योजय` (pile propre, jamais de recopie).

Seule limite à la promotion : une valeur contenant une **vue locale**
(référence ou tranche vers un stockage local) ne peut pas quitter un
`क्षेत्र`.
