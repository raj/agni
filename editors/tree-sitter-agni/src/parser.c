#include "tree_sitter/parser.h"

#if defined(__GNUC__) || defined(__clang__)
#pragma GCC diagnostic ignored "-Wmissing-field-initializers"
#endif

#ifdef _MSC_VER
#pragma optimize("", off)
#elif defined(__clang__)
#pragma clang optimize off
#elif defined(__GNUC__)
#pragma GCC optimize ("O0")
#endif

#define LANGUAGE_VERSION 14
#define STATE_COUNT 25
#define LARGE_STATE_COUNT 23
#define SYMBOL_COUNT 149
#define ALIAS_COUNT 0
#define TOKEN_COUNT 141
#define EXTERNAL_TOKEN_COUNT 0
#define FIELD_COUNT 0
#define MAX_ALIAS_SEQUENCE_LENGTH 3
#define PRODUCTION_ID_COUNT 1

enum ts_symbol_identifiers {
  aux_sym_comment_token1 = 1,
  aux_sym_comment_token2 = 2,
  sym_string_literal = 3,
  sym_char_literal = 4,
  sym_number = 5,
  anon_sym_u0938u0924u094du092fu092eu094d = 6,
  anon_sym_u092eu093fu0925u094du092fu093e = 7,
  anon_sym_satyam = 8,
  anon_sym_mithya = 9,
  anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903 = 10,
  anon_sym_u0926u0936u093eu0902u0936u0903 = 11,
  anon_sym_u0936u0942u0928u094du092fu092eu094d = 12,
  anon_sym_u0935u093eu0915u094du092fu092eu094d = 13,
  anon_sym_u0936u094du0930u0947u0923u0940 = 14,
  anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e = 15,
  anon_sym_purnanka = 16,
  anon_sym_dashamsha = 17,
  anon_sym_shunyam = 18,
  anon_sym_vakyam = 19,
  anon_sym_shreni = 20,
  anon_sym_pratijna = 21,
  anon_sym_varint = 22,
  anon_sym_i8 = 23,
  anon_sym_i16 = 24,
  anon_sym_i32 = 25,
  anon_sym_i64 = 26,
  anon_sym_u8 = 27,
  anon_sym_u16 = 28,
  anon_sym_u32 = 29,
  anon_sym_u64 = 30,
  anon_sym_f32 = 31,
  anon_sym_f64 = 32,
  anon_sym_u0915u093eu0930u094du092fu092eu094d = 33,
  anon_sym_karyam = 34,
  anon_sym_u092eu0941u0916u094du092fu092eu094d = 35,
  anon_sym_mukhyam = 36,
  anon_sym_u092eu093eu0928 = 37,
  anon_sym_mana = 38,
  anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f = 39,
  anon_sym_parivartya = 40,
  anon_sym_u0928u093fu0924u094du092fu092eu094d = 41,
  anon_sym_nityam = 42,
  anon_sym_u092au094du0930u0915u093eu0930 = 43,
  anon_sym_prakara = 44,
  anon_sym_u0930u0942u092au092eu094d = 45,
  anon_sym_rupam = 46,
  anon_sym_u091cu093eu0924u093f = 47,
  anon_sym_jati = 48,
  anon_sym_u0927u0930u094du092e = 49,
  anon_sym_u0927u0930u094du092eu0903 = 50,
  anon_sym_dharma = 51,
  anon_sym_dharmah = 52,
  anon_sym_u0938u093eu0927u092fu0924u093f = 53,
  anon_sym_sadhayati = 54,
  anon_sym_u0935u093fu0927u093fu0903 = 55,
  anon_sym_vidhi = 56,
  anon_sym_u092fu0926u093f = 57,
  anon_sym_yadi = 58,
  anon_sym_u0924u0930u094du0939u093f = 59,
  anon_sym_tarhi = 60,
  anon_sym_u0905u0928u094du092fu0925u093e = 61,
  anon_sym_anyatha = 62,
  anon_sym_else = 63,
  anon_sym_u092fu093eu0935u0924u094d = 64,
  anon_sym_yavat = 65,
  anon_sym_u092au094du0930u0924u093f = 66,
  anon_sym_prati = 67,
  anon_sym_u0905u0928u0941 = 68,
  anon_sym_anu = 69,
  anon_sym_u092au094du0930u0924u093fu0917u091au094du091b = 70,
  anon_sym_pratigaccha = 71,
  anon_sym_u0924u094du092fu091c = 72,
  anon_sym_tyaj = 73,
  anon_sym_u092au0941u0928u0903 = 74,
  anon_sym_punah = 75,
  anon_sym_u092au0930u0940u0915u094du0937 = 76,
  anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d = 77,
  anon_sym_pariksha = 78,
  anon_sym_u0930u0915u094du0937u093e = 79,
  anon_sym_raksha = 80,
  anon_sym_guard = 81,
  anon_sym_u0938u094du0925u0917u093fu0924u092eu094d = 82,
  anon_sym_sthagitam = 83,
  anon_sym_defer = 84,
  anon_sym_u0928u093fu0936u094du091au092fu092eu094d = 85,
  anon_sym_nishchayam = 86,
  anon_sym_assert = 87,
  anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d = 88,
  anon_sym_u0915u094du0937u0947u0924u094du0930 = 89,
  anon_sym_kshetram = 90,
  anon_sym_kshetra = 91,
  anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915 = 92,
  anon_sym_asamakalika = 93,
  anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935 = 94,
  anon_sym_pratikshasva = 95,
  anon_sym_u0928u093eu0921u0940 = 96,
  anon_sym_nadi = 97,
  anon_sym_u092au094du0930u0947u0937u092f = 98,
  anon_sym_preshaya = 99,
  anon_sym_u0938u094du0935u0940u0915u0941u0930u0941 = 100,
  anon_sym_svikuru = 101,
  anon_sym_u0938u092eu0930u094du092au0923 = 102,
  anon_sym_samarpana = 103,
  anon_sym_u0906u092fu093eu0924 = 104,
  anon_sym_u0906u092fu093eu0924u092eu094d = 105,
  anon_sym_aayaata = 106,
  anon_sym_import = 107,
  anon_sym_u092cu093eu0939u094du092fu092eu094d = 108,
  anon_sym_bahyam = 109,
  anon_sym_extern = 110,
  anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d = 111,
  anon_sym_vaishvikam = 112,
  anon_sym_global = 113,
  anon_sym_u0917u0941u092au094du0924 = 114,
  anon_sym_gupta = 115,
  anon_sym_u092au094du0930u0915u091f = 116,
  anon_sym_prakata = 117,
  anon_sym_pub = 118,
  anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d = 119,
  anon_sym_namespace = 120,
  anon_sym_u092eu0941u0926u094du0930u092f = 121,
  anon_sym_mudraya = 122,
  anon_sym_u092eu093eu0924u094du0930u093e = 123,
  anon_sym_matra = 124,
  anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d = 125,
  anon_sym_visthapanam = 126,
  anon_sym_u0907u0926u092eu094d = 127,
  anon_sym_idam = 128,
  anon_sym_u0930u093fu0915u094du0924u092eu094d = 129,
  anon_sym_null = 130,
  anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f = 131,
  anon_sym_pratilipi = 132,
  anon_sym_copy = 133,
  anon_sym_as = 134,
  anon_sym_as_BANG = 135,
  sym_identifier = 136,
  anon_sym_LBRACE = 137,
  anon_sym_RBRACE = 138,
  sym_operator = 139,
  sym_punctuation = 140,
  sym_source_file = 141,
  sym_comment = 142,
  sym_boolean = 143,
  sym_type_name = 144,
  sym_keyword = 145,
  sym_block = 146,
  sym__token = 147,
  aux_sym_source_file_repeat1 = 148,
};

static const char * const ts_symbol_names[] = {
  [ts_builtin_sym_end] = "end",
  [aux_sym_comment_token1] = "comment_token1",
  [aux_sym_comment_token2] = "comment_token2",
  [sym_string_literal] = "string_literal",
  [sym_char_literal] = "char_literal",
  [sym_number] = "number",
  [anon_sym_u0938u0924u094du092fu092eu094d] = "\u0938\u0924\u094d\u092f\u092e\u094d",
  [anon_sym_u092eu093fu0925u094du092fu093e] = "\u092e\u093f\u0925\u094d\u092f\u093e",
  [anon_sym_satyam] = "satyam",
  [anon_sym_mithya] = "mithya",
  [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = "\u092a\u0942\u0930\u094d\u0923\u093e\u0919\u094d\u0915\u0903",
  [anon_sym_u0926u0936u093eu0902u0936u0903] = "\u0926\u0936\u093e\u0902\u0936\u0903",
  [anon_sym_u0936u0942u0928u094du092fu092eu094d] = "\u0936\u0942\u0928\u094d\u092f\u092e\u094d",
  [anon_sym_u0935u093eu0915u094du092fu092eu094d] = "\u0935\u093e\u0915\u094d\u092f\u092e\u094d",
  [anon_sym_u0936u094du0930u0947u0923u0940] = "\u0936\u094d\u0930\u0947\u0923\u0940",
  [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = "\u092a\u094d\u0930\u0924\u093f\u091c\u094d\u091e\u093e",
  [anon_sym_purnanka] = "purnanka",
  [anon_sym_dashamsha] = "dashamsha",
  [anon_sym_shunyam] = "shunyam",
  [anon_sym_vakyam] = "vakyam",
  [anon_sym_shreni] = "shreni",
  [anon_sym_pratijna] = "pratijna",
  [anon_sym_varint] = "varint",
  [anon_sym_i8] = "i8",
  [anon_sym_i16] = "i16",
  [anon_sym_i32] = "i32",
  [anon_sym_i64] = "i64",
  [anon_sym_u8] = "u8",
  [anon_sym_u16] = "u16",
  [anon_sym_u32] = "u32",
  [anon_sym_u64] = "u64",
  [anon_sym_f32] = "f32",
  [anon_sym_f64] = "f64",
  [anon_sym_u0915u093eu0930u094du092fu092eu094d] = "\u0915\u093e\u0930\u094d\u092f\u092e\u094d",
  [anon_sym_karyam] = "karyam",
  [anon_sym_u092eu0941u0916u094du092fu092eu094d] = "\u092e\u0941\u0916\u094d\u092f\u092e\u094d",
  [anon_sym_mukhyam] = "mukhyam",
  [anon_sym_u092eu093eu0928] = "\u092e\u093e\u0928",
  [anon_sym_mana] = "mana",
  [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = "\u092a\u0930\u093f\u0935\u0930\u094d\u0924\u094d\u092f",
  [anon_sym_parivartya] = "parivartya",
  [anon_sym_u0928u093fu0924u094du092fu092eu094d] = "\u0928\u093f\u0924\u094d\u092f\u092e\u094d",
  [anon_sym_nityam] = "nityam",
  [anon_sym_u092au094du0930u0915u093eu0930] = "\u092a\u094d\u0930\u0915\u093e\u0930",
  [anon_sym_prakara] = "prakara",
  [anon_sym_u0930u0942u092au092eu094d] = "\u0930\u0942\u092a\u092e\u094d",
  [anon_sym_rupam] = "rupam",
  [anon_sym_u091cu093eu0924u093f] = "\u091c\u093e\u0924\u093f",
  [anon_sym_jati] = "jati",
  [anon_sym_u0927u0930u094du092e] = "\u0927\u0930\u094d\u092e",
  [anon_sym_u0927u0930u094du092eu0903] = "\u0927\u0930\u094d\u092e\u0903",
  [anon_sym_dharma] = "dharma",
  [anon_sym_dharmah] = "dharmah",
  [anon_sym_u0938u093eu0927u092fu0924u093f] = "\u0938\u093e\u0927\u092f\u0924\u093f",
  [anon_sym_sadhayati] = "sadhayati",
  [anon_sym_u0935u093fu0927u093fu0903] = "\u0935\u093f\u0927\u093f\u0903",
  [anon_sym_vidhi] = "vidhi",
  [anon_sym_u092fu0926u093f] = "\u092f\u0926\u093f",
  [anon_sym_yadi] = "yadi",
  [anon_sym_u0924u0930u094du0939u093f] = "\u0924\u0930\u094d\u0939\u093f",
  [anon_sym_tarhi] = "tarhi",
  [anon_sym_u0905u0928u094du092fu0925u093e] = "\u0905\u0928\u094d\u092f\u0925\u093e",
  [anon_sym_anyatha] = "anyatha",
  [anon_sym_else] = "else",
  [anon_sym_u092fu093eu0935u0924u094d] = "\u092f\u093e\u0935\u0924\u094d",
  [anon_sym_yavat] = "yavat",
  [anon_sym_u092au094du0930u0924u093f] = "\u092a\u094d\u0930\u0924\u093f",
  [anon_sym_prati] = "prati",
  [anon_sym_u0905u0928u0941] = "\u0905\u0928\u0941",
  [anon_sym_anu] = "anu",
  [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = "\u092a\u094d\u0930\u0924\u093f\u0917\u091a\u094d\u091b",
  [anon_sym_pratigaccha] = "pratigaccha",
  [anon_sym_u0924u094du092fu091c] = "\u0924\u094d\u092f\u091c",
  [anon_sym_tyaj] = "tyaj",
  [anon_sym_u092au0941u0928u0903] = "\u092a\u0941\u0928\u0903",
  [anon_sym_punah] = "punah",
  [anon_sym_u092au0930u0940u0915u094du0937] = "\u092a\u0930\u0940\u0915\u094d\u0937",
  [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = "\u092a\u0930\u0940\u0915\u094d\u0937\u093e\u092e\u094d",
  [anon_sym_pariksha] = "pariksha",
  [anon_sym_u0930u0915u094du0937u093e] = "\u0930\u0915\u094d\u0937\u093e",
  [anon_sym_raksha] = "raksha",
  [anon_sym_guard] = "guard",
  [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = "\u0938\u094d\u0925\u0917\u093f\u0924\u092e\u094d",
  [anon_sym_sthagitam] = "sthagitam",
  [anon_sym_defer] = "defer",
  [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = "\u0928\u093f\u0936\u094d\u091a\u092f\u092e\u094d",
  [anon_sym_nishchayam] = "nishchayam",
  [anon_sym_assert] = "assert",
  [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = "\u0915\u094d\u0937\u0947\u0924\u094d\u0930\u092e\u094d",
  [anon_sym_u0915u094du0937u0947u0924u094du0930] = "\u0915\u094d\u0937\u0947\u0924\u094d\u0930",
  [anon_sym_kshetram] = "kshetram",
  [anon_sym_kshetra] = "kshetra",
  [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = "\u0905\u0938\u092e\u0915\u093e\u0932\u093f\u0915",
  [anon_sym_asamakalika] = "asamakalika",
  [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = "\u092a\u094d\u0930\u0924\u0940\u0915\u094d\u0937\u0938\u094d\u0935",
  [anon_sym_pratikshasva] = "pratikshasva",
  [anon_sym_u0928u093eu0921u0940] = "\u0928\u093e\u0921\u0940",
  [anon_sym_nadi] = "nadi",
  [anon_sym_u092au094du0930u0947u0937u092f] = "\u092a\u094d\u0930\u0947\u0937\u092f",
  [anon_sym_preshaya] = "preshaya",
  [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = "\u0938\u094d\u0935\u0940\u0915\u0941\u0930\u0941",
  [anon_sym_svikuru] = "svikuru",
  [anon_sym_u0938u092eu0930u094du092au0923] = "\u0938\u092e\u0930\u094d\u092a\u0923",
  [anon_sym_samarpana] = "samarpana",
  [anon_sym_u0906u092fu093eu0924] = "\u0906\u092f\u093e\u0924",
  [anon_sym_u0906u092fu093eu0924u092eu094d] = "\u0906\u092f\u093e\u0924\u092e\u094d",
  [anon_sym_aayaata] = "aayaata",
  [anon_sym_import] = "import",
  [anon_sym_u092cu093eu0939u094du092fu092eu094d] = "\u092c\u093e\u0939\u094d\u092f\u092e\u094d",
  [anon_sym_bahyam] = "bahyam",
  [anon_sym_extern] = "extern",
  [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = "\u0935\u0948\u0936\u094d\u0935\u093f\u0915\u092e\u094d",
  [anon_sym_vaishvikam] = "vaishvikam",
  [anon_sym_global] = "global",
  [anon_sym_u0917u0941u092au094du0924] = "\u0917\u0941\u092a\u094d\u0924",
  [anon_sym_gupta] = "gupta",
  [anon_sym_u092au094du0930u0915u091f] = "\u092a\u094d\u0930\u0915\u091f",
  [anon_sym_prakata] = "prakata",
  [anon_sym_pub] = "pub",
  [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = "\u0928\u093e\u092e\u0938\u094d\u0925\u093e\u0928\u092e\u094d",
  [anon_sym_namespace] = "namespace",
  [anon_sym_u092eu0941u0926u094du0930u092f] = "\u092e\u0941\u0926\u094d\u0930\u092f",
  [anon_sym_mudraya] = "mudraya",
  [anon_sym_u092eu093eu0924u094du0930u093e] = "\u092e\u093e\u0924\u094d\u0930\u093e",
  [anon_sym_matra] = "matra",
  [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = "\u0935\u093f\u0938\u094d\u0925\u093e\u092a\u0928\u092e\u094d",
  [anon_sym_visthapanam] = "visthapanam",
  [anon_sym_u0907u0926u092eu094d] = "\u0907\u0926\u092e\u094d",
  [anon_sym_idam] = "idam",
  [anon_sym_u0930u093fu0915u094du0924u092eu094d] = "\u0930\u093f\u0915\u094d\u0924\u092e\u094d",
  [anon_sym_null] = "null",
  [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = "\u092a\u094d\u0930\u0924\u093f\u0932\u093f\u092a\u093f",
  [anon_sym_pratilipi] = "pratilipi",
  [anon_sym_copy] = "copy",
  [anon_sym_as] = "as",
  [anon_sym_as_BANG] = "as!",
  [sym_identifier] = "identifier",
  [anon_sym_LBRACE] = "{",
  [anon_sym_RBRACE] = "}",
  [sym_operator] = "operator",
  [sym_punctuation] = "punctuation",
  [sym_source_file] = "source_file",
  [sym_comment] = "comment",
  [sym_boolean] = "boolean",
  [sym_type_name] = "type_name",
  [sym_keyword] = "keyword",
  [sym_block] = "block",
  [sym__token] = "_token",
  [aux_sym_source_file_repeat1] = "source_file_repeat1",
};

static const TSSymbol ts_symbol_map[] = {
  [ts_builtin_sym_end] = ts_builtin_sym_end,
  [aux_sym_comment_token1] = aux_sym_comment_token1,
  [aux_sym_comment_token2] = aux_sym_comment_token2,
  [sym_string_literal] = sym_string_literal,
  [sym_char_literal] = sym_char_literal,
  [sym_number] = sym_number,
  [anon_sym_u0938u0924u094du092fu092eu094d] = anon_sym_u0938u0924u094du092fu092eu094d,
  [anon_sym_u092eu093fu0925u094du092fu093e] = anon_sym_u092eu093fu0925u094du092fu093e,
  [anon_sym_satyam] = anon_sym_satyam,
  [anon_sym_mithya] = anon_sym_mithya,
  [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903,
  [anon_sym_u0926u0936u093eu0902u0936u0903] = anon_sym_u0926u0936u093eu0902u0936u0903,
  [anon_sym_u0936u0942u0928u094du092fu092eu094d] = anon_sym_u0936u0942u0928u094du092fu092eu094d,
  [anon_sym_u0935u093eu0915u094du092fu092eu094d] = anon_sym_u0935u093eu0915u094du092fu092eu094d,
  [anon_sym_u0936u094du0930u0947u0923u0940] = anon_sym_u0936u094du0930u0947u0923u0940,
  [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e,
  [anon_sym_purnanka] = anon_sym_purnanka,
  [anon_sym_dashamsha] = anon_sym_dashamsha,
  [anon_sym_shunyam] = anon_sym_shunyam,
  [anon_sym_vakyam] = anon_sym_vakyam,
  [anon_sym_shreni] = anon_sym_shreni,
  [anon_sym_pratijna] = anon_sym_pratijna,
  [anon_sym_varint] = anon_sym_varint,
  [anon_sym_i8] = anon_sym_i8,
  [anon_sym_i16] = anon_sym_i16,
  [anon_sym_i32] = anon_sym_i32,
  [anon_sym_i64] = anon_sym_i64,
  [anon_sym_u8] = anon_sym_u8,
  [anon_sym_u16] = anon_sym_u16,
  [anon_sym_u32] = anon_sym_u32,
  [anon_sym_u64] = anon_sym_u64,
  [anon_sym_f32] = anon_sym_f32,
  [anon_sym_f64] = anon_sym_f64,
  [anon_sym_u0915u093eu0930u094du092fu092eu094d] = anon_sym_u0915u093eu0930u094du092fu092eu094d,
  [anon_sym_karyam] = anon_sym_karyam,
  [anon_sym_u092eu0941u0916u094du092fu092eu094d] = anon_sym_u092eu0941u0916u094du092fu092eu094d,
  [anon_sym_mukhyam] = anon_sym_mukhyam,
  [anon_sym_u092eu093eu0928] = anon_sym_u092eu093eu0928,
  [anon_sym_mana] = anon_sym_mana,
  [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f,
  [anon_sym_parivartya] = anon_sym_parivartya,
  [anon_sym_u0928u093fu0924u094du092fu092eu094d] = anon_sym_u0928u093fu0924u094du092fu092eu094d,
  [anon_sym_nityam] = anon_sym_nityam,
  [anon_sym_u092au094du0930u0915u093eu0930] = anon_sym_u092au094du0930u0915u093eu0930,
  [anon_sym_prakara] = anon_sym_prakara,
  [anon_sym_u0930u0942u092au092eu094d] = anon_sym_u0930u0942u092au092eu094d,
  [anon_sym_rupam] = anon_sym_rupam,
  [anon_sym_u091cu093eu0924u093f] = anon_sym_u091cu093eu0924u093f,
  [anon_sym_jati] = anon_sym_jati,
  [anon_sym_u0927u0930u094du092e] = anon_sym_u0927u0930u094du092e,
  [anon_sym_u0927u0930u094du092eu0903] = anon_sym_u0927u0930u094du092eu0903,
  [anon_sym_dharma] = anon_sym_dharma,
  [anon_sym_dharmah] = anon_sym_dharmah,
  [anon_sym_u0938u093eu0927u092fu0924u093f] = anon_sym_u0938u093eu0927u092fu0924u093f,
  [anon_sym_sadhayati] = anon_sym_sadhayati,
  [anon_sym_u0935u093fu0927u093fu0903] = anon_sym_u0935u093fu0927u093fu0903,
  [anon_sym_vidhi] = anon_sym_vidhi,
  [anon_sym_u092fu0926u093f] = anon_sym_u092fu0926u093f,
  [anon_sym_yadi] = anon_sym_yadi,
  [anon_sym_u0924u0930u094du0939u093f] = anon_sym_u0924u0930u094du0939u093f,
  [anon_sym_tarhi] = anon_sym_tarhi,
  [anon_sym_u0905u0928u094du092fu0925u093e] = anon_sym_u0905u0928u094du092fu0925u093e,
  [anon_sym_anyatha] = anon_sym_anyatha,
  [anon_sym_else] = anon_sym_else,
  [anon_sym_u092fu093eu0935u0924u094d] = anon_sym_u092fu093eu0935u0924u094d,
  [anon_sym_yavat] = anon_sym_yavat,
  [anon_sym_u092au094du0930u0924u093f] = anon_sym_u092au094du0930u0924u093f,
  [anon_sym_prati] = anon_sym_prati,
  [anon_sym_u0905u0928u0941] = anon_sym_u0905u0928u0941,
  [anon_sym_anu] = anon_sym_anu,
  [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = anon_sym_u092au094du0930u0924u093fu0917u091au094du091b,
  [anon_sym_pratigaccha] = anon_sym_pratigaccha,
  [anon_sym_u0924u094du092fu091c] = anon_sym_u0924u094du092fu091c,
  [anon_sym_tyaj] = anon_sym_tyaj,
  [anon_sym_u092au0941u0928u0903] = anon_sym_u092au0941u0928u0903,
  [anon_sym_punah] = anon_sym_punah,
  [anon_sym_u092au0930u0940u0915u094du0937] = anon_sym_u092au0930u0940u0915u094du0937,
  [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d,
  [anon_sym_pariksha] = anon_sym_pariksha,
  [anon_sym_u0930u0915u094du0937u093e] = anon_sym_u0930u0915u094du0937u093e,
  [anon_sym_raksha] = anon_sym_raksha,
  [anon_sym_guard] = anon_sym_guard,
  [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = anon_sym_u0938u094du0925u0917u093fu0924u092eu094d,
  [anon_sym_sthagitam] = anon_sym_sthagitam,
  [anon_sym_defer] = anon_sym_defer,
  [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = anon_sym_u0928u093fu0936u094du091au092fu092eu094d,
  [anon_sym_nishchayam] = anon_sym_nishchayam,
  [anon_sym_assert] = anon_sym_assert,
  [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d,
  [anon_sym_u0915u094du0937u0947u0924u094du0930] = anon_sym_u0915u094du0937u0947u0924u094du0930,
  [anon_sym_kshetram] = anon_sym_kshetram,
  [anon_sym_kshetra] = anon_sym_kshetra,
  [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915,
  [anon_sym_asamakalika] = anon_sym_asamakalika,
  [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935,
  [anon_sym_pratikshasva] = anon_sym_pratikshasva,
  [anon_sym_u0928u093eu0921u0940] = anon_sym_u0928u093eu0921u0940,
  [anon_sym_nadi] = anon_sym_nadi,
  [anon_sym_u092au094du0930u0947u0937u092f] = anon_sym_u092au094du0930u0947u0937u092f,
  [anon_sym_preshaya] = anon_sym_preshaya,
  [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = anon_sym_u0938u094du0935u0940u0915u0941u0930u0941,
  [anon_sym_svikuru] = anon_sym_svikuru,
  [anon_sym_u0938u092eu0930u094du092au0923] = anon_sym_u0938u092eu0930u094du092au0923,
  [anon_sym_samarpana] = anon_sym_samarpana,
  [anon_sym_u0906u092fu093eu0924] = anon_sym_u0906u092fu093eu0924,
  [anon_sym_u0906u092fu093eu0924u092eu094d] = anon_sym_u0906u092fu093eu0924u092eu094d,
  [anon_sym_aayaata] = anon_sym_aayaata,
  [anon_sym_import] = anon_sym_import,
  [anon_sym_u092cu093eu0939u094du092fu092eu094d] = anon_sym_u092cu093eu0939u094du092fu092eu094d,
  [anon_sym_bahyam] = anon_sym_bahyam,
  [anon_sym_extern] = anon_sym_extern,
  [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d,
  [anon_sym_vaishvikam] = anon_sym_vaishvikam,
  [anon_sym_global] = anon_sym_global,
  [anon_sym_u0917u0941u092au094du0924] = anon_sym_u0917u0941u092au094du0924,
  [anon_sym_gupta] = anon_sym_gupta,
  [anon_sym_u092au094du0930u0915u091f] = anon_sym_u092au094du0930u0915u091f,
  [anon_sym_prakata] = anon_sym_prakata,
  [anon_sym_pub] = anon_sym_pub,
  [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d,
  [anon_sym_namespace] = anon_sym_namespace,
  [anon_sym_u092eu0941u0926u094du0930u092f] = anon_sym_u092eu0941u0926u094du0930u092f,
  [anon_sym_mudraya] = anon_sym_mudraya,
  [anon_sym_u092eu093eu0924u094du0930u093e] = anon_sym_u092eu093eu0924u094du0930u093e,
  [anon_sym_matra] = anon_sym_matra,
  [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d,
  [anon_sym_visthapanam] = anon_sym_visthapanam,
  [anon_sym_u0907u0926u092eu094d] = anon_sym_u0907u0926u092eu094d,
  [anon_sym_idam] = anon_sym_idam,
  [anon_sym_u0930u093fu0915u094du0924u092eu094d] = anon_sym_u0930u093fu0915u094du0924u092eu094d,
  [anon_sym_null] = anon_sym_null,
  [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f,
  [anon_sym_pratilipi] = anon_sym_pratilipi,
  [anon_sym_copy] = anon_sym_copy,
  [anon_sym_as] = anon_sym_as,
  [anon_sym_as_BANG] = anon_sym_as_BANG,
  [sym_identifier] = sym_identifier,
  [anon_sym_LBRACE] = anon_sym_LBRACE,
  [anon_sym_RBRACE] = anon_sym_RBRACE,
  [sym_operator] = sym_operator,
  [sym_punctuation] = sym_punctuation,
  [sym_source_file] = sym_source_file,
  [sym_comment] = sym_comment,
  [sym_boolean] = sym_boolean,
  [sym_type_name] = sym_type_name,
  [sym_keyword] = sym_keyword,
  [sym_block] = sym_block,
  [sym__token] = sym__token,
  [aux_sym_source_file_repeat1] = aux_sym_source_file_repeat1,
};

static const TSSymbolMetadata ts_symbol_metadata[] = {
  [ts_builtin_sym_end] = {
    .visible = false,
    .named = true,
  },
  [aux_sym_comment_token1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_comment_token2] = {
    .visible = false,
    .named = false,
  },
  [sym_string_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_char_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_number] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_u0938u0924u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092eu093fu0925u094du092fu093e] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_satyam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_mithya] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0926u0936u093eu0902u0936u0903] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0936u0942u0928u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0935u093eu0915u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0936u094du0930u0947u0923u0940] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_purnanka] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_dashamsha] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_shunyam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_vakyam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_shreni] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_pratijna] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_varint] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_i8] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_i16] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_i32] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_i64] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u8] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u16] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u32] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u64] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_f32] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_f64] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0915u093eu0930u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_karyam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092eu0941u0916u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_mukhyam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092eu093eu0928] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_mana] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_parivartya] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0928u093fu0924u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_nityam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0915u093eu0930] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_prakara] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0930u0942u092au092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_rupam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u091cu093eu0924u093f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_jati] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0927u0930u094du092e] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0927u0930u094du092eu0903] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_dharma] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_dharmah] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0938u093eu0927u092fu0924u093f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_sadhayati] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0935u093fu0927u093fu0903] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_vidhi] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092fu0926u093f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_yadi] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0924u0930u094du0939u093f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_tarhi] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0905u0928u094du092fu0925u093e] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_anyatha] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_else] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092fu093eu0935u0924u094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_yavat] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0924u093f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_prati] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0905u0928u0941] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_anu] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_pratigaccha] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0924u094du092fu091c] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_tyaj] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au0941u0928u0903] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_punah] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au0930u0940u0915u094du0937] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_pariksha] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0930u0915u094du0937u093e] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_raksha] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_guard] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_sthagitam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_defer] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_nishchayam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_assert] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0915u094du0937u0947u0924u094du0930] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_kshetram] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_kshetra] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_asamakalika] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_pratikshasva] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0928u093eu0921u0940] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_nadi] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0947u0937u092f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_preshaya] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_svikuru] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0938u092eu0930u094du092au0923] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_samarpana] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0906u092fu093eu0924] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0906u092fu093eu0924u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_aayaata] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_import] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092cu093eu0939u094du092fu092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_bahyam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_extern] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_vaishvikam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_global] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0917u0941u092au094du0924] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_gupta] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0915u091f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_prakata] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_pub] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_namespace] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092eu0941u0926u094du0930u092f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_mudraya] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092eu093eu0924u094du0930u093e] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_matra] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_visthapanam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0907u0926u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_idam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u0930u093fu0915u094du0924u092eu094d] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_null] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_pratilipi] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_copy] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_as] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_as_BANG] = {
    .visible = true,
    .named = false,
  },
  [sym_identifier] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_LBRACE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RBRACE] = {
    .visible = true,
    .named = false,
  },
  [sym_operator] = {
    .visible = true,
    .named = true,
  },
  [sym_punctuation] = {
    .visible = true,
    .named = true,
  },
  [sym_source_file] = {
    .visible = true,
    .named = true,
  },
  [sym_comment] = {
    .visible = true,
    .named = true,
  },
  [sym_boolean] = {
    .visible = true,
    .named = true,
  },
  [sym_type_name] = {
    .visible = true,
    .named = true,
  },
  [sym_keyword] = {
    .visible = true,
    .named = true,
  },
  [sym_block] = {
    .visible = true,
    .named = true,
  },
  [sym__token] = {
    .visible = false,
    .named = true,
  },
  [aux_sym_source_file_repeat1] = {
    .visible = false,
    .named = false,
  },
};

static const TSSymbol ts_alias_sequences[PRODUCTION_ID_COUNT][MAX_ALIAS_SEQUENCE_LENGTH] = {
  [0] = {0},
};

static const uint16_t ts_non_terminal_alias_map[] = {
  0,
};

static const TSStateId ts_primary_state_ids[STATE_COUNT] = {
  [0] = 0,
  [1] = 1,
  [2] = 2,
  [3] = 3,
  [4] = 4,
  [5] = 5,
  [6] = 5,
  [7] = 4,
  [8] = 2,
  [9] = 9,
  [10] = 10,
  [11] = 11,
  [12] = 12,
  [13] = 13,
  [14] = 14,
  [15] = 10,
  [16] = 12,
  [17] = 13,
  [18] = 11,
  [19] = 19,
  [20] = 19,
  [21] = 14,
  [22] = 9,
  [23] = 23,
  [24] = 24,
};

static bool ts_lex(TSLexer *lexer, TSStateId state) {
  START_LEXER();
  eof = lexer->eof(lexer);
  switch (state) {
    case 0:
      if (eof) ADVANCE(12);
      ADVANCE_MAP(
        '!', 636,
        '"', 1,
        '%', 636,
        '&', 638,
        '\'', 5,
        '*', 636,
        '+', 639,
        '-', 642,
        '.', 634,
        '/', 633,
        '0', 17,
        ':', 644,
        '<', 635,
        '=', 641,
        '>', 637,
        '^', 636,
        'a', 164,
        'b', 165,
        'c', 342,
        'd', 166,
        'e', 313,
        'f', 158,
        'g', 312,
        'i', 153,
        'j', 200,
        'k', 167,
        'm', 168,
        'n', 169,
        'p', 201,
        'r', 170,
        's', 171,
        't', 204,
        'u', 154,
        'v', 172,
        'y', 173,
        '{', 630,
        '|', 640,
        '}', 631,
        0x905, 465,
        0x906, 499,
        0x907, 462,
        0x915, 555,
        0x917, 572,
        0x91c, 540,
        0x924, 509,
        0x926, 528,
        0x927, 514,
        0x928, 541,
        0x92a, 510,
        0x92c, 542,
        0x92e, 543,
        0x92f, 461,
        0x930, 423,
        0x935, 556,
        0x936, 576,
        0x938, 447,
        '?', 632,
        '~', 632,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(0);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(19);
      if (lookahead == '#' ||
          ('(' <= lookahead && lookahead <= '@') ||
          lookahead == '[' ||
          lookahead == ']' ||
          lookahead == 0x964 ||
          lookahead == 0x965) ADVANCE(643);
      if ((0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(18);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      if ((0x900 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 1:
      if (lookahead == '"') ADVANCE(15);
      if (lookahead == '\\') ADVANCE(10);
      if (lookahead != 0 &&
          lookahead != '\n') ADVANCE(1);
      END_STATE();
    case 2:
      if (lookahead == '\'') ADVANCE(16);
      END_STATE();
    case 3:
      if (lookahead == '*') ADVANCE(3);
      if (lookahead == '/') ADVANCE(14);
      if (lookahead != 0) ADVANCE(4);
      END_STATE();
    case 4:
      if (lookahead == '*') ADVANCE(3);
      if (lookahead != 0) ADVANCE(4);
      END_STATE();
    case 5:
      if (lookahead == '\\') ADVANCE(11);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\'') ADVANCE(2);
      END_STATE();
    case 6:
      if (lookahead == '+' ||
          lookahead == '-') ADVANCE(8);
      if (('0' <= lookahead && lookahead <= '9') ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(21);
      END_STATE();
    case 7:
      if (('0' <= lookahead && lookahead <= '9') ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(20);
      END_STATE();
    case 8:
      if (('0' <= lookahead && lookahead <= '9') ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(21);
      END_STATE();
    case 9:
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(22);
      END_STATE();
    case 10:
      if (lookahead != 0 &&
          lookahead != '\n') ADVANCE(1);
      END_STATE();
    case 11:
      if (lookahead != 0 &&
          lookahead != '\n') ADVANCE(2);
      END_STATE();
    case 12:
      ACCEPT_TOKEN(ts_builtin_sym_end);
      END_STATE();
    case 13:
      ACCEPT_TOKEN(aux_sym_comment_token1);
      if (lookahead != 0 &&
          lookahead != '\n') ADVANCE(13);
      END_STATE();
    case 14:
      ACCEPT_TOKEN(aux_sym_comment_token2);
      END_STATE();
    case 15:
      ACCEPT_TOKEN(sym_string_literal);
      END_STATE();
    case 16:
      ACCEPT_TOKEN(sym_char_literal);
      END_STATE();
    case 17:
      ACCEPT_TOKEN(sym_number);
      if (lookahead == '.') ADVANCE(7);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(6);
      if (lookahead == 'X' ||
          lookahead == 'x') ADVANCE(9);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_' ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(19);
      END_STATE();
    case 18:
      ACCEPT_TOKEN(sym_number);
      if (lookahead == '.') ADVANCE(7);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(6);
      if ((0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(18);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(19);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x970 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 19:
      ACCEPT_TOKEN(sym_number);
      if (lookahead == '.') ADVANCE(7);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(6);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_' ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(19);
      END_STATE();
    case 20:
      ACCEPT_TOKEN(sym_number);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(6);
      if (('0' <= lookahead && lookahead <= '9') ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(20);
      END_STATE();
    case 21:
      ACCEPT_TOKEN(sym_number);
      if (('0' <= lookahead && lookahead <= '9') ||
          (0x966 <= lookahead && lookahead <= 0x96f)) ADVANCE(21);
      END_STATE();
    case 22:
      ACCEPT_TOKEN(sym_number);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(22);
      END_STATE();
    case 23:
      ACCEPT_TOKEN(anon_sym_u0938u0924u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 24:
      ACCEPT_TOKEN(anon_sym_u092eu093fu0925u094du092fu093e);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 25:
      ACCEPT_TOKEN(anon_sym_satyam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 26:
      ACCEPT_TOKEN(anon_sym_mithya);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 27:
      ACCEPT_TOKEN(anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 28:
      ACCEPT_TOKEN(anon_sym_u0926u0936u093eu0902u0936u0903);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 29:
      ACCEPT_TOKEN(anon_sym_u0936u0942u0928u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 30:
      ACCEPT_TOKEN(anon_sym_u0935u093eu0915u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 31:
      ACCEPT_TOKEN(anon_sym_u0936u094du0930u0947u0923u0940);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 32:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 33:
      ACCEPT_TOKEN(anon_sym_purnanka);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 34:
      ACCEPT_TOKEN(anon_sym_dashamsha);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 35:
      ACCEPT_TOKEN(anon_sym_shunyam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 36:
      ACCEPT_TOKEN(anon_sym_vakyam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 37:
      ACCEPT_TOKEN(anon_sym_shreni);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 38:
      ACCEPT_TOKEN(anon_sym_pratijna);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 39:
      ACCEPT_TOKEN(anon_sym_varint);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 40:
      ACCEPT_TOKEN(anon_sym_i8);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 41:
      ACCEPT_TOKEN(anon_sym_i16);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 42:
      ACCEPT_TOKEN(anon_sym_i32);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 43:
      ACCEPT_TOKEN(anon_sym_i64);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 44:
      ACCEPT_TOKEN(anon_sym_u8);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 45:
      ACCEPT_TOKEN(anon_sym_u16);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 46:
      ACCEPT_TOKEN(anon_sym_u32);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 47:
      ACCEPT_TOKEN(anon_sym_u64);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 48:
      ACCEPT_TOKEN(anon_sym_f32);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 49:
      ACCEPT_TOKEN(anon_sym_f64);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 50:
      ACCEPT_TOKEN(anon_sym_u0915u093eu0930u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 51:
      ACCEPT_TOKEN(anon_sym_karyam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 52:
      ACCEPT_TOKEN(anon_sym_u092eu0941u0916u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 53:
      ACCEPT_TOKEN(anon_sym_mukhyam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 54:
      ACCEPT_TOKEN(anon_sym_u092eu093eu0928);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 55:
      ACCEPT_TOKEN(anon_sym_mana);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 56:
      ACCEPT_TOKEN(anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 57:
      ACCEPT_TOKEN(anon_sym_parivartya);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 58:
      ACCEPT_TOKEN(anon_sym_u0928u093fu0924u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 59:
      ACCEPT_TOKEN(anon_sym_nityam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 60:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0915u093eu0930);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 61:
      ACCEPT_TOKEN(anon_sym_prakara);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 62:
      ACCEPT_TOKEN(anon_sym_u0930u0942u092au092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 63:
      ACCEPT_TOKEN(anon_sym_rupam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 64:
      ACCEPT_TOKEN(anon_sym_u091cu093eu0924u093f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 65:
      ACCEPT_TOKEN(anon_sym_jati);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 66:
      ACCEPT_TOKEN(anon_sym_u0927u0930u094du092e);
      if (lookahead == 0x903) ADVANCE(67);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 67:
      ACCEPT_TOKEN(anon_sym_u0927u0930u094du092eu0903);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 68:
      ACCEPT_TOKEN(anon_sym_dharma);
      if (lookahead == 'h') ADVANCE(69);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 69:
      ACCEPT_TOKEN(anon_sym_dharmah);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 70:
      ACCEPT_TOKEN(anon_sym_u0938u093eu0927u092fu0924u093f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 71:
      ACCEPT_TOKEN(anon_sym_sadhayati);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 72:
      ACCEPT_TOKEN(anon_sym_u0935u093fu0927u093fu0903);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 73:
      ACCEPT_TOKEN(anon_sym_vidhi);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 74:
      ACCEPT_TOKEN(anon_sym_u092fu0926u093f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 75:
      ACCEPT_TOKEN(anon_sym_yadi);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 76:
      ACCEPT_TOKEN(anon_sym_u0924u0930u094du0939u093f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 77:
      ACCEPT_TOKEN(anon_sym_tarhi);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 78:
      ACCEPT_TOKEN(anon_sym_u0905u0928u094du092fu0925u093e);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 79:
      ACCEPT_TOKEN(anon_sym_anyatha);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 80:
      ACCEPT_TOKEN(anon_sym_else);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 81:
      ACCEPT_TOKEN(anon_sym_u092fu093eu0935u0924u094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 82:
      ACCEPT_TOKEN(anon_sym_yavat);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 83:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0924u093f);
      if (lookahead == 0x917) ADVANCE(434);
      if (lookahead == 0x91c) ADVANCE(588);
      if (lookahead == 0x932) ADVANCE(566);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 84:
      ACCEPT_TOKEN(anon_sym_prati);
      if (lookahead == 'g') ADVANCE(208);
      if (lookahead == 'j') ADVANCE(337);
      if (lookahead == 'k') ADVANCE(378);
      if (lookahead == 'l') ADVANCE(295);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 85:
      ACCEPT_TOKEN(anon_sym_u0905u0928u0941);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 86:
      ACCEPT_TOKEN(anon_sym_anu);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 87:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0924u093fu0917u091au094du091b);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 88:
      ACCEPT_TOKEN(anon_sym_pratigaccha);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 89:
      ACCEPT_TOKEN(anon_sym_u0924u094du092fu091c);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 90:
      ACCEPT_TOKEN(anon_sym_tyaj);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 91:
      ACCEPT_TOKEN(anon_sym_u092au0941u0928u0903);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 92:
      ACCEPT_TOKEN(anon_sym_punah);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 93:
      ACCEPT_TOKEN(anon_sym_u092au0930u0940u0915u094du0937);
      if (lookahead == 0x93e) ADVANCE(489);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 94:
      ACCEPT_TOKEN(anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 95:
      ACCEPT_TOKEN(anon_sym_pariksha);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 96:
      ACCEPT_TOKEN(anon_sym_u0930u0915u094du0937u093e);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 97:
      ACCEPT_TOKEN(anon_sym_raksha);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 98:
      ACCEPT_TOKEN(anon_sym_guard);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 99:
      ACCEPT_TOKEN(anon_sym_u0938u094du0925u0917u093fu0924u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 100:
      ACCEPT_TOKEN(anon_sym_sthagitam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 101:
      ACCEPT_TOKEN(anon_sym_defer);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 102:
      ACCEPT_TOKEN(anon_sym_u0928u093fu0936u094du091au092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 103:
      ACCEPT_TOKEN(anon_sym_nishchayam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 104:
      ACCEPT_TOKEN(anon_sym_assert);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 105:
      ACCEPT_TOKEN(anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 106:
      ACCEPT_TOKEN(anon_sym_u0915u094du0937u0947u0924u094du0930);
      if (lookahead == 0x92e) ADVANCE(597);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 107:
      ACCEPT_TOKEN(anon_sym_kshetram);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 108:
      ACCEPT_TOKEN(anon_sym_kshetra);
      if (lookahead == 'm') ADVANCE(107);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 109:
      ACCEPT_TOKEN(anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 110:
      ACCEPT_TOKEN(anon_sym_asamakalika);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 111:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 112:
      ACCEPT_TOKEN(anon_sym_pratikshasva);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 113:
      ACCEPT_TOKEN(anon_sym_u0928u093eu0921u0940);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 114:
      ACCEPT_TOKEN(anon_sym_nadi);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 115:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0947u0937u092f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 116:
      ACCEPT_TOKEN(anon_sym_preshaya);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 117:
      ACCEPT_TOKEN(anon_sym_u0938u094du0935u0940u0915u0941u0930u0941);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 118:
      ACCEPT_TOKEN(anon_sym_svikuru);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 119:
      ACCEPT_TOKEN(anon_sym_u0938u092eu0930u094du092au0923);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 120:
      ACCEPT_TOKEN(anon_sym_samarpana);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 121:
      ACCEPT_TOKEN(anon_sym_u0906u092fu093eu0924);
      if (lookahead == 0x92e) ADVANCE(584);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 122:
      ACCEPT_TOKEN(anon_sym_u0906u092fu093eu0924u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 123:
      ACCEPT_TOKEN(anon_sym_aayaata);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 124:
      ACCEPT_TOKEN(anon_sym_import);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 125:
      ACCEPT_TOKEN(anon_sym_u092cu093eu0939u094du092fu092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 126:
      ACCEPT_TOKEN(anon_sym_bahyam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 127:
      ACCEPT_TOKEN(anon_sym_extern);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 128:
      ACCEPT_TOKEN(anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 129:
      ACCEPT_TOKEN(anon_sym_vaishvikam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 130:
      ACCEPT_TOKEN(anon_sym_global);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 131:
      ACCEPT_TOKEN(anon_sym_u0917u0941u092au094du0924);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 132:
      ACCEPT_TOKEN(anon_sym_gupta);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 133:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0915u091f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 134:
      ACCEPT_TOKEN(anon_sym_prakata);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 135:
      ACCEPT_TOKEN(anon_sym_pub);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 136:
      ACCEPT_TOKEN(anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 137:
      ACCEPT_TOKEN(anon_sym_namespace);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 138:
      ACCEPT_TOKEN(anon_sym_u092eu0941u0926u094du0930u092f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 139:
      ACCEPT_TOKEN(anon_sym_mudraya);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 140:
      ACCEPT_TOKEN(anon_sym_u092eu093eu0924u094du0930u093e);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 141:
      ACCEPT_TOKEN(anon_sym_matra);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 142:
      ACCEPT_TOKEN(anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 143:
      ACCEPT_TOKEN(anon_sym_visthapanam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 144:
      ACCEPT_TOKEN(anon_sym_u0907u0926u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 145:
      ACCEPT_TOKEN(anon_sym_idam);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 146:
      ACCEPT_TOKEN(anon_sym_u0930u093fu0915u094du0924u092eu094d);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 147:
      ACCEPT_TOKEN(anon_sym_null);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 148:
      ACCEPT_TOKEN(anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 149:
      ACCEPT_TOKEN(anon_sym_pratilipi);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 150:
      ACCEPT_TOKEN(anon_sym_copy);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 151:
      ACCEPT_TOKEN(anon_sym_as);
      if (lookahead == '!') ADVANCE(152);
      if (lookahead == 'a') ADVANCE(329);
      if (lookahead == 's') ADVANCE(258);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 152:
      ACCEPT_TOKEN(anon_sym_as_BANG);
      END_STATE();
    case 153:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '1') ADVANCE(162);
      if (lookahead == '3') ADVANCE(156);
      if (lookahead == '6') ADVANCE(160);
      if (lookahead == '8') ADVANCE(40);
      if (lookahead == 'd') ADVANCE(202);
      if (lookahead == 'm') ADVANCE(346);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 154:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '1') ADVANCE(163);
      if (lookahead == '3') ADVANCE(157);
      if (lookahead == '6') ADVANCE(161);
      if (lookahead == '8') ADVANCE(44);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 155:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '2') ADVANCE(48);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 156:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '2') ADVANCE(42);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 157:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '2') ADVANCE(46);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 158:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '3') ADVANCE(155);
      if (lookahead == '6') ADVANCE(159);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 159:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '4') ADVANCE(49);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 160:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '4') ADVANCE(43);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 161:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '4') ADVANCE(47);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 162:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '6') ADVANCE(41);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 163:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == '6') ADVANCE(45);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 164:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(401);
      if (lookahead == 'n') ADVANCE(395);
      if (lookahead == 's') ADVANCE(151);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 165:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(278);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 166:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(373);
      if (lookahead == 'e') ADVANCE(261);
      if (lookahead == 'h') ADVANCE(210);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 167:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(367);
      if (lookahead == 's') ADVANCE(266);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 168:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(333);
      if (lookahead == 'i') ADVANCE(394);
      if (lookahead == 'u') ADVANCE(251);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 169:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(248);
      if (lookahead == 'i') ADVANCE(371);
      if (lookahead == 'u') ADVANCE(314);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 170:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(308);
      if (lookahead == 'u') ADVANCE(347);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 171:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(252);
      if (lookahead == 'h') ADVANCE(357);
      if (lookahead == 't') ADVANCE(269);
      if (lookahead == 'v') ADVANCE(294);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 172:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(297);
      if (lookahead == 'i') ADVANCE(250);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 173:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(249);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 174:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(303);
      if (lookahead == 'e') ADVANCE(379);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 175:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(301);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 176:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(55);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 177:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(262);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 178:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(132);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 179:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(141);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 180:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(365);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 181:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(68);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 182:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(26);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 183:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(97);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 184:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(123);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 185:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(79);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 186:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(108);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 187:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(139);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 188:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(61);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 189:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(134);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 190:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(95);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 191:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(38);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 192:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(116);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 193:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(33);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 194:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(34);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 195:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(120);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 196:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(57);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 197:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(110);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 198:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(88);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 199:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(112);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 200:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(384);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 201:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(355);
      if (lookahead == 'r') ADVANCE(174);
      if (lookahead == 'u') ADVANCE(241);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 202:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(316);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 203:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(243);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 204:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(356);
      if (lookahead == 'y') ADVANCE(175);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 205:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(311);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 206:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(304);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 207:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(317);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 208:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(245);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 209:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(370);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 210:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(366);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 211:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(315);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 212:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(318);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 213:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(352);
      if (lookahead == 'p') ADVANCE(386);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 214:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(331);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 215:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(264);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 216:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(319);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 217:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(340);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 218:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(380);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 219:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(320);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 220:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(321);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 221:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(322);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 222:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(368);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 223:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(323);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 224:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(324);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 225:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(325);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 226:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(326);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 227:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(327);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 228:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(328);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 229:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(385);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 230:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(387);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 231:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(338);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 232:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(361);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 233:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(339);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 234:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(230);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 235:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(410);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 236:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(414);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 237:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(411);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 238:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(412);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 239:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(392);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 240:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'a') ADVANCE(351);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 241:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'b') ADVANCE(135);
      if (lookahead == 'n') ADVANCE(215);
      if (lookahead == 'r') ADVANCE(336);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 242:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'b') ADVANCE(205);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 243:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'c') ADVANCE(254);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 244:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'c') ADVANCE(277);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 245:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'c') ADVANCE(244);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 246:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'c') ADVANCE(283);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 247:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'd') ADVANCE(98);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 248:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'd') ADVANCE(285);
      if (lookahead == 'm') ADVANCE(255);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 249:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'd') ADVANCE(287);
      if (lookahead == 'v') ADVANCE(218);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 250:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'd') ADVANCE(268);
      if (lookahead == 's') ADVANCE(391);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 251:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'd') ADVANCE(363);
      if (lookahead == 'k') ADVANCE(280);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 252:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'd') ADVANCE(281);
      if (lookahead == 'm') ADVANCE(222);
      if (lookahead == 't') ADVANCE(405);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 253:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(80);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 254:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(137);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 255:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(374);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 256:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(335);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 257:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(390);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 258:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(359);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 259:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(353);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 260:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'e') ADVANCE(358);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 261:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'f') ADVANCE(259);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 262:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'g') ADVANCE(299);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 263:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(246);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 264:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(92);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 265:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(399);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 266:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(257);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 267:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(289);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 268:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(290);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 269:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(177);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 270:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(214);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 271:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(183);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 272:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(240);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 273:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(185);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 274:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(190);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 275:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(194);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 276:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(209);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 277:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(198);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 278:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(402);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 279:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(407);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 280:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(408);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 281:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(236);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 282:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(237);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 283:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'h') ADVANCE(238);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 284:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(65);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 285:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(114);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 286:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(309);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 287:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(75);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 288:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(84);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 289:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(77);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 290:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(73);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 291:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(37);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 292:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(149);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 293:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(71);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 294:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(302);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 295:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(348);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 296:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(334);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 297:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(372);
      if (lookahead == 'k') ADVANCE(406);
      if (lookahead == 'r') ADVANCE(296);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 298:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(306);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 299:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(388);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 300:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'i') ADVANCE(307);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 301:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'j') ADVANCE(90);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 302:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(397);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 303:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(180);
      if (lookahead == 't') ADVANCE(288);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 304:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(211);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 305:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(193);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 306:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(227);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 307:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(197);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 308:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(375);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 309:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'k') ADVANCE(376);
      if (lookahead == 'v') ADVANCE(232);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 310:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'l') ADVANCE(147);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 311:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'l') ADVANCE(130);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 312:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'l') ADVANCE(343);
      if (lookahead == 'u') ADVANCE(213);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 313:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'l') ADVANCE(369);
      if (lookahead == 'x') ADVANCE(389);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 314:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'l') ADVANCE(310);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 315:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'l') ADVANCE(300);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 316:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(145);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 317:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(63);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 318:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(126);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 319:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(51);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 320:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(59);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 321:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(25);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 322:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(36);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 323:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(53);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 324:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(35);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 325:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(100);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 326:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(103);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 327:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(129);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 328:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(143);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 329:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(206);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 330:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(181);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 331:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'm') ADVANCE(377);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 332:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(127);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 333:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(176);
      if (lookahead == 't') ADVANCE(362);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 334:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(383);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 335:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(291);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 336:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(217);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 337:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(191);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 338:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(195);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 339:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(228);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 340:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(305);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 341:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'n') ADVANCE(409);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 342:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'o') ADVANCE(345);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 343:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'o') ADVANCE(242);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 344:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'o') ADVANCE(360);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 345:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(400);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 346:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(344);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 347:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(207);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 348:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(292);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 349:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(203);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 350:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(231);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 351:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'p') ADVANCE(233);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 352:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(247);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 353:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(101);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 354:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(396);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 355:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(286);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 356:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(267);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 357:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(256);
      if (lookahead == 'u') ADVANCE(341);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 358:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(332);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 359:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(381);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 360:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(382);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 361:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(393);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 362:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(179);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 363:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(235);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 364:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(186);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 365:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(188);
      if (lookahead == 't') ADVANCE(189);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 366:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(330);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 367:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(403);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 368:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'r') ADVANCE(350);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 369:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(253);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 370:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(398);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 371:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(263);
      if (lookahead == 't') ADVANCE(404);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 372:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(265);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 373:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(270);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 374:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(349);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 375:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(271);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 376:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(274);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 377:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(275);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 378:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(276);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 379:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 's') ADVANCE(282);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 380:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(82);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 381:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(104);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 382:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(124);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 383:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(39);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 384:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(284);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 385:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(293);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 386:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(178);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 387:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(184);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 388:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(225);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 389:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(260);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 390:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 391:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(272);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 392:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(273);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 393:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(413);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 394:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 't') ADVANCE(279);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 395:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'u') ADVANCE(86);
      if (lookahead == 'y') ADVANCE(239);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 396:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'u') ADVANCE(118);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 397:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'u') ADVANCE(354);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 398:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'v') ADVANCE(199);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 399:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'v') ADVANCE(298);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 400:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(150);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 401:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(234);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 402:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(212);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 403:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(216);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 404:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(219);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 405:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(220);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 406:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(221);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 407:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(182);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 408:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(223);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 409:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(224);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 410:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(187);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 411:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(192);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 412:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(226);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 413:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(196);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 414:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 'y') ADVANCE(229);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 415:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x902) ADVANCE(529);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 416:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x903) ADVANCE(91);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 417:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x903) ADVANCE(72);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 418:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x903) ADVANCE(28);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 419:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x903) ADVANCE(27);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 420:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(439);
      if (lookahead == 0x924) ADVANCE(560);
      if (lookahead == 0x947) ADVANCE(534);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 421:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(109);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 422:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(575);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 423:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(602);
      if (lookahead == 0x93f) ADVANCE(426);
      if (lookahead == 0x942) ADVANCE(473);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 424:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(545);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 425:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(419);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 426:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(614);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 427:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(609);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 428:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(613);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 429:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(490);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 430:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x915) ADVANCE(626);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 431:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x916) ADVANCE(625);
      if (lookahead == 0x926) ADVANCE(612);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 432:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x917) ADVANCE(568);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 433:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x919) ADVANCE(615);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 434:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x91a) ADVANCE(595);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 435:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x91a) ADVANCE(508);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 436:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x91b) ADVANCE(87);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 437:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x91c) ADVANCE(89);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 438:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x91e) ADVANCE(551);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 439:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x91f) ADVANCE(133);
      if (lookahead == 0x93e) ADVANCE(512);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 440:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x921) ADVANCE(569);
      if (lookahead == 0x92e) ADVANCE(537);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 441:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x923) ADVANCE(119);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 442:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x923) ADVANCE(570);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 443:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x923) ADVANCE(548);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 444:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(121);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 445:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(131);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 446:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(558);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 447:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(607);
      if (lookahead == 0x92e) ADVANCE(520);
      if (lookahead == 0x93e) ADVANCE(464);
      if (lookahead == 0x94d) ADVANCE(456);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 448:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(561);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 449:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(608);
      if (lookahead == 0x928) ADVANCE(54);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 450:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(582);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 451:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(616);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 452:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(617);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 453:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(484);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 454:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(488);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 455:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x924) ADVANCE(623);
      if (lookahead == 0x936) ADVANCE(580);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 456:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x925) ADVANCE(432);
      if (lookahead == 0x935) ADVANCE(571);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 457:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x925) ADVANCE(547);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 458:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x925) ADVANCE(554);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 459:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x925) ADVANCE(618);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 460:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x925) ADVANCE(553);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 461:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x926) ADVANCE(557);
      if (lookahead == 0x93e) ADVANCE(525);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 462:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x926) ADVANCE(477);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 463:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x927) ADVANCE(564);
      if (lookahead == 0x938) ADVANCE(619);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 464:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x927) ADVANCE(500);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 465:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x928) ADVANCE(573);
      if (lookahead == 0x938) ADVANCE(476);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 466:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x928) ADVANCE(416);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 467:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x928) ADVANCE(491);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 468:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x928) ADVANCE(492);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 469:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x928) ADVANCE(627);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 470:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92a) ADVANCE(441);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 471:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92a) ADVANCE(610);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 472:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92a) ADVANCE(562);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 473:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92a) ADVANCE(478);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 474:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92a) ADVANCE(468);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 475:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(66);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 476:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(424);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 477:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(579);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 478:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(583);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 479:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(585);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 480:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(586);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 481:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(587);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 482:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(589);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 483:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(590);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 484:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(591);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 485:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(592);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 486:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(593);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 487:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(594);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 488:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(596);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 489:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(598);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 490:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(599);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 491:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(600);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 492:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92e) ADVANCE(601);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 493:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(437);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 494:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(115);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 495:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(138);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 496:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(56);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 497:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(457);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 498:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(550);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 499:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(552);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 500:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(448);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 501:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(479);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 502:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(480);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 503:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(481);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 504:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(482);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 505:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(483);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 506:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(485);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 507:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(486);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 508:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x92f) ADVANCE(487);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 509:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(603);
      if (lookahead == 0x94d) ADVANCE(493);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 510:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(563);
      if (lookahead == 0x941) ADVANCE(466);
      if (lookahead == 0x942) ADVANCE(519);
      if (lookahead == 0x94d) ADVANCE(511);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 511:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(420);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 512:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(60);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 513:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(106);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 514:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(604);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 515:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(577);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 516:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(574);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 517:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(495);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 518:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(549);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 519:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(581);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 520:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(605);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 521:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(621);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 522:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x930) ADVANCE(622);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 523:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x932) ADVANCE(567);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 524:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x935) ADVANCE(111);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 525:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x935) ADVANCE(450);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 526:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x935) ADVANCE(565);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 527:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x935) ADVANCE(521);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 528:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x936) ADVANCE(544);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 529:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x936) ADVANCE(418);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 530:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x936) ADVANCE(606);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 531:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x937) ADVANCE(578);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 532:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x937) ADVANCE(93);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 533:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x937) ADVANCE(546);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 534:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x937) ADVANCE(494);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 535:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x937) ADVANCE(536);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 536:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x938) ADVANCE(611);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 537:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x938) ADVANCE(620);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 538:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x939) ADVANCE(559);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 539:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x939) ADVANCE(624);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 540:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(446);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 541:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(440);
      if (lookahead == 0x93f) ADVANCE(455);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 542:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(539);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 543:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(449);
      if (lookahead == 0x93f) ADVANCE(459);
      if (lookahead == 0x941) ADVANCE(431);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 544:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(415);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 545:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(523);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 546:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(96);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 547:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(78);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 548:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(433);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 549:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(140);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 550:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(24);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 551:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(32);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 552:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(444);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 553:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(467);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 554:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(474);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 555:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(522);
      if (lookahead == 0x94d) ADVANCE(531);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 556:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93e) ADVANCE(430);
      if (lookahead == 0x93f) ADVANCE(463);
      if (lookahead == 0x948) ADVANCE(530);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 557:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(74);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 558:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(64);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 559:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(76);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 560:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(83);
      if (lookahead == 0x940) ADVANCE(428);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 561:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(70);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 562:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(148);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 563:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(527);
      if (lookahead == 0x940) ADVANCE(427);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 564:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(417);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 565:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(429);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 566:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(472);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 567:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(421);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 568:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x93f) ADVANCE(454);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 569:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x940) ADVANCE(113);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 570:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x940) ADVANCE(31);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 571:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x940) ADVANCE(422);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 572:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x941) ADVANCE(471);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 573:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x941) ADVANCE(85);
      if (lookahead == 0x94d) ADVANCE(497);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 574:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x941) ADVANCE(117);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 575:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x941) ADVANCE(516);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 576:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x942) ADVANCE(469);
      if (lookahead == 0x94d) ADVANCE(515);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 577:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x947) ADVANCE(442);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 578:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x947) ADVANCE(451);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 579:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(144);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 580:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(435);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 581:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(443);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 582:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(81);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 583:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(62);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 584:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(122);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 585:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(23);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 586:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(50);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 587:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(58);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 588:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(438);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 589:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(125);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 590:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(52);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 591:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(146);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 592:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(30);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 593:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(29);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 594:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(102);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 595:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(436);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 596:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(99);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 597:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(105);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 598:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(94);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 599:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(128);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 600:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(136);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 601:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(142);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 602:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(533);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 603:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(538);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 604:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(475);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 605:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(470);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 606:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(526);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 607:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(501);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 608:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(518);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 609:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(532);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 610:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(445);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 611:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(524);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 612:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(517);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 613:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(535);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 614:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(453);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 615:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(425);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 616:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(513);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 617:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(496);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 618:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(498);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 619:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(458);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 620:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(460);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 621:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(452);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 622:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(502);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 623:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(503);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 624:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(504);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 625:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(505);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 626:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(506);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 627:
      ACCEPT_TOKEN(sym_identifier);
      if (lookahead == 0x94d) ADVANCE(507);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 628:
      ACCEPT_TOKEN(sym_identifier);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(628);
      END_STATE();
    case 629:
      ACCEPT_TOKEN(sym_identifier);
      if ((0x300 <= lookahead && lookahead <= 0x36f) ||
          (0x900 <= lookahead && lookahead <= 0x963) ||
          (0x966 <= lookahead && lookahead <= 0x97f)) ADVANCE(629);
      END_STATE();
    case 630:
      ACCEPT_TOKEN(anon_sym_LBRACE);
      END_STATE();
    case 631:
      ACCEPT_TOKEN(anon_sym_RBRACE);
      END_STATE();
    case 632:
      ACCEPT_TOKEN(sym_operator);
      END_STATE();
    case 633:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '*') ADVANCE(4);
      if (lookahead == '/') ADVANCE(13);
      if (lookahead == '=') ADVANCE(632);
      END_STATE();
    case 634:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '.') ADVANCE(636);
      if (lookahead == '=') ADVANCE(632);
      END_STATE();
    case 635:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '<') ADVANCE(636);
      if (lookahead == '=') ADVANCE(632);
      END_STATE();
    case 636:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '=') ADVANCE(632);
      END_STATE();
    case 637:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '=') ADVANCE(632);
      if (lookahead == '>') ADVANCE(636);
      END_STATE();
    case 638:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '&' ||
          lookahead == '=') ADVANCE(632);
      END_STATE();
    case 639:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '+' ||
          lookahead == '=') ADVANCE(632);
      END_STATE();
    case 640:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '=' ||
          lookahead == '|') ADVANCE(632);
      END_STATE();
    case 641:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '=' ||
          lookahead == '>') ADVANCE(632);
      END_STATE();
    case 642:
      ACCEPT_TOKEN(sym_operator);
      if (lookahead == '-' ||
          lookahead == '=' ||
          lookahead == '>') ADVANCE(632);
      END_STATE();
    case 643:
      ACCEPT_TOKEN(sym_punctuation);
      END_STATE();
    case 644:
      ACCEPT_TOKEN(sym_punctuation);
      if (lookahead == ':') ADVANCE(632);
      END_STATE();
    default:
      return false;
  }
}

static const TSLexMode ts_lex_modes[STATE_COUNT] = {
  [0] = {.lex_state = 0},
  [1] = {.lex_state = 0},
  [2] = {.lex_state = 0},
  [3] = {.lex_state = 0},
  [4] = {.lex_state = 0},
  [5] = {.lex_state = 0},
  [6] = {.lex_state = 0},
  [7] = {.lex_state = 0},
  [8] = {.lex_state = 0},
  [9] = {.lex_state = 0},
  [10] = {.lex_state = 0},
  [11] = {.lex_state = 0},
  [12] = {.lex_state = 0},
  [13] = {.lex_state = 0},
  [14] = {.lex_state = 0},
  [15] = {.lex_state = 0},
  [16] = {.lex_state = 0},
  [17] = {.lex_state = 0},
  [18] = {.lex_state = 0},
  [19] = {.lex_state = 0},
  [20] = {.lex_state = 0},
  [21] = {.lex_state = 0},
  [22] = {.lex_state = 0},
  [23] = {.lex_state = 0},
  [24] = {(TSStateId)(-1)},
};

static const uint16_t ts_parse_table[LARGE_STATE_COUNT][SYMBOL_COUNT] = {
  [0] = {
    [sym_comment] = STATE(0),
    [ts_builtin_sym_end] = ACTIONS(1),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(1),
    [sym_char_literal] = ACTIONS(1),
    [sym_number] = ACTIONS(1),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(1),
    [anon_sym_satyam] = ACTIONS(1),
    [anon_sym_mithya] = ACTIONS(1),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(1),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(1),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(1),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(1),
    [anon_sym_purnanka] = ACTIONS(1),
    [anon_sym_dashamsha] = ACTIONS(1),
    [anon_sym_shunyam] = ACTIONS(1),
    [anon_sym_vakyam] = ACTIONS(1),
    [anon_sym_shreni] = ACTIONS(1),
    [anon_sym_pratijna] = ACTIONS(1),
    [anon_sym_varint] = ACTIONS(1),
    [anon_sym_i8] = ACTIONS(1),
    [anon_sym_i16] = ACTIONS(1),
    [anon_sym_i32] = ACTIONS(1),
    [anon_sym_i64] = ACTIONS(1),
    [anon_sym_u8] = ACTIONS(1),
    [anon_sym_u16] = ACTIONS(1),
    [anon_sym_u32] = ACTIONS(1),
    [anon_sym_u64] = ACTIONS(1),
    [anon_sym_f32] = ACTIONS(1),
    [anon_sym_f64] = ACTIONS(1),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_karyam] = ACTIONS(1),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_mukhyam] = ACTIONS(1),
    [anon_sym_u092eu093eu0928] = ACTIONS(1),
    [anon_sym_mana] = ACTIONS(1),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(1),
    [anon_sym_parivartya] = ACTIONS(1),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_nityam] = ACTIONS(1),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(1),
    [anon_sym_prakara] = ACTIONS(1),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(1),
    [anon_sym_rupam] = ACTIONS(1),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(1),
    [anon_sym_jati] = ACTIONS(1),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(1),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(1),
    [anon_sym_dharma] = ACTIONS(1),
    [anon_sym_dharmah] = ACTIONS(1),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(1),
    [anon_sym_sadhayati] = ACTIONS(1),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(1),
    [anon_sym_vidhi] = ACTIONS(1),
    [anon_sym_u092fu0926u093f] = ACTIONS(1),
    [anon_sym_yadi] = ACTIONS(1),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(1),
    [anon_sym_tarhi] = ACTIONS(1),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(1),
    [anon_sym_anyatha] = ACTIONS(1),
    [anon_sym_else] = ACTIONS(1),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(1),
    [anon_sym_yavat] = ACTIONS(1),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(1),
    [anon_sym_prati] = ACTIONS(1),
    [anon_sym_u0905u0928u0941] = ACTIONS(1),
    [anon_sym_anu] = ACTIONS(1),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(1),
    [anon_sym_pratigaccha] = ACTIONS(1),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(1),
    [anon_sym_tyaj] = ACTIONS(1),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(1),
    [anon_sym_punah] = ACTIONS(1),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(1),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(1),
    [anon_sym_pariksha] = ACTIONS(1),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(1),
    [anon_sym_raksha] = ACTIONS(1),
    [anon_sym_guard] = ACTIONS(1),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(1),
    [anon_sym_sthagitam] = ACTIONS(1),
    [anon_sym_defer] = ACTIONS(1),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(1),
    [anon_sym_nishchayam] = ACTIONS(1),
    [anon_sym_assert] = ACTIONS(1),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(1),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(1),
    [anon_sym_kshetram] = ACTIONS(1),
    [anon_sym_kshetra] = ACTIONS(1),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(1),
    [anon_sym_asamakalika] = ACTIONS(1),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(1),
    [anon_sym_pratikshasva] = ACTIONS(1),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(1),
    [anon_sym_nadi] = ACTIONS(1),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(1),
    [anon_sym_preshaya] = ACTIONS(1),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(1),
    [anon_sym_svikuru] = ACTIONS(1),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(1),
    [anon_sym_samarpana] = ACTIONS(1),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(1),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(1),
    [anon_sym_aayaata] = ACTIONS(1),
    [anon_sym_import] = ACTIONS(1),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(1),
    [anon_sym_bahyam] = ACTIONS(1),
    [anon_sym_extern] = ACTIONS(1),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(1),
    [anon_sym_vaishvikam] = ACTIONS(1),
    [anon_sym_global] = ACTIONS(1),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(1),
    [anon_sym_gupta] = ACTIONS(1),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(1),
    [anon_sym_prakata] = ACTIONS(1),
    [anon_sym_pub] = ACTIONS(1),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(1),
    [anon_sym_namespace] = ACTIONS(1),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(1),
    [anon_sym_mudraya] = ACTIONS(1),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(1),
    [anon_sym_matra] = ACTIONS(1),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(1),
    [anon_sym_visthapanam] = ACTIONS(1),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(1),
    [anon_sym_idam] = ACTIONS(1),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(1),
    [anon_sym_null] = ACTIONS(1),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(1),
    [anon_sym_pratilipi] = ACTIONS(1),
    [anon_sym_copy] = ACTIONS(1),
    [anon_sym_as] = ACTIONS(1),
    [anon_sym_as_BANG] = ACTIONS(1),
    [sym_identifier] = ACTIONS(1),
    [anon_sym_LBRACE] = ACTIONS(1),
    [anon_sym_RBRACE] = ACTIONS(1),
    [sym_operator] = ACTIONS(1),
    [sym_punctuation] = ACTIONS(1),
  },
  [1] = {
    [sym_source_file] = STATE(23),
    [sym_comment] = STATE(1),
    [sym_boolean] = STATE(11),
    [sym_type_name] = STATE(11),
    [sym_keyword] = STATE(11),
    [sym_block] = STATE(13),
    [sym__token] = STATE(13),
    [aux_sym_source_file_repeat1] = STATE(3),
    [ts_builtin_sym_end] = ACTIONS(7),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(5),
    [sym_char_literal] = ACTIONS(5),
    [sym_number] = ACTIONS(9),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(11),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(11),
    [anon_sym_satyam] = ACTIONS(11),
    [anon_sym_mithya] = ACTIONS(11),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(13),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(13),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(13),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(13),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(13),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(13),
    [anon_sym_purnanka] = ACTIONS(13),
    [anon_sym_dashamsha] = ACTIONS(13),
    [anon_sym_shunyam] = ACTIONS(13),
    [anon_sym_vakyam] = ACTIONS(13),
    [anon_sym_shreni] = ACTIONS(13),
    [anon_sym_pratijna] = ACTIONS(13),
    [anon_sym_varint] = ACTIONS(13),
    [anon_sym_i8] = ACTIONS(13),
    [anon_sym_i16] = ACTIONS(13),
    [anon_sym_i32] = ACTIONS(13),
    [anon_sym_i64] = ACTIONS(13),
    [anon_sym_u8] = ACTIONS(13),
    [anon_sym_u16] = ACTIONS(13),
    [anon_sym_u32] = ACTIONS(13),
    [anon_sym_u64] = ACTIONS(13),
    [anon_sym_f32] = ACTIONS(13),
    [anon_sym_f64] = ACTIONS(13),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_karyam] = ACTIONS(15),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_mukhyam] = ACTIONS(15),
    [anon_sym_u092eu093eu0928] = ACTIONS(15),
    [anon_sym_mana] = ACTIONS(15),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(15),
    [anon_sym_parivartya] = ACTIONS(15),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_nityam] = ACTIONS(15),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(15),
    [anon_sym_prakara] = ACTIONS(15),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(15),
    [anon_sym_rupam] = ACTIONS(15),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(15),
    [anon_sym_jati] = ACTIONS(15),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(15),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(15),
    [anon_sym_dharma] = ACTIONS(15),
    [anon_sym_dharmah] = ACTIONS(15),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(15),
    [anon_sym_sadhayati] = ACTIONS(15),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(15),
    [anon_sym_vidhi] = ACTIONS(15),
    [anon_sym_u092fu0926u093f] = ACTIONS(15),
    [anon_sym_yadi] = ACTIONS(15),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(15),
    [anon_sym_tarhi] = ACTIONS(15),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(15),
    [anon_sym_anyatha] = ACTIONS(15),
    [anon_sym_else] = ACTIONS(15),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(15),
    [anon_sym_yavat] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(15),
    [anon_sym_prati] = ACTIONS(15),
    [anon_sym_u0905u0928u0941] = ACTIONS(15),
    [anon_sym_anu] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(15),
    [anon_sym_pratigaccha] = ACTIONS(15),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(15),
    [anon_sym_tyaj] = ACTIONS(15),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(15),
    [anon_sym_punah] = ACTIONS(15),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(15),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(15),
    [anon_sym_pariksha] = ACTIONS(15),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(15),
    [anon_sym_raksha] = ACTIONS(15),
    [anon_sym_guard] = ACTIONS(15),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(15),
    [anon_sym_sthagitam] = ACTIONS(15),
    [anon_sym_defer] = ACTIONS(15),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(15),
    [anon_sym_nishchayam] = ACTIONS(15),
    [anon_sym_assert] = ACTIONS(15),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(15),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(15),
    [anon_sym_kshetram] = ACTIONS(15),
    [anon_sym_kshetra] = ACTIONS(15),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(15),
    [anon_sym_asamakalika] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(15),
    [anon_sym_pratikshasva] = ACTIONS(15),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(15),
    [anon_sym_nadi] = ACTIONS(15),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(15),
    [anon_sym_preshaya] = ACTIONS(15),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(15),
    [anon_sym_svikuru] = ACTIONS(15),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(15),
    [anon_sym_samarpana] = ACTIONS(15),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(15),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(15),
    [anon_sym_aayaata] = ACTIONS(15),
    [anon_sym_import] = ACTIONS(15),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_bahyam] = ACTIONS(15),
    [anon_sym_extern] = ACTIONS(15),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(15),
    [anon_sym_vaishvikam] = ACTIONS(15),
    [anon_sym_global] = ACTIONS(15),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(15),
    [anon_sym_gupta] = ACTIONS(15),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(15),
    [anon_sym_prakata] = ACTIONS(15),
    [anon_sym_pub] = ACTIONS(15),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(15),
    [anon_sym_namespace] = ACTIONS(15),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(15),
    [anon_sym_mudraya] = ACTIONS(15),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(15),
    [anon_sym_matra] = ACTIONS(15),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(15),
    [anon_sym_visthapanam] = ACTIONS(15),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(15),
    [anon_sym_idam] = ACTIONS(15),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(15),
    [anon_sym_null] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(15),
    [anon_sym_pratilipi] = ACTIONS(15),
    [anon_sym_copy] = ACTIONS(15),
    [anon_sym_as] = ACTIONS(15),
    [anon_sym_as_BANG] = ACTIONS(17),
    [sym_identifier] = ACTIONS(9),
    [anon_sym_LBRACE] = ACTIONS(19),
    [sym_operator] = ACTIONS(9),
    [sym_punctuation] = ACTIONS(9),
  },
  [2] = {
    [sym_comment] = STATE(2),
    [sym_boolean] = STATE(18),
    [sym_type_name] = STATE(18),
    [sym_keyword] = STATE(18),
    [sym_block] = STATE(17),
    [sym__token] = STATE(17),
    [aux_sym_source_file_repeat1] = STATE(4),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(21),
    [sym_char_literal] = ACTIONS(21),
    [sym_number] = ACTIONS(23),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(25),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(25),
    [anon_sym_satyam] = ACTIONS(25),
    [anon_sym_mithya] = ACTIONS(25),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(27),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(27),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(27),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(27),
    [anon_sym_purnanka] = ACTIONS(27),
    [anon_sym_dashamsha] = ACTIONS(27),
    [anon_sym_shunyam] = ACTIONS(27),
    [anon_sym_vakyam] = ACTIONS(27),
    [anon_sym_shreni] = ACTIONS(27),
    [anon_sym_pratijna] = ACTIONS(27),
    [anon_sym_varint] = ACTIONS(27),
    [anon_sym_i8] = ACTIONS(27),
    [anon_sym_i16] = ACTIONS(27),
    [anon_sym_i32] = ACTIONS(27),
    [anon_sym_i64] = ACTIONS(27),
    [anon_sym_u8] = ACTIONS(27),
    [anon_sym_u16] = ACTIONS(27),
    [anon_sym_u32] = ACTIONS(27),
    [anon_sym_u64] = ACTIONS(27),
    [anon_sym_f32] = ACTIONS(27),
    [anon_sym_f64] = ACTIONS(27),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_karyam] = ACTIONS(29),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_mukhyam] = ACTIONS(29),
    [anon_sym_u092eu093eu0928] = ACTIONS(29),
    [anon_sym_mana] = ACTIONS(29),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(29),
    [anon_sym_parivartya] = ACTIONS(29),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_nityam] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(29),
    [anon_sym_prakara] = ACTIONS(29),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(29),
    [anon_sym_rupam] = ACTIONS(29),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(29),
    [anon_sym_jati] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(29),
    [anon_sym_dharma] = ACTIONS(29),
    [anon_sym_dharmah] = ACTIONS(29),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(29),
    [anon_sym_sadhayati] = ACTIONS(29),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(29),
    [anon_sym_vidhi] = ACTIONS(29),
    [anon_sym_u092fu0926u093f] = ACTIONS(29),
    [anon_sym_yadi] = ACTIONS(29),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(29),
    [anon_sym_tarhi] = ACTIONS(29),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(29),
    [anon_sym_anyatha] = ACTIONS(29),
    [anon_sym_else] = ACTIONS(29),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(29),
    [anon_sym_yavat] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(29),
    [anon_sym_prati] = ACTIONS(29),
    [anon_sym_u0905u0928u0941] = ACTIONS(29),
    [anon_sym_anu] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(29),
    [anon_sym_pratigaccha] = ACTIONS(29),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(29),
    [anon_sym_tyaj] = ACTIONS(29),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(29),
    [anon_sym_punah] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(29),
    [anon_sym_pariksha] = ACTIONS(29),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(29),
    [anon_sym_raksha] = ACTIONS(29),
    [anon_sym_guard] = ACTIONS(29),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(29),
    [anon_sym_sthagitam] = ACTIONS(29),
    [anon_sym_defer] = ACTIONS(29),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(29),
    [anon_sym_nishchayam] = ACTIONS(29),
    [anon_sym_assert] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(29),
    [anon_sym_kshetram] = ACTIONS(29),
    [anon_sym_kshetra] = ACTIONS(29),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(29),
    [anon_sym_asamakalika] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(29),
    [anon_sym_pratikshasva] = ACTIONS(29),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(29),
    [anon_sym_nadi] = ACTIONS(29),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(29),
    [anon_sym_preshaya] = ACTIONS(29),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(29),
    [anon_sym_svikuru] = ACTIONS(29),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(29),
    [anon_sym_samarpana] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(29),
    [anon_sym_aayaata] = ACTIONS(29),
    [anon_sym_import] = ACTIONS(29),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_bahyam] = ACTIONS(29),
    [anon_sym_extern] = ACTIONS(29),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(29),
    [anon_sym_vaishvikam] = ACTIONS(29),
    [anon_sym_global] = ACTIONS(29),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(29),
    [anon_sym_gupta] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(29),
    [anon_sym_prakata] = ACTIONS(29),
    [anon_sym_pub] = ACTIONS(29),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(29),
    [anon_sym_namespace] = ACTIONS(29),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(29),
    [anon_sym_mudraya] = ACTIONS(29),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(29),
    [anon_sym_matra] = ACTIONS(29),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(29),
    [anon_sym_visthapanam] = ACTIONS(29),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(29),
    [anon_sym_idam] = ACTIONS(29),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(29),
    [anon_sym_null] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(29),
    [anon_sym_pratilipi] = ACTIONS(29),
    [anon_sym_copy] = ACTIONS(29),
    [anon_sym_as] = ACTIONS(29),
    [anon_sym_as_BANG] = ACTIONS(31),
    [sym_identifier] = ACTIONS(23),
    [anon_sym_LBRACE] = ACTIONS(33),
    [anon_sym_RBRACE] = ACTIONS(35),
    [sym_operator] = ACTIONS(23),
    [sym_punctuation] = ACTIONS(23),
  },
  [3] = {
    [sym_comment] = STATE(3),
    [sym_boolean] = STATE(11),
    [sym_type_name] = STATE(11),
    [sym_keyword] = STATE(11),
    [sym_block] = STATE(13),
    [sym__token] = STATE(13),
    [aux_sym_source_file_repeat1] = STATE(5),
    [ts_builtin_sym_end] = ACTIONS(37),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(5),
    [sym_char_literal] = ACTIONS(5),
    [sym_number] = ACTIONS(9),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(11),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(11),
    [anon_sym_satyam] = ACTIONS(11),
    [anon_sym_mithya] = ACTIONS(11),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(13),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(13),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(13),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(13),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(13),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(13),
    [anon_sym_purnanka] = ACTIONS(13),
    [anon_sym_dashamsha] = ACTIONS(13),
    [anon_sym_shunyam] = ACTIONS(13),
    [anon_sym_vakyam] = ACTIONS(13),
    [anon_sym_shreni] = ACTIONS(13),
    [anon_sym_pratijna] = ACTIONS(13),
    [anon_sym_varint] = ACTIONS(13),
    [anon_sym_i8] = ACTIONS(13),
    [anon_sym_i16] = ACTIONS(13),
    [anon_sym_i32] = ACTIONS(13),
    [anon_sym_i64] = ACTIONS(13),
    [anon_sym_u8] = ACTIONS(13),
    [anon_sym_u16] = ACTIONS(13),
    [anon_sym_u32] = ACTIONS(13),
    [anon_sym_u64] = ACTIONS(13),
    [anon_sym_f32] = ACTIONS(13),
    [anon_sym_f64] = ACTIONS(13),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_karyam] = ACTIONS(15),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_mukhyam] = ACTIONS(15),
    [anon_sym_u092eu093eu0928] = ACTIONS(15),
    [anon_sym_mana] = ACTIONS(15),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(15),
    [anon_sym_parivartya] = ACTIONS(15),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_nityam] = ACTIONS(15),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(15),
    [anon_sym_prakara] = ACTIONS(15),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(15),
    [anon_sym_rupam] = ACTIONS(15),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(15),
    [anon_sym_jati] = ACTIONS(15),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(15),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(15),
    [anon_sym_dharma] = ACTIONS(15),
    [anon_sym_dharmah] = ACTIONS(15),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(15),
    [anon_sym_sadhayati] = ACTIONS(15),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(15),
    [anon_sym_vidhi] = ACTIONS(15),
    [anon_sym_u092fu0926u093f] = ACTIONS(15),
    [anon_sym_yadi] = ACTIONS(15),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(15),
    [anon_sym_tarhi] = ACTIONS(15),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(15),
    [anon_sym_anyatha] = ACTIONS(15),
    [anon_sym_else] = ACTIONS(15),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(15),
    [anon_sym_yavat] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(15),
    [anon_sym_prati] = ACTIONS(15),
    [anon_sym_u0905u0928u0941] = ACTIONS(15),
    [anon_sym_anu] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(15),
    [anon_sym_pratigaccha] = ACTIONS(15),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(15),
    [anon_sym_tyaj] = ACTIONS(15),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(15),
    [anon_sym_punah] = ACTIONS(15),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(15),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(15),
    [anon_sym_pariksha] = ACTIONS(15),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(15),
    [anon_sym_raksha] = ACTIONS(15),
    [anon_sym_guard] = ACTIONS(15),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(15),
    [anon_sym_sthagitam] = ACTIONS(15),
    [anon_sym_defer] = ACTIONS(15),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(15),
    [anon_sym_nishchayam] = ACTIONS(15),
    [anon_sym_assert] = ACTIONS(15),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(15),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(15),
    [anon_sym_kshetram] = ACTIONS(15),
    [anon_sym_kshetra] = ACTIONS(15),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(15),
    [anon_sym_asamakalika] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(15),
    [anon_sym_pratikshasva] = ACTIONS(15),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(15),
    [anon_sym_nadi] = ACTIONS(15),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(15),
    [anon_sym_preshaya] = ACTIONS(15),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(15),
    [anon_sym_svikuru] = ACTIONS(15),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(15),
    [anon_sym_samarpana] = ACTIONS(15),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(15),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(15),
    [anon_sym_aayaata] = ACTIONS(15),
    [anon_sym_import] = ACTIONS(15),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(15),
    [anon_sym_bahyam] = ACTIONS(15),
    [anon_sym_extern] = ACTIONS(15),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(15),
    [anon_sym_vaishvikam] = ACTIONS(15),
    [anon_sym_global] = ACTIONS(15),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(15),
    [anon_sym_gupta] = ACTIONS(15),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(15),
    [anon_sym_prakata] = ACTIONS(15),
    [anon_sym_pub] = ACTIONS(15),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(15),
    [anon_sym_namespace] = ACTIONS(15),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(15),
    [anon_sym_mudraya] = ACTIONS(15),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(15),
    [anon_sym_matra] = ACTIONS(15),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(15),
    [anon_sym_visthapanam] = ACTIONS(15),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(15),
    [anon_sym_idam] = ACTIONS(15),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(15),
    [anon_sym_null] = ACTIONS(15),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(15),
    [anon_sym_pratilipi] = ACTIONS(15),
    [anon_sym_copy] = ACTIONS(15),
    [anon_sym_as] = ACTIONS(15),
    [anon_sym_as_BANG] = ACTIONS(17),
    [sym_identifier] = ACTIONS(9),
    [anon_sym_LBRACE] = ACTIONS(19),
    [sym_operator] = ACTIONS(9),
    [sym_punctuation] = ACTIONS(9),
  },
  [4] = {
    [sym_comment] = STATE(4),
    [sym_boolean] = STATE(18),
    [sym_type_name] = STATE(18),
    [sym_keyword] = STATE(18),
    [sym_block] = STATE(17),
    [sym__token] = STATE(17),
    [aux_sym_source_file_repeat1] = STATE(6),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(21),
    [sym_char_literal] = ACTIONS(21),
    [sym_number] = ACTIONS(23),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(25),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(25),
    [anon_sym_satyam] = ACTIONS(25),
    [anon_sym_mithya] = ACTIONS(25),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(27),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(27),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(27),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(27),
    [anon_sym_purnanka] = ACTIONS(27),
    [anon_sym_dashamsha] = ACTIONS(27),
    [anon_sym_shunyam] = ACTIONS(27),
    [anon_sym_vakyam] = ACTIONS(27),
    [anon_sym_shreni] = ACTIONS(27),
    [anon_sym_pratijna] = ACTIONS(27),
    [anon_sym_varint] = ACTIONS(27),
    [anon_sym_i8] = ACTIONS(27),
    [anon_sym_i16] = ACTIONS(27),
    [anon_sym_i32] = ACTIONS(27),
    [anon_sym_i64] = ACTIONS(27),
    [anon_sym_u8] = ACTIONS(27),
    [anon_sym_u16] = ACTIONS(27),
    [anon_sym_u32] = ACTIONS(27),
    [anon_sym_u64] = ACTIONS(27),
    [anon_sym_f32] = ACTIONS(27),
    [anon_sym_f64] = ACTIONS(27),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_karyam] = ACTIONS(29),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_mukhyam] = ACTIONS(29),
    [anon_sym_u092eu093eu0928] = ACTIONS(29),
    [anon_sym_mana] = ACTIONS(29),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(29),
    [anon_sym_parivartya] = ACTIONS(29),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_nityam] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(29),
    [anon_sym_prakara] = ACTIONS(29),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(29),
    [anon_sym_rupam] = ACTIONS(29),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(29),
    [anon_sym_jati] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(29),
    [anon_sym_dharma] = ACTIONS(29),
    [anon_sym_dharmah] = ACTIONS(29),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(29),
    [anon_sym_sadhayati] = ACTIONS(29),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(29),
    [anon_sym_vidhi] = ACTIONS(29),
    [anon_sym_u092fu0926u093f] = ACTIONS(29),
    [anon_sym_yadi] = ACTIONS(29),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(29),
    [anon_sym_tarhi] = ACTIONS(29),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(29),
    [anon_sym_anyatha] = ACTIONS(29),
    [anon_sym_else] = ACTIONS(29),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(29),
    [anon_sym_yavat] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(29),
    [anon_sym_prati] = ACTIONS(29),
    [anon_sym_u0905u0928u0941] = ACTIONS(29),
    [anon_sym_anu] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(29),
    [anon_sym_pratigaccha] = ACTIONS(29),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(29),
    [anon_sym_tyaj] = ACTIONS(29),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(29),
    [anon_sym_punah] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(29),
    [anon_sym_pariksha] = ACTIONS(29),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(29),
    [anon_sym_raksha] = ACTIONS(29),
    [anon_sym_guard] = ACTIONS(29),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(29),
    [anon_sym_sthagitam] = ACTIONS(29),
    [anon_sym_defer] = ACTIONS(29),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(29),
    [anon_sym_nishchayam] = ACTIONS(29),
    [anon_sym_assert] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(29),
    [anon_sym_kshetram] = ACTIONS(29),
    [anon_sym_kshetra] = ACTIONS(29),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(29),
    [anon_sym_asamakalika] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(29),
    [anon_sym_pratikshasva] = ACTIONS(29),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(29),
    [anon_sym_nadi] = ACTIONS(29),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(29),
    [anon_sym_preshaya] = ACTIONS(29),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(29),
    [anon_sym_svikuru] = ACTIONS(29),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(29),
    [anon_sym_samarpana] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(29),
    [anon_sym_aayaata] = ACTIONS(29),
    [anon_sym_import] = ACTIONS(29),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_bahyam] = ACTIONS(29),
    [anon_sym_extern] = ACTIONS(29),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(29),
    [anon_sym_vaishvikam] = ACTIONS(29),
    [anon_sym_global] = ACTIONS(29),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(29),
    [anon_sym_gupta] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(29),
    [anon_sym_prakata] = ACTIONS(29),
    [anon_sym_pub] = ACTIONS(29),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(29),
    [anon_sym_namespace] = ACTIONS(29),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(29),
    [anon_sym_mudraya] = ACTIONS(29),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(29),
    [anon_sym_matra] = ACTIONS(29),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(29),
    [anon_sym_visthapanam] = ACTIONS(29),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(29),
    [anon_sym_idam] = ACTIONS(29),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(29),
    [anon_sym_null] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(29),
    [anon_sym_pratilipi] = ACTIONS(29),
    [anon_sym_copy] = ACTIONS(29),
    [anon_sym_as] = ACTIONS(29),
    [anon_sym_as_BANG] = ACTIONS(31),
    [sym_identifier] = ACTIONS(23),
    [anon_sym_LBRACE] = ACTIONS(33),
    [anon_sym_RBRACE] = ACTIONS(39),
    [sym_operator] = ACTIONS(23),
    [sym_punctuation] = ACTIONS(23),
  },
  [5] = {
    [sym_comment] = STATE(5),
    [sym_boolean] = STATE(11),
    [sym_type_name] = STATE(11),
    [sym_keyword] = STATE(11),
    [sym_block] = STATE(13),
    [sym__token] = STATE(13),
    [aux_sym_source_file_repeat1] = STATE(5),
    [ts_builtin_sym_end] = ACTIONS(41),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(43),
    [sym_char_literal] = ACTIONS(43),
    [sym_number] = ACTIONS(46),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(49),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(49),
    [anon_sym_satyam] = ACTIONS(49),
    [anon_sym_mithya] = ACTIONS(49),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(52),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(52),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(52),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(52),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(52),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(52),
    [anon_sym_purnanka] = ACTIONS(52),
    [anon_sym_dashamsha] = ACTIONS(52),
    [anon_sym_shunyam] = ACTIONS(52),
    [anon_sym_vakyam] = ACTIONS(52),
    [anon_sym_shreni] = ACTIONS(52),
    [anon_sym_pratijna] = ACTIONS(52),
    [anon_sym_varint] = ACTIONS(52),
    [anon_sym_i8] = ACTIONS(52),
    [anon_sym_i16] = ACTIONS(52),
    [anon_sym_i32] = ACTIONS(52),
    [anon_sym_i64] = ACTIONS(52),
    [anon_sym_u8] = ACTIONS(52),
    [anon_sym_u16] = ACTIONS(52),
    [anon_sym_u32] = ACTIONS(52),
    [anon_sym_u64] = ACTIONS(52),
    [anon_sym_f32] = ACTIONS(52),
    [anon_sym_f64] = ACTIONS(52),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(55),
    [anon_sym_karyam] = ACTIONS(55),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(55),
    [anon_sym_mukhyam] = ACTIONS(55),
    [anon_sym_u092eu093eu0928] = ACTIONS(55),
    [anon_sym_mana] = ACTIONS(55),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(55),
    [anon_sym_parivartya] = ACTIONS(55),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(55),
    [anon_sym_nityam] = ACTIONS(55),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(55),
    [anon_sym_prakara] = ACTIONS(55),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(55),
    [anon_sym_rupam] = ACTIONS(55),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(55),
    [anon_sym_jati] = ACTIONS(55),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(55),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(55),
    [anon_sym_dharma] = ACTIONS(55),
    [anon_sym_dharmah] = ACTIONS(55),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(55),
    [anon_sym_sadhayati] = ACTIONS(55),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(55),
    [anon_sym_vidhi] = ACTIONS(55),
    [anon_sym_u092fu0926u093f] = ACTIONS(55),
    [anon_sym_yadi] = ACTIONS(55),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(55),
    [anon_sym_tarhi] = ACTIONS(55),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(55),
    [anon_sym_anyatha] = ACTIONS(55),
    [anon_sym_else] = ACTIONS(55),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(55),
    [anon_sym_yavat] = ACTIONS(55),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(55),
    [anon_sym_prati] = ACTIONS(55),
    [anon_sym_u0905u0928u0941] = ACTIONS(55),
    [anon_sym_anu] = ACTIONS(55),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(55),
    [anon_sym_pratigaccha] = ACTIONS(55),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(55),
    [anon_sym_tyaj] = ACTIONS(55),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(55),
    [anon_sym_punah] = ACTIONS(55),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(55),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(55),
    [anon_sym_pariksha] = ACTIONS(55),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(55),
    [anon_sym_raksha] = ACTIONS(55),
    [anon_sym_guard] = ACTIONS(55),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(55),
    [anon_sym_sthagitam] = ACTIONS(55),
    [anon_sym_defer] = ACTIONS(55),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(55),
    [anon_sym_nishchayam] = ACTIONS(55),
    [anon_sym_assert] = ACTIONS(55),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(55),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(55),
    [anon_sym_kshetram] = ACTIONS(55),
    [anon_sym_kshetra] = ACTIONS(55),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(55),
    [anon_sym_asamakalika] = ACTIONS(55),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(55),
    [anon_sym_pratikshasva] = ACTIONS(55),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(55),
    [anon_sym_nadi] = ACTIONS(55),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(55),
    [anon_sym_preshaya] = ACTIONS(55),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(55),
    [anon_sym_svikuru] = ACTIONS(55),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(55),
    [anon_sym_samarpana] = ACTIONS(55),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(55),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(55),
    [anon_sym_aayaata] = ACTIONS(55),
    [anon_sym_import] = ACTIONS(55),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(55),
    [anon_sym_bahyam] = ACTIONS(55),
    [anon_sym_extern] = ACTIONS(55),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(55),
    [anon_sym_vaishvikam] = ACTIONS(55),
    [anon_sym_global] = ACTIONS(55),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(55),
    [anon_sym_gupta] = ACTIONS(55),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(55),
    [anon_sym_prakata] = ACTIONS(55),
    [anon_sym_pub] = ACTIONS(55),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(55),
    [anon_sym_namespace] = ACTIONS(55),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(55),
    [anon_sym_mudraya] = ACTIONS(55),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(55),
    [anon_sym_matra] = ACTIONS(55),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(55),
    [anon_sym_visthapanam] = ACTIONS(55),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(55),
    [anon_sym_idam] = ACTIONS(55),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(55),
    [anon_sym_null] = ACTIONS(55),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(55),
    [anon_sym_pratilipi] = ACTIONS(55),
    [anon_sym_copy] = ACTIONS(55),
    [anon_sym_as] = ACTIONS(55),
    [anon_sym_as_BANG] = ACTIONS(58),
    [sym_identifier] = ACTIONS(46),
    [anon_sym_LBRACE] = ACTIONS(61),
    [sym_operator] = ACTIONS(46),
    [sym_punctuation] = ACTIONS(46),
  },
  [6] = {
    [sym_comment] = STATE(6),
    [sym_boolean] = STATE(18),
    [sym_type_name] = STATE(18),
    [sym_keyword] = STATE(18),
    [sym_block] = STATE(17),
    [sym__token] = STATE(17),
    [aux_sym_source_file_repeat1] = STATE(6),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(64),
    [sym_char_literal] = ACTIONS(64),
    [sym_number] = ACTIONS(67),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(70),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(70),
    [anon_sym_satyam] = ACTIONS(70),
    [anon_sym_mithya] = ACTIONS(70),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(73),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(73),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(73),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(73),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(73),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(73),
    [anon_sym_purnanka] = ACTIONS(73),
    [anon_sym_dashamsha] = ACTIONS(73),
    [anon_sym_shunyam] = ACTIONS(73),
    [anon_sym_vakyam] = ACTIONS(73),
    [anon_sym_shreni] = ACTIONS(73),
    [anon_sym_pratijna] = ACTIONS(73),
    [anon_sym_varint] = ACTIONS(73),
    [anon_sym_i8] = ACTIONS(73),
    [anon_sym_i16] = ACTIONS(73),
    [anon_sym_i32] = ACTIONS(73),
    [anon_sym_i64] = ACTIONS(73),
    [anon_sym_u8] = ACTIONS(73),
    [anon_sym_u16] = ACTIONS(73),
    [anon_sym_u32] = ACTIONS(73),
    [anon_sym_u64] = ACTIONS(73),
    [anon_sym_f32] = ACTIONS(73),
    [anon_sym_f64] = ACTIONS(73),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(76),
    [anon_sym_karyam] = ACTIONS(76),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(76),
    [anon_sym_mukhyam] = ACTIONS(76),
    [anon_sym_u092eu093eu0928] = ACTIONS(76),
    [anon_sym_mana] = ACTIONS(76),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(76),
    [anon_sym_parivartya] = ACTIONS(76),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(76),
    [anon_sym_nityam] = ACTIONS(76),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(76),
    [anon_sym_prakara] = ACTIONS(76),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(76),
    [anon_sym_rupam] = ACTIONS(76),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(76),
    [anon_sym_jati] = ACTIONS(76),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(76),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(76),
    [anon_sym_dharma] = ACTIONS(76),
    [anon_sym_dharmah] = ACTIONS(76),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(76),
    [anon_sym_sadhayati] = ACTIONS(76),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(76),
    [anon_sym_vidhi] = ACTIONS(76),
    [anon_sym_u092fu0926u093f] = ACTIONS(76),
    [anon_sym_yadi] = ACTIONS(76),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(76),
    [anon_sym_tarhi] = ACTIONS(76),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(76),
    [anon_sym_anyatha] = ACTIONS(76),
    [anon_sym_else] = ACTIONS(76),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(76),
    [anon_sym_yavat] = ACTIONS(76),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(76),
    [anon_sym_prati] = ACTIONS(76),
    [anon_sym_u0905u0928u0941] = ACTIONS(76),
    [anon_sym_anu] = ACTIONS(76),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(76),
    [anon_sym_pratigaccha] = ACTIONS(76),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(76),
    [anon_sym_tyaj] = ACTIONS(76),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(76),
    [anon_sym_punah] = ACTIONS(76),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(76),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(76),
    [anon_sym_pariksha] = ACTIONS(76),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(76),
    [anon_sym_raksha] = ACTIONS(76),
    [anon_sym_guard] = ACTIONS(76),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(76),
    [anon_sym_sthagitam] = ACTIONS(76),
    [anon_sym_defer] = ACTIONS(76),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(76),
    [anon_sym_nishchayam] = ACTIONS(76),
    [anon_sym_assert] = ACTIONS(76),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(76),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(76),
    [anon_sym_kshetram] = ACTIONS(76),
    [anon_sym_kshetra] = ACTIONS(76),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(76),
    [anon_sym_asamakalika] = ACTIONS(76),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(76),
    [anon_sym_pratikshasva] = ACTIONS(76),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(76),
    [anon_sym_nadi] = ACTIONS(76),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(76),
    [anon_sym_preshaya] = ACTIONS(76),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(76),
    [anon_sym_svikuru] = ACTIONS(76),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(76),
    [anon_sym_samarpana] = ACTIONS(76),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(76),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(76),
    [anon_sym_aayaata] = ACTIONS(76),
    [anon_sym_import] = ACTIONS(76),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(76),
    [anon_sym_bahyam] = ACTIONS(76),
    [anon_sym_extern] = ACTIONS(76),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(76),
    [anon_sym_vaishvikam] = ACTIONS(76),
    [anon_sym_global] = ACTIONS(76),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(76),
    [anon_sym_gupta] = ACTIONS(76),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(76),
    [anon_sym_prakata] = ACTIONS(76),
    [anon_sym_pub] = ACTIONS(76),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(76),
    [anon_sym_namespace] = ACTIONS(76),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(76),
    [anon_sym_mudraya] = ACTIONS(76),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(76),
    [anon_sym_matra] = ACTIONS(76),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(76),
    [anon_sym_visthapanam] = ACTIONS(76),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(76),
    [anon_sym_idam] = ACTIONS(76),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(76),
    [anon_sym_null] = ACTIONS(76),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(76),
    [anon_sym_pratilipi] = ACTIONS(76),
    [anon_sym_copy] = ACTIONS(76),
    [anon_sym_as] = ACTIONS(76),
    [anon_sym_as_BANG] = ACTIONS(79),
    [sym_identifier] = ACTIONS(67),
    [anon_sym_LBRACE] = ACTIONS(82),
    [anon_sym_RBRACE] = ACTIONS(41),
    [sym_operator] = ACTIONS(67),
    [sym_punctuation] = ACTIONS(67),
  },
  [7] = {
    [sym_comment] = STATE(7),
    [sym_boolean] = STATE(18),
    [sym_type_name] = STATE(18),
    [sym_keyword] = STATE(18),
    [sym_block] = STATE(17),
    [sym__token] = STATE(17),
    [aux_sym_source_file_repeat1] = STATE(6),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(21),
    [sym_char_literal] = ACTIONS(21),
    [sym_number] = ACTIONS(23),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(25),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(25),
    [anon_sym_satyam] = ACTIONS(25),
    [anon_sym_mithya] = ACTIONS(25),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(27),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(27),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(27),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(27),
    [anon_sym_purnanka] = ACTIONS(27),
    [anon_sym_dashamsha] = ACTIONS(27),
    [anon_sym_shunyam] = ACTIONS(27),
    [anon_sym_vakyam] = ACTIONS(27),
    [anon_sym_shreni] = ACTIONS(27),
    [anon_sym_pratijna] = ACTIONS(27),
    [anon_sym_varint] = ACTIONS(27),
    [anon_sym_i8] = ACTIONS(27),
    [anon_sym_i16] = ACTIONS(27),
    [anon_sym_i32] = ACTIONS(27),
    [anon_sym_i64] = ACTIONS(27),
    [anon_sym_u8] = ACTIONS(27),
    [anon_sym_u16] = ACTIONS(27),
    [anon_sym_u32] = ACTIONS(27),
    [anon_sym_u64] = ACTIONS(27),
    [anon_sym_f32] = ACTIONS(27),
    [anon_sym_f64] = ACTIONS(27),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_karyam] = ACTIONS(29),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_mukhyam] = ACTIONS(29),
    [anon_sym_u092eu093eu0928] = ACTIONS(29),
    [anon_sym_mana] = ACTIONS(29),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(29),
    [anon_sym_parivartya] = ACTIONS(29),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_nityam] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(29),
    [anon_sym_prakara] = ACTIONS(29),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(29),
    [anon_sym_rupam] = ACTIONS(29),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(29),
    [anon_sym_jati] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(29),
    [anon_sym_dharma] = ACTIONS(29),
    [anon_sym_dharmah] = ACTIONS(29),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(29),
    [anon_sym_sadhayati] = ACTIONS(29),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(29),
    [anon_sym_vidhi] = ACTIONS(29),
    [anon_sym_u092fu0926u093f] = ACTIONS(29),
    [anon_sym_yadi] = ACTIONS(29),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(29),
    [anon_sym_tarhi] = ACTIONS(29),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(29),
    [anon_sym_anyatha] = ACTIONS(29),
    [anon_sym_else] = ACTIONS(29),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(29),
    [anon_sym_yavat] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(29),
    [anon_sym_prati] = ACTIONS(29),
    [anon_sym_u0905u0928u0941] = ACTIONS(29),
    [anon_sym_anu] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(29),
    [anon_sym_pratigaccha] = ACTIONS(29),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(29),
    [anon_sym_tyaj] = ACTIONS(29),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(29),
    [anon_sym_punah] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(29),
    [anon_sym_pariksha] = ACTIONS(29),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(29),
    [anon_sym_raksha] = ACTIONS(29),
    [anon_sym_guard] = ACTIONS(29),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(29),
    [anon_sym_sthagitam] = ACTIONS(29),
    [anon_sym_defer] = ACTIONS(29),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(29),
    [anon_sym_nishchayam] = ACTIONS(29),
    [anon_sym_assert] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(29),
    [anon_sym_kshetram] = ACTIONS(29),
    [anon_sym_kshetra] = ACTIONS(29),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(29),
    [anon_sym_asamakalika] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(29),
    [anon_sym_pratikshasva] = ACTIONS(29),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(29),
    [anon_sym_nadi] = ACTIONS(29),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(29),
    [anon_sym_preshaya] = ACTIONS(29),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(29),
    [anon_sym_svikuru] = ACTIONS(29),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(29),
    [anon_sym_samarpana] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(29),
    [anon_sym_aayaata] = ACTIONS(29),
    [anon_sym_import] = ACTIONS(29),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_bahyam] = ACTIONS(29),
    [anon_sym_extern] = ACTIONS(29),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(29),
    [anon_sym_vaishvikam] = ACTIONS(29),
    [anon_sym_global] = ACTIONS(29),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(29),
    [anon_sym_gupta] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(29),
    [anon_sym_prakata] = ACTIONS(29),
    [anon_sym_pub] = ACTIONS(29),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(29),
    [anon_sym_namespace] = ACTIONS(29),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(29),
    [anon_sym_mudraya] = ACTIONS(29),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(29),
    [anon_sym_matra] = ACTIONS(29),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(29),
    [anon_sym_visthapanam] = ACTIONS(29),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(29),
    [anon_sym_idam] = ACTIONS(29),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(29),
    [anon_sym_null] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(29),
    [anon_sym_pratilipi] = ACTIONS(29),
    [anon_sym_copy] = ACTIONS(29),
    [anon_sym_as] = ACTIONS(29),
    [anon_sym_as_BANG] = ACTIONS(31),
    [sym_identifier] = ACTIONS(23),
    [anon_sym_LBRACE] = ACTIONS(33),
    [anon_sym_RBRACE] = ACTIONS(85),
    [sym_operator] = ACTIONS(23),
    [sym_punctuation] = ACTIONS(23),
  },
  [8] = {
    [sym_comment] = STATE(8),
    [sym_boolean] = STATE(18),
    [sym_type_name] = STATE(18),
    [sym_keyword] = STATE(18),
    [sym_block] = STATE(17),
    [sym__token] = STATE(17),
    [aux_sym_source_file_repeat1] = STATE(7),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(21),
    [sym_char_literal] = ACTIONS(21),
    [sym_number] = ACTIONS(23),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(25),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(25),
    [anon_sym_satyam] = ACTIONS(25),
    [anon_sym_mithya] = ACTIONS(25),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(27),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(27),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(27),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(27),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(27),
    [anon_sym_purnanka] = ACTIONS(27),
    [anon_sym_dashamsha] = ACTIONS(27),
    [anon_sym_shunyam] = ACTIONS(27),
    [anon_sym_vakyam] = ACTIONS(27),
    [anon_sym_shreni] = ACTIONS(27),
    [anon_sym_pratijna] = ACTIONS(27),
    [anon_sym_varint] = ACTIONS(27),
    [anon_sym_i8] = ACTIONS(27),
    [anon_sym_i16] = ACTIONS(27),
    [anon_sym_i32] = ACTIONS(27),
    [anon_sym_i64] = ACTIONS(27),
    [anon_sym_u8] = ACTIONS(27),
    [anon_sym_u16] = ACTIONS(27),
    [anon_sym_u32] = ACTIONS(27),
    [anon_sym_u64] = ACTIONS(27),
    [anon_sym_f32] = ACTIONS(27),
    [anon_sym_f64] = ACTIONS(27),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_karyam] = ACTIONS(29),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_mukhyam] = ACTIONS(29),
    [anon_sym_u092eu093eu0928] = ACTIONS(29),
    [anon_sym_mana] = ACTIONS(29),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(29),
    [anon_sym_parivartya] = ACTIONS(29),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_nityam] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(29),
    [anon_sym_prakara] = ACTIONS(29),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(29),
    [anon_sym_rupam] = ACTIONS(29),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(29),
    [anon_sym_jati] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(29),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(29),
    [anon_sym_dharma] = ACTIONS(29),
    [anon_sym_dharmah] = ACTIONS(29),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(29),
    [anon_sym_sadhayati] = ACTIONS(29),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(29),
    [anon_sym_vidhi] = ACTIONS(29),
    [anon_sym_u092fu0926u093f] = ACTIONS(29),
    [anon_sym_yadi] = ACTIONS(29),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(29),
    [anon_sym_tarhi] = ACTIONS(29),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(29),
    [anon_sym_anyatha] = ACTIONS(29),
    [anon_sym_else] = ACTIONS(29),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(29),
    [anon_sym_yavat] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(29),
    [anon_sym_prati] = ACTIONS(29),
    [anon_sym_u0905u0928u0941] = ACTIONS(29),
    [anon_sym_anu] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(29),
    [anon_sym_pratigaccha] = ACTIONS(29),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(29),
    [anon_sym_tyaj] = ACTIONS(29),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(29),
    [anon_sym_punah] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(29),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(29),
    [anon_sym_pariksha] = ACTIONS(29),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(29),
    [anon_sym_raksha] = ACTIONS(29),
    [anon_sym_guard] = ACTIONS(29),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(29),
    [anon_sym_sthagitam] = ACTIONS(29),
    [anon_sym_defer] = ACTIONS(29),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(29),
    [anon_sym_nishchayam] = ACTIONS(29),
    [anon_sym_assert] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(29),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(29),
    [anon_sym_kshetram] = ACTIONS(29),
    [anon_sym_kshetra] = ACTIONS(29),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(29),
    [anon_sym_asamakalika] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(29),
    [anon_sym_pratikshasva] = ACTIONS(29),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(29),
    [anon_sym_nadi] = ACTIONS(29),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(29),
    [anon_sym_preshaya] = ACTIONS(29),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(29),
    [anon_sym_svikuru] = ACTIONS(29),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(29),
    [anon_sym_samarpana] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(29),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(29),
    [anon_sym_aayaata] = ACTIONS(29),
    [anon_sym_import] = ACTIONS(29),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(29),
    [anon_sym_bahyam] = ACTIONS(29),
    [anon_sym_extern] = ACTIONS(29),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(29),
    [anon_sym_vaishvikam] = ACTIONS(29),
    [anon_sym_global] = ACTIONS(29),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(29),
    [anon_sym_gupta] = ACTIONS(29),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(29),
    [anon_sym_prakata] = ACTIONS(29),
    [anon_sym_pub] = ACTIONS(29),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(29),
    [anon_sym_namespace] = ACTIONS(29),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(29),
    [anon_sym_mudraya] = ACTIONS(29),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(29),
    [anon_sym_matra] = ACTIONS(29),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(29),
    [anon_sym_visthapanam] = ACTIONS(29),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(29),
    [anon_sym_idam] = ACTIONS(29),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(29),
    [anon_sym_null] = ACTIONS(29),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(29),
    [anon_sym_pratilipi] = ACTIONS(29),
    [anon_sym_copy] = ACTIONS(29),
    [anon_sym_as] = ACTIONS(29),
    [anon_sym_as_BANG] = ACTIONS(31),
    [sym_identifier] = ACTIONS(23),
    [anon_sym_LBRACE] = ACTIONS(33),
    [anon_sym_RBRACE] = ACTIONS(87),
    [sym_operator] = ACTIONS(23),
    [sym_punctuation] = ACTIONS(23),
  },
  [9] = {
    [sym_comment] = STATE(9),
    [ts_builtin_sym_end] = ACTIONS(89),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(89),
    [sym_char_literal] = ACTIONS(89),
    [sym_number] = ACTIONS(91),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(91),
    [anon_sym_satyam] = ACTIONS(91),
    [anon_sym_mithya] = ACTIONS(91),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(91),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(91),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(91),
    [anon_sym_purnanka] = ACTIONS(91),
    [anon_sym_dashamsha] = ACTIONS(91),
    [anon_sym_shunyam] = ACTIONS(91),
    [anon_sym_vakyam] = ACTIONS(91),
    [anon_sym_shreni] = ACTIONS(91),
    [anon_sym_pratijna] = ACTIONS(91),
    [anon_sym_varint] = ACTIONS(91),
    [anon_sym_i8] = ACTIONS(91),
    [anon_sym_i16] = ACTIONS(91),
    [anon_sym_i32] = ACTIONS(91),
    [anon_sym_i64] = ACTIONS(91),
    [anon_sym_u8] = ACTIONS(91),
    [anon_sym_u16] = ACTIONS(91),
    [anon_sym_u32] = ACTIONS(91),
    [anon_sym_u64] = ACTIONS(91),
    [anon_sym_f32] = ACTIONS(91),
    [anon_sym_f64] = ACTIONS(91),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_karyam] = ACTIONS(91),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_mukhyam] = ACTIONS(91),
    [anon_sym_u092eu093eu0928] = ACTIONS(91),
    [anon_sym_mana] = ACTIONS(91),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(91),
    [anon_sym_parivartya] = ACTIONS(91),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_nityam] = ACTIONS(91),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(91),
    [anon_sym_prakara] = ACTIONS(91),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(91),
    [anon_sym_rupam] = ACTIONS(91),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(91),
    [anon_sym_jati] = ACTIONS(91),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(91),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(91),
    [anon_sym_dharma] = ACTIONS(91),
    [anon_sym_dharmah] = ACTIONS(91),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(91),
    [anon_sym_sadhayati] = ACTIONS(91),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(91),
    [anon_sym_vidhi] = ACTIONS(91),
    [anon_sym_u092fu0926u093f] = ACTIONS(91),
    [anon_sym_yadi] = ACTIONS(91),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(91),
    [anon_sym_tarhi] = ACTIONS(91),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(91),
    [anon_sym_anyatha] = ACTIONS(91),
    [anon_sym_else] = ACTIONS(91),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(91),
    [anon_sym_yavat] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(91),
    [anon_sym_prati] = ACTIONS(91),
    [anon_sym_u0905u0928u0941] = ACTIONS(91),
    [anon_sym_anu] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(91),
    [anon_sym_pratigaccha] = ACTIONS(91),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(91),
    [anon_sym_tyaj] = ACTIONS(91),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(91),
    [anon_sym_punah] = ACTIONS(91),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(91),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(91),
    [anon_sym_pariksha] = ACTIONS(91),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(91),
    [anon_sym_raksha] = ACTIONS(91),
    [anon_sym_guard] = ACTIONS(91),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(91),
    [anon_sym_sthagitam] = ACTIONS(91),
    [anon_sym_defer] = ACTIONS(91),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(91),
    [anon_sym_nishchayam] = ACTIONS(91),
    [anon_sym_assert] = ACTIONS(91),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(91),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(91),
    [anon_sym_kshetram] = ACTIONS(91),
    [anon_sym_kshetra] = ACTIONS(91),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(91),
    [anon_sym_asamakalika] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(91),
    [anon_sym_pratikshasva] = ACTIONS(91),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(91),
    [anon_sym_nadi] = ACTIONS(91),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(91),
    [anon_sym_preshaya] = ACTIONS(91),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(91),
    [anon_sym_svikuru] = ACTIONS(91),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(91),
    [anon_sym_samarpana] = ACTIONS(91),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(91),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(91),
    [anon_sym_aayaata] = ACTIONS(91),
    [anon_sym_import] = ACTIONS(91),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_bahyam] = ACTIONS(91),
    [anon_sym_extern] = ACTIONS(91),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(91),
    [anon_sym_vaishvikam] = ACTIONS(91),
    [anon_sym_global] = ACTIONS(91),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(91),
    [anon_sym_gupta] = ACTIONS(91),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(91),
    [anon_sym_prakata] = ACTIONS(91),
    [anon_sym_pub] = ACTIONS(91),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(91),
    [anon_sym_namespace] = ACTIONS(91),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(91),
    [anon_sym_mudraya] = ACTIONS(91),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(91),
    [anon_sym_matra] = ACTIONS(91),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(91),
    [anon_sym_visthapanam] = ACTIONS(91),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(91),
    [anon_sym_idam] = ACTIONS(91),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(91),
    [anon_sym_null] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(91),
    [anon_sym_pratilipi] = ACTIONS(91),
    [anon_sym_copy] = ACTIONS(91),
    [anon_sym_as] = ACTIONS(91),
    [anon_sym_as_BANG] = ACTIONS(89),
    [sym_identifier] = ACTIONS(91),
    [anon_sym_LBRACE] = ACTIONS(89),
    [sym_operator] = ACTIONS(91),
    [sym_punctuation] = ACTIONS(91),
  },
  [10] = {
    [sym_comment] = STATE(10),
    [ts_builtin_sym_end] = ACTIONS(93),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(93),
    [sym_char_literal] = ACTIONS(93),
    [sym_number] = ACTIONS(95),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(95),
    [anon_sym_satyam] = ACTIONS(95),
    [anon_sym_mithya] = ACTIONS(95),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(95),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(95),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(95),
    [anon_sym_purnanka] = ACTIONS(95),
    [anon_sym_dashamsha] = ACTIONS(95),
    [anon_sym_shunyam] = ACTIONS(95),
    [anon_sym_vakyam] = ACTIONS(95),
    [anon_sym_shreni] = ACTIONS(95),
    [anon_sym_pratijna] = ACTIONS(95),
    [anon_sym_varint] = ACTIONS(95),
    [anon_sym_i8] = ACTIONS(95),
    [anon_sym_i16] = ACTIONS(95),
    [anon_sym_i32] = ACTIONS(95),
    [anon_sym_i64] = ACTIONS(95),
    [anon_sym_u8] = ACTIONS(95),
    [anon_sym_u16] = ACTIONS(95),
    [anon_sym_u32] = ACTIONS(95),
    [anon_sym_u64] = ACTIONS(95),
    [anon_sym_f32] = ACTIONS(95),
    [anon_sym_f64] = ACTIONS(95),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_karyam] = ACTIONS(95),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_mukhyam] = ACTIONS(95),
    [anon_sym_u092eu093eu0928] = ACTIONS(95),
    [anon_sym_mana] = ACTIONS(95),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(95),
    [anon_sym_parivartya] = ACTIONS(95),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_nityam] = ACTIONS(95),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(95),
    [anon_sym_prakara] = ACTIONS(95),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(95),
    [anon_sym_rupam] = ACTIONS(95),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(95),
    [anon_sym_jati] = ACTIONS(95),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(95),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(95),
    [anon_sym_dharma] = ACTIONS(95),
    [anon_sym_dharmah] = ACTIONS(95),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(95),
    [anon_sym_sadhayati] = ACTIONS(95),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(95),
    [anon_sym_vidhi] = ACTIONS(95),
    [anon_sym_u092fu0926u093f] = ACTIONS(95),
    [anon_sym_yadi] = ACTIONS(95),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(95),
    [anon_sym_tarhi] = ACTIONS(95),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(95),
    [anon_sym_anyatha] = ACTIONS(95),
    [anon_sym_else] = ACTIONS(95),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(95),
    [anon_sym_yavat] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(95),
    [anon_sym_prati] = ACTIONS(95),
    [anon_sym_u0905u0928u0941] = ACTIONS(95),
    [anon_sym_anu] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(95),
    [anon_sym_pratigaccha] = ACTIONS(95),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(95),
    [anon_sym_tyaj] = ACTIONS(95),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(95),
    [anon_sym_punah] = ACTIONS(95),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(95),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(95),
    [anon_sym_pariksha] = ACTIONS(95),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(95),
    [anon_sym_raksha] = ACTIONS(95),
    [anon_sym_guard] = ACTIONS(95),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(95),
    [anon_sym_sthagitam] = ACTIONS(95),
    [anon_sym_defer] = ACTIONS(95),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(95),
    [anon_sym_nishchayam] = ACTIONS(95),
    [anon_sym_assert] = ACTIONS(95),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(95),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(95),
    [anon_sym_kshetram] = ACTIONS(95),
    [anon_sym_kshetra] = ACTIONS(95),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(95),
    [anon_sym_asamakalika] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(95),
    [anon_sym_pratikshasva] = ACTIONS(95),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(95),
    [anon_sym_nadi] = ACTIONS(95),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(95),
    [anon_sym_preshaya] = ACTIONS(95),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(95),
    [anon_sym_svikuru] = ACTIONS(95),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(95),
    [anon_sym_samarpana] = ACTIONS(95),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(95),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(95),
    [anon_sym_aayaata] = ACTIONS(95),
    [anon_sym_import] = ACTIONS(95),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_bahyam] = ACTIONS(95),
    [anon_sym_extern] = ACTIONS(95),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(95),
    [anon_sym_vaishvikam] = ACTIONS(95),
    [anon_sym_global] = ACTIONS(95),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(95),
    [anon_sym_gupta] = ACTIONS(95),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(95),
    [anon_sym_prakata] = ACTIONS(95),
    [anon_sym_pub] = ACTIONS(95),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(95),
    [anon_sym_namespace] = ACTIONS(95),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(95),
    [anon_sym_mudraya] = ACTIONS(95),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(95),
    [anon_sym_matra] = ACTIONS(95),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(95),
    [anon_sym_visthapanam] = ACTIONS(95),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(95),
    [anon_sym_idam] = ACTIONS(95),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(95),
    [anon_sym_null] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(95),
    [anon_sym_pratilipi] = ACTIONS(95),
    [anon_sym_copy] = ACTIONS(95),
    [anon_sym_as] = ACTIONS(95),
    [anon_sym_as_BANG] = ACTIONS(93),
    [sym_identifier] = ACTIONS(95),
    [anon_sym_LBRACE] = ACTIONS(93),
    [sym_operator] = ACTIONS(95),
    [sym_punctuation] = ACTIONS(95),
  },
  [11] = {
    [sym_comment] = STATE(11),
    [ts_builtin_sym_end] = ACTIONS(97),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(97),
    [sym_char_literal] = ACTIONS(97),
    [sym_number] = ACTIONS(99),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(99),
    [anon_sym_satyam] = ACTIONS(99),
    [anon_sym_mithya] = ACTIONS(99),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(99),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(99),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(99),
    [anon_sym_purnanka] = ACTIONS(99),
    [anon_sym_dashamsha] = ACTIONS(99),
    [anon_sym_shunyam] = ACTIONS(99),
    [anon_sym_vakyam] = ACTIONS(99),
    [anon_sym_shreni] = ACTIONS(99),
    [anon_sym_pratijna] = ACTIONS(99),
    [anon_sym_varint] = ACTIONS(99),
    [anon_sym_i8] = ACTIONS(99),
    [anon_sym_i16] = ACTIONS(99),
    [anon_sym_i32] = ACTIONS(99),
    [anon_sym_i64] = ACTIONS(99),
    [anon_sym_u8] = ACTIONS(99),
    [anon_sym_u16] = ACTIONS(99),
    [anon_sym_u32] = ACTIONS(99),
    [anon_sym_u64] = ACTIONS(99),
    [anon_sym_f32] = ACTIONS(99),
    [anon_sym_f64] = ACTIONS(99),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_karyam] = ACTIONS(99),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_mukhyam] = ACTIONS(99),
    [anon_sym_u092eu093eu0928] = ACTIONS(99),
    [anon_sym_mana] = ACTIONS(99),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(99),
    [anon_sym_parivartya] = ACTIONS(99),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_nityam] = ACTIONS(99),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(99),
    [anon_sym_prakara] = ACTIONS(99),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(99),
    [anon_sym_rupam] = ACTIONS(99),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(99),
    [anon_sym_jati] = ACTIONS(99),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(99),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(99),
    [anon_sym_dharma] = ACTIONS(99),
    [anon_sym_dharmah] = ACTIONS(99),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(99),
    [anon_sym_sadhayati] = ACTIONS(99),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(99),
    [anon_sym_vidhi] = ACTIONS(99),
    [anon_sym_u092fu0926u093f] = ACTIONS(99),
    [anon_sym_yadi] = ACTIONS(99),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(99),
    [anon_sym_tarhi] = ACTIONS(99),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(99),
    [anon_sym_anyatha] = ACTIONS(99),
    [anon_sym_else] = ACTIONS(99),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(99),
    [anon_sym_yavat] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(99),
    [anon_sym_prati] = ACTIONS(99),
    [anon_sym_u0905u0928u0941] = ACTIONS(99),
    [anon_sym_anu] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(99),
    [anon_sym_pratigaccha] = ACTIONS(99),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(99),
    [anon_sym_tyaj] = ACTIONS(99),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(99),
    [anon_sym_punah] = ACTIONS(99),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(99),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(99),
    [anon_sym_pariksha] = ACTIONS(99),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(99),
    [anon_sym_raksha] = ACTIONS(99),
    [anon_sym_guard] = ACTIONS(99),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(99),
    [anon_sym_sthagitam] = ACTIONS(99),
    [anon_sym_defer] = ACTIONS(99),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(99),
    [anon_sym_nishchayam] = ACTIONS(99),
    [anon_sym_assert] = ACTIONS(99),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(99),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(99),
    [anon_sym_kshetram] = ACTIONS(99),
    [anon_sym_kshetra] = ACTIONS(99),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(99),
    [anon_sym_asamakalika] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(99),
    [anon_sym_pratikshasva] = ACTIONS(99),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(99),
    [anon_sym_nadi] = ACTIONS(99),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(99),
    [anon_sym_preshaya] = ACTIONS(99),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(99),
    [anon_sym_svikuru] = ACTIONS(99),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(99),
    [anon_sym_samarpana] = ACTIONS(99),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(99),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(99),
    [anon_sym_aayaata] = ACTIONS(99),
    [anon_sym_import] = ACTIONS(99),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_bahyam] = ACTIONS(99),
    [anon_sym_extern] = ACTIONS(99),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(99),
    [anon_sym_vaishvikam] = ACTIONS(99),
    [anon_sym_global] = ACTIONS(99),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(99),
    [anon_sym_gupta] = ACTIONS(99),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(99),
    [anon_sym_prakata] = ACTIONS(99),
    [anon_sym_pub] = ACTIONS(99),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(99),
    [anon_sym_namespace] = ACTIONS(99),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(99),
    [anon_sym_mudraya] = ACTIONS(99),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(99),
    [anon_sym_matra] = ACTIONS(99),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(99),
    [anon_sym_visthapanam] = ACTIONS(99),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(99),
    [anon_sym_idam] = ACTIONS(99),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(99),
    [anon_sym_null] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(99),
    [anon_sym_pratilipi] = ACTIONS(99),
    [anon_sym_copy] = ACTIONS(99),
    [anon_sym_as] = ACTIONS(99),
    [anon_sym_as_BANG] = ACTIONS(97),
    [sym_identifier] = ACTIONS(99),
    [anon_sym_LBRACE] = ACTIONS(97),
    [sym_operator] = ACTIONS(99),
    [sym_punctuation] = ACTIONS(99),
  },
  [12] = {
    [sym_comment] = STATE(12),
    [ts_builtin_sym_end] = ACTIONS(101),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(101),
    [sym_char_literal] = ACTIONS(101),
    [sym_number] = ACTIONS(103),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(103),
    [anon_sym_satyam] = ACTIONS(103),
    [anon_sym_mithya] = ACTIONS(103),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(103),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(103),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(103),
    [anon_sym_purnanka] = ACTIONS(103),
    [anon_sym_dashamsha] = ACTIONS(103),
    [anon_sym_shunyam] = ACTIONS(103),
    [anon_sym_vakyam] = ACTIONS(103),
    [anon_sym_shreni] = ACTIONS(103),
    [anon_sym_pratijna] = ACTIONS(103),
    [anon_sym_varint] = ACTIONS(103),
    [anon_sym_i8] = ACTIONS(103),
    [anon_sym_i16] = ACTIONS(103),
    [anon_sym_i32] = ACTIONS(103),
    [anon_sym_i64] = ACTIONS(103),
    [anon_sym_u8] = ACTIONS(103),
    [anon_sym_u16] = ACTIONS(103),
    [anon_sym_u32] = ACTIONS(103),
    [anon_sym_u64] = ACTIONS(103),
    [anon_sym_f32] = ACTIONS(103),
    [anon_sym_f64] = ACTIONS(103),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_karyam] = ACTIONS(103),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_mukhyam] = ACTIONS(103),
    [anon_sym_u092eu093eu0928] = ACTIONS(103),
    [anon_sym_mana] = ACTIONS(103),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(103),
    [anon_sym_parivartya] = ACTIONS(103),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_nityam] = ACTIONS(103),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(103),
    [anon_sym_prakara] = ACTIONS(103),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(103),
    [anon_sym_rupam] = ACTIONS(103),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(103),
    [anon_sym_jati] = ACTIONS(103),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(103),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(103),
    [anon_sym_dharma] = ACTIONS(103),
    [anon_sym_dharmah] = ACTIONS(103),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(103),
    [anon_sym_sadhayati] = ACTIONS(103),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(103),
    [anon_sym_vidhi] = ACTIONS(103),
    [anon_sym_u092fu0926u093f] = ACTIONS(103),
    [anon_sym_yadi] = ACTIONS(103),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(103),
    [anon_sym_tarhi] = ACTIONS(103),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(103),
    [anon_sym_anyatha] = ACTIONS(103),
    [anon_sym_else] = ACTIONS(103),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(103),
    [anon_sym_yavat] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(103),
    [anon_sym_prati] = ACTIONS(103),
    [anon_sym_u0905u0928u0941] = ACTIONS(103),
    [anon_sym_anu] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(103),
    [anon_sym_pratigaccha] = ACTIONS(103),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(103),
    [anon_sym_tyaj] = ACTIONS(103),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(103),
    [anon_sym_punah] = ACTIONS(103),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(103),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(103),
    [anon_sym_pariksha] = ACTIONS(103),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(103),
    [anon_sym_raksha] = ACTIONS(103),
    [anon_sym_guard] = ACTIONS(103),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(103),
    [anon_sym_sthagitam] = ACTIONS(103),
    [anon_sym_defer] = ACTIONS(103),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(103),
    [anon_sym_nishchayam] = ACTIONS(103),
    [anon_sym_assert] = ACTIONS(103),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(103),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(103),
    [anon_sym_kshetram] = ACTIONS(103),
    [anon_sym_kshetra] = ACTIONS(103),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(103),
    [anon_sym_asamakalika] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(103),
    [anon_sym_pratikshasva] = ACTIONS(103),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(103),
    [anon_sym_nadi] = ACTIONS(103),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(103),
    [anon_sym_preshaya] = ACTIONS(103),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(103),
    [anon_sym_svikuru] = ACTIONS(103),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(103),
    [anon_sym_samarpana] = ACTIONS(103),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(103),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(103),
    [anon_sym_aayaata] = ACTIONS(103),
    [anon_sym_import] = ACTIONS(103),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_bahyam] = ACTIONS(103),
    [anon_sym_extern] = ACTIONS(103),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(103),
    [anon_sym_vaishvikam] = ACTIONS(103),
    [anon_sym_global] = ACTIONS(103),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(103),
    [anon_sym_gupta] = ACTIONS(103),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(103),
    [anon_sym_prakata] = ACTIONS(103),
    [anon_sym_pub] = ACTIONS(103),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(103),
    [anon_sym_namespace] = ACTIONS(103),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(103),
    [anon_sym_mudraya] = ACTIONS(103),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(103),
    [anon_sym_matra] = ACTIONS(103),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(103),
    [anon_sym_visthapanam] = ACTIONS(103),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(103),
    [anon_sym_idam] = ACTIONS(103),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(103),
    [anon_sym_null] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(103),
    [anon_sym_pratilipi] = ACTIONS(103),
    [anon_sym_copy] = ACTIONS(103),
    [anon_sym_as] = ACTIONS(103),
    [anon_sym_as_BANG] = ACTIONS(101),
    [sym_identifier] = ACTIONS(103),
    [anon_sym_LBRACE] = ACTIONS(101),
    [sym_operator] = ACTIONS(103),
    [sym_punctuation] = ACTIONS(103),
  },
  [13] = {
    [sym_comment] = STATE(13),
    [ts_builtin_sym_end] = ACTIONS(105),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(105),
    [sym_char_literal] = ACTIONS(105),
    [sym_number] = ACTIONS(107),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(107),
    [anon_sym_satyam] = ACTIONS(107),
    [anon_sym_mithya] = ACTIONS(107),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(107),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(107),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(107),
    [anon_sym_purnanka] = ACTIONS(107),
    [anon_sym_dashamsha] = ACTIONS(107),
    [anon_sym_shunyam] = ACTIONS(107),
    [anon_sym_vakyam] = ACTIONS(107),
    [anon_sym_shreni] = ACTIONS(107),
    [anon_sym_pratijna] = ACTIONS(107),
    [anon_sym_varint] = ACTIONS(107),
    [anon_sym_i8] = ACTIONS(107),
    [anon_sym_i16] = ACTIONS(107),
    [anon_sym_i32] = ACTIONS(107),
    [anon_sym_i64] = ACTIONS(107),
    [anon_sym_u8] = ACTIONS(107),
    [anon_sym_u16] = ACTIONS(107),
    [anon_sym_u32] = ACTIONS(107),
    [anon_sym_u64] = ACTIONS(107),
    [anon_sym_f32] = ACTIONS(107),
    [anon_sym_f64] = ACTIONS(107),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_karyam] = ACTIONS(107),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_mukhyam] = ACTIONS(107),
    [anon_sym_u092eu093eu0928] = ACTIONS(107),
    [anon_sym_mana] = ACTIONS(107),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(107),
    [anon_sym_parivartya] = ACTIONS(107),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_nityam] = ACTIONS(107),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(107),
    [anon_sym_prakara] = ACTIONS(107),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(107),
    [anon_sym_rupam] = ACTIONS(107),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(107),
    [anon_sym_jati] = ACTIONS(107),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(107),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(107),
    [anon_sym_dharma] = ACTIONS(107),
    [anon_sym_dharmah] = ACTIONS(107),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(107),
    [anon_sym_sadhayati] = ACTIONS(107),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(107),
    [anon_sym_vidhi] = ACTIONS(107),
    [anon_sym_u092fu0926u093f] = ACTIONS(107),
    [anon_sym_yadi] = ACTIONS(107),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(107),
    [anon_sym_tarhi] = ACTIONS(107),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(107),
    [anon_sym_anyatha] = ACTIONS(107),
    [anon_sym_else] = ACTIONS(107),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(107),
    [anon_sym_yavat] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(107),
    [anon_sym_prati] = ACTIONS(107),
    [anon_sym_u0905u0928u0941] = ACTIONS(107),
    [anon_sym_anu] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(107),
    [anon_sym_pratigaccha] = ACTIONS(107),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(107),
    [anon_sym_tyaj] = ACTIONS(107),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(107),
    [anon_sym_punah] = ACTIONS(107),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(107),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(107),
    [anon_sym_pariksha] = ACTIONS(107),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(107),
    [anon_sym_raksha] = ACTIONS(107),
    [anon_sym_guard] = ACTIONS(107),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(107),
    [anon_sym_sthagitam] = ACTIONS(107),
    [anon_sym_defer] = ACTIONS(107),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(107),
    [anon_sym_nishchayam] = ACTIONS(107),
    [anon_sym_assert] = ACTIONS(107),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(107),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(107),
    [anon_sym_kshetram] = ACTIONS(107),
    [anon_sym_kshetra] = ACTIONS(107),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(107),
    [anon_sym_asamakalika] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(107),
    [anon_sym_pratikshasva] = ACTIONS(107),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(107),
    [anon_sym_nadi] = ACTIONS(107),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(107),
    [anon_sym_preshaya] = ACTIONS(107),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(107),
    [anon_sym_svikuru] = ACTIONS(107),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(107),
    [anon_sym_samarpana] = ACTIONS(107),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(107),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(107),
    [anon_sym_aayaata] = ACTIONS(107),
    [anon_sym_import] = ACTIONS(107),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_bahyam] = ACTIONS(107),
    [anon_sym_extern] = ACTIONS(107),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(107),
    [anon_sym_vaishvikam] = ACTIONS(107),
    [anon_sym_global] = ACTIONS(107),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(107),
    [anon_sym_gupta] = ACTIONS(107),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(107),
    [anon_sym_prakata] = ACTIONS(107),
    [anon_sym_pub] = ACTIONS(107),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(107),
    [anon_sym_namespace] = ACTIONS(107),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(107),
    [anon_sym_mudraya] = ACTIONS(107),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(107),
    [anon_sym_matra] = ACTIONS(107),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(107),
    [anon_sym_visthapanam] = ACTIONS(107),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(107),
    [anon_sym_idam] = ACTIONS(107),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(107),
    [anon_sym_null] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(107),
    [anon_sym_pratilipi] = ACTIONS(107),
    [anon_sym_copy] = ACTIONS(107),
    [anon_sym_as] = ACTIONS(107),
    [anon_sym_as_BANG] = ACTIONS(105),
    [sym_identifier] = ACTIONS(107),
    [anon_sym_LBRACE] = ACTIONS(105),
    [sym_operator] = ACTIONS(107),
    [sym_punctuation] = ACTIONS(107),
  },
  [14] = {
    [sym_comment] = STATE(14),
    [ts_builtin_sym_end] = ACTIONS(109),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(109),
    [sym_char_literal] = ACTIONS(109),
    [sym_number] = ACTIONS(111),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(111),
    [anon_sym_satyam] = ACTIONS(111),
    [anon_sym_mithya] = ACTIONS(111),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(111),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(111),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(111),
    [anon_sym_purnanka] = ACTIONS(111),
    [anon_sym_dashamsha] = ACTIONS(111),
    [anon_sym_shunyam] = ACTIONS(111),
    [anon_sym_vakyam] = ACTIONS(111),
    [anon_sym_shreni] = ACTIONS(111),
    [anon_sym_pratijna] = ACTIONS(111),
    [anon_sym_varint] = ACTIONS(111),
    [anon_sym_i8] = ACTIONS(111),
    [anon_sym_i16] = ACTIONS(111),
    [anon_sym_i32] = ACTIONS(111),
    [anon_sym_i64] = ACTIONS(111),
    [anon_sym_u8] = ACTIONS(111),
    [anon_sym_u16] = ACTIONS(111),
    [anon_sym_u32] = ACTIONS(111),
    [anon_sym_u64] = ACTIONS(111),
    [anon_sym_f32] = ACTIONS(111),
    [anon_sym_f64] = ACTIONS(111),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_karyam] = ACTIONS(111),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_mukhyam] = ACTIONS(111),
    [anon_sym_u092eu093eu0928] = ACTIONS(111),
    [anon_sym_mana] = ACTIONS(111),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(111),
    [anon_sym_parivartya] = ACTIONS(111),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_nityam] = ACTIONS(111),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(111),
    [anon_sym_prakara] = ACTIONS(111),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(111),
    [anon_sym_rupam] = ACTIONS(111),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(111),
    [anon_sym_jati] = ACTIONS(111),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(111),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(111),
    [anon_sym_dharma] = ACTIONS(111),
    [anon_sym_dharmah] = ACTIONS(111),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(111),
    [anon_sym_sadhayati] = ACTIONS(111),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(111),
    [anon_sym_vidhi] = ACTIONS(111),
    [anon_sym_u092fu0926u093f] = ACTIONS(111),
    [anon_sym_yadi] = ACTIONS(111),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(111),
    [anon_sym_tarhi] = ACTIONS(111),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(111),
    [anon_sym_anyatha] = ACTIONS(111),
    [anon_sym_else] = ACTIONS(111),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(111),
    [anon_sym_yavat] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(111),
    [anon_sym_prati] = ACTIONS(111),
    [anon_sym_u0905u0928u0941] = ACTIONS(111),
    [anon_sym_anu] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(111),
    [anon_sym_pratigaccha] = ACTIONS(111),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(111),
    [anon_sym_tyaj] = ACTIONS(111),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(111),
    [anon_sym_punah] = ACTIONS(111),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(111),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(111),
    [anon_sym_pariksha] = ACTIONS(111),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(111),
    [anon_sym_raksha] = ACTIONS(111),
    [anon_sym_guard] = ACTIONS(111),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(111),
    [anon_sym_sthagitam] = ACTIONS(111),
    [anon_sym_defer] = ACTIONS(111),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(111),
    [anon_sym_nishchayam] = ACTIONS(111),
    [anon_sym_assert] = ACTIONS(111),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(111),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(111),
    [anon_sym_kshetram] = ACTIONS(111),
    [anon_sym_kshetra] = ACTIONS(111),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(111),
    [anon_sym_asamakalika] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(111),
    [anon_sym_pratikshasva] = ACTIONS(111),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(111),
    [anon_sym_nadi] = ACTIONS(111),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(111),
    [anon_sym_preshaya] = ACTIONS(111),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(111),
    [anon_sym_svikuru] = ACTIONS(111),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(111),
    [anon_sym_samarpana] = ACTIONS(111),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(111),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(111),
    [anon_sym_aayaata] = ACTIONS(111),
    [anon_sym_import] = ACTIONS(111),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_bahyam] = ACTIONS(111),
    [anon_sym_extern] = ACTIONS(111),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(111),
    [anon_sym_vaishvikam] = ACTIONS(111),
    [anon_sym_global] = ACTIONS(111),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(111),
    [anon_sym_gupta] = ACTIONS(111),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(111),
    [anon_sym_prakata] = ACTIONS(111),
    [anon_sym_pub] = ACTIONS(111),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(111),
    [anon_sym_namespace] = ACTIONS(111),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(111),
    [anon_sym_mudraya] = ACTIONS(111),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(111),
    [anon_sym_matra] = ACTIONS(111),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(111),
    [anon_sym_visthapanam] = ACTIONS(111),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(111),
    [anon_sym_idam] = ACTIONS(111),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(111),
    [anon_sym_null] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(111),
    [anon_sym_pratilipi] = ACTIONS(111),
    [anon_sym_copy] = ACTIONS(111),
    [anon_sym_as] = ACTIONS(111),
    [anon_sym_as_BANG] = ACTIONS(109),
    [sym_identifier] = ACTIONS(111),
    [anon_sym_LBRACE] = ACTIONS(109),
    [sym_operator] = ACTIONS(111),
    [sym_punctuation] = ACTIONS(111),
  },
  [15] = {
    [sym_comment] = STATE(15),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(93),
    [sym_char_literal] = ACTIONS(93),
    [sym_number] = ACTIONS(95),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(95),
    [anon_sym_satyam] = ACTIONS(95),
    [anon_sym_mithya] = ACTIONS(95),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(95),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(95),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(95),
    [anon_sym_purnanka] = ACTIONS(95),
    [anon_sym_dashamsha] = ACTIONS(95),
    [anon_sym_shunyam] = ACTIONS(95),
    [anon_sym_vakyam] = ACTIONS(95),
    [anon_sym_shreni] = ACTIONS(95),
    [anon_sym_pratijna] = ACTIONS(95),
    [anon_sym_varint] = ACTIONS(95),
    [anon_sym_i8] = ACTIONS(95),
    [anon_sym_i16] = ACTIONS(95),
    [anon_sym_i32] = ACTIONS(95),
    [anon_sym_i64] = ACTIONS(95),
    [anon_sym_u8] = ACTIONS(95),
    [anon_sym_u16] = ACTIONS(95),
    [anon_sym_u32] = ACTIONS(95),
    [anon_sym_u64] = ACTIONS(95),
    [anon_sym_f32] = ACTIONS(95),
    [anon_sym_f64] = ACTIONS(95),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_karyam] = ACTIONS(95),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_mukhyam] = ACTIONS(95),
    [anon_sym_u092eu093eu0928] = ACTIONS(95),
    [anon_sym_mana] = ACTIONS(95),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(95),
    [anon_sym_parivartya] = ACTIONS(95),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_nityam] = ACTIONS(95),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(95),
    [anon_sym_prakara] = ACTIONS(95),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(95),
    [anon_sym_rupam] = ACTIONS(95),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(95),
    [anon_sym_jati] = ACTIONS(95),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(95),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(95),
    [anon_sym_dharma] = ACTIONS(95),
    [anon_sym_dharmah] = ACTIONS(95),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(95),
    [anon_sym_sadhayati] = ACTIONS(95),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(95),
    [anon_sym_vidhi] = ACTIONS(95),
    [anon_sym_u092fu0926u093f] = ACTIONS(95),
    [anon_sym_yadi] = ACTIONS(95),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(95),
    [anon_sym_tarhi] = ACTIONS(95),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(95),
    [anon_sym_anyatha] = ACTIONS(95),
    [anon_sym_else] = ACTIONS(95),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(95),
    [anon_sym_yavat] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(95),
    [anon_sym_prati] = ACTIONS(95),
    [anon_sym_u0905u0928u0941] = ACTIONS(95),
    [anon_sym_anu] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(95),
    [anon_sym_pratigaccha] = ACTIONS(95),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(95),
    [anon_sym_tyaj] = ACTIONS(95),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(95),
    [anon_sym_punah] = ACTIONS(95),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(95),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(95),
    [anon_sym_pariksha] = ACTIONS(95),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(95),
    [anon_sym_raksha] = ACTIONS(95),
    [anon_sym_guard] = ACTIONS(95),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(95),
    [anon_sym_sthagitam] = ACTIONS(95),
    [anon_sym_defer] = ACTIONS(95),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(95),
    [anon_sym_nishchayam] = ACTIONS(95),
    [anon_sym_assert] = ACTIONS(95),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(95),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(95),
    [anon_sym_kshetram] = ACTIONS(95),
    [anon_sym_kshetra] = ACTIONS(95),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(95),
    [anon_sym_asamakalika] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(95),
    [anon_sym_pratikshasva] = ACTIONS(95),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(95),
    [anon_sym_nadi] = ACTIONS(95),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(95),
    [anon_sym_preshaya] = ACTIONS(95),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(95),
    [anon_sym_svikuru] = ACTIONS(95),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(95),
    [anon_sym_samarpana] = ACTIONS(95),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(95),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(95),
    [anon_sym_aayaata] = ACTIONS(95),
    [anon_sym_import] = ACTIONS(95),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(95),
    [anon_sym_bahyam] = ACTIONS(95),
    [anon_sym_extern] = ACTIONS(95),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(95),
    [anon_sym_vaishvikam] = ACTIONS(95),
    [anon_sym_global] = ACTIONS(95),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(95),
    [anon_sym_gupta] = ACTIONS(95),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(95),
    [anon_sym_prakata] = ACTIONS(95),
    [anon_sym_pub] = ACTIONS(95),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(95),
    [anon_sym_namespace] = ACTIONS(95),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(95),
    [anon_sym_mudraya] = ACTIONS(95),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(95),
    [anon_sym_matra] = ACTIONS(95),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(95),
    [anon_sym_visthapanam] = ACTIONS(95),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(95),
    [anon_sym_idam] = ACTIONS(95),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(95),
    [anon_sym_null] = ACTIONS(95),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(95),
    [anon_sym_pratilipi] = ACTIONS(95),
    [anon_sym_copy] = ACTIONS(95),
    [anon_sym_as] = ACTIONS(95),
    [anon_sym_as_BANG] = ACTIONS(93),
    [sym_identifier] = ACTIONS(95),
    [anon_sym_LBRACE] = ACTIONS(93),
    [anon_sym_RBRACE] = ACTIONS(93),
    [sym_operator] = ACTIONS(95),
    [sym_punctuation] = ACTIONS(95),
  },
  [16] = {
    [sym_comment] = STATE(16),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(101),
    [sym_char_literal] = ACTIONS(101),
    [sym_number] = ACTIONS(103),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(103),
    [anon_sym_satyam] = ACTIONS(103),
    [anon_sym_mithya] = ACTIONS(103),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(103),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(103),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(103),
    [anon_sym_purnanka] = ACTIONS(103),
    [anon_sym_dashamsha] = ACTIONS(103),
    [anon_sym_shunyam] = ACTIONS(103),
    [anon_sym_vakyam] = ACTIONS(103),
    [anon_sym_shreni] = ACTIONS(103),
    [anon_sym_pratijna] = ACTIONS(103),
    [anon_sym_varint] = ACTIONS(103),
    [anon_sym_i8] = ACTIONS(103),
    [anon_sym_i16] = ACTIONS(103),
    [anon_sym_i32] = ACTIONS(103),
    [anon_sym_i64] = ACTIONS(103),
    [anon_sym_u8] = ACTIONS(103),
    [anon_sym_u16] = ACTIONS(103),
    [anon_sym_u32] = ACTIONS(103),
    [anon_sym_u64] = ACTIONS(103),
    [anon_sym_f32] = ACTIONS(103),
    [anon_sym_f64] = ACTIONS(103),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_karyam] = ACTIONS(103),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_mukhyam] = ACTIONS(103),
    [anon_sym_u092eu093eu0928] = ACTIONS(103),
    [anon_sym_mana] = ACTIONS(103),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(103),
    [anon_sym_parivartya] = ACTIONS(103),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_nityam] = ACTIONS(103),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(103),
    [anon_sym_prakara] = ACTIONS(103),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(103),
    [anon_sym_rupam] = ACTIONS(103),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(103),
    [anon_sym_jati] = ACTIONS(103),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(103),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(103),
    [anon_sym_dharma] = ACTIONS(103),
    [anon_sym_dharmah] = ACTIONS(103),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(103),
    [anon_sym_sadhayati] = ACTIONS(103),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(103),
    [anon_sym_vidhi] = ACTIONS(103),
    [anon_sym_u092fu0926u093f] = ACTIONS(103),
    [anon_sym_yadi] = ACTIONS(103),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(103),
    [anon_sym_tarhi] = ACTIONS(103),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(103),
    [anon_sym_anyatha] = ACTIONS(103),
    [anon_sym_else] = ACTIONS(103),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(103),
    [anon_sym_yavat] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(103),
    [anon_sym_prati] = ACTIONS(103),
    [anon_sym_u0905u0928u0941] = ACTIONS(103),
    [anon_sym_anu] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(103),
    [anon_sym_pratigaccha] = ACTIONS(103),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(103),
    [anon_sym_tyaj] = ACTIONS(103),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(103),
    [anon_sym_punah] = ACTIONS(103),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(103),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(103),
    [anon_sym_pariksha] = ACTIONS(103),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(103),
    [anon_sym_raksha] = ACTIONS(103),
    [anon_sym_guard] = ACTIONS(103),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(103),
    [anon_sym_sthagitam] = ACTIONS(103),
    [anon_sym_defer] = ACTIONS(103),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(103),
    [anon_sym_nishchayam] = ACTIONS(103),
    [anon_sym_assert] = ACTIONS(103),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(103),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(103),
    [anon_sym_kshetram] = ACTIONS(103),
    [anon_sym_kshetra] = ACTIONS(103),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(103),
    [anon_sym_asamakalika] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(103),
    [anon_sym_pratikshasva] = ACTIONS(103),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(103),
    [anon_sym_nadi] = ACTIONS(103),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(103),
    [anon_sym_preshaya] = ACTIONS(103),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(103),
    [anon_sym_svikuru] = ACTIONS(103),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(103),
    [anon_sym_samarpana] = ACTIONS(103),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(103),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(103),
    [anon_sym_aayaata] = ACTIONS(103),
    [anon_sym_import] = ACTIONS(103),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(103),
    [anon_sym_bahyam] = ACTIONS(103),
    [anon_sym_extern] = ACTIONS(103),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(103),
    [anon_sym_vaishvikam] = ACTIONS(103),
    [anon_sym_global] = ACTIONS(103),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(103),
    [anon_sym_gupta] = ACTIONS(103),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(103),
    [anon_sym_prakata] = ACTIONS(103),
    [anon_sym_pub] = ACTIONS(103),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(103),
    [anon_sym_namespace] = ACTIONS(103),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(103),
    [anon_sym_mudraya] = ACTIONS(103),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(103),
    [anon_sym_matra] = ACTIONS(103),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(103),
    [anon_sym_visthapanam] = ACTIONS(103),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(103),
    [anon_sym_idam] = ACTIONS(103),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(103),
    [anon_sym_null] = ACTIONS(103),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(103),
    [anon_sym_pratilipi] = ACTIONS(103),
    [anon_sym_copy] = ACTIONS(103),
    [anon_sym_as] = ACTIONS(103),
    [anon_sym_as_BANG] = ACTIONS(101),
    [sym_identifier] = ACTIONS(103),
    [anon_sym_LBRACE] = ACTIONS(101),
    [anon_sym_RBRACE] = ACTIONS(101),
    [sym_operator] = ACTIONS(103),
    [sym_punctuation] = ACTIONS(103),
  },
  [17] = {
    [sym_comment] = STATE(17),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(105),
    [sym_char_literal] = ACTIONS(105),
    [sym_number] = ACTIONS(107),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(107),
    [anon_sym_satyam] = ACTIONS(107),
    [anon_sym_mithya] = ACTIONS(107),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(107),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(107),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(107),
    [anon_sym_purnanka] = ACTIONS(107),
    [anon_sym_dashamsha] = ACTIONS(107),
    [anon_sym_shunyam] = ACTIONS(107),
    [anon_sym_vakyam] = ACTIONS(107),
    [anon_sym_shreni] = ACTIONS(107),
    [anon_sym_pratijna] = ACTIONS(107),
    [anon_sym_varint] = ACTIONS(107),
    [anon_sym_i8] = ACTIONS(107),
    [anon_sym_i16] = ACTIONS(107),
    [anon_sym_i32] = ACTIONS(107),
    [anon_sym_i64] = ACTIONS(107),
    [anon_sym_u8] = ACTIONS(107),
    [anon_sym_u16] = ACTIONS(107),
    [anon_sym_u32] = ACTIONS(107),
    [anon_sym_u64] = ACTIONS(107),
    [anon_sym_f32] = ACTIONS(107),
    [anon_sym_f64] = ACTIONS(107),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_karyam] = ACTIONS(107),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_mukhyam] = ACTIONS(107),
    [anon_sym_u092eu093eu0928] = ACTIONS(107),
    [anon_sym_mana] = ACTIONS(107),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(107),
    [anon_sym_parivartya] = ACTIONS(107),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_nityam] = ACTIONS(107),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(107),
    [anon_sym_prakara] = ACTIONS(107),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(107),
    [anon_sym_rupam] = ACTIONS(107),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(107),
    [anon_sym_jati] = ACTIONS(107),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(107),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(107),
    [anon_sym_dharma] = ACTIONS(107),
    [anon_sym_dharmah] = ACTIONS(107),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(107),
    [anon_sym_sadhayati] = ACTIONS(107),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(107),
    [anon_sym_vidhi] = ACTIONS(107),
    [anon_sym_u092fu0926u093f] = ACTIONS(107),
    [anon_sym_yadi] = ACTIONS(107),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(107),
    [anon_sym_tarhi] = ACTIONS(107),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(107),
    [anon_sym_anyatha] = ACTIONS(107),
    [anon_sym_else] = ACTIONS(107),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(107),
    [anon_sym_yavat] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(107),
    [anon_sym_prati] = ACTIONS(107),
    [anon_sym_u0905u0928u0941] = ACTIONS(107),
    [anon_sym_anu] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(107),
    [anon_sym_pratigaccha] = ACTIONS(107),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(107),
    [anon_sym_tyaj] = ACTIONS(107),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(107),
    [anon_sym_punah] = ACTIONS(107),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(107),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(107),
    [anon_sym_pariksha] = ACTIONS(107),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(107),
    [anon_sym_raksha] = ACTIONS(107),
    [anon_sym_guard] = ACTIONS(107),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(107),
    [anon_sym_sthagitam] = ACTIONS(107),
    [anon_sym_defer] = ACTIONS(107),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(107),
    [anon_sym_nishchayam] = ACTIONS(107),
    [anon_sym_assert] = ACTIONS(107),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(107),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(107),
    [anon_sym_kshetram] = ACTIONS(107),
    [anon_sym_kshetra] = ACTIONS(107),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(107),
    [anon_sym_asamakalika] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(107),
    [anon_sym_pratikshasva] = ACTIONS(107),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(107),
    [anon_sym_nadi] = ACTIONS(107),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(107),
    [anon_sym_preshaya] = ACTIONS(107),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(107),
    [anon_sym_svikuru] = ACTIONS(107),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(107),
    [anon_sym_samarpana] = ACTIONS(107),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(107),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(107),
    [anon_sym_aayaata] = ACTIONS(107),
    [anon_sym_import] = ACTIONS(107),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(107),
    [anon_sym_bahyam] = ACTIONS(107),
    [anon_sym_extern] = ACTIONS(107),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(107),
    [anon_sym_vaishvikam] = ACTIONS(107),
    [anon_sym_global] = ACTIONS(107),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(107),
    [anon_sym_gupta] = ACTIONS(107),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(107),
    [anon_sym_prakata] = ACTIONS(107),
    [anon_sym_pub] = ACTIONS(107),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(107),
    [anon_sym_namespace] = ACTIONS(107),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(107),
    [anon_sym_mudraya] = ACTIONS(107),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(107),
    [anon_sym_matra] = ACTIONS(107),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(107),
    [anon_sym_visthapanam] = ACTIONS(107),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(107),
    [anon_sym_idam] = ACTIONS(107),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(107),
    [anon_sym_null] = ACTIONS(107),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(107),
    [anon_sym_pratilipi] = ACTIONS(107),
    [anon_sym_copy] = ACTIONS(107),
    [anon_sym_as] = ACTIONS(107),
    [anon_sym_as_BANG] = ACTIONS(105),
    [sym_identifier] = ACTIONS(107),
    [anon_sym_LBRACE] = ACTIONS(105),
    [anon_sym_RBRACE] = ACTIONS(105),
    [sym_operator] = ACTIONS(107),
    [sym_punctuation] = ACTIONS(107),
  },
  [18] = {
    [sym_comment] = STATE(18),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(97),
    [sym_char_literal] = ACTIONS(97),
    [sym_number] = ACTIONS(99),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(99),
    [anon_sym_satyam] = ACTIONS(99),
    [anon_sym_mithya] = ACTIONS(99),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(99),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(99),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(99),
    [anon_sym_purnanka] = ACTIONS(99),
    [anon_sym_dashamsha] = ACTIONS(99),
    [anon_sym_shunyam] = ACTIONS(99),
    [anon_sym_vakyam] = ACTIONS(99),
    [anon_sym_shreni] = ACTIONS(99),
    [anon_sym_pratijna] = ACTIONS(99),
    [anon_sym_varint] = ACTIONS(99),
    [anon_sym_i8] = ACTIONS(99),
    [anon_sym_i16] = ACTIONS(99),
    [anon_sym_i32] = ACTIONS(99),
    [anon_sym_i64] = ACTIONS(99),
    [anon_sym_u8] = ACTIONS(99),
    [anon_sym_u16] = ACTIONS(99),
    [anon_sym_u32] = ACTIONS(99),
    [anon_sym_u64] = ACTIONS(99),
    [anon_sym_f32] = ACTIONS(99),
    [anon_sym_f64] = ACTIONS(99),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_karyam] = ACTIONS(99),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_mukhyam] = ACTIONS(99),
    [anon_sym_u092eu093eu0928] = ACTIONS(99),
    [anon_sym_mana] = ACTIONS(99),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(99),
    [anon_sym_parivartya] = ACTIONS(99),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_nityam] = ACTIONS(99),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(99),
    [anon_sym_prakara] = ACTIONS(99),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(99),
    [anon_sym_rupam] = ACTIONS(99),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(99),
    [anon_sym_jati] = ACTIONS(99),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(99),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(99),
    [anon_sym_dharma] = ACTIONS(99),
    [anon_sym_dharmah] = ACTIONS(99),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(99),
    [anon_sym_sadhayati] = ACTIONS(99),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(99),
    [anon_sym_vidhi] = ACTIONS(99),
    [anon_sym_u092fu0926u093f] = ACTIONS(99),
    [anon_sym_yadi] = ACTIONS(99),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(99),
    [anon_sym_tarhi] = ACTIONS(99),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(99),
    [anon_sym_anyatha] = ACTIONS(99),
    [anon_sym_else] = ACTIONS(99),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(99),
    [anon_sym_yavat] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(99),
    [anon_sym_prati] = ACTIONS(99),
    [anon_sym_u0905u0928u0941] = ACTIONS(99),
    [anon_sym_anu] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(99),
    [anon_sym_pratigaccha] = ACTIONS(99),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(99),
    [anon_sym_tyaj] = ACTIONS(99),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(99),
    [anon_sym_punah] = ACTIONS(99),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(99),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(99),
    [anon_sym_pariksha] = ACTIONS(99),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(99),
    [anon_sym_raksha] = ACTIONS(99),
    [anon_sym_guard] = ACTIONS(99),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(99),
    [anon_sym_sthagitam] = ACTIONS(99),
    [anon_sym_defer] = ACTIONS(99),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(99),
    [anon_sym_nishchayam] = ACTIONS(99),
    [anon_sym_assert] = ACTIONS(99),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(99),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(99),
    [anon_sym_kshetram] = ACTIONS(99),
    [anon_sym_kshetra] = ACTIONS(99),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(99),
    [anon_sym_asamakalika] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(99),
    [anon_sym_pratikshasva] = ACTIONS(99),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(99),
    [anon_sym_nadi] = ACTIONS(99),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(99),
    [anon_sym_preshaya] = ACTIONS(99),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(99),
    [anon_sym_svikuru] = ACTIONS(99),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(99),
    [anon_sym_samarpana] = ACTIONS(99),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(99),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(99),
    [anon_sym_aayaata] = ACTIONS(99),
    [anon_sym_import] = ACTIONS(99),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(99),
    [anon_sym_bahyam] = ACTIONS(99),
    [anon_sym_extern] = ACTIONS(99),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(99),
    [anon_sym_vaishvikam] = ACTIONS(99),
    [anon_sym_global] = ACTIONS(99),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(99),
    [anon_sym_gupta] = ACTIONS(99),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(99),
    [anon_sym_prakata] = ACTIONS(99),
    [anon_sym_pub] = ACTIONS(99),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(99),
    [anon_sym_namespace] = ACTIONS(99),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(99),
    [anon_sym_mudraya] = ACTIONS(99),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(99),
    [anon_sym_matra] = ACTIONS(99),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(99),
    [anon_sym_visthapanam] = ACTIONS(99),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(99),
    [anon_sym_idam] = ACTIONS(99),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(99),
    [anon_sym_null] = ACTIONS(99),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(99),
    [anon_sym_pratilipi] = ACTIONS(99),
    [anon_sym_copy] = ACTIONS(99),
    [anon_sym_as] = ACTIONS(99),
    [anon_sym_as_BANG] = ACTIONS(97),
    [sym_identifier] = ACTIONS(99),
    [anon_sym_LBRACE] = ACTIONS(97),
    [anon_sym_RBRACE] = ACTIONS(97),
    [sym_operator] = ACTIONS(99),
    [sym_punctuation] = ACTIONS(99),
  },
  [19] = {
    [sym_comment] = STATE(19),
    [ts_builtin_sym_end] = ACTIONS(113),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(113),
    [sym_char_literal] = ACTIONS(113),
    [sym_number] = ACTIONS(115),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(115),
    [anon_sym_satyam] = ACTIONS(115),
    [anon_sym_mithya] = ACTIONS(115),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(115),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(115),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(115),
    [anon_sym_purnanka] = ACTIONS(115),
    [anon_sym_dashamsha] = ACTIONS(115),
    [anon_sym_shunyam] = ACTIONS(115),
    [anon_sym_vakyam] = ACTIONS(115),
    [anon_sym_shreni] = ACTIONS(115),
    [anon_sym_pratijna] = ACTIONS(115),
    [anon_sym_varint] = ACTIONS(115),
    [anon_sym_i8] = ACTIONS(115),
    [anon_sym_i16] = ACTIONS(115),
    [anon_sym_i32] = ACTIONS(115),
    [anon_sym_i64] = ACTIONS(115),
    [anon_sym_u8] = ACTIONS(115),
    [anon_sym_u16] = ACTIONS(115),
    [anon_sym_u32] = ACTIONS(115),
    [anon_sym_u64] = ACTIONS(115),
    [anon_sym_f32] = ACTIONS(115),
    [anon_sym_f64] = ACTIONS(115),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_karyam] = ACTIONS(115),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_mukhyam] = ACTIONS(115),
    [anon_sym_u092eu093eu0928] = ACTIONS(115),
    [anon_sym_mana] = ACTIONS(115),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(115),
    [anon_sym_parivartya] = ACTIONS(115),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_nityam] = ACTIONS(115),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(115),
    [anon_sym_prakara] = ACTIONS(115),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(115),
    [anon_sym_rupam] = ACTIONS(115),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(115),
    [anon_sym_jati] = ACTIONS(115),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(115),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(115),
    [anon_sym_dharma] = ACTIONS(115),
    [anon_sym_dharmah] = ACTIONS(115),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(115),
    [anon_sym_sadhayati] = ACTIONS(115),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(115),
    [anon_sym_vidhi] = ACTIONS(115),
    [anon_sym_u092fu0926u093f] = ACTIONS(115),
    [anon_sym_yadi] = ACTIONS(115),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(115),
    [anon_sym_tarhi] = ACTIONS(115),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(115),
    [anon_sym_anyatha] = ACTIONS(115),
    [anon_sym_else] = ACTIONS(115),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(115),
    [anon_sym_yavat] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(115),
    [anon_sym_prati] = ACTIONS(115),
    [anon_sym_u0905u0928u0941] = ACTIONS(115),
    [anon_sym_anu] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(115),
    [anon_sym_pratigaccha] = ACTIONS(115),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(115),
    [anon_sym_tyaj] = ACTIONS(115),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(115),
    [anon_sym_punah] = ACTIONS(115),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(115),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(115),
    [anon_sym_pariksha] = ACTIONS(115),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(115),
    [anon_sym_raksha] = ACTIONS(115),
    [anon_sym_guard] = ACTIONS(115),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(115),
    [anon_sym_sthagitam] = ACTIONS(115),
    [anon_sym_defer] = ACTIONS(115),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(115),
    [anon_sym_nishchayam] = ACTIONS(115),
    [anon_sym_assert] = ACTIONS(115),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(115),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(115),
    [anon_sym_kshetram] = ACTIONS(115),
    [anon_sym_kshetra] = ACTIONS(115),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(115),
    [anon_sym_asamakalika] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(115),
    [anon_sym_pratikshasva] = ACTIONS(115),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(115),
    [anon_sym_nadi] = ACTIONS(115),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(115),
    [anon_sym_preshaya] = ACTIONS(115),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(115),
    [anon_sym_svikuru] = ACTIONS(115),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(115),
    [anon_sym_samarpana] = ACTIONS(115),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(115),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(115),
    [anon_sym_aayaata] = ACTIONS(115),
    [anon_sym_import] = ACTIONS(115),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_bahyam] = ACTIONS(115),
    [anon_sym_extern] = ACTIONS(115),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(115),
    [anon_sym_vaishvikam] = ACTIONS(115),
    [anon_sym_global] = ACTIONS(115),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(115),
    [anon_sym_gupta] = ACTIONS(115),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(115),
    [anon_sym_prakata] = ACTIONS(115),
    [anon_sym_pub] = ACTIONS(115),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(115),
    [anon_sym_namespace] = ACTIONS(115),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(115),
    [anon_sym_mudraya] = ACTIONS(115),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(115),
    [anon_sym_matra] = ACTIONS(115),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(115),
    [anon_sym_visthapanam] = ACTIONS(115),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(115),
    [anon_sym_idam] = ACTIONS(115),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(115),
    [anon_sym_null] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(115),
    [anon_sym_pratilipi] = ACTIONS(115),
    [anon_sym_copy] = ACTIONS(115),
    [anon_sym_as] = ACTIONS(115),
    [anon_sym_as_BANG] = ACTIONS(113),
    [sym_identifier] = ACTIONS(115),
    [anon_sym_LBRACE] = ACTIONS(113),
    [sym_operator] = ACTIONS(115),
    [sym_punctuation] = ACTIONS(115),
  },
  [20] = {
    [sym_comment] = STATE(20),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(113),
    [sym_char_literal] = ACTIONS(113),
    [sym_number] = ACTIONS(115),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(115),
    [anon_sym_satyam] = ACTIONS(115),
    [anon_sym_mithya] = ACTIONS(115),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(115),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(115),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(115),
    [anon_sym_purnanka] = ACTIONS(115),
    [anon_sym_dashamsha] = ACTIONS(115),
    [anon_sym_shunyam] = ACTIONS(115),
    [anon_sym_vakyam] = ACTIONS(115),
    [anon_sym_shreni] = ACTIONS(115),
    [anon_sym_pratijna] = ACTIONS(115),
    [anon_sym_varint] = ACTIONS(115),
    [anon_sym_i8] = ACTIONS(115),
    [anon_sym_i16] = ACTIONS(115),
    [anon_sym_i32] = ACTIONS(115),
    [anon_sym_i64] = ACTIONS(115),
    [anon_sym_u8] = ACTIONS(115),
    [anon_sym_u16] = ACTIONS(115),
    [anon_sym_u32] = ACTIONS(115),
    [anon_sym_u64] = ACTIONS(115),
    [anon_sym_f32] = ACTIONS(115),
    [anon_sym_f64] = ACTIONS(115),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_karyam] = ACTIONS(115),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_mukhyam] = ACTIONS(115),
    [anon_sym_u092eu093eu0928] = ACTIONS(115),
    [anon_sym_mana] = ACTIONS(115),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(115),
    [anon_sym_parivartya] = ACTIONS(115),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_nityam] = ACTIONS(115),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(115),
    [anon_sym_prakara] = ACTIONS(115),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(115),
    [anon_sym_rupam] = ACTIONS(115),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(115),
    [anon_sym_jati] = ACTIONS(115),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(115),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(115),
    [anon_sym_dharma] = ACTIONS(115),
    [anon_sym_dharmah] = ACTIONS(115),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(115),
    [anon_sym_sadhayati] = ACTIONS(115),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(115),
    [anon_sym_vidhi] = ACTIONS(115),
    [anon_sym_u092fu0926u093f] = ACTIONS(115),
    [anon_sym_yadi] = ACTIONS(115),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(115),
    [anon_sym_tarhi] = ACTIONS(115),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(115),
    [anon_sym_anyatha] = ACTIONS(115),
    [anon_sym_else] = ACTIONS(115),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(115),
    [anon_sym_yavat] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(115),
    [anon_sym_prati] = ACTIONS(115),
    [anon_sym_u0905u0928u0941] = ACTIONS(115),
    [anon_sym_anu] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(115),
    [anon_sym_pratigaccha] = ACTIONS(115),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(115),
    [anon_sym_tyaj] = ACTIONS(115),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(115),
    [anon_sym_punah] = ACTIONS(115),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(115),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(115),
    [anon_sym_pariksha] = ACTIONS(115),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(115),
    [anon_sym_raksha] = ACTIONS(115),
    [anon_sym_guard] = ACTIONS(115),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(115),
    [anon_sym_sthagitam] = ACTIONS(115),
    [anon_sym_defer] = ACTIONS(115),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(115),
    [anon_sym_nishchayam] = ACTIONS(115),
    [anon_sym_assert] = ACTIONS(115),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(115),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(115),
    [anon_sym_kshetram] = ACTIONS(115),
    [anon_sym_kshetra] = ACTIONS(115),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(115),
    [anon_sym_asamakalika] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(115),
    [anon_sym_pratikshasva] = ACTIONS(115),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(115),
    [anon_sym_nadi] = ACTIONS(115),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(115),
    [anon_sym_preshaya] = ACTIONS(115),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(115),
    [anon_sym_svikuru] = ACTIONS(115),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(115),
    [anon_sym_samarpana] = ACTIONS(115),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(115),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(115),
    [anon_sym_aayaata] = ACTIONS(115),
    [anon_sym_import] = ACTIONS(115),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(115),
    [anon_sym_bahyam] = ACTIONS(115),
    [anon_sym_extern] = ACTIONS(115),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(115),
    [anon_sym_vaishvikam] = ACTIONS(115),
    [anon_sym_global] = ACTIONS(115),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(115),
    [anon_sym_gupta] = ACTIONS(115),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(115),
    [anon_sym_prakata] = ACTIONS(115),
    [anon_sym_pub] = ACTIONS(115),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(115),
    [anon_sym_namespace] = ACTIONS(115),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(115),
    [anon_sym_mudraya] = ACTIONS(115),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(115),
    [anon_sym_matra] = ACTIONS(115),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(115),
    [anon_sym_visthapanam] = ACTIONS(115),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(115),
    [anon_sym_idam] = ACTIONS(115),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(115),
    [anon_sym_null] = ACTIONS(115),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(115),
    [anon_sym_pratilipi] = ACTIONS(115),
    [anon_sym_copy] = ACTIONS(115),
    [anon_sym_as] = ACTIONS(115),
    [anon_sym_as_BANG] = ACTIONS(113),
    [sym_identifier] = ACTIONS(115),
    [anon_sym_LBRACE] = ACTIONS(113),
    [anon_sym_RBRACE] = ACTIONS(113),
    [sym_operator] = ACTIONS(115),
    [sym_punctuation] = ACTIONS(115),
  },
  [21] = {
    [sym_comment] = STATE(21),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(109),
    [sym_char_literal] = ACTIONS(109),
    [sym_number] = ACTIONS(111),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(111),
    [anon_sym_satyam] = ACTIONS(111),
    [anon_sym_mithya] = ACTIONS(111),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(111),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(111),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(111),
    [anon_sym_purnanka] = ACTIONS(111),
    [anon_sym_dashamsha] = ACTIONS(111),
    [anon_sym_shunyam] = ACTIONS(111),
    [anon_sym_vakyam] = ACTIONS(111),
    [anon_sym_shreni] = ACTIONS(111),
    [anon_sym_pratijna] = ACTIONS(111),
    [anon_sym_varint] = ACTIONS(111),
    [anon_sym_i8] = ACTIONS(111),
    [anon_sym_i16] = ACTIONS(111),
    [anon_sym_i32] = ACTIONS(111),
    [anon_sym_i64] = ACTIONS(111),
    [anon_sym_u8] = ACTIONS(111),
    [anon_sym_u16] = ACTIONS(111),
    [anon_sym_u32] = ACTIONS(111),
    [anon_sym_u64] = ACTIONS(111),
    [anon_sym_f32] = ACTIONS(111),
    [anon_sym_f64] = ACTIONS(111),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_karyam] = ACTIONS(111),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_mukhyam] = ACTIONS(111),
    [anon_sym_u092eu093eu0928] = ACTIONS(111),
    [anon_sym_mana] = ACTIONS(111),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(111),
    [anon_sym_parivartya] = ACTIONS(111),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_nityam] = ACTIONS(111),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(111),
    [anon_sym_prakara] = ACTIONS(111),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(111),
    [anon_sym_rupam] = ACTIONS(111),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(111),
    [anon_sym_jati] = ACTIONS(111),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(111),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(111),
    [anon_sym_dharma] = ACTIONS(111),
    [anon_sym_dharmah] = ACTIONS(111),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(111),
    [anon_sym_sadhayati] = ACTIONS(111),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(111),
    [anon_sym_vidhi] = ACTIONS(111),
    [anon_sym_u092fu0926u093f] = ACTIONS(111),
    [anon_sym_yadi] = ACTIONS(111),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(111),
    [anon_sym_tarhi] = ACTIONS(111),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(111),
    [anon_sym_anyatha] = ACTIONS(111),
    [anon_sym_else] = ACTIONS(111),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(111),
    [anon_sym_yavat] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(111),
    [anon_sym_prati] = ACTIONS(111),
    [anon_sym_u0905u0928u0941] = ACTIONS(111),
    [anon_sym_anu] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(111),
    [anon_sym_pratigaccha] = ACTIONS(111),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(111),
    [anon_sym_tyaj] = ACTIONS(111),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(111),
    [anon_sym_punah] = ACTIONS(111),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(111),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(111),
    [anon_sym_pariksha] = ACTIONS(111),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(111),
    [anon_sym_raksha] = ACTIONS(111),
    [anon_sym_guard] = ACTIONS(111),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(111),
    [anon_sym_sthagitam] = ACTIONS(111),
    [anon_sym_defer] = ACTIONS(111),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(111),
    [anon_sym_nishchayam] = ACTIONS(111),
    [anon_sym_assert] = ACTIONS(111),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(111),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(111),
    [anon_sym_kshetram] = ACTIONS(111),
    [anon_sym_kshetra] = ACTIONS(111),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(111),
    [anon_sym_asamakalika] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(111),
    [anon_sym_pratikshasva] = ACTIONS(111),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(111),
    [anon_sym_nadi] = ACTIONS(111),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(111),
    [anon_sym_preshaya] = ACTIONS(111),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(111),
    [anon_sym_svikuru] = ACTIONS(111),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(111),
    [anon_sym_samarpana] = ACTIONS(111),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(111),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(111),
    [anon_sym_aayaata] = ACTIONS(111),
    [anon_sym_import] = ACTIONS(111),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(111),
    [anon_sym_bahyam] = ACTIONS(111),
    [anon_sym_extern] = ACTIONS(111),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(111),
    [anon_sym_vaishvikam] = ACTIONS(111),
    [anon_sym_global] = ACTIONS(111),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(111),
    [anon_sym_gupta] = ACTIONS(111),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(111),
    [anon_sym_prakata] = ACTIONS(111),
    [anon_sym_pub] = ACTIONS(111),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(111),
    [anon_sym_namespace] = ACTIONS(111),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(111),
    [anon_sym_mudraya] = ACTIONS(111),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(111),
    [anon_sym_matra] = ACTIONS(111),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(111),
    [anon_sym_visthapanam] = ACTIONS(111),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(111),
    [anon_sym_idam] = ACTIONS(111),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(111),
    [anon_sym_null] = ACTIONS(111),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(111),
    [anon_sym_pratilipi] = ACTIONS(111),
    [anon_sym_copy] = ACTIONS(111),
    [anon_sym_as] = ACTIONS(111),
    [anon_sym_as_BANG] = ACTIONS(109),
    [sym_identifier] = ACTIONS(111),
    [anon_sym_LBRACE] = ACTIONS(109),
    [anon_sym_RBRACE] = ACTIONS(109),
    [sym_operator] = ACTIONS(111),
    [sym_punctuation] = ACTIONS(111),
  },
  [22] = {
    [sym_comment] = STATE(22),
    [aux_sym_comment_token1] = ACTIONS(3),
    [aux_sym_comment_token2] = ACTIONS(5),
    [sym_string_literal] = ACTIONS(89),
    [sym_char_literal] = ACTIONS(89),
    [sym_number] = ACTIONS(91),
    [anon_sym_u0938u0924u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_u092eu093fu0925u094du092fu093e] = ACTIONS(91),
    [anon_sym_satyam] = ACTIONS(91),
    [anon_sym_mithya] = ACTIONS(91),
    [anon_sym_u092au0942u0930u094du0923u093eu0919u094du0915u0903] = ACTIONS(91),
    [anon_sym_u0926u0936u093eu0902u0936u0903] = ACTIONS(91),
    [anon_sym_u0936u0942u0928u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_u0935u093eu0915u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_u0936u094du0930u0947u0923u0940] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093fu091cu094du091eu093e] = ACTIONS(91),
    [anon_sym_purnanka] = ACTIONS(91),
    [anon_sym_dashamsha] = ACTIONS(91),
    [anon_sym_shunyam] = ACTIONS(91),
    [anon_sym_vakyam] = ACTIONS(91),
    [anon_sym_shreni] = ACTIONS(91),
    [anon_sym_pratijna] = ACTIONS(91),
    [anon_sym_varint] = ACTIONS(91),
    [anon_sym_i8] = ACTIONS(91),
    [anon_sym_i16] = ACTIONS(91),
    [anon_sym_i32] = ACTIONS(91),
    [anon_sym_i64] = ACTIONS(91),
    [anon_sym_u8] = ACTIONS(91),
    [anon_sym_u16] = ACTIONS(91),
    [anon_sym_u32] = ACTIONS(91),
    [anon_sym_u64] = ACTIONS(91),
    [anon_sym_f32] = ACTIONS(91),
    [anon_sym_f64] = ACTIONS(91),
    [anon_sym_u0915u093eu0930u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_karyam] = ACTIONS(91),
    [anon_sym_u092eu0941u0916u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_mukhyam] = ACTIONS(91),
    [anon_sym_u092eu093eu0928] = ACTIONS(91),
    [anon_sym_mana] = ACTIONS(91),
    [anon_sym_u092au0930u093fu0935u0930u094du0924u094du092f] = ACTIONS(91),
    [anon_sym_parivartya] = ACTIONS(91),
    [anon_sym_u0928u093fu0924u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_nityam] = ACTIONS(91),
    [anon_sym_u092au094du0930u0915u093eu0930] = ACTIONS(91),
    [anon_sym_prakara] = ACTIONS(91),
    [anon_sym_u0930u0942u092au092eu094d] = ACTIONS(91),
    [anon_sym_rupam] = ACTIONS(91),
    [anon_sym_u091cu093eu0924u093f] = ACTIONS(91),
    [anon_sym_jati] = ACTIONS(91),
    [anon_sym_u0927u0930u094du092e] = ACTIONS(91),
    [anon_sym_u0927u0930u094du092eu0903] = ACTIONS(91),
    [anon_sym_dharma] = ACTIONS(91),
    [anon_sym_dharmah] = ACTIONS(91),
    [anon_sym_u0938u093eu0927u092fu0924u093f] = ACTIONS(91),
    [anon_sym_sadhayati] = ACTIONS(91),
    [anon_sym_u0935u093fu0927u093fu0903] = ACTIONS(91),
    [anon_sym_vidhi] = ACTIONS(91),
    [anon_sym_u092fu0926u093f] = ACTIONS(91),
    [anon_sym_yadi] = ACTIONS(91),
    [anon_sym_u0924u0930u094du0939u093f] = ACTIONS(91),
    [anon_sym_tarhi] = ACTIONS(91),
    [anon_sym_u0905u0928u094du092fu0925u093e] = ACTIONS(91),
    [anon_sym_anyatha] = ACTIONS(91),
    [anon_sym_else] = ACTIONS(91),
    [anon_sym_u092fu093eu0935u0924u094d] = ACTIONS(91),
    [anon_sym_yavat] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093f] = ACTIONS(91),
    [anon_sym_prati] = ACTIONS(91),
    [anon_sym_u0905u0928u0941] = ACTIONS(91),
    [anon_sym_anu] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093fu0917u091au094du091b] = ACTIONS(91),
    [anon_sym_pratigaccha] = ACTIONS(91),
    [anon_sym_u0924u094du092fu091c] = ACTIONS(91),
    [anon_sym_tyaj] = ACTIONS(91),
    [anon_sym_u092au0941u0928u0903] = ACTIONS(91),
    [anon_sym_punah] = ACTIONS(91),
    [anon_sym_u092au0930u0940u0915u094du0937] = ACTIONS(91),
    [anon_sym_u092au0930u0940u0915u094du0937u093eu092eu094d] = ACTIONS(91),
    [anon_sym_pariksha] = ACTIONS(91),
    [anon_sym_u0930u0915u094du0937u093e] = ACTIONS(91),
    [anon_sym_raksha] = ACTIONS(91),
    [anon_sym_guard] = ACTIONS(91),
    [anon_sym_u0938u094du0925u0917u093fu0924u092eu094d] = ACTIONS(91),
    [anon_sym_sthagitam] = ACTIONS(91),
    [anon_sym_defer] = ACTIONS(91),
    [anon_sym_u0928u093fu0936u094du091au092fu092eu094d] = ACTIONS(91),
    [anon_sym_nishchayam] = ACTIONS(91),
    [anon_sym_assert] = ACTIONS(91),
    [anon_sym_u0915u094du0937u0947u0924u094du0930u092eu094d] = ACTIONS(91),
    [anon_sym_u0915u094du0937u0947u0924u094du0930] = ACTIONS(91),
    [anon_sym_kshetram] = ACTIONS(91),
    [anon_sym_kshetra] = ACTIONS(91),
    [anon_sym_u0905u0938u092eu0915u093eu0932u093fu0915] = ACTIONS(91),
    [anon_sym_asamakalika] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u0940u0915u094du0937u0938u094du0935] = ACTIONS(91),
    [anon_sym_pratikshasva] = ACTIONS(91),
    [anon_sym_u0928u093eu0921u0940] = ACTIONS(91),
    [anon_sym_nadi] = ACTIONS(91),
    [anon_sym_u092au094du0930u0947u0937u092f] = ACTIONS(91),
    [anon_sym_preshaya] = ACTIONS(91),
    [anon_sym_u0938u094du0935u0940u0915u0941u0930u0941] = ACTIONS(91),
    [anon_sym_svikuru] = ACTIONS(91),
    [anon_sym_u0938u092eu0930u094du092au0923] = ACTIONS(91),
    [anon_sym_samarpana] = ACTIONS(91),
    [anon_sym_u0906u092fu093eu0924] = ACTIONS(91),
    [anon_sym_u0906u092fu093eu0924u092eu094d] = ACTIONS(91),
    [anon_sym_aayaata] = ACTIONS(91),
    [anon_sym_import] = ACTIONS(91),
    [anon_sym_u092cu093eu0939u094du092fu092eu094d] = ACTIONS(91),
    [anon_sym_bahyam] = ACTIONS(91),
    [anon_sym_extern] = ACTIONS(91),
    [anon_sym_u0935u0948u0936u094du0935u093fu0915u092eu094d] = ACTIONS(91),
    [anon_sym_vaishvikam] = ACTIONS(91),
    [anon_sym_global] = ACTIONS(91),
    [anon_sym_u0917u0941u092au094du0924] = ACTIONS(91),
    [anon_sym_gupta] = ACTIONS(91),
    [anon_sym_u092au094du0930u0915u091f] = ACTIONS(91),
    [anon_sym_prakata] = ACTIONS(91),
    [anon_sym_pub] = ACTIONS(91),
    [anon_sym_u0928u093eu092eu0938u094du0925u093eu0928u092eu094d] = ACTIONS(91),
    [anon_sym_namespace] = ACTIONS(91),
    [anon_sym_u092eu0941u0926u094du0930u092f] = ACTIONS(91),
    [anon_sym_mudraya] = ACTIONS(91),
    [anon_sym_u092eu093eu0924u094du0930u093e] = ACTIONS(91),
    [anon_sym_matra] = ACTIONS(91),
    [anon_sym_u0935u093fu0938u094du0925u093eu092au0928u092eu094d] = ACTIONS(91),
    [anon_sym_visthapanam] = ACTIONS(91),
    [anon_sym_u0907u0926u092eu094d] = ACTIONS(91),
    [anon_sym_idam] = ACTIONS(91),
    [anon_sym_u0930u093fu0915u094du0924u092eu094d] = ACTIONS(91),
    [anon_sym_null] = ACTIONS(91),
    [anon_sym_u092au094du0930u0924u093fu0932u093fu092au093f] = ACTIONS(91),
    [anon_sym_pratilipi] = ACTIONS(91),
    [anon_sym_copy] = ACTIONS(91),
    [anon_sym_as] = ACTIONS(91),
    [anon_sym_as_BANG] = ACTIONS(89),
    [sym_identifier] = ACTIONS(91),
    [anon_sym_LBRACE] = ACTIONS(89),
    [anon_sym_RBRACE] = ACTIONS(89),
    [sym_operator] = ACTIONS(91),
    [sym_punctuation] = ACTIONS(91),
  },
};

static const uint16_t ts_small_parse_table[] = {
  [0] = 4,
    ACTIONS(3), 1,
      aux_sym_comment_token1,
    ACTIONS(5), 1,
      aux_sym_comment_token2,
    ACTIONS(117), 1,
      ts_builtin_sym_end,
    STATE(23), 1,
      sym_comment,
  [13] = 1,
    ACTIONS(119), 1,
      ts_builtin_sym_end,
};

static const uint32_t ts_small_parse_table_map[] = {
  [SMALL_STATE(23)] = 0,
  [SMALL_STATE(24)] = 13,
};

static const TSParseActionEntry ts_parse_actions[] = {
  [0] = {.entry = {.count = 0, .reusable = false}},
  [1] = {.entry = {.count = 1, .reusable = false}}, RECOVER(),
  [3] = {.entry = {.count = 1, .reusable = true}}, SHIFT(24),
  [5] = {.entry = {.count = 1, .reusable = true}}, SHIFT(11),
  [7] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_source_file, 0, 0, 0),
  [9] = {.entry = {.count = 1, .reusable = false}}, SHIFT(11),
  [11] = {.entry = {.count = 1, .reusable = false}}, SHIFT(10),
  [13] = {.entry = {.count = 1, .reusable = false}}, SHIFT(9),
  [15] = {.entry = {.count = 1, .reusable = false}}, SHIFT(12),
  [17] = {.entry = {.count = 1, .reusable = true}}, SHIFT(12),
  [19] = {.entry = {.count = 1, .reusable = true}}, SHIFT(2),
  [21] = {.entry = {.count = 1, .reusable = true}}, SHIFT(18),
  [23] = {.entry = {.count = 1, .reusable = false}}, SHIFT(18),
  [25] = {.entry = {.count = 1, .reusable = false}}, SHIFT(15),
  [27] = {.entry = {.count = 1, .reusable = false}}, SHIFT(22),
  [29] = {.entry = {.count = 1, .reusable = false}}, SHIFT(16),
  [31] = {.entry = {.count = 1, .reusable = true}}, SHIFT(16),
  [33] = {.entry = {.count = 1, .reusable = true}}, SHIFT(8),
  [35] = {.entry = {.count = 1, .reusable = true}}, SHIFT(14),
  [37] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_source_file, 1, 0, 0),
  [39] = {.entry = {.count = 1, .reusable = true}}, SHIFT(19),
  [41] = {.entry = {.count = 1, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0),
  [43] = {.entry = {.count = 2, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(11),
  [46] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(11),
  [49] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(10),
  [52] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(9),
  [55] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(12),
  [58] = {.entry = {.count = 2, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(12),
  [61] = {.entry = {.count = 2, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(2),
  [64] = {.entry = {.count = 2, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(18),
  [67] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(18),
  [70] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(15),
  [73] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(22),
  [76] = {.entry = {.count = 2, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(16),
  [79] = {.entry = {.count = 2, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(16),
  [82] = {.entry = {.count = 2, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 2, 0, 0), SHIFT_REPEAT(8),
  [85] = {.entry = {.count = 1, .reusable = true}}, SHIFT(20),
  [87] = {.entry = {.count = 1, .reusable = true}}, SHIFT(21),
  [89] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_type_name, 1, 0, 0),
  [91] = {.entry = {.count = 1, .reusable = false}}, REDUCE(sym_type_name, 1, 0, 0),
  [93] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_boolean, 1, 0, 0),
  [95] = {.entry = {.count = 1, .reusable = false}}, REDUCE(sym_boolean, 1, 0, 0),
  [97] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym__token, 1, 0, 0),
  [99] = {.entry = {.count = 1, .reusable = false}}, REDUCE(sym__token, 1, 0, 0),
  [101] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_keyword, 1, 0, 0),
  [103] = {.entry = {.count = 1, .reusable = false}}, REDUCE(sym_keyword, 1, 0, 0),
  [105] = {.entry = {.count = 1, .reusable = true}}, REDUCE(aux_sym_source_file_repeat1, 1, 0, 0),
  [107] = {.entry = {.count = 1, .reusable = false}}, REDUCE(aux_sym_source_file_repeat1, 1, 0, 0),
  [109] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_block, 2, 0, 0),
  [111] = {.entry = {.count = 1, .reusable = false}}, REDUCE(sym_block, 2, 0, 0),
  [113] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_block, 3, 0, 0),
  [115] = {.entry = {.count = 1, .reusable = false}}, REDUCE(sym_block, 3, 0, 0),
  [117] = {.entry = {.count = 1, .reusable = true}},  ACCEPT_INPUT(),
  [119] = {.entry = {.count = 1, .reusable = true}}, REDUCE(sym_comment, 1, 0, 0),
};

#ifdef __cplusplus
extern "C" {
#endif
#ifdef TREE_SITTER_HIDE_SYMBOLS
#define TS_PUBLIC
#elif defined(_WIN32)
#define TS_PUBLIC __declspec(dllexport)
#else
#define TS_PUBLIC __attribute__((visibility("default")))
#endif

TS_PUBLIC const TSLanguage *tree_sitter_agni(void) {
  static const TSLanguage language = {
    .version = LANGUAGE_VERSION,
    .symbol_count = SYMBOL_COUNT,
    .alias_count = ALIAS_COUNT,
    .token_count = TOKEN_COUNT,
    .external_token_count = EXTERNAL_TOKEN_COUNT,
    .state_count = STATE_COUNT,
    .large_state_count = LARGE_STATE_COUNT,
    .production_id_count = PRODUCTION_ID_COUNT,
    .field_count = FIELD_COUNT,
    .max_alias_sequence_length = MAX_ALIAS_SEQUENCE_LENGTH,
    .parse_table = &ts_parse_table[0][0],
    .small_parse_table = ts_small_parse_table,
    .small_parse_table_map = ts_small_parse_table_map,
    .parse_actions = ts_parse_actions,
    .symbol_names = ts_symbol_names,
    .symbol_metadata = ts_symbol_metadata,
    .public_symbol_map = ts_symbol_map,
    .alias_map = ts_non_terminal_alias_map,
    .alias_sequences = &ts_alias_sequences[0][0],
    .lex_modes = ts_lex_modes,
    .lex_fn = ts_lex,
    .primary_state_ids = ts_primary_state_ids,
  };
  return &language;
}
#ifdef __cplusplus
}
#endif
