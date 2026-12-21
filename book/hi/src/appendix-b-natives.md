# परिशिष्ट B. मूल फलन

रनटाइम के वे फलन जिन्हें संकलक पहचानता है, बिना इंपोर्ट ; उनके नाम (और
उनके सभी उपनाम) **आरक्षित** हैं — यूज़र फलन उन्हें फिर से परिभाषित नहीं
कर सकता। `मुद्रय` / `mudraya` (जाँचा गया लिटरल फ़ॉर्मैट) भाषा संदर्भ के
अध्याय 10 में वर्णित है। (पूरी तालिका : `docs/reference.html`, परिशिष्ट B।)

| देवनागरी | लैटिन | टाइप / भूमिका |
| :--- | :--- | :--- |
| `स्मृति_उपयोगः()` | `smriti_upayogah()` | `-> purnanka` : साझा स्टैक पर उपयोग किए गए बाइट |
| `दीर्घता(t)` | `dairghyam(t)` / `len(t)` | `-> purnanka` : ऐरे की लंबाई |
| `तर्काः()` | `args()` | `-> shreni[vakyam]` (आवंटित) : प्रोग्राम के आर्ग्युमेंट |
| `परिवर्तय(x)` | `parivartaya(x)` / `convert(x)` | दिशात्मक संख्यात्मक कन्वर्ज़न |
| `अङ्क_पठ(s)` | `anka_patha(s)` / `parse_int(s)` | `-> purnanka` : इंटीजर (सख़्त, अपठनीय होने पर पैनिक) |
| `दशांश_पठ(s)` | `dashamsha_patha(s)` / `parse_float(s)` | `-> dashamsha` : फ़्लोट (सख़्त, अपठनीय होने पर पैनिक) |
| `नाडी_नवीन(n)` | `nadi_new(n)` | `-> nadi` : इंटीजर चैनल |
| `वर्गमूलम्(x)` | `vargamulam(x)` | `-> dashamsha` : वर्गमूल |
| `घातम्(b, e)` | `ghatam(b, e)` | `-> dashamsha` : घात |
| `परममूल्यम्(n)` | `paramamulyam(n)` | `-> purnanka` : परिमाण मान |
| `सञ्चिका_पठ(पथ)` | `sanchika_patha(path)` | `-> vakyam` (आवंटित) : फ़ाइल पढ़ता है |
| `सञ्चिका_लिख(पथ, txt)` | `sanchika_likha(path, txt)` | `-> purnanka` : फ़ाइल लिखता है |
| `पठ_पङ्क्ति()` | `patha_pankti()` | `-> vakyam` (आवंटित) : कीबोर्ड से एक लाइन पढ़ता है |
| `विराम(ms)` | `virama(ms)` | मिलीसेकंड में विराम |
| `समर्पण()` | `samarpana()` | शेड्यूलर को हाथ सौंपता है |
| `समय_मिलि()` | `samaya_mili()` | `-> purnanka` : मिलीसेकंड में घड़ी |
| `वाक्य_दीर्घता(s)` | `vakya_dairghyam(s)` | `-> purnanka` : स्ट्रिंग की लंबाई |
| `वाक्य_अंतर्भवति(s, sub)` | `vakya_antarbhavati(s, sub)` | `-> purnanka` : समाहित करता है ? |
| `वाक्य_संख्या(n)` | `vakya_sankhya(n)` | `-> vakyam` (आवंटित) : इंटीजर → स्ट्रिंग |
| `वाक्य_तुलना(a, b)` | `vakya_tulana(a, b)` | `-> purnanka` : तुलना (`strcmp`) |
| `प्रतिलिपि(x)` | `copy(x)` / `pratilipi(x)` | स्पष्ट डीप कॉपी |
| — | `memcpy(dst, src)` | `min(len)` तत्व कॉपी करता है |
| — | `memset(dst, val)` | हर तत्व भरता है |
| — | `format(fmt, …)` | `-> vakyam` : टाइप्ड फ़ॉर्मैटिंग |
| — | `print(…)` | टाइप्ड प्रदर्शन + नई लाइन |
| — | `unicode_nfc(s)` / `unicode_nfd(s)` | `-> vakyam` (आवंटित) : यूनिकोड री-नॉर्मलाइज़ेशन |
| — | `varint_encodage(v)` | `-> shreni[u8]` (आवंटित) : मान → LEB128 |
| — | `varint_decodage(b)` | `-> (varint, purnanka)` : LEB128 → (मान, उपभोक्त) |
| — | `os_env(name)` | `-> vakyam` (आवंटित) : एनवायरनमेंट वेरिएबल |
| — | `os_platform()` | `-> vakyam` (आवंटित) : `linux`/`macos`/`windows` |
| — | `os_read_dir(path)` | `-> shreni[vakyam]` (आवंटित) : डायरेक्टरी के नाम |
| — | `os_read_bytes(path)` | `-> shreni[u8]` (आवंटित) : फ़ाइल के बाइट |
| — | `os_write_bytes(path, data)` | `-> purnanka` : बाइट लिखता है |
| — | `os_spawn(prog, args)` | `-> purnanka` : चाइल्ड प्रोसेस लॉन्च करता है |
| — | `os_is_dir(path)` / `os_is_file(path)` | `-> satyam` |
| — | `binary_f64_bytes(v, little_endian)` | `-> shreni[u8]` (आवंटित) |
| — | `binary_read_f64(b, offset, little_endian)` | `-> (dashamsha, satyam)` |
| — | `queue_new<T>(cap)` | `-> queue[T]` : टाइप्ड क्यू |
| — | `queue_send(q, v)` | भेजता है (ब्लॉकिंग) |
| — | `queue_recv(q, default)` | `-> T` (ब्लॉकिंग ; बंद और खाली होने पर डिफ़ॉल्ट) |
| — | `queue_try_recv(q, default)` | `-> (T, satyam)` नॉन-ब्लॉकिंग |
| — | `queue_close(q)` / `queue_len(q)` / `queue_capacity(q)` | बंद / लंबाई / क्षमता |
| — | `format_float_exact(x, decimals)` | `-> vakyam` (आवंटित) : N दशमलव तक फ़्लोट |
| — | `parse_float_exact(s)` | `-> (dashamsha, satyam)` : बिना पैनिक सटीक पार्सिंग |
| — | `format_float_short(x)` | `-> vakyam` (आवंटित) : सबसे छोटा सटीक रूप |
| — | `float_is_finite(x)` | `-> satyam` |
