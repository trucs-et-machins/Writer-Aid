//! What each sync place is called, as a title and inside a sentence.

use wa_api::RemoteKind;

/// The place as a title.
pub const fn title(place: RemoteKind) -> &'static str {
    match place {
        RemoteKind::None => "Not syncing",
        RemoteKind::Folder => "A sync folder",
        RemoteKind::Dropbox => "Dropbox",
        RemoteKind::Nextcloud => "Nextcloud",
        RemoteKind::Koofr => "Koofr",
        RemoteKind::WebDav => "Another WebDAV service",
    }
}

/// The place inside a sentence, as in "Your vault stays safe in …".
pub const fn in_words(place: RemoteKind) -> &'static str {
    match place {
        RemoteKind::None => "no other place",
        RemoteKind::Folder => "your sync folder",
        RemoteKind::Dropbox => "Dropbox",
        RemoteKind::Nextcloud => "Nextcloud",
        RemoteKind::Koofr => "Koofr",
        RemoteKind::WebDav => "your WebDAV service",
    }
}

/// The heading over the form that connects the place.
pub const fn connect(place: RemoteKind) -> &'static str {
    match place {
        RemoteKind::None => "Sync",
        RemoteKind::Folder => "Sync with a folder",
        RemoteKind::Dropbox => "Connect Dropbox",
        RemoteKind::Nextcloud => "Connect Nextcloud",
        RemoteKind::Koofr => "Connect Koofr",
        RemoteKind::WebDav => "Connect another WebDAV service",
    }
}

/// The heading over the form that connects it again.
pub const fn connect_again(place: RemoteKind) -> &'static str {
    match place {
        RemoteKind::None => "Sync",
        RemoteKind::Folder => "Connect the folder again",
        RemoteKind::Dropbox => "Connect Dropbox again",
        RemoteKind::Nextcloud => "Connect Nextcloud again",
        RemoteKind::Koofr => "Connect Koofr again",
        RemoteKind::WebDav => "Connect your WebDAV service again",
    }
}

/// `text` with a capital first letter.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|first| first.to_uppercase().to_string());
    format!("{}{}", first.unwrap_or_default(), chars.as_str())
}
