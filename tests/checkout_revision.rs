#[path = "../build_revision.rs"]
mod build_revision;

#[test]
fn a_checkout_without_a_commit_warns_and_a_tarball_does_not() {
    assert_eq!(
        build_revision::checkout_revision_warning(true, false),
        Some(build_revision::CHECKOUT_REVISION_WARNING)
    );
    assert_eq!(build_revision::checkout_revision_warning(true, true), None);
    assert_eq!(
        build_revision::checkout_revision_warning(false, false),
        None,
        "a packaged tarball has no checkout and must stay quiet"
    );
}
