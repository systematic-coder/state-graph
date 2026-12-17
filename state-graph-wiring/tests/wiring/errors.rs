#[test]
fn a_mistake_in_the_wiring_does_not_build() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/errors/*.rs");
}

#[test]
fn a_private_app_struct_with_values_builds_without_warnings() {
    let cases = trybuild::TestCases::new();
    cases.pass("tests/pass/*.rs");
}
