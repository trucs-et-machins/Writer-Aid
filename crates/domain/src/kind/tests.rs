use super::{builtin, is_hidden_kind};
use crate::slug::KindKey;

#[test]
fn only_the_spelling_dictionary_is_hidden() {
    let hidden = |kind: &str| is_hidden_kind(&KindKey::new(kind).unwrap());
    assert!(hidden(builtin::DICTIONARY), "the dictionary");
    for shown in [builtin::SCENE, builtin::NOTE, builtin::CALENDAR, "ship"] {
        assert!(!hidden(shown), "{shown}");
    }
}
