//! Which downloads Dropbox caps: an image blob's largest envelope, nothing else.

use super::download_cap;

#[test]
fn only_blob_downloads_get_the_blob_cap() {
    let blob = format!("blobs/{:026}.wa", 1);
    let cap = u64::try_from(wa_vault::envelope_max(wa_vault::ObjectKind::Blob)).unwrap();
    assert_eq!(download_cap(&blob), Some(cap), "a blob is capped");
    assert!(cap > 16 << 20 && cap < 17 << 20, "about 16.5 MiB: {cap}");
    assert_eq!(
        download_cap(&format!("v2/{blob}")),
        Some(cap),
        "as Dropbox names it"
    );
    assert_eq!(
        download_cap("vault.json"),
        None,
        "the header keeps today's limit"
    );
    assert_eq!(
        download_cap(&format!("pages/{:026}.wa", 1)),
        None,
        "pages too"
    );
}
