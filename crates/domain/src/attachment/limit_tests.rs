use serde_json::json;

use super::{AttachmentError, AttachmentRecord};

fn check_of(bytes: u64) -> Result<(), AttachmentError> {
    let plain = json!({"state": "live", "id": "1pj6se48sc43j6kvzvt5g08jrt", "name": "Map",
        "mime": "image/png", "width": 1, "height": 1, "bytes": bytes, "sha256": "a".repeat(64)});
    let Ok(AttachmentRecord::Live(live)) = AttachmentRecord::read(plain.to_string().as_bytes())
    else {
        return Err(AttachmentError::NotARecord);
    };
    live.check()
}

#[test]
fn a_picture_may_take_8_mib_and_not_a_byte_more() {
    assert_eq!(check_of(8_388_608), Ok(()), "exactly 8 MiB");
    assert_eq!(
        check_of(8_388_609),
        Err(AttachmentError::Limit("the picture is over 8 MiB")),
        "one byte more"
    );
}
