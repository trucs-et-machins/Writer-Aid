//! What each sync place is called, as a title and inside a sentence.

use wa_api::RemoteKind;

use crate::backend;

/// The place as a title.
pub fn title(place: RemoteKind) -> &'static str {
    title_on(place, backend::phone_folders())
}

/// [`title`], for a phone or a computer.
pub const fn title_on(place: RemoteKind, phone: bool) -> &'static str {
    match place {
        RemoteKind::None => "Not syncing",
        RemoteKind::Folder if phone => "Folder on this phone",
        RemoteKind::Folder => "A sync folder",
        RemoteKind::Dropbox => "Dropbox",
        RemoteKind::Nextcloud => "Nextcloud",
        RemoteKind::Koofr => "Koofr",
        RemoteKind::WebDav => "Another WebDAV service",
    }
}

/// The place inside a sentence, as in "Your vault stays safe in …".
pub fn in_words(place: RemoteKind) -> &'static str {
    in_words_on(place, backend::phone_folders())
}

/// [`in_words`], for a phone or a computer.
pub const fn in_words_on(place: RemoteKind, phone: bool) -> &'static str {
    match place {
        RemoteKind::None => "no other place",
        RemoteKind::Folder if phone => "the folder on this phone",
        RemoteKind::Folder => "your sync folder",
        RemoteKind::Dropbox => "Dropbox",
        RemoteKind::Nextcloud => "Nextcloud",
        RemoteKind::Koofr => "Koofr",
        RemoteKind::WebDav => "your WebDAV service",
    }
}

/// The heading over the form that connects the place.
pub fn connect(place: RemoteKind) -> &'static str {
    connect_on(place, backend::phone_folders())
}

/// [`connect`], for a phone or a computer.
pub const fn connect_on(place: RemoteKind, phone: bool) -> &'static str {
    match place {
        RemoteKind::None => "Sync",
        RemoteKind::Folder if phone => "Folder on this phone",
        RemoteKind::Folder => "Sync with a folder",
        RemoteKind::Dropbox => "Connect Dropbox",
        RemoteKind::Nextcloud => "Connect Nextcloud",
        RemoteKind::Koofr => "Connect Koofr",
        RemoteKind::WebDav => "Connect another WebDAV service",
    }
}

/// The heading over the form that connects it again.
pub fn connect_again(place: RemoteKind) -> &'static str {
    connect_again_on(place, backend::phone_folders())
}

/// [`connect_again`], for a phone or a computer.
pub const fn connect_again_on(place: RemoteKind, phone: bool) -> &'static str {
    match place {
        RemoteKind::None => "Sync",
        RemoteKind::Folder if phone => "Connect the folder on this phone again",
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

#[cfg(test)]
mod tests {
    use wa_api::RemoteKind;

    use super::{connect_again_on, connect_on, in_words_on, title_on};

    #[test]
    fn a_phone_calls_the_folder_by_what_it_is() {
        let folder = RemoteKind::Folder;
        assert_eq!(title_on(folder, true), "Folder on this phone");
        assert_eq!(in_words_on(folder, true), "the folder on this phone");
        assert_eq!(connect_on(folder, true), "Folder on this phone");
        assert!(connect_again_on(folder, true).contains("this phone"));
        assert_eq!(title_on(folder, false), "A sync folder", "a computer");
        let dropbox = title_on(RemoteKind::Dropbox, true);
        assert_eq!(dropbox, "Dropbox", "the others are the same");
    }
}
