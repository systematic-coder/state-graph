#[test]
fn a_mistake_in_the_wiring_does_not_build() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/errors/*.rs");
}
