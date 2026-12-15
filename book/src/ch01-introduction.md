# 1. Introduction

Agni est un petit langage compilé, conçu comme un laboratoire : y tester,
sans ramasse-miettes ni subtilités d'exécution, un modèle mémoire
alternatif fondé sur des **piles de données** (*Data Stacks*) gérées
statiquement par le compilateur.

Un programme Agni ressemble à du C ou du Rust sans leurs pièges habituels :

```agni
karyam fib(n: purnanka) -> purnanka {
    yadi (n < 2) { pratigaccha n; }
    pratigaccha fib(n - 1) + fib(n - 2);
}

karyam mukhyam() -> purnanka {
    mudraya("fib(%ld) = %ld\n", 10, fib(10));
    pratigaccha 0;
}
```

```text
fib(10) = 55
```

Trois idées structurent tout le langage — le reste du livre n'est que
leur déploiement :

1. **La mémoire est une pile, pas un tas.** Allouer, c'est avancer un
   pointeur ; libérer, c'est reculer — en une instruction, sans compteur
   de références ni pauses de GC. Le compilateur prouve statiquement
   qu'aucun pointeur ne survit à sa pile (chapitre 8).
2. **Les variables croissantes ont leur propre pile.** Pousser dans un
   tableau local est un `O(1)` sans recopie, et l'adresse des éléments
   est stable — les références vers des éléments restent valides après
   n'importe quel nombre de `योजय` (chapitre 4).
3. **La concurrence est structurée.** Une tâche ne survit jamais à la
   portée qui l'a lancée ; elle est jointe automatiquement. Pas de
   variable partagée mutable au hasard : on communique par canaux
   (chapitre 12).

À quoi s'ajoute une particularité visible dès la première ligne : Agni
s'écrit en **deux écritures**. Les mots-clés, les types et les fonctions
natives existent en devanāgarī authentique (`कार्यम् मुख्यम्()`) comme en
translittération latine (`karyam mukhyam()`), et les deux se mélangent
librement, y compris dans une même expression.

## 1.1. Ce qu'Agni n'est pas

Agni n'est pas un langage de production généraliste, et il ne prétend pas
remplacer Rust, C ou Go sur leur terrain. C'est un langage de recherche
et d'apprentissage, petit et complet : un compilateur d'un seul binaire,
une bibliothèque standard livrée avec les sources, et un modèle mémoire
que l'on peut tenir entièrement dans sa tête. Si vous cherchez un
langage pour vos systèmes, lisez le livre quand même : le chapitre 8
explique une discipline de mémoire qui se transpose ailleurs.

## 1.2. Le modèle Goose en une page

Le modèle de Goose, dont Agni est l'implémentation, tient en trois
règles :

- **Chaque thread possède des piles de données** réservées par
  `mmap` (1 Gio d'espace virtuel, pages à la demande, page de garde) :
  une pile commune, plus une pile propre par variable croissante
  (`T[>..]`) et par champ croissant de structure racine.
- **Le compilateur attribue chaque allocation à une pile et prouve les
  durées de vie.** Pas de ramasse-miettes, pas de destructeurs, pas de
  `free` manuel : sortir d'un `क्षेत्र` (un *scope* mémoire) ou d'une
  itération de boucle ramène le sommet de la pile, et c'est tout.
- **Les références sont transparentes mais enracinées.** `r + 1` avec
  `r: T&` lit le désigné, `r.x = 5` écrit dedans — mais une référence ne
  peut pas survivre à la variable qui possède son stockage, et le
  compilateur le refuse à la compilation.

Le chapitre 8 déroule tout cela avec des exemples mesurables, dont la
récupération automatique par itération et au retour de fonction.
