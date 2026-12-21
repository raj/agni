# 6. एनम और पैटर्न मिलान

## 6.1. वेरिएंट और `परीक्ष`

`जाति` / `jati` एक एल्जेब्राइक टाइप है : यूनिट वेरिएंट या मान ले जाने वाले
वेरिएंट। निर्माण `::` से होता है, फ़िल्टरिंग `परीक्ष` / `pariksha` से :

```agni
jati vikalpah {
    asti(purnanka),
    shunyam
}

karyam mukhyam() -> purnanka {
    mana v1: vikalpah = vikalpah::asti(42);
    mana v2: vikalpah = vikalpah::shunyam;
    pariksha v1 {
        vikalpah::asti(mulyam) => {
            mudraya("valeur : %ld\n", mulyam);
        },
        vikalpah::shunyam => {
            mudraya("vide\n");
        }
    }
    pariksha v2 {
        vikalpah::asti(mulyam) => { mudraya("valeur : %ld\n", mulyam); },
        vikalpah::shunyam => { mudraya("vide\n"); }
    }
    pratigaccha 0;
}
```

```text
valeur : 42
vide
```

यूनिट वेरिएंट बिना कोष्ठक लिखे जाते हैं ; वाइल्डकार्ड `_` (या `अन्यथा`)
बाकी सब कैप्चर करता है। कई वेरिएंट एक ही आर्म साझा कर सकते हैं
(`A::x | A::y => …`), विकल्पों में पेलोड बाइंडिंग के बिना। संरचनाओं की तरह,
`जाति` की सिमेंटिक्स मान-द्वारा है। स्मृति में : एक `i64` डिस्क्रिमिनेंट,
आगे सबसे बड़े पेलोड का क्षेत्र — डेटा स्टैक ले जाने वाला पेलोड यहाँ पॉइंटर
से रखा जाता है।

`परीक्ष` एक **एक्सप्रेशन** भी है : आर्म अकेला एक्सप्रेशन हो सकता है
(`=> x + 1`), और पैटर्न मिलान पहले उस आर्म का मान लौटाता है जो मान बनाता है —
`प्रतिगच्छ`/`त्यज`/`पुनः` से समाप्त आर्म मान नहीं बनाता और परिणाम के टाइप
में शामिल नहीं होता।

## 6.2. स्केलर और संरचनाओं पर पैटर्न

`परीक्ष` सीधे इंटीजर पर भी फ़िल्टर करता है : लिटरल, रेंज `a..b` / `a..=b`,
विकल्प। इंटीजर पर वाइल्डकार्ड अनिवार्य है (एक्सहॉस्टिविटी सिद्ध नहीं हो
सकती) और वह अंतिम आर्म ही रहना चाहिए।

```agni
karyam classe(n: purnanka) -> vakyam {
    pratigaccha pariksha n {
        0 => "zéro",
        1..10 => "petit",
        10..=99 => "moyen",
        100 | 200 => "rond",
        _ => "grand"
    };
}

karyam mukhyam() -> purnanka {
    mudraya("%s %s %s\n", classe(0), classe(42), classe(100));
    pratigaccha 0;
}
```

```text
zéro moyen rond
```

संरचनाओं के **डिकंस्ट्रक्शन** नामांकित फ़ील्ड बाइंड करते हैं (बाकी अनदेखे)
और सब-पैटर्न आज़ादी से रिकर्स करते हैं — तब पैटर्न मिलान में एक टोटल आर्म
होना चाहिए। स्क्रूटिनी `T&`/`T?` पर, कोई पैटर्न `&` (या `const &`) से
संदर्भ को पार कर सकता है ; बाइंडिंग मान कॉपी करती है, और वैकल्पिक के `null`
केस के लिए वाइल्डकार्ड ज़रूरी है।

```agni
rupam Pt { x: purnanka, y: purnanka }

karyam somme(p: Pt) -> purnanka {
    pratigaccha pariksha p {
        Pt { x: 0, y: v } => v,
        Pt { x: a, y: b } => a + b
    };
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %ld\n", somme(Pt { x: 0, y: 7 }), somme(Pt { x: 3, y: 4 }));
    pratigaccha 0;
}
```

```text
7 7
```
