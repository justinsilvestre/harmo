use harmo_cli::view::base64::encode;

#[test]
fn encodes_the_rfc_4648_test_vectors() {
    let encoded: Vec<String> =
        ["", "f", "fo", "foo", "foob", "fooba"].iter().map(|s| encode(s.as_bytes())).collect();
    assert_eq!(encoded, ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE="]);
}
