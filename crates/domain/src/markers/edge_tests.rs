use super::{LooseEndKind, loose_ends};

#[test]
fn a_tk_is_listed_unless_it_sits_inside_a_comment() {
    let body = "TK %%TK, fix TK%%TK then TK";
    let tks: Vec<usize> = loose_ends(body)
        .into_iter()
        .filter(|found| found.kind == LooseEndKind::Tk)
        .map(|found| found.start)
        .collect();
    assert_eq!(tks, [0, 17, 25], "before, right after and later");
}
