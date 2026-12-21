# 9. त्रुटि प्रबंधन

अग्नि के तीन रास्ते हैं, पूरक और सभी स्पष्ट : बग्स के लिए पैनिक (सही ढंग से
जारी रहना असंभव), अनुपस्थितियों और अपेक्षित त्रुटियों के लिए `Option` या
`Result` लौटाना, और — अच्छी तरह चिह्नित केसों के लिए — लॉन्ग-रेंज रिटर्न।

## 9.1. सही ढंग से पैनिक करना

कई स्थितियाँ रनटाइम पर पकड़ी जाती हैं और प्रोग्राम को लोकलाइज़्ड संदेश
(फ़ाइल, लाइन, कॉलम) के साथ रोक देती हैं, अपरिभाषित व्यवहार की बजाय :
शून्य से विभाजन (हमेशा, ऑप्टिमाइज़्ड होने पर भी), out-of-bounds इंडेक्स,
डिबग मोड में साइंड ओवरफ़्लो, `anka_patha` द्वारा अपठनीय स्ट्रिंग पढ़ना,
अवैध regex पैटर्न का इंसर्शन जो रनटाइम की बजाय संकलन पर अस्वीकृत होता है…

```agni
karyam mukhyam() -> purnanka {
    mana t: shreni[purnanka] = [1, 2, 3];
    mudraya("%ld\n", t[7]);      // पैनिक : Index hors limites
    pratigaccha 0;
}
```

```text
🔥 [अग्नि-प्रमाद / Agni Panic] : Index hors limites : index 7 pour une taille de 3
```

`निश्चयम्` / `assert(cond)` आपका स्पष्ट पैनिक है, सोर्स पोज़िशन के साथ :

```agni
nishchayam(x > 0);   // या assert(x > 0);
```

भाषा की अनुशासन यह बनाती है कि अधिकांश *जीवनकाल* की त्रुटियाँ रनटाइम पर
हो ही न सकें : वे संकलन पर अस्वीकृत होती हैं (अध्याय 8)। जो पैनिक करता है
वे मानों के इनवेरिएंट हैं (इंडेक्स, डिवीज़न, डिबग मोड में जाँचे गए
कन्वर्ज़न)।

## 9.2. `Option` और `Result`

stdlib (`std/vikalpa.ag`, अम्ब्रेला इंपोर्ट `std/mula.ag` के रास्ते)
`Option<T>` देती है — `option_some`/`option_none`, `.is_some()`,
`.unwrap_or(d)`, `.map(f)`, `.filter(p)`, `.and_then(f)`,
`.or_else(fallback)`, `.expect(msg)`, `.ok_or(err)` — और `Result<T, E>` —
`result_ok`/`result_err`, `.is_ok()`, `.unwrap_or(d)`, `.map(f)`,
`.map_err(g)`, `.and_then(f)`, `.or_else(g)`, `.expect(msg)`,
`.unwrap_or_else(f)`, `.ok()`, `.err()`। एक पूरा उदाहरण :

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

`?`-जैसा प्रपोगेशन नहीं है : `map`/`and_then` से कंपोज़ कीजिए, या स्पष्ट
ब्रांच कीजिए। जो API «सामान्य» तरीके से फेल होती हैं (`json_parse`,
`csv_parse`, `base64_decode`, बाइनरी रीडिंग), वे `Option` लौटाती हैं —
ख़राब इनपुट के लिए कभी पैनिक नहीं (अध्याय 10)।

## 9.3. लॉन्ग-रेंज रिटर्न

उन कोड के लिए जिन्हें कॉल स्टैक के कई फ़्रेम छोड़ने होते हैं (गहराई में
फेल होने वाला पार्सर, ब्लॉक से बाहर निकलने वाला इंटरप्रेटर), अग्नि के पास
**लॉन्ग-रेंज रिटर्न** है : `pratigaccha valeur from cible;` `valeur` सीधे
`cible` नाम के फलन को लौटाता है — बीच के फ़्रेम अनरोल करते हुए (उनके
`defer` और स्टैक रिस्टोरेशन समेत), बिना किसी बीच के मान को रिटर्न-दर-रिटर्न
आगे बढ़ाए।

```agni
karyam cherche() -> purnanka {
    boom();
    pratigaccha 0;
}

karyam boom() -> shunyam {
    pratigaccha 42 from cherche;
}

karyam mukhyam() -> purnanka {
    mudraya("%ld\n", cherche());   // 42, boom के कुछ भी लौटाए बिना
    pratigaccha 0;
}
```

```text
42
```

बाधाएँ स्टैटिकली जाँची जाती हैं : लक्ष्य संभावित कॉल चेन में पूर्वज होना
चाहिए (अगर कोई कॉलर उसे दे ही न सके, तो टाइपिंग त्रुटि है), ले जाया गया
टाइप फ्लैट मान है (रनटाइम पर 256 बाइट का बफ़र), और रिटर्न लक्ष्य पर
साधारण रिटर्न की तरह पकड़ा जाता है — प्रमोशन समेत।
