#[test]
fn nesting_limit_cannot_be_bypassed() {
    assert!(super::parse(&format!("{}x", "\\sqrt".repeat(400))).is_err());
    assert!(super::parse(&format!("x{}{}", "^{".repeat(300), "}".repeat(300))).is_err());
    assert!(super::parse("\\frac{a}{\\sqrt{b}}").is_ok());
}
