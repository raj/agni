# 10. संग्रह और मानक पुस्तकालय

मानक पुस्तकालय `std/` में रहती है और अम्ब्रेला इंपोर्ट `std/mula.ag` से
इंपोर्ट होती है (या सीधे, मॉड्यूल-दर-मॉड्यूल)। वह कोई नया प्रिमिटिव टाइप
नहीं जोड़ती — सब कुछ `श्रेणी`, `रूपम्` और `जाति` पर बना है — पर रोज़मर्रा
के स्ट्रक्चर और एल्गोरिद्म देती है।

## 10.1. डिक्शनरी

`std/dictionnaire.ag` दो ओपन-एड्रेसिंग डिक्शनरी देती है (×2 ग्रोथ,
डिलीशन पर टूम्बस्टोन) :

- `dictionary_new<V>()` → `Dictionary<V>`, `purnanka` कीज़ ;
- `dictionary_str_new<V>()` → `DictionaryStr<V>`, `u8[:]` कीज़ — कीज़
  रखने पर **कॉपी** होती हैं (कॉलर की ओर ज़ीरो-कॉपी, डिक्शनरी की ओर
  मालिकियत)।

```agni
aayaata "std/dictionnaire.ag";

karyam mukhyam() -> purnanka {
    mana d = dictionary_str_new<purnanka>();
    d.update("pomme", 10);
    d.update("poire", 20);
    d.update("pomme", 11);                       // ओवरराइट
    mudraya("%ld %ld %ld\n", d.len(),
        d.lookup("pomme").unwrap_or(-1), d.lookup("poire").unwrap_or(-1));
    mudraya("%ld %ld\n", d.remove("pomme"), d.contains_key("pomme"));
    mana ks = d.keys();
    mudraya("%s\n", ks[0]);
    pratigaccha 0;
}
```

```text
2 11 20
1 0
poire
```

पूरी API (`update`, `lookup`, `remove`, `contains_key`, `len`,
`dairghyam`, `capacity`, `clear`, `keys`) दोनों के लिए एक जैसी है।

## 10.2. एल्गोरिद्म और स्ट्रिंग

`std/algo.ag` : `sort(a)` (इन-प्लेस सिलेक्शन सॉर्ट) और
`binary_search(a, key)`। `std/vakya.ag` (`mula.ag` के रास्ते) : इंडेक्स
खोज (`string_find`, अनुपस्थित पर −1), प्रीफ़िक्स/सफ़िक्स, तुलना,
`string_trim`/`replace`/`split`/`words`/`join`, यूनिकोड केस
(`string_to_lower`/`upper`, `string_nfc`/`nfd`), नॉन-पैनिकिंग पार्सिंग
(`string_parse_int`, `string_parse_float` → `(मान, सफलता)`) और फ़ॉर्मैटिंग
(`string_format_int`, `string_format_float`)।

```agni
aayaata "std/mula.ag";

karyam mukhyam() -> purnanka {
    mana t = [5, 2, 9, 1, 7];
    sort(t);
    mudraya("%ld %ld %ld %ld %ld\n", t[0], t[1], t[2], t[3], t[4]);
    mudraya("%ld %ld\n", binary_search(t, 9), binary_search(t, 4));
    mudraya("%s %s\n", string_to_upper("agni"), string_trim("  feu  "));
    pratigaccha 0;
}
```

```text
1 2 5 7 9
4 -1
AGNI feu
```

## 10.3. JSON, CSV, regex

- **JSON** (`std/json.ag`) : हैंडल-द्वारा रिकर्सिव `Json` एनम,
  `json_parse(s) -> Option` (बिना पैनिक फेलियर, बिना हीप), `json_stringify`
  (सबसे छोटा सटीक रूप ; नॉन-फ़ाइनाइट फ़्लोट के लिए `null`), एक्सेस
  `json_get`, `json_as_int/float/str/bool`।
- **CSV** (`std/csv.ag`) : `csv_parse(s) -> Option` — फिक्स्ड कॉमा,
  कोटेड/एस्केप्ड फ़ील्ड, CRLF ; ख़राब इनपुट = `none`, वैध खाली इनपुट =
  शून्य लाइन ; `csv_write(rows)`।
- **Regex** (`std/regex.ag`) : इंस्ट्रक्शन में कंपाइल हुए पैटर्न,
  बैकट्रैकिंग VM — क्लास, ग्रुप, ऑल्टरनेशन, `{m,n}`, ग्रीडी/लेज़ी
  क्वांटिफ़ायर, एंकर। `regex_find(pattern, text)` मैच की शुरुआत या −1
  लौटाता है, `regex_is_match` बूलियन ; अवैध पैटर्न कभी मैच नहीं करता।

```agni
aayaata "std/regex.ag";

karyam mukhyam() -> purnanka {
    mudraya("%ld %ld\n",
        regex_find("[0-9]+", "abc123def"),
        regex_is_match("^a.*z$", "abz"));
    pratigaccha 0;
}
```

```text
3 1
```

स्मृति की एक बारीकी जानने लायक (अध्याय 8), 5,000 लूप कॉल पर
`smriti_upayogah()` से मापी गई :

| लूप में `regex_find` के आर्ग्युमेंट | अवशेष |
| :--- | ---: |
| लिटरल, या लिटरल से इनिशियलाइज़्ड लोकल वेरिएबल | **0** |
| फलन का पैरामीटर, या `yojaya`/कंकैटिनेशन से बना वेरिएबल | ≈ 2 MB |

कारण आर्ग्युमेंटों की *उत्पत्ति* है, लूप खुद नहीं : `regex_find` का संक्षिप्त
«रिसाव करने वाला» सारांश है, और रिक्लेम प्रोब लूप को तुरंत अस्वीकार कर देती
है जब कोई मिला आर्ग्युमेंट ऐसे स्टोरेज को निर्देशित करे जो इटरेशन का नहीं
है। लिटरल ऐसा कुछ निर्देशित नहीं करता ; पैरामीटर या ताज़ा आवंटन करता है।
तीन जाँचे हुए परिणाम : लिटरलों के साथ लूप `mukhyam` में रिक्लेम होता है, पर
जैसे ही उसे ऐसे फलन में अलग किया जाता है जो उन्हें पैरामीटर के रूप में पाता
है, नहीं ; कॉल के चारों ओर `क्षेत्र` मदद नहीं करता (वही कारण देकर अस्वीकृत) ;
और टेम्पोररीज़ तब होस्ट फलन के रिटर्न तक जमा होती रहती हैं — जो, अपनी ओर,
निजी होने पर स्टैक लौटा देता है। अवशेष इस फलन की अवधि से बँधा रहता है :
खोज के लूप को समर्पित फलन में रखिए, और मापिए।
