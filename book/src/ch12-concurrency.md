# 12. Concurrence structurée

Agni emprunte aux coroutines Kotlin et aux canaux CSP un modèle simple à
raisonner : **aucune tâche ne survit à la portée qui l'a lancée**. À la
sortie d'un `क्षेत्र`, à chaque `प्रतिगच्छ` (y compris par `त्यज`/`पुनः`)
et avant le retour de la fonction ou de la tâche hôte, toutes les tâches
lancées depuis sont **jointes**. Il n'y a donc jamais de tâche orpheline
ni d'accès concurrent non synchronisé à la mémoire de l'appelant.

## 12.1. Tâches et jointure

Un bloc `असमकालिक` / `asamakalika` lance une tâche sur son propre thread,
avec ses propres piles de données. Sans poignée, elle est simplement
lancée puis jointe au plus tard à la fin de sa portée :

```agni
karyam mukhyam() -> purnanka {
    mana ca: nadi = nadi_new(2);
    mana t = asamakalika {
        preshaya(ca, 41);
        preshaya(ca, 1);
    };
    mudraya("%ld\n", svikuru(ca) + svikuru(ca));
    pratigaccha 0;
}
```

Avec une
poignée `प्रतिज्ञा`, la tâche rend un résultat plat (chapitre 9) que
`प्रतीक्षस्व` / `pratikshasva` attend — attendre deux fois rend le même
résultat :

```agni
karyam mukhyam() -> purnanka {
    mana t: pratijna = asamakalika {
        parivartya yogah = 0;
        parivartya i = 1;
        yavat (i <= 10) { yogah = yogah + i; i = i + 1; }
        pratigaccha yogah;
    };
    mudraya("%ld\n", pratikshasva(t));    // 55
    pratigaccha 0;
}
```

Le `pratigaccha` d'une tâche termine la **tâche**, pas la fonction
englobante, et son type est indépendant du sien.

## 12.2. Canaux et files typées

Le canal `नाडी` / `nadi` transporte des `purnanka` (ou ce qui s'y élargit
sans perte) : `nadi_new(n)`, `preshaya(ch, v)` (envoi bloquant),
`svikuru(ch)` (réception bloquante). Pour d'autres valeurs plates,
le type `queue[T]` (une native du compilateur, annexe B) transporte toute
valeur plate `T` par copie d'octets thread-safe : `queue_new<T>(cap)`, `queue_send` bloquant,
`queue_recv(q, défaut)` bloquant (défaut si fermée et vide),
`queue_try_recv(q, défaut) -> (valeur, reçu)` non bloquant,
`queue_close`, `queue_len`, `queue_capacity`.

```agni
karyam mukhyam() -> purnanka {
    mana q = queue_new<purnanka>(4);
    queue_send(q, 42);
    mana v = queue_recv(q, -1);
    queue_close(q);
    mudraya("%ld\n", v);
    pratigaccha 0;
}
```

```text
42
```

`virama(ms)` dort, `samarpana()` cède la main à l'ordonnanceur.

## 12.3. Captures et poignées

Le corps d'une tâche voit toutes les variables visibles au point de
lancement, **copiées par valeur** — scalaires, poignées de `श्रेणी`/`नाडी`,
et `रूपम्`/`जाति`/tranches/tableaux fixes copiés en ligne dans
l'environnement de la tâche. Une variable capturée — y compris `idam` —
est **en lecture seule** dans la tâche : affectation, écriture de champ
ou d'élément et `योजय` y sont rejetés à la compilation. Pour communiquer,
utilisez un canal ou le résultat de la tâche.

C'est la jointure structurée qui rend cela sûr : si une valeur capturée
contient une référence ou une tranche pointant vers le parent, le parent
reste vivant jusqu'à la jointure. `त्यज`/`पुनः` sont interdits dans le
corps d'une tâche, même lancée depuis une boucle.

La poignée `pratijna<T>` vit avec sa fonction hôte : elle peut être
rangée dans un champ de `रूपम्`, un payload de `जाति` ou un élément de
tableau fixe **local** — jamais en paramètre, en retour, en globale, ni
en élément de `श्रेणी`. Elle n'est pas réassignable et ne peut pas être
capturée par une autre tâche. `T` doit être plat (chapitre 9) : jamais
de référence, tranche, `श्रेणी` ni tâche imbriquée dans le résultat.
