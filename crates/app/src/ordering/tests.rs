use super::{ORDERS, label};

#[test]
fn the_ordering_control_offers_by_browser_then_by_name_then_by_last_use() {
    assert_eq!(ORDERS.map(label), ["By browser", "By name", "By last use"]);
}
