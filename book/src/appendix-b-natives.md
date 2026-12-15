# Annexe B. Fonctions natives

Fonctions du runtime reconnaissables par le compilateur, sans import ;
leurs noms (et tous leurs alias) sont **réservés** — une fonction
utilisateur ne peut pas les redéfinir. `मुद्रय` / `mudraya` (format
littéral vérifié) est décrite au chapitre 10 de la référence du langage.
(Table complète : `docs/reference.html`, annexe B.)

| Devanāgarī | Latin | Type / rôle |
| :--- | :--- | :--- |
| `स्मृति_उपयोगः()` | `smriti_upayogah()` | `-> purnanka` : octets utilisés sur la pile commune |
| `दीर्घता(t)` | `dairghyam(t)` / `len(t)` | `-> purnanka` : longueur de tableau |
| `तर्काः()` | `args()` | `-> shreni[vakyam]` (allouée) : arguments du programme |
| `परिवर्तय(x)` | `parivartaya(x)` / `convert(x)` | conversion numérique directionnelle |
| `अङ्क_पठ(s)` | `anka_patha(s)` / `parse_int(s)` | `-> purnanka` : entier (strict, panic si illisible) |
| `दशांश_पठ(s)` | `dashamsha_patha(s)` / `parse_float(s)` | `-> dashamsha` : flottant (strict, panic si illisible) |
| `नाडी_नवीन(n)` | `nadi_new(n)` | `-> nadi` : canal d'entiers |
| `वर्गमूलम्(x)` | `vargamulam(x)` | `-> dashamsha` : racine carrée |
| `घातम्(b, e)` | `ghatam(b, e)` | `-> dashamsha` : puissance |
| `परममूल्यम्(n)` | `paramamulyam(n)` | `-> purnanka` : valeur absolue |
| `सञ्चिका_पठ(chemin)` | `sanchika_patha(path)` | `-> vakyam` (allouée) : lit un fichier |
| `सञ्चिका_लिख(chemin, txt)` | `sanchika_likha(path, txt)` | `-> purnanka` : écrit un fichier |
| `पठ_पङ्क्ति()` | `patha_pankti()` | `-> vakyam` (allouée) : lit une ligne au clavier |
| `विराम(ms)` | `virama(ms)` | pause en millisecondes |
| `समर्पण()` | `samarpana()` | cède la main à l'ordonnanceur |
| `समय_मिलि()` | `samaya_mili()` | `-> purnanka` : horloge en millisecondes |
| `वाक्य_दीर्घता(s)` | `vakya_dairghyam(s)` | `-> purnanka` : longueur de chaîne |
| `वाक्य_अंतर्भवति(s, sub)` | `vakya_antarbhavati(s, sub)` | `-> purnanka` : contient ? |
| `वाक्य_संख्या(n)` | `vakya_sankhya(n)` | `-> vakyam` (allouée) : entier → chaîne |
| `वाक्य_तुलना(a, b)` | `vakya_tulana(a, b)` | `-> purnanka` : comparaison (`strcmp`) |
| `प्रतिलिपि(x)` | `copy(x)` / `pratilipi(x)` | copie profonde explicite |
| — | `memcpy(dst, src)` | copie `min(len)` éléments |
| — | `memset(dst, val)` | remplit chaque élément |
| — | `format(fmt, …)` | `-> vakyam` : formatage typé |
| — | `print(…)` | affichage typé + saut de ligne |
| — | `unicode_nfc(s)` / `unicode_nfd(s)` | `-> vakyam` (allouée) : renormalisation Unicode |
| — | `varint_encodage(v)` | `-> shreni[u8]` (allouée) : valeur → LEB128 |
| — | `varint_decodage(b)` | `-> (varint, purnanka)` : LEB128 → (valeur, consommés) |
| — | `os_env(nom)` | `-> vakyam` (allouée) : variable d'environnement |
| — | `os_platform()` | `-> vakyam` (allouée) : `linux`/`macos`/`windows` |
| — | `os_read_dir(path)` | `-> shreni[vakyam]` (allouée) : noms d'un répertoire |
| — | `os_read_bytes(path)` | `-> shreni[u8]` (allouée) : octets d'un fichier |
| — | `os_write_bytes(path, data)` | `-> purnanka` : écrit des octets |
| — | `os_spawn(prog, args)` | `-> purnanka` : lance un processus fils |
| — | `os_is_dir(path)` / `os_is_file(path)` | `-> satyam` |
| — | `binary_f64_bytes(v, petit_boutiste)` | `-> shreni[u8]` (allouée) |
| — | `binary_read_f64(b, offset, petit_boutiste)` | `-> (dashamsha, satyam)` |
| — | `queue_new<T>(cap)` | `-> queue[T]` : file typée |
| — | `queue_send(q, v)` | envoie (bloquant) |
| — | `queue_recv(q, défaut)` | `-> T` (bloquant ; défaut si fermée et vide) |
| — | `queue_try_recv(q, défaut)` | `-> (T, satyam)` non bloquant |
| — | `queue_close(q)` / `queue_len(q)` / `queue_capacity(q)` | fermer / longueur / capacité |
| — | `format_float_exact(x, decimales)` | `-> vakyam` (allouée) : flottant à N décimales |
| — | `parse_float_exact(s)` | `-> (dashamsha, satyam)` : parsing exact sans panic |
| — | `format_float_short(x)` | `-> vakyam` (allouée) : plus courte forme fidèle |
| — | `float_is_finite(x)` | `-> satyam` |
