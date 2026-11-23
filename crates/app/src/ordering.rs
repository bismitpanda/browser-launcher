#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::Order;

pub const ORDERS: [Order; 3] = [Order::Browser, Order::Name, Order::Recent];

#[must_use]
pub const fn label(order: Order) -> &'static str {
    match order {
        Order::Browser => "By browser",
        Order::Name => "By name",
        Order::Recent => "By last use",
    }
}
