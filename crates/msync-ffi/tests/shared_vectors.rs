//! Runs the fixtures in `test-vectors/` against core. The Android app and the web client run copies of
//! the same files, so a value changed here has to be changed there too. See `test-vectors/README.md`.

use std::{collections::BTreeSet, fs, path::Path};

use msync_canon::WorkMatcher;
use msync_ffi::{
    canonicalize_tag_json, compact_sync_ops_json, decode_sync_ops_gzip_base64,
    decrypt_e2e_payload_base64, encode_sync_ops_gzip_base64, parse_chapter_number_json,
    parse_s3_list_objects_keys_json, parse_webdav_hrefs_json, sign_s3_request_json,
};
use serde_json::Value;

const DOMAINS: [&str; 10] = [
    "chapter-number",
    "compaction",
    "manga-key",
    "mse2-envelope",
    "s3-listing",
    "s3-sigv4",
    "sync-op-wire",
    "tag-canonicalization",
    "title-normalization",
    "webdav-listing",
];

fn cases(domain: &str) -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-vectors")
        .join(format!("{domain}.json"));
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["format"].as_i64(), Some(1), "{domain}");
    assert_eq!(doc["domain"].as_str(), Some(domain));
    let cases = doc["cases"].as_array().unwrap().clone();
    assert!(!cases.is_empty(), "{domain} has no cases");
    cases
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

/// `expected` is shared by every implementation. `expectedBy` records a known difference, which has
/// to be a real one: once the values agree the case should move to `expected`.
fn expected(case: &Value) -> &Value {
    let Some(by) = case.get("expectedBy") else {
        return case.get("expected").expect("expected or expectedBy");
    };
    let core = &by["core"];
    let others = by.as_object().unwrap();
    assert!(
        others.values().any(|v| v != core) && case.get("why").is_some(),
        "{} no longer differs, use expected",
        case["id"]
    );
    core
}

fn data(envelope: &str) -> Value {
    let envelope: Value = serde_json::from_str(envelope).unwrap();
    assert_eq!(envelope["ok"].as_bool(), Some(true), "{envelope}");
    envelope["data"].clone()
}

fn check(domain: &str, run: impl Fn(&Value) -> Value) {
    for case in cases(domain) {
        assert_eq!(
            &run(&case["input"]),
            expected(&case),
            "{domain}/{}",
            case["id"]
        );
    }
}

fn through_core(line: &str) -> Value {
    let encoded = data(&encode_sync_ops_gzip_base64(&format!("[{line}]")));
    data(&decode_sync_ops_gzip_base64(text(&encoded)))[0].clone()
}

#[test]
fn every_fixture_file_has_a_test() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-vectors");
    let files: BTreeSet<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".json").map(str::to_owned)
        })
        .collect();
    assert_eq!(files, DOMAINS.map(str::to_owned).into());
}

#[test]
fn title_normalization() {
    check("title-normalization", |input| {
        Value::from(WorkMatcher::normalize_title(text(input)))
    });
}

#[test]
fn tag_canonicalization() {
    check("tag-canonicalization", |input| {
        data(&canonicalize_tag_json(text(input)))
    });
}

#[test]
fn chapter_number() {
    for case in cases("chapter-number") {
        let input = &case["input"];
        let actual = data(&parse_chapter_number_json(
            text(&input["name"]),
            input["sourceNumber"].as_f64(),
        ));
        let want = expected(&case);
        // The fixtures write whole numbers without a fraction, so compare as f64.
        for field in ["volume", "number"] {
            assert_eq!(
                actual[field].as_f64(),
                want[field].as_f64(),
                "{} {field}",
                case["id"]
            );
        }
        assert_eq!(actual["isExtra"], want["isExtra"], "{} isExtra", case["id"]);
    }
}

#[test]
fn s3_sigv4() {
    check("s3-sigv4", |input| {
        data(&sign_s3_request_json(&input.to_string()))["Authorization"].clone()
    });
}

#[test]
fn mse2_envelope() {
    for case in cases("mse2-envelope") {
        let input = &case["input"];
        let envelope: Value = serde_json::from_str(&decrypt_e2e_payload_base64(
            text(&input["passphrase"]),
            "",
            text(&input["envelopeBase64"]),
        ))
        .unwrap();
        match expected(&case).as_str() {
            Some(plaintext) => {
                let bytes = base64_decode(text(&envelope["data"]));
                assert_eq!(bytes, plaintext.as_bytes(), "{}", case["id"]);
            }
            None => assert_eq!(envelope["ok"].as_bool(), Some(false), "{}", case["id"]),
        }
    }
}

fn base64_decode(encoded: &str) -> Vec<u8> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .unwrap()
}

#[test]
fn compaction() {
    check("compaction", |input| {
        let kept = data(&compact_sync_ops_json(&input.to_string()));
        let ids = kept.as_array().unwrap().iter().map(|op| op["opId"].clone());
        Value::from(ids.collect::<Vec<_>>())
    });
}

#[test]
fn sync_op_wire() {
    for case in cases("sync-op-wire") {
        let want: Value = serde_json::from_str(text(&case["coreOutput"])).unwrap();
        assert_eq!(through_core(text(&case["input"])), want, "{}", case["id"]);
        assert_eq!(
            text(&case["kotlinReadsCoreOutputAs"]) == "same",
            case.get("why").is_none(),
            "{} needs a why exactly when Kotlin reads it differently",
            case["id"]
        );
    }
}

#[test]
fn manga_key() {
    check("manga-key", |input| {
        let op = through_core(text(input));
        let manga = &op["manga"];
        Value::from(format!("{}|{}", manga["source"], text(&manga["url"])))
    });
}

#[test]
fn webdav_listing() {
    for case in cases("webdav-listing") {
        let actual = data(&parse_webdav_hrefs_json(text(&case["input"]["xml"])));
        assert_eq!(actual, case["coreHrefs"], "{}", case["id"]);
    }
}

#[test]
fn s3_listing() {
    for case in cases("s3-listing") {
        let actual = data(&parse_s3_list_objects_keys_json(text(
            &case["input"]["xml"],
        )));
        assert_eq!(actual, case["coreKeys"], "{}", case["id"]);
    }
}
