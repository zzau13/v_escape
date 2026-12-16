// Inputs are raw values passed to an escaper, before any serialization.
pub const SHARED: &[(&str, &str)] = &[
    (
        "plain",
        "Delivery scheduled for Tuesday 14 July 2026 at 09:30 CET. Please have your booking reference and a photo ID ready when the driver arrives.",
    ),
    (
        "identifier",
        "eu-west-2:orders:2026-07-14:5ec7b8d2-3df0-46c2-9ec8-f2493dfb2c72",
    ),
    (
        "unicode",
        "¡Gracias por tu compra! 🛒 Tu envío llegará el miércoles. 会員限定のお知らせです。الطلب قيد التجهيز. Добро пожаловать!",
    ),
    (
        "url",
        "https://shop.example.org/search?q=caf%C3%A9+molido&sort=price&page=2&currency=EUR#results",
    ),
    ("message", include_str!("../data/support-message.txt")),
];

pub const HTML: &[(&str, &str)] = &[
    ("title", "L'Atelier & Co. — 20% off \"Summer essentials\""),
    (
        "comment",
        "If x < 10 && y > 5, use 'compact' mode. See /docs/layout for examples.",
    ),
    ("preview", include_str!("../data/preview.html")),
];

pub const JSON: &[(&str, &str)] = &[
    ("path", r"C:\Users\Zoë\Documents\Q4\invoice_1234.pdf"),
    (
        "clipboard",
        "Name\tCity\tNotes\r\nLéa\tLyon\t\"Call after 5\"\r\nMina\t東京\tDelivery before 12:00\r\n",
    ),
    ("trace", include_str!("../data/trace.txt")),
];

pub const LATEX: &[(&str, &str)] = &[
    (
        "caption",
        "Figure 3: Revenue & margin by region (USD, 95% CI)",
    ),
    (
        "formula",
        "Run #42: {A_1, A_2} at ~25 °C, R^2 > 0.98, error < 2%, $0.13 per kWh.",
    ),
    ("report", include_str!("../data/report.txt")),
];

pub fn inputs<'a>(
    cases: &'a [(&'a str, &'a str)],
    log: &'a str,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    SHARED
        .iter()
        .chain(cases)
        .copied()
        .chain([("access-log", log)])
}

/// Deterministic application log for a large text field. Vary row lengths
/// and status codes so matches do not always fall in the same SIMD lanes.
pub fn access_log() -> String {
    use std::fmt::Write;
    let mut log = String::new();
    let routes = ["catalog", "items", "orders", "search", "customers"];
    for i in 0..2048 {
        let route = routes[i % routes.len()];
        let status = if i % 19 == 0 { 404 } else { 200 };
        writeln!(log,
            "2026-03-16T08:{:02}:{:02}Z INFO request_id={i:08x} method=GET url=\"/api/v2/{route}?page={}&limit=25\" status={status} duration_ms={}",
            i / 60, i % 60, 1 + i % 127, 3 + i * 17 % 419
        ).unwrap();
    }
    log
}
