//! Image attachments: the checks that run before a picture or pin is first kept.

#[expect(
    dead_code,
    reason = "no caller until the image import calls the device check (PR #89 and after)"
)]
mod gate;
