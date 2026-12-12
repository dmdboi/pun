//! `curl_getinfo()` return type provider, a port of PHPStan's CurlGetinfoFunctionDynamicReturnTypeExtension.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::KnownItems;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_float;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_keyed_array;
use mago_codex::ttype::get_list;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_string;
use mago_codex::ttype::union::TUnion;
use mago_word::Word;

use mago_analyzer::plugin::context::InvocationInfo;
use mago_analyzer::plugin::context::ProviderContext;
use mago_analyzer::plugin::provider::Provider;
use mago_analyzer::plugin::provider::ProviderMeta;
use mago_analyzer::plugin::provider::function::FunctionReturnTypeProvider;
use mago_analyzer::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "pun-curl-getinfo",
    "pun",
    "PHPStan's curl_getinfo() return type",
);

pub(super) struct CurlGetinfo;

impl Provider for CurlGetinfo {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

#[derive(Clone, Copy)]
enum Info {
    String,
    Int,
    Float,
    StringOrFalse,
    StringOrNull,
    IntOrFalse,
    StringList,
    NestedArrayList,
    Mixed,
}

impl Info {
    fn to_union(self) -> TUnion {
        let or = |mut union: TUnion, other: TAtomic| {
            union.types.to_mut().push(other);
            union
        };
        match self {
            Info::String => get_string(),
            Info::Int => get_int(),
            Info::Float => get_float(),
            Info::StringOrFalse => or(get_string(), get_false().get_single_owned()),
            Info::StringOrNull => or(get_string(), TAtomic::Null),
            Info::IntOrFalse => or(get_int(), get_false().get_single_owned()),
            Info::StringList => get_list(get_string()),
            Info::NestedArrayList => get_list(get_keyed_array(get_string(), get_string())),
            Info::Mixed => get_mixed(),
        }
    }
}

/// `componentTypesPairedConstants`: each `CURLINFO_*` constant's value (from Pun's PHP symbols) and its type.
/// `CURLINFO_SIZE_DELIVERED` is left out because the symbols do not define it.
const OPTIONS: [(i64, Info); 73] = [
    (1048577, Info::String),          // CURLINFO_EFFECTIVE_URL
    (2097166, Info::Int),             // CURLINFO_FILETIME
    (3145731, Info::Float),           // CURLINFO_TOTAL_TIME
    (3145732, Info::Float),           // CURLINFO_NAMELOOKUP_TIME
    (3145733, Info::Float),           // CURLINFO_CONNECT_TIME
    (3145734, Info::Float),           // CURLINFO_PRETRANSFER_TIME
    (3145745, Info::Float),           // CURLINFO_STARTTRANSFER_TIME
    (2097172, Info::Int),             // CURLINFO_REDIRECT_COUNT
    (3145747, Info::Float),           // CURLINFO_REDIRECT_TIME
    (1048607, Info::StringOrFalse),   // CURLINFO_REDIRECT_URL
    (1048608, Info::String),          // CURLINFO_PRIMARY_IP
    (2097192, Info::Int),             // CURLINFO_PRIMARY_PORT
    (1048617, Info::String),          // CURLINFO_LOCAL_IP
    (2097194, Info::Int),             // CURLINFO_LOCAL_PORT
    (3145735, Info::Float),           // CURLINFO_SIZE_UPLOAD
    (3145736, Info::Float),           // CURLINFO_SIZE_DOWNLOAD
    (3145737, Info::Float),           // CURLINFO_SPEED_DOWNLOAD
    (3145738, Info::Float),           // CURLINFO_SPEED_UPLOAD
    (2097163, Info::Int),             // CURLINFO_HEADER_SIZE
    (2, Info::StringOrFalse),         // CURLINFO_HEADER_OUT
    (2097164, Info::Int),             // CURLINFO_REQUEST_SIZE
    (2097165, Info::Int),             // CURLINFO_SSL_VERIFYRESULT
    (3145743, Info::Float),           // CURLINFO_CONTENT_LENGTH_DOWNLOAD
    (3145744, Info::Float),           // CURLINFO_CONTENT_LENGTH_UPLOAD
    (1048594, Info::StringOrFalse),   // CURLINFO_CONTENT_TYPE
    (1048597, Info::Mixed),           // CURLINFO_PRIVATE
    (2097154, Info::Int),             // CURLINFO_RESPONSE_CODE
    (2097154, Info::Int),             // CURLINFO_HTTP_CODE
    (2097174, Info::Int),             // CURLINFO_HTTP_CONNECTCODE
    (2097175, Info::Int),             // CURLINFO_HTTPAUTH_AVAIL
    (2097176, Info::Int),             // CURLINFO_PROXYAUTH_AVAIL
    (2097177, Info::Int),             // CURLINFO_OS_ERRNO
    (2097178, Info::Int),             // CURLINFO_NUM_CONNECTS
    (4194331, Info::StringList),      // CURLINFO_SSL_ENGINES
    (4194332, Info::StringList),      // CURLINFO_COOKIELIST
    (1048606, Info::StringOrFalse),   // CURLINFO_FTP_ENTRY_PATH
    (3145761, Info::Float),           // CURLINFO_APPCONNECT_TIME
    (4194338, Info::NestedArrayList), // CURLINFO_CERTINFO
    (2097187, Info::Int),             // CURLINFO_CONDITION_UNMET
    (2097189, Info::Int),             // CURLINFO_RTSP_CLIENT_CSEQ
    (2097191, Info::Int),             // CURLINFO_RTSP_CSEQ_RECV
    (2097190, Info::Int),             // CURLINFO_RTSP_SERVER_CSEQ
    (1048612, Info::StringOrFalse),   // CURLINFO_RTSP_SESSION_ID
    (2097198, Info::Int),             // CURLINFO_HTTP_VERSION
    (2097200, Info::Int),             // CURLINFO_PROTOCOL
    (2097199, Info::Int),             // CURLINFO_PROXY_SSL_VERIFYRESULT
    (1048625, Info::String),          // CURLINFO_SCHEME
    (6291471, Info::Int),             // CURLINFO_CONTENT_LENGTH_DOWNLOAD_T
    (6291472, Info::Int),             // CURLINFO_CONTENT_LENGTH_UPLOAD_T
    (6291464, Info::Int),             // CURLINFO_SIZE_DOWNLOAD_T
    (6291463, Info::Int),             // CURLINFO_SIZE_UPLOAD_T
    (6291465, Info::Int),             // CURLINFO_SPEED_DOWNLOAD_T
    (6291466, Info::Int),             // CURLINFO_SPEED_UPLOAD_T
    (6291512, Info::Int),             // CURLINFO_APPCONNECT_TIME_T
    (6291508, Info::Int),             // CURLINFO_CONNECT_TIME_T
    (6291470, Info::Int),             // CURLINFO_FILETIME_T
    (6291507, Info::Int),             // CURLINFO_NAMELOOKUP_TIME_T
    (6291509, Info::Int),             // CURLINFO_PRETRANSFER_TIME_T
    (6291511, Info::Int),             // CURLINFO_REDIRECT_TIME_T
    (6291510, Info::Int),             // CURLINFO_STARTTRANSFER_TIME_T
    (6291506, Info::Int),             // CURLINFO_TOTAL_TIME_T
    (1048634, Info::String),          // CURLINFO_EFFECTIVE_METHOD
    (2097211, Info::Int),             // CURLINFO_PROXY_ERROR
    (1048636, Info::StringOrFalse),   // CURLINFO_REFERER
    (6291513, Info::Int),             // CURLINFO_RETRY_AFTER
    (1048637, Info::StringOrFalse),   // CURLINFO_CAINFO
    (1048638, Info::StringOrFalse),   // CURLINFO_CAPATH
    (6291523, Info::IntOrFalse),      // CURLINFO_POSTTRANSFER_TIME_T
    (6291521, Info::IntOrFalse),      // CURLINFO_QUEUE_TIME_T
    (2097218, Info::IntOrFalse),      // CURLINFO_USED_PROXY
    (2097221, Info::IntOrFalse),      // CURLINFO_HTTPAUTH_USED
    (2097222, Info::IntOrFalse),      // CURLINFO_PROXYAUTH_USED
    (6291520, Info::IntOrFalse),      // CURLINFO_CONN_ID
];

/// `componentTypesPairedStrings`: the keys of the array that `curl_getinfo()` returns without an option.
const COMPONENTS: [(&str, Info); 48] = [
    ("url", Info::String),
    ("content_type", Info::StringOrNull),
    ("http_code", Info::Int),
    ("header_size", Info::Int),
    ("request_size", Info::Int),
    ("filetime", Info::Int),
    ("ssl_verify_result", Info::Int),
    ("redirect_count", Info::Int),
    ("total_time", Info::Float),
    ("namelookup_time", Info::Float),
    ("connect_time", Info::Float),
    ("pretransfer_time", Info::Float),
    ("size_upload", Info::Float),
    ("size_download", Info::Float),
    ("size_delivered", Info::Int),
    ("speed_download", Info::Float),
    ("speed_upload", Info::Float),
    ("download_content_length", Info::Float),
    ("upload_content_length", Info::Float),
    ("starttransfer_time", Info::Float),
    ("redirect_time", Info::Float),
    ("redirect_url", Info::String),
    ("primary_ip", Info::String),
    ("certinfo", Info::NestedArrayList),
    ("primary_port", Info::Int),
    ("local_ip", Info::String),
    ("local_port", Info::Int),
    ("http_version", Info::Int),
    ("protocol", Info::Int),
    ("ssl_verifyresult", Info::Int),
    ("scheme", Info::String),
    ("appconnect_time_us", Info::Int),
    ("queue_time_us", Info::Int),
    ("connect_time_us", Info::Int),
    ("namelookup_time_us", Info::Int),
    ("pretransfer_time_us", Info::Int),
    ("redirect_time_us", Info::Int),
    ("starttransfer_time_us", Info::Int),
    ("posttransfer_time_us", Info::Int),
    ("total_time_us", Info::Int),
    ("request_header", Info::String),
    ("effective_method", Info::String),
    ("capath", Info::String),
    ("cainfo", Info::String),
    ("used_proxy", Info::Int),
    ("httpauth_used", Info::Int),
    ("proxyauth_used", Info::Int),
    ("conn_id", Info::Int),
];

impl FunctionReturnTypeProvider for CurlGetinfo {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"curl_getinfo")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        invocation.get_argument(0, &[b"handle"])?;
        let Some(option) = invocation.get_argument(1, &[b"option"]) else {
            return Some(all_components());
        };
        let option = context.get_expression_type(option)?;
        // A component that may be null, or is not one known int, returns every component.
        let value = match option.types.as_ref() {
            [TAtomic::Scalar(TScalar::Integer(integer))] => integer.get_literal_value(),
            _ => None,
        };
        let Some(value) = value else {
            return Some(all_components());
        };

        Some(
            OPTIONS
                .iter()
                .find(|(option, _)| *option == value)
                .map_or_else(get_false, |(_, info)| info.to_union()),
        )
    }
}

/// `createAllComponentsReturnType()`: the benevolent `(array{...}|false)`.
fn all_components() -> TUnion {
    let known_items: KnownItems = COMPONENTS
        .iter()
        .map(|(key, info)| (ArrayKey::String(Word::from(*key)), (false, info.to_union())))
        .collect();
    let mut union = TUnion::from_vec(vec![
        get_false().get_single_owned(),
        TAtomic::Array(TArray::Keyed(
            TKeyedArray::new().with_known_items(known_items),
        )),
    ]);
    union.set_ignore_nullable_issues(true);
    union.set_ignore_falsable_issues(true);
    union
}
