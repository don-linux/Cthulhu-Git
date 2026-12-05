/// Shown when this build is a git checkout and `git log` did not yield a
/// commit and a date. A release would otherwise say "unknown" in About
/// with no signal during the build.
pub const CHECKOUT_REVISION_WARNING: &str =
    "git log failed in this checkout; About shows an unknown commit";

pub fn checkout_revision_warning(in_checkout: bool, found: bool) -> Option<&'static str> {
    (in_checkout && !found).then_some(CHECKOUT_REVISION_WARNING)
}
