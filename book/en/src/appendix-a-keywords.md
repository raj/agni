# Appendix A. Keywords

Every keyword exists in Devanāgarī and in Latin; some accept Western
aliases. Both scripts mix freely within the same file. (Complete
table, source of truth: `docs/reference.html`, appendix A.)

| Devanāgarī | Latin | Alias | Role |
| :--- | :--- | :--- | :--- |
| `कार्यम्` | `karyam` | — | Function declaration |
| `मुख्यम्` | `mukhyam` | — | Entry point |
| `पूर्णाङ्कः` | `purnanka` | `i64`, `int`, `ankah` | 64-bit integer |
| `दशांशः` | `dashamsha` | `f64`, `float`, `double` | Double-precision float |
| `वाक्यम्` | `vakyam` | `string`, `str` | UTF-8 string |
| `शून्यम्` | `shunyam` | `void` | Void type |
| `सत्यम्` | `satyam` | `bool`, `boolean` | Boolean |
| `मिथ्या` | `mithya` | — | False |
| `मान` | `mana` | — | Immutable variable |
| `परिवर्त्य` | `parivartya` | — | Reassignable variable |
| — | `i8`, `i16`, `i32`, `u8`, `u16`, `u32`, `u64` | — | Sized integers |
| — | `f32` | — | Single-precision float |
| — | `as`, `as!` | — | Explicit conversion (checked / never checked) |
| `यदि` | `yadi` | — | Condition |
| `तर्हि` | `tarhi` | — | Then (optional) |
| `अन्यथा` | `anyatha` | — | Else / generic pattern |
| `यावत्` | `yavat` | — | While loop |
| `प्रति` | `prati` | — | Loop over range / collection |
| `अनु` | `anu` | — | "in": iterable of a `प्रति` loop |
| `त्यज` | `tyaj` | `break` | Loop exit |
| `पुनः` | `punah` | `continue` | Next iteration |
| `प्रतिगच्छ` | `pratigaccha` | — | Value return |
| `मुद्रय` | `mudraya` | — | Printing |
| `रूपम्` | `rupam` | — | Struct |
| `धर्म` | `dharma` | `dharmah` | Trait / interface |
| `साधयति` | `sadhayati` | — | Implementation |
| `इदम्` | `idam` | — | Current instance (self) |
| `बाह्यम्` | `extern` | `bahyam` | External C function (FFI) |
| `रिक्तम्` | `null` | — | Literal of a null optional reference (`T?`) |
| `रक्षा` | `guard` | `raksha` | Guard for abrupt exit |
| `स्थगितम्` | `defer` | `sthagitam` | Block run at any scope exit |
| `गुप्त` | `gupta` | — | Declaration private to the file |
| `प्रकट` | `prakata` | `pub` | Explicit public declaration |
| `विधिः` | `vidhi` | — | Function type (`vidhi[T] -> R`) |
| `जाति` | `jati` | — | Enum / algebraic type |
| `परीक्ष` | `pariksha` | — | Pattern matching |
| `क्षेत्रम्` | `kshetram` | `kshetra` | Memory scope |
| `श्रेणी` | `shreni` | — | Array |
| `असमकालिक` | `asamakalika` | `async` | Asynchronous task |
| `प्रतीक्षस्व` | `pratikshasva` | `await` | Await |
| `नाडी` | `nadi` | — | Channel type |
| `प्रतिज्ञा` | `pratijna` | `task` | Task-handle type (type name) |
| `प्रेषय` | `preshaya` | — | Channel send |
| `स्वीकुरु` | `svikuru` | — | Channel receive |
| `समर्पण` | `samarpana` | — | Yield |
| `आयात` | `aayaata` | `import` | Module import |
| `वैश्विकम्` | `vaishvikam` | `global` | Per-thread global variable |
| `नामस्थानम्` | `namespace` | — | Namespace (top of file) |
| `नित्यम्` | `nityam` | — | Global constant |
| `प्रकार` | `prakara` | — | Type alias |
| `निश्चयम्` | `nishchayam` | `assert` | Runtime assertion |
| `मात्रा` | `matra` | `sizeof` | Size of a type in bytes (constant) |
| `विस्थापनम्` | `visthapanam` | `offsetof` | Offset of a field (constant) |
| `_` | `_` | — | Wildcard of a `परीक्ष` arm |
| `। ॥` | `;` | — | End of statement (danda) |
