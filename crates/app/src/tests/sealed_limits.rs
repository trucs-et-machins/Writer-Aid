//! Refusals of the sealed inbox (ADR 0030): no vault, no key file, blank text, text over
//! 100 000 characters, and 500 waiting captures. A refusal never drops a capture.

use std::fs;

use wa_api::{ApiError, SealedInbox};

use super::join::unlock;
use super::sealed::{captures, key_file, lock, seal, titles, waiting, was_files};
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

#[test]
fn without_a_vault_a_seal_is_refused() {
    let device = Device::new(Fence::Dev);
    assert_eq!(seal(&device, "An idea"), Err(ApiError::NoVault));
    assert_eq!(
        waiting(&device),
        SealedInbox {
            ready: false,
            waiting: 0,
            unreadable: 0,
            damaged: 0,
        }
    );
}

#[test]
fn locked_without_a_key_file_a_seal_is_refused() {
    let (device, _words) = Device::created();
    lock(&device);
    fs::remove_file(key_file(&device)).unwrap();
    assert_eq!(seal(&device, "An idea"), Err(ApiError::Locked));
    assert!(was_files(&device).is_empty(), "nothing was written");
    assert!(!waiting(&device).ready, "no key file, not ready");
}

#[test]
fn blank_text_is_refused_and_nothing_waits() {
    let (device, _words) = Device::created();
    lock(&device);
    for blank in ["", " ", "\n\t \r\n"] {
        let refused = seal(&device, blank);
        assert!(matches!(refused, Err(ApiError::Invalid(_))), "{blank:?}");
    }
    assert_eq!(waiting(&device).waiting, 0);
}

#[test]
fn text_over_100_000_characters_is_refused_and_the_limit_is_kept_whole() {
    let (device, _words) = Device::created();
    lock(&device);
    let over = "a".repeat(100_001);
    assert!(matches!(seal(&device, &over), Err(ApiError::Invalid(_))));
    let over_accented = "é".repeat(100_001);
    assert!(matches!(
        seal(&device, &over_accented),
        Err(ApiError::Invalid(_))
    ));
    assert_eq!(waiting(&device).waiting, 0, "both refused, none written");
    let limit = "é".repeat(100_000);
    assert_eq!(seal(&device, &limit).unwrap().waiting, 1);
    unlock(&device, PASSPHRASE).unwrap();
    let inbox = captures(&device);
    assert_eq!(inbox.len(), 1);
    let view = device.ask(&wa_api::GetPage { id: inbox[0].id }).unwrap();
    assert_eq!(view.page.body, limit, "kept whole, never cut");
}

#[test]
fn five_hundred_waiting_refuse_the_next_and_drop_none() {
    let (device, _words) = Device::created();
    lock(&device);
    for n in 0..500 {
        seal(&device, &format!("Capture {n}")).unwrap();
    }
    let refused = seal(&device, "Capture 500");
    assert!(
        matches!(&refused, Err(ApiError::Invalid(message)) if !message.is_empty()),
        "{refused:?}"
    );
    assert_eq!(
        waiting(&device),
        SealedInbox {
            ready: true,
            waiting: 500,
            unreadable: 0,
            damaged: 0,
        }
    );
    assert_eq!(was_files(&device).len(), 500, "no file dropped");
    unlock(&device, PASSPHRASE).unwrap();
    let mut found = titles(&device);
    found.sort();
    let mut expected: Vec<String> = (0..500).map(|n| format!("Capture {n}")).collect();
    expected.sort();
    assert_eq!(found, expected, "every capture is filed, none dropped");
}
