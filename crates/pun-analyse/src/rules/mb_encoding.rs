//! Return type provider for the mbstring functions that take an encoding, a port of PHPStan's
//! MbFunctionsReturnTypeExtension.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::get_bool;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_string;
use mago_codex::ttype::get_true;
use mago_codex::ttype::union::TUnion;

use mago_analyzer::plugin::context::InvocationInfo;
use mago_analyzer::plugin::context::ProviderContext;
use mago_analyzer::plugin::provider::Provider;
use mago_analyzer::plugin::provider::ProviderMeta;
use mago_analyzer::plugin::provider::function::FunctionReturnTypeProvider;
use mago_analyzer::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "pun-mb-encoding",
    "pun",
    "PHPStan's return types of the mbstring functions that take an encoding",
);

/// An unsupported encoding throws from PHP 8 (PhpVersion::throwsOnInvalidMbStringEncoding()).
pub(super) struct MbEncoding {
    pub(super) php_version: u32,
}

impl Provider for MbEncoding {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

/// `mb_list_encodings()` and their `mb_encoding_aliases()`, upper-cased, on PHP 8.5, without `PASS` and its alias
/// `NONE`, which PHP 8 no longer supports (MbFunctionsReturnTypeExtensionTrait::getSupportedEncodings()).
const SUPPORTED_ENCODINGS: [&[u8]; 204] = [
    b"7BIT",
    b"8BIT",
    b"ANSI_X3.4-1968",
    b"ANSI_X3.4-1986",
    b"ARABIC",
    b"ARMSCII-8",
    b"ARMSCII8",
    b"ASCII",
    b"BASE64",
    b"BIG-5",
    b"BIG-FIVE",
    b"BIGFIVE",
    b"BINARY",
    b"BYTE2BE",
    b"BYTE2LE",
    b"BYTE4BE",
    b"BYTE4LE",
    b"CN-BIG5",
    b"CN-GB",
    b"CP-1251",
    b"CP-1254",
    b"CP-850",
    b"CP-866",
    b"CP-936",
    b"CP1251",
    b"CP1252",
    b"CP1254",
    b"CP367",
    b"CP50220",
    b"CP50220-RAW",
    b"CP50220RAW",
    b"CP50221",
    b"CP50222",
    b"CP51932",
    b"CP850",
    b"CP866",
    b"CP932",
    b"CP936",
    b"CP949",
    b"CP950",
    b"CSASCII",
    b"CYRILLIC",
    b"EUC",
    b"EUC-CN",
    b"EUC-JP",
    b"EUC-JP-2004",
    b"EUC-KR",
    b"EUC-TW",
    b"EUCCN",
    b"EUCJP",
    b"EUCJP-MS",
    b"EUCJP-OPEN",
    b"EUCJP-WIN",
    b"EUCKR",
    b"EUCTW",
    b"EUC_CN",
    b"EUC_JP",
    b"EUC_JP-2004",
    b"EUC_KR",
    b"EUC_TW",
    b"GB-18030",
    b"GB-18030-2000",
    b"GB18030",
    b"GB18030-2022",
    b"GB2312",
    b"GBK",
    b"GREEK",
    b"HEBREW",
    b"HTML",
    b"HTML-ENTITIES",
    b"HZ",
    b"IBM-367",
    b"IBM-850",
    b"IBM-866",
    b"IBM367",
    b"IBM850",
    b"IBM866",
    b"ISO-10646-UCS-2",
    b"ISO-10646-UCS-4",
    b"ISO-2022-JP",
    b"ISO-2022-JP-2004",
    b"ISO-2022-JP-KDDI",
    b"ISO-2022-JP-MOBILE#KDDI",
    b"ISO-2022-JP-MS",
    b"ISO-2022-KR",
    b"ISO-8859-1",
    b"ISO-8859-10",
    b"ISO-8859-13",
    b"ISO-8859-14",
    b"ISO-8859-15",
    b"ISO-8859-16",
    b"ISO-8859-2",
    b"ISO-8859-3",
    b"ISO-8859-4",
    b"ISO-8859-5",
    b"ISO-8859-6",
    b"ISO-8859-7",
    b"ISO-8859-8",
    b"ISO-8859-9",
    b"ISO-IR-6",
    b"ISO2022JPMS",
    b"ISO646-US",
    b"ISO8859-1",
    b"ISO8859-10",
    b"ISO8859-13",
    b"ISO8859-14",
    b"ISO8859-15",
    b"ISO8859-16",
    b"ISO8859-2",
    b"ISO8859-3",
    b"ISO8859-4",
    b"ISO8859-5",
    b"ISO8859-6",
    b"ISO8859-7",
    b"ISO8859-8",
    b"ISO8859-9",
    b"ISO_646.IRV:1991",
    b"JIS",
    b"JIS-MS",
    b"KOI8-R",
    b"KOI8-U",
    b"KOI8R",
    b"KOI8U",
    b"LATIN1",
    b"LATIN2",
    b"LATIN3",
    b"LATIN4",
    b"LATIN5",
    b"LATIN6",
    b"LATIN8",
    b"MACJAPANESE",
    b"MS932",
    b"MS_KANJI",
    b"MUTF-7",
    b"QPRINT",
    b"QUOTED-PRINTABLE",
    b"SHIFT-JIS",
    b"SHIFT_JIS-2004",
    b"SHIFT_JIS-IMODE",
    b"SHIFT_JIS-KDDI",
    b"SHIFT_JIS-SOFTBANK",
    b"SJIS",
    b"SJIS-2004",
    b"SJIS-DOCOMO",
    b"SJIS-KDDI",
    b"SJIS-MAC",
    b"SJIS-MOBILE#DOCOMO",
    b"SJIS-MOBILE#KDDI",
    b"SJIS-MOBILE#SOFTBANK",
    b"SJIS-MS",
    b"SJIS-OPEN",
    b"SJIS-SOFTBANK",
    b"SJIS-WIN",
    b"SJIS2004",
    b"UCS-2",
    b"UCS-2BE",
    b"UCS-2LE",
    b"UCS-4",
    b"UCS-4BE",
    b"UCS-4LE",
    b"UCS2",
    b"UCS4",
    b"UHC",
    b"UNICODE",
    b"US",
    b"US-ASCII",
    b"UTF-16",
    b"UTF-16BE",
    b"UTF-16LE",
    b"UTF-32",
    b"UTF-32BE",
    b"UTF-32LE",
    b"UTF-7",
    b"UTF-8",
    b"UTF-8-DOCOMO",
    b"UTF-8-KDDI",
    b"UTF-8-MOBILE#DOCOMO",
    b"UTF-8-MOBILE#KDDI",
    b"UTF-8-MOBILE#KDDI-A",
    b"UTF-8-MOBILE#KDDI-B",
    b"UTF-8-MOBILE#SOFTBANK",
    b"UTF-8-SOFTBANK",
    b"UTF16",
    b"UTF32",
    b"UTF7",
    b"UTF7-IMAP",
    b"UTF8",
    b"UTF8-DOCOMO",
    b"UTF8-KDDI",
    b"UTF8-SOFTBANK",
    b"UUENCODE",
    b"WINDOWS-1251",
    b"WINDOWS-1252",
    b"WINDOWS-1254",
    b"WINDOWS-31J",
    b"X-EUC-CN",
    b"X-EUC-JP",
    b"X-EUC-KR",
    b"X-EUC-TW",
    b"X-MAC-JAPANESE",
    b"X-SJIS",
    b"X-SJIS-EMOJI-DOCOMO",
    b"X-SJIS-EMOJI-KDDI",
    b"X-SJIS-EMOJI-SOFTBANK",
];

impl FunctionReturnTypeProvider for MbEncoding {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[
            b"mb_http_output",
            b"mb_regex_encoding",
            b"mb_internal_encoding",
            b"mb_encoding_aliases",
            b"mb_chr",
            b"mb_ord",
        ])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let name = invocation.function_name().to_ascii_lowercase();
        // `$encodingPositionMap`, and the declared return type without its `false` (or `bool`), `None` for
        // `mb_encoding_aliases()`'s `list<non-falsy-string>`, which has none
        let (position, without_false, is_string_or_bool) = match name.as_str() {
            "mb_chr" => (2, Some(get_string()), false),
            "mb_ord" => (2, Some(get_int()), false),
            "mb_encoding_aliases" => (1, None, false),
            _ => (1, Some(get_string()), true),
        };

        let Some(encoding) = invocation.get_argument(position - 1, &[b"encoding"]) else {
            return without_false;
        };

        // `getConstantStrings()`: every part of the type must be a literal string
        let encoding = context.get_expression_type(encoding)?;
        let mut results = vec![];
        for atomic in encoding.types.iter() {
            let TAtomic::Scalar(scalar) = atomic else {
                results.clear();
                break;
            };
            let Some(value) = scalar.get_known_literal_string_value() else {
                results.clear();
                break;
            };
            let supported = SUPPORTED_ENCODINGS.contains(&value.to_ascii_uppercase().as_slice());
            if !results.contains(&supported) {
                results.push(supported);
            }
        }

        if is_string_or_bool {
            return Some(match results.as_slice() {
                [true] => get_true(),
                [false] => get_false(),
                _ => get_bool(),
            });
        }

        match results.as_slice() {
            [false] if self.php_version >= 80000 => Some(get_never()),
            [false] => Some(get_false()),
            [true] => without_false,
            _ => None,
        }
    }
}
