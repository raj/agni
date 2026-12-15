# 9. Gestion d'erreurs

Agni a trois voies, complémentaires et toutes explicites : paniquer pour
les bugs (impossible de continuer correctement), rendre un `Option` ou un
`Result` pour les absences et erreurs attendues, et — pour les cas bien
balisés — le retour longue distance.

## 9.1. Paniquer proprement

Beaucoup de situations sont détectées à l'exécution et arrêtent le
programme avec un message localisé (fichier, ligne, colonne) plutôt
qu'un comportement indéfini : division par zéro (toujours, même
optimisé), index hors bornes, débordement signé en mode debug, lecture
d'une chaîne illisible par `anka_patha`, insertion d'un motif regex
invalide rejeté à la compilation plutôt qu'à l'exécution…

```agni
karyam mukhyam() -> purnanka {
    mana t: shreni[purnanka] = [1, 2, 3];
    mudraya("%ld\n", t[7]);      // panic : Index hors limites
    pratigaccha 0;
}
```

```text
🔥 [अग्नि-प्रमाद / Agni Panic] : Index hors limites : index 7 pour une taille de 3
```

`निश्चयम्` / `assert(cond)` est votre panic explicite, avec la position
source :

```agni
nishchayam(x > 0);   // ou assert(x > 0);
```

La discipline du langage fait que la plupart des erreurs de *durée de
vie* ne peuvent pas arriver à l'exécution : elles sont refusées à la
compilation (chapitre 8). Ce qui panique, ce sont les invariants de
valeurs (indices, divisions, conversions vérifiées en mode debug).

## 9.2. `Option` et `Result`

La stdlib (`std/vikalpa.ag`, via le parapluie `std/mula.ag`) fournit
`Option<T>` — `option_some`/`option_none`, `.is_some()`, `.unwrap_or(d)`,
`.map(f)`, `.filter(p)`, `.and_then(f)`, `.or_else(fallback)`,
`.expect(msg)`, `.ok_or(err)` — et `Result<T, E>` — `result_ok`/
`result_err`, `.is_ok()`, `.unwrap_or(d)`, `.map(f)`, `.map_err(g)`,
`.and_then(f)`, `.or_else(g)`, `.expect(msg)`, `.unwrap_or_else(f)`,
`.ok()`, `.err()`. Un exemple complet :

```agni
aayaata "std/mula.ag";

karyam diviser(a: purnanka, b: purnanka) -> Result<purnanka, vakyam> {
    yadi (b == 0) {
        pratigaccha result_err<purnanka, vakyam>("division par zero");
    }
    pratigaccha result_ok<purnanka, vakyam>(a / b);
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %s\n", diviser(100, 4).unwrap_or(-1), diviser(1, 0).err().unwrap_or("ok"));
    pratigaccha 0;
}
```

```text
25 division par zero
```

La propagation `?`-like n'existe pas : on compose avec `map`/`and_then`,
ou on branche explicitement. Les APIs qui échouent « normalement »
(`json_parse`, `csv_parse`, `base64_decode`, lectures binaires) rendent
des `Option` — jamais de panic pour une entrée malformée (chapitre 10).

## 9.3. Retour longue distance

Pour les codes qui doivent abandonner plusieurs cadres d'appels (un
parseur qui échoue au fond, un interprète qui sort d'un bloc), Agni a le
**retour longue distance** : `pratigaccha valeur from cible;` rend
`valeur` directement à la fonction nommée `cible` — en déroulant les
cadres intermédiaires (avec leurs `defer` et restaurations de piles),
sans valeur intermédiaire à propager de retour en retour.

```agni
karyam cherche() -> purnanka {
    boom();
    pratigaccha 0;
}

karyam boom() -> shunyam {
    pratigaccha 42 from cherche;
}

karyam mukhyam() -> purnanka {
    mudraya("%ld\n", cherche());   // 42, sans que boom rende quoi que ce soit
    pratigaccha 0;
}
```

```text
42
```

Les contraintes sont vérifiées statiquement : la cible doit être un
ancêtre dans la chaîne d'appels *possible* (si aucun appelant ne peut la
fournir, c'est une erreur de typage), le type transporté est une valeur
plate (tampon de 256 octets au runtime), et le retour est intercepté à la
cible comme un retour ordinaire — promotion comprise.
