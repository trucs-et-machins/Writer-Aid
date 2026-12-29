use super::Rank;

#[test]
fn one_digit_is_used_whenever_one_fits_between_two_siblings() {
    for (low, high) in [
        ("V", "WG"),
        ("Vzz", "W1"),
        ("01", "11"),
        ("y", "z1"),
        ("1", "3"),
    ] {
        let (low, high) = (Rank::parse(low).unwrap(), Rank::parse(high).unwrap());
        let middle = Rank::between(Some(&low), Some(&high));
        assert!(low < middle && middle < high, "{low:?} {middle:?} {high:?}");
        assert_eq!(middle.as_str().len(), 1, "{low:?} {middle:?} {high:?}");
    }
}
