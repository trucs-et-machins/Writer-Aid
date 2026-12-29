//! Which move a row menu takes: the corkboard's own shift only for the board's menu.

use super::corkboard_for;

#[test]
fn the_corkboard_menu_takes_the_board_when_it_is_in_scope() {
    assert_eq!(corkboard_for(true, Some(7)), Some(7));
}

#[test]
fn a_binder_menu_never_takes_the_board_beside_it() {
    assert_eq!(corkboard_for(false, Some(7)), None);
}

#[test]
fn without_a_board_in_scope_the_move_is_the_binder_one() {
    assert_eq!(corkboard_for(true, None::<u8>), None);
}
