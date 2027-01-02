use ::rades::{
    CommitmentQualifier, CommitmentType, CommitmentTypeIndication, ObjectIdentifier, SignerLocation,
};

use super::cades::{a_cades, policy_of, refused_with, ALGORITHM, A_POLICY};
use super::{a_chain_with, an_rsa_key, presigned, Asked, Rades, AN_INSTANT, SIGN};
use crate::signing::domain::bridge::{BridgeError, SignatureOperation};

fn signed_with(extra_params: &str) -> Vec<u8> {
    a_cades(&a_chain_with(an_rsa_key()), extra_params)
}

fn commitments_of(signature: &[u8]) -> Vec<CommitmentTypeIndication> {
    let decoded = ::rades::cades::decode(signature).expect("rades lee su CAdES");
    decoded.signers()[0].commitment_types().to_vec()
}

fn roles_of(signature: &[u8]) -> Option<Vec<String>> {
    let decoded = ::rades::cades::decode(signature).expect("rades lee su CAdES");
    decoded.signers()[0]
        .signer_attributes()
        .map(|attributes| attributes.roles().to_vec())
}

fn location_of(signature: &[u8]) -> Option<SignerLocation> {
    let decoded = ::rades::cades::decode(signature).expect("rades lee su CAdES");
    decoded.signers()[0].signer_location().cloned()
}

fn assert_refused_naming(declared: &str, named: &str) {
    let refused = refused_with(SignatureOperation::Sign, ALGORITHM, declared);

    assert!(
        matches!(&refused, BridgeError::NotSupported(what) if what.contains(named)),
        "{declared}: {refused}"
    );
}

#[test]
fn each_of_the_six_identifiers_is_signed_with_its_commitment_type() {
    for (identifier, expected) in [
        ("1", CommitmentType::ProofOfOrigin),
        ("2", CommitmentType::ProofOfReceipt),
        ("3", CommitmentType::ProofOfDelivery),
        ("4", CommitmentType::ProofOfSender),
        ("5", CommitmentType::ProofOfApproval),
        ("6", CommitmentType::ProofOfCreation),
    ] {
        let signature = signed_with(&format!(
            "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier={identifier}\n"
        ));

        assert_eq!(
            commitments_of(&signature),
            [CommitmentTypeIndication::new(expected)],
            "{identifier}"
        );
    }
}

#[test]
fn the_qualifiers_of_a_commitment_are_signed_in_the_order_given() {
    let signature = signed_with(
        "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=5\n\
         commitmentTypeIndication0CommitmentTypeQualifiers=1.2.3.9|1.2.3.1\n",
    );

    let expected = CommitmentTypeIndication::new(CommitmentType::ProofOfApproval)
        .qualifier(CommitmentQualifier::new(ObjectIdentifier::new_unwrap(
            "1.2.3.9",
        )))
        .qualifier(CommitmentQualifier::new(ObjectIdentifier::new_unwrap(
            "1.2.3.1",
        )));
    assert_eq!(commitments_of(&signature), [expected]);
}

#[test]
fn a_count_of_zero_or_an_empty_qualifier_list_adds_nothing_of_its_own() {
    assert!(commitments_of(&signed_with("commitmentTypeIndications=0\n")).is_empty());
    let signature = signed_with(
        "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
         commitmentTypeIndication0CommitmentTypeQualifiers=\n",
    );
    assert_eq!(
        commitments_of(&signature),
        [CommitmentTypeIndication::new(CommitmentType::ProofOfOrigin)]
    );
}

#[test]
fn a_commitment_beyond_the_count_is_refused_with_its_key_instead_of_being_added() {
    assert_refused_naming(
        "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
         commitmentTypeIndication1Identifier=2\n",
        "commitmentTypeIndication1Identifier",
    );
}

#[test]
fn an_indexed_key_outside_the_declared_commitments_is_refused_with_its_name() {
    for (declared, key) in [
        (
            "commitmentTypeIndication0Identifier=1\n",
            "commitmentTypeIndication0Identifier",
        ),
        (
            "commitmentTypeIndications=0\ncommitmentTypeIndication0Identifier=1\n",
            "commitmentTypeIndication0Identifier",
        ),
        (
            "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
             commitmentTypeIndication1CommitmentTypeQualifiers=1.2.3\n",
            "commitmentTypeIndication1CommitmentTypeQualifiers",
        ),
        (
            "commitmentTypeIndications=1\ncommitmentTypeIndication00Identifier=1\n",
            "commitmentTypeIndication00Identifier",
        ),
    ] {
        assert_refused_naming(declared, key);
    }
}

#[test]
fn a_count_that_is_not_a_number_is_refused_with_the_key_and_the_value() {
    for count in ["dos", "-1", ""] {
        assert_refused_naming(
            &format!("commitmentTypeIndications={count}\n"),
            &format!("commitmentTypeIndications={count}"),
        );
    }
}

#[test]
fn a_declared_commitment_without_identifier_is_refused_with_the_missing_key() {
    assert_refused_naming(
        "commitmentTypeIndications=1\n",
        "commitmentTypeIndication0Identifier",
    );
}

#[test]
fn an_identifier_outside_one_to_six_is_refused_with_its_key_and_value() {
    for identifier in ["0", "7", "01", "1.2.3", ""] {
        assert_refused_naming(
            &format!(
                "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier={identifier}\n"
            ),
            &format!("commitmentTypeIndication0Identifier={identifier}"),
        );
    }
}

#[test]
fn a_qualifier_that_is_not_an_oid_is_refused_with_its_key_and_value() {
    for qualifiers in ["uno", "1.2.3|", "1.2.3||1.2.4"] {
        assert_refused_naming(
            &format!(
                "commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
                 commitmentTypeIndication0CommitmentTypeQualifiers={qualifiers}\n"
            ),
            &format!("commitmentTypeIndication0CommitmentTypeQualifiers={qualifiers}"),
        );
    }
}

#[test]
fn more_than_one_commitment_is_refused_because_rades_keeps_only_one() {
    assert_refused_naming(
        "commitmentTypeIndications=2\ncommitmentTypeIndication0Identifier=1\n\
         commitmentTypeIndication1Identifier=2\n",
        "commitmentTypeIndications=2",
    );
}

#[test]
fn the_claimed_roles_are_split_at_the_bar() {
    let signature = signed_with("signerClaimedRoles=Directora|Apoderada\n");

    assert_eq!(
        roles_of(&signature),
        Some(vec!["Directora".to_owned(), "Apoderada".to_owned()])
    );
}

#[test]
fn an_empty_roles_value_claims_none() {
    assert_eq!(roles_of(&signed_with("signerClaimedRoles=\n")), None);
}

#[test]
fn an_empty_role_among_others_is_refused_with_the_key() {
    for roles in ["Directora|", "|Directora", "Directora||Apoderada"] {
        assert_refused_naming(
            &format!("signerClaimedRoles={roles}\n"),
            "signerClaimedRoles",
        );
    }
}

#[test]
fn the_city_the_country_and_the_postal_code_are_the_signer_location() {
    let signature = signed_with(
        "signatureProductionCity=C\\u00f3rdoba\nsignatureProductionCountry=ES\n\
         signatureProductionPostalCode=14001\n",
    );

    assert_eq!(
        location_of(&signature),
        Some(
            SignerLocation::new()
                .locality("Córdoba")
                .country("ES")
                .postal_address(["14001"])
        )
    );
}

#[test]
fn each_part_of_the_location_counts_on_its_own() {
    for (declared, expected) in [
        (
            "signatureProductionCity=Sevilla\n",
            SignerLocation::new().locality("Sevilla"),
        ),
        (
            "signatureProductionCountry=ES\n",
            SignerLocation::new().country("ES"),
        ),
        (
            "signatureProductionPostalCode=41001\n",
            SignerLocation::new().postal_address(["41001"]),
        ),
    ] {
        assert_eq!(
            location_of(&signed_with(declared)),
            Some(expected),
            "{declared}"
        );
    }
}

#[test]
fn an_empty_location_value_is_as_if_the_key_were_not_there() {
    let all_empty = signed_with(
        "signatureProductionCity=\nsignatureProductionCountry=\nsignatureProductionPostalCode=\n",
    );
    let one_filled = signed_with("signatureProductionCity=\nsignatureProductionCountry=ES\n");

    assert_eq!(location_of(&all_empty), None);
    assert_eq!(
        location_of(&one_filled),
        Some(SignerLocation::new().country("ES"))
    );
}

#[test]
fn a_cades_carries_policy_commitment_roles_and_location_at_once() {
    let signature = signed_with(&format!(
        "{A_POLICY}commitmentTypeIndications=1\ncommitmentTypeIndication0Identifier=1\n\
         signerClaimedRoles=Directora\nsignatureProductionCity=Sevilla\n"
    ));

    assert!(matches!(
        policy_of(&signature),
        ::rades::SignaturePolicy::Explicit(_)
    ));
    assert_eq!(commitments_of(&signature).len(), 1);
    assert_eq!(roles_of(&signature), Some(vec!["Directora".to_owned()]));
    assert_eq!(
        location_of(&signature),
        Some(SignerLocation::new().locality("Sevilla"))
    );
}

#[test]
fn a_bare_cms_refuses_the_attribute_keys_with_their_names() {
    let chain = a_chain_with(an_rsa_key());

    for key in [
        "commitmentTypeIndications",
        "commitmentTypeIndication0Identifier",
        "signerClaimedRoles",
        "signatureProductionCity",
        "signatureProductionCountry",
        "signatureProductionPostalCode",
    ] {
        let extra_params = format!("{key}=1\n");
        let refused = presigned(
            &Rades::at(|| AN_INSTANT),
            &chain,
            &Asked {
                extra_params: &extra_params,
                ..SIGN
            },
        )
        .expect_err("un CMS básico no lleva atributos");

        assert!(
            matches!(&refused, BridgeError::NotSupported(what) if what == key),
            "{refused}"
        );
    }
}
