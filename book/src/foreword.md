# Préface

Bienvenue dans Agni (अग्नि) — « feu » en sanskrit.

Agni est un langage compilé, bilingue devanāgarī/latin, inspiré de deux
sources qui n'ont a priori rien à voir : la grammaire formelle du
sanskrit de Pāṇini, et le modèle mémoire de Goose — des piles de données
gérées par le compilateur, des références transparentes, et une
concurrence structurée sans surprises. Le compilateur, `agnic`, est écrit
en Rust et produit du LLVM IR assemblé en binaire natif.

Ce livre est le chemin long et posé pour apprendre le langage. Il
présuppose que vous savez programmer — dans n'importe quel langage
impératif — et il explique ce qu'Agni fait *différemment* et *pourquoi* :
des variables immuables par défaut, des tableaux dont l'adresse ne bouge
jamais quand on pousse, une mémoire qui se libère par remise d'un sommet
de pile plutôt que par un ramasse-miettes, et des tâches qui ne survivent
jamais à la portée qui les a lancées.

Chaque chapitre se termine sur des programmes complets que vous pouvez
compiler et lancer. Les exemples utilisent la translittération latine
(`karyam`, `mana`, `yavat`) ; chaque mot-clé existe aussi en devanāgarī
(`कार्यम्`, `मान`, `यावत्`), et les deux écritures se mélangent librement
dans un même fichier. L'annexe C explique comment saisir le devanāgarī
avec un clavier latin.

Ce livre ne remplace pas la [documentation de référence](https://github.com/raj/agni/blob/master/docs/reference.html)
— elle reste la description exhaustive et pointue du langage. Le livre
explique ; la référence décrit. Le [tutoriel pas à pas](https://github.com/raj/agni/blob/master/docs/tutoriel.md)
est un parcours plus court pour les premiers pas.

Ce livre existe aussi en [English](https://github.com/raj/agni/tree/master/book/en)
et en [हिन्दी](https://github.com/raj/agni/tree/master/book/hi).

Bon apprentissage — et bon feu. 🔥
