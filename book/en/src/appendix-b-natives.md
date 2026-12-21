# Appendix B. Native functions

Runtime functions recognized by the compiler, with no import; their
names (and all their aliases) are **reserved** — a user function
cannot redefine them. `मुद्रय` / `mudraya` (checked literal format) is
described in chapter 10 of the language reference. (Complete table:
`docs/reference.html`, appendix B.)

| Devanāgarī | Latin | Type / role |
| :--- | :--- | :--- |
| `स्मृति_उपयोगः()` | `smriti_upayogah()` | `-> purnanka`: bytes used on the common stack |
| `दीर्घता(t)` | `dairghyam(t)` / `len(t)` | `-> purnanka`: array length |
| `तर्काः()` | `args()` | `-> shreni[vakyam]` (allocated): program arguments |
| `परिवर्तय(x)` | `parivartaya(x)` / `convert(x)` | directional numeric conversion |
| `अङ्क_पठ(s)` | `anka_patha(s)` / `parse_int(s)` | `-> purnanka`: integer (strict, panic if unparseable) |
| `दशांश_पठ(s)` | `dashamsha_patha(s)` / `parse_float(s)` | `-> dashamsha`: float (strict, panic if unparseable) |
| `नाडी_नवीन(n)` | `nadi_new(n)` | `-> nadi`: integer channel |
| `वर्गमूलम्(x)` | `vargamulam(x)` | `-> dashamsha`: square root |
| `घातम्(b, e)` | `ghatam(b, e)` | `-> dashamsha`: power |
| `परममूल्यम्(n)` | `paramamulyam(n)` | `-> purnanka`: absolute value |
| `सञ्चिका_पठ(chemin)` | `sanchika_patha(path)` | `-> vakyam` (allocated): reads a file |
| `सञ्चिका_लिख(chemin, txt)` | `sanchika_likha(path, txt)` | `-> purnanka`: writes a file |
| `पठ_पङ्क्ति()` | `patha_pankti()` | `-> vakyam` (allocated): reads a line from the keyboard |
| `विराम(ms)` | `virama(ms)` | pause in milliseconds |
| `समर्पण()` | `samarpana()` | yields to the scheduler |
| `समय_मिलि()` | `samaya_mili()` | `-> purnanka`: clock in milliseconds |
| `वाक्य_दीर्घता(s)` | `vakya_dairghyam(s)` | `-> purnanka`: string length |
| `वाक्य_अंतर्भवति(s, sub)` | `vakya_antarbhavati(s, sub)` | `-> purnanka`: contains? |
| `वाक्य_संख्या(n)` | `vakya_sankhya(n)` | `-> vakyam` (allocated): integer → string |
| `वाक्य_तुलना(a, b)` | `vakya_tulana(a, b)` | `-> purnanka`: comparison (`strcmp`) |
| `प्रतिलिपि(x)` | `copy(x)` / `pratilipi(x)` | explicit deep copy |
| — | `memcpy(dst, src)` | copies `min(len)` elements |
| — | `memset(dst, val)` | fills every element |
| — | `format(fmt, …)` | `-> vakyam`: typed formatting |
| — | `print(…)` | typed printing + newline |
| — | `unicode_nfc(s)` / `unicode_nfd(s)` | `-> vakyam` (allocated): Unicode renormalization |
| — | `varint_encodage(v)` | `-> shreni[u8]` (allocated): value → LEB128 |
| — | `varint_decodage(b)` | `-> (varint, purnanka)`: LEB128 → (value, consumed) |
| — | `os_env(nom)` | `-> vakyam` (allocated): environment variable |
| — | `os_platform()` | `-> vakyam` (allocated): `linux`/`macos`/`windows` |
| — | `os_read_dir(path)` | `-> shreni[vakyam]` (allocated): names of a directory |
| — | `os_read_bytes(path)` | `-> shreni[u8]` (allocated): bytes of a file |
| — | `os_write_bytes(path, data)` | `-> purnanka`: writes bytes |
| — | `os_spawn(prog, args)` | `-> purnanka`: spawns a child process |
| — | `os_is_dir(path)` / `os_is_file(path)` | `-> satyam` |
| — | `binary_f64_bytes(v, petit_boutiste)` | `-> shreni[u8]` (allocated) |
| — | `binary_read_f64(b, offset, petit_boutiste)` | `-> (dashamsha, satyam)` |
| — | `queue_new<T>(cap)` | `-> queue[T]`: typed queue |
| — | `queue_send(q, v)` | sends (blocking) |
| — | `queue_recv(q, default)` | `-> T` (blocking; default if closed and empty) |
| — | `queue_try_recv(q, default)` | `-> (T, satyam)` non-blocking |
| — | `queue_close(q)` / `queue_len(q)` / `queue_capacity(q)` | close / length / capacity |
| — | `format_float_exact(x, decimales)` | `-> vakyam` (allocated): float at N decimals |
| — | `parse_float_exact(s)` | `-> (dashamsha, satyam)`: exact parsing without panic |
| — | `format_float_short(x)` | `-> vakyam` (allocated): shortest faithful form |
| — | `float_is_finite(x)` | `-> satyam` |
