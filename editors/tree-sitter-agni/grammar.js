/**
 * Grammaire Tree-sitter pour Agni (coloration Neovim / Helix / Zed / GitHub).
 *
 * Périmètre « surlignage » : reconnaissance des mots-clés bilingues
 * (Devanāgarī et latin), types, littéraux, commentaires et opérateurs.
 * La grammaire complète du langage est celle du compilateur (src/parser.rs) ;
 * ce fichier vise l'indexation et la coloration, pas le typage. Les blocs
 * `{ … }` sont délimités ; le reste est une suite de tokens classés.
 *
 * Régénérer le parseur :  npx tree-sitter-cli generate
 * Tester le surlignage :  npx tree-sitter-cli highlight ../../examples/namaste.ag
 */
module.exports = grammar({
  name: "agni",

  extras: $ => [
    /\s/,
    $.comment,
  ],

  rules: {
    source_file: $ => repeat(choice(
      $.block,
      $._token,
    )),

    comment: _ => choice(
      token(seq("//", /.*/)),
      token(seq("/*", /[^*]*\*+([^/*][^*]*\*+)*/, "/")),
    ),

    string_literal: _ => token(seq(
      '"',
      repeat(choice(/[^"\\\n]/, /\\./)),
      '"',
    )),

    char_literal: _ => token(seq(
      "'",
      choice(/[^'\\\n]/, /\\./),
      "'",
    )),

    number: _ => token(choice(
      /0[xX][0-9a-fA-F_]+/,
      /[0-9०-९][0-9०-९_]*(\.[0-9०-९]+)?([eE][+-]?[0-9०-९]+)?/,
    )),

    boolean: _ => choice("सत्यम्", "मिथ्या", "satyam", "mithya"),

    type_name: _ => choice(
      "पूर्णाङ्कः", "दशांशः", "शून्यम्", "वाक्यम्", "श्रेणी", "प्रतिज्ञा",
      "purnanka", "dashamsha", "shunyam", "vakyam", "shreni", "pratijna", "varint",
      "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32", "f64",
    ),

    keyword: _ => choice(
      // Déclarations et types
      "कार्यम्", "karyam", "मुख्यम्", "mukhyam", "मान", "mana",
      "परिवर्त्य", "parivartya", "नित्यम्", "nityam", "प्रकार", "prakara",
      "रूपम्", "rupam", "जाति", "jati", "धर्म", "धर्मः", "dharma", "dharmah",
      "साधयति", "sadhayati", "विधिः", "vidhi",
      // Contrôle de flux
      "यदि", "yadi", "तर्हि", "tarhi", "अन्यथा", "anyatha", "else",
      "यावत्", "yavat", "प्रति", "prati", "अनु", "anu",
      "प्रतिगच्छ", "pratigaccha", "त्यज", "tyaj", "पुनः", "punah",
      "परीक्ष", "परीक्षाम्", "pariksha", "रक्षा", "raksha", "guard",
      "स्थगितम्", "sthagitam", "defer", "निश्चयम्", "nishchayam", "assert",
      // Mémoire, concurrence, modules, FFI
      "क्षेत्रम्", "क्षेत्र", "kshetram", "kshetra",
      "असमकालिक", "asamakalika", "प्रतीक्षस्व", "pratikshasva",
      "नाडी", "nadi", "प्रेषय", "preshaya", "स्वीकुरु", "svikuru",
      "समर्पण", "samarpana", "आयात", "आयातम्", "aayaata", "import",
      "बाह्यम्", "bahyam", "extern", "वैश्विकम्", "vaishvikam", "global",
      "गुप्त", "gupta", "प्रकट", "prakata", "pub",
      "नामस्थानम्", "namespace", "मुद्रय", "mudraya",
      "मात्रा", "matra", "विस्थापनम्", "visthapanam", "इदम्", "idam",
      "रिक्तम्", "null", "प्रतिलिपि", "pratilipi", "copy",
      // Conversions
      "as", "as!",
    ),

    // Dandas (U+0964/U+0965) exclus : ce sont des terminateurs
    // d'instruction (comme `;`), jamais des caractères d'identifiant —
    // le lexer Rust les exclut aussi de is_ident_continue.
    identifier: _ => token(choice(
      /[A-Za-z_][A-Za-z0-9_]*/,
      /[\u0900-\u0963\u0966-\u097F][\u0900-\u0963\u0966-\u097F\u0300-\u036F]*/,
    )),

    block: $ => seq(
      "{",
      repeat(choice($.block, $._token)),
      "}",
    ),

    _token: $ => choice(
      $.string_literal,
      $.char_literal,
      $.number,
      $.boolean,
      $.type_name,
      $.keyword,
      $.identifier,
      $.operator,
      $.punctuation,
    ),

    operator: _ => token(choice(
      "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=",
      "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "=>", "->", "::", "..=", "..", ".=",
      "+", "-", "*", "/", "%", "<", ">", "=", "&", "|", "^", "~", "!", "?", ".",
    )),

    punctuation: _ => token(choice(
      "(", ")", "[", "]", ",", ":", ";", "।", "॥", "@", "#",
    )),
  },
});
