use super::VersionExtension;

#[test]
fn only_an_extension_counts_and_what_cannot_be_compared_does_not() {
    assert!(VersionExtension::Extends.holds());
    for refused in [
        VersionExtension::PreviousBytesLost,
        VersionExtension::NotOneMoreSignature,
        VersionExtension::BrokenSignature,
        VersionExtension::DocumentNotCovered,
        VersionExtension::ContentChanged,
        VersionExtension::NotComparable,
    ] {
        assert!(!refused.holds(), "{refused:?}");
    }
}
