//! What the demo reads from the address bar: `?join=`, `?place=`, `?locked` and the like.

use wa_api::SessionState;

use crate::screens::search::kit::raw_param;

/// Whether the demo shows the phone's folders: `?place=phone…`, or an Android browser.
pub fn phone_folders() -> bool {
    let asked = || preview_place().is_some_and(|place| place.starts_with("phone"));
    cfg!(target_arch = "wasm32") && (asked() || crate::platform::is_android())
}

/// Whether the address has `?name`.
pub fn flag(name: &str) -> bool {
    let search = crate::start::search();
    crate::start::pairs(&search).any(|(key, _value)| key == name)
}

/// The join state `?join=` asks to show.
pub fn preview() -> Option<String> {
    raw_param(&crate::start::search(), "join").map(str::to_owned)
}

/// The state of the sync places `?place=` asks to show.
pub fn preview_place() -> Option<String> {
    raw_param(&crate::start::search(), "place").map(str::to_owned)
}

/// A stand-in for the shared Dropbox app's key when the address has `?dropbox=builtin`.
pub fn preview_app_key() -> Option<&'static str> {
    let search = crate::start::search();
    let builtin = crate::start::pairs(&search).any(|pair| pair == ("dropbox", "builtin"));
    builtin.then_some("writeraiddemo")
}

/// The session the address bar asks for: `?locked`, `?novault`, else unlocked.
pub fn start_session() -> SessionState {
    session_for(&crate::start::search())
}

/// The session a query string asks for.
fn session_for(search: &str) -> SessionState {
    let mut state = SessionState::Unlocked;
    for (key, value) in crate::start::pairs(search) {
        match key {
            "locked" => state = SessionState::Locked,
            "join" if matches!(value, "lost" | "paused") => state = SessionState::Unlocked,
            "join" if value == "found" => state = SessionState::Locked,
            "novault" | "join" => state = SessionState::NoVault,
            _ => {},
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use wa_api::SessionState;

    use super::session_for;

    #[test]
    fn query_picks_the_session() {
        assert_eq!(session_for(""), SessionState::Unlocked, "default");
        assert_eq!(session_for("?locked"), SessionState::Locked, "locked");
        assert_eq!(
            session_for("?locked?theme=dark"),
            SessionState::Locked,
            "sloppy"
        );
        assert_eq!(
            session_for("?theme=light&novault"),
            SessionState::NoVault,
            "no vault"
        );
        let joining = session_for("?join=cut?theme=dark");
        assert_eq!(joining, SessionState::NoVault, "joining");
        let found = session_for("?join=found");
        assert_eq!(found, SessionState::Locked, "joined");
    }
}
