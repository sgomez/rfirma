use super::*;

fn only_owned_by(owner: &'static str, query: &'static str) -> Option<Installation> {
    package_installation(|program, flag| program == owner && flag == query)
}

#[test]
fn an_executable_belongs_to_the_package_manager_that_claims_it() {
    assert_eq!(only_owned_by("dpkg", "-S"), Some(Installation::Deb));
    assert_eq!(only_owned_by("rpm", "-qf"), Some(Installation::Rpm));
    assert_eq!(only_owned_by("pacman", "-Qo"), Some(Installation::Pacman));
}

#[test]
fn an_executable_no_package_manager_claims_belongs_to_no_package() {
    assert_eq!(package_installation(|_, _| false), None);
}
