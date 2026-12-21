//! Regression tests ensuring malformed/adversarial NFO XML payloads never panic (`Subphase 7.1.1`).

use umh_media::nfo::parse_nfo;

#[test]
fn malformed_and_adversarial_nfo_xml_never_panics() {
    let adversarial_inputs = [
        "",
        "<<<>>><<>>",
        "<movie><title>Unclosed",
        "</movie></movie></movie>",
        "<movie><title>\0null\0bytes</title><year>not-a-year</year></movie>",
        &format!("{}payload{}", "<a>".repeat(256), "</b>".repeat(256)),
    ];

    for payload in adversarial_inputs {
        let _ = parse_nfo(payload);
    }
}
