# 11. Généricité

Les fonctions, méthodes, `रूपम्`, `जाति` et blocs `साधयति` acceptent des
paramètres de type entre chevrons : `<T>`, `<T, E>`. La généricité est
résolue par **monomorphisation** avant le vérificateur de types et LLVM :
zéro coût à l'exécution (chaque instanciation est une fonction/​un type
concret), et les règles d'échappement du chapitre 8 s'appliquent à
chaque copie comme si elle avait été écrite à la main.

```agni
rupam Boite<T> { valeur: T }

sadhayati Boite<T> {
    karyam lire() -> T { pratigaccha idam.valeur; }
}

jati Choix<T> { Plein(T), Vide }

karyam defaut<T>(c: Choix<T>, d: T) -> T {
    pratigaccha pariksha c {
        Choix::Plein(v) => v,
        Choix::Vide => d
    };
}

karyam mukhyam() -> purnanka {
    mana a = Boite<purnanka> { valeur: 42 };
    mana b = Boite<vakyam> { valeur: "feu" };
    mudraya("%ld %s %ld\n", a.lire(),
        defaut(Choix::Vide, "rien"), defaut(Choix::Plein(7), 0));
    pratigaccha 0;
}
```

```text
42 rien 7
```

L'inférence se fait à l'appel : les arguments de type sont déduits depuis
les arguments, puis si nécessaire depuis le type attendu ; les littéraux
(`42`, `[]`) laissent la priorité aux types concrets puis sont affinés
dans une seconde passe. Les chevrons imbriqués (`Box<Choix<i32>>`) se
lisent sans ambiguïté — le `>>` se découpe en deux `>`.

Deux gardes :

- **Terminaison.** Les permutations finies (`f<A, B>` → `f<B, A>`)
  terminent ; une spécialisation dont les types grandissent indéfiniment
  (`f<T>` → `f<Box<T>>`, ou `Bad<T> { x: Wrap<Bad<Wrap<T>>> }`) est
  rejetée à la compilation.
- **Interdits.** `मुख्यम्` (`main`) et les alias `प्रकार` ne peuvent pas
  être génériques.

Un paramètre de fonction ou de méthode **sans annotation** déclare
automatiquement un paramètre de type polymorphe (chapitre 7) :
`karyam egaux(a, b) -> satyam { pratigaccha a == b; }` est une fonction
générique en `a` et `b`. Dans une signature de `धर्म`, au contraire, le
type explicite est obligatoire.

Les fonctions génériques acceptent aussi des paramètres `vidhi[T] -> T`
spécialisés par la monomorphisation — par exemple les combinateurs
`map`/`filter`/`and_then` d'`Option` et de `Result` (chapitre 9), qui
prennent des lambdas typées.
