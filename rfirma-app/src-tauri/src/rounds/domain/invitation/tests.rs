use serde_json::{json, Value};

use super::*;

const GOOGLE: &str = "https://www.googleapis.com";

fn an_id(position: usize) -> String {
    format!("1fake{position:024}")
}

fn a_work_file(position: usize) -> Value {
    json!({
        "id": an_id(position),
        "uploadUrl": format!("{GOOGLE}/upload/drive/v3/files/x?upload_id={position}"),
    })
}

fn an_invitation() -> Value {
    let turns: Vec<Value> = (0..8)
        .map(|turn| {
            json!({
                "reservation": a_work_file(turn * 2 + 1),
                "signature": a_work_file(turn * 2 + 2),
            })
        })
        .collect();
    json!({
        "version": 1,
        "documentName": "Contrato.pdf",
        "sha256": "5468d8749d0a6249892ff88be1b7133032a14f36f4bd1f008f26aac9f6db81f3",
        "original": an_id(0),
        "signers": ["GIL LOPEZ MARTA", "Ana Ruiz", "Luis Peña"],
        "organizer": 0,
        "createdAt": 1_773_133_200,
        "reservationSeconds": 600,
        "turns": turns,
    })
}

fn with(pointer: &str, value: Value) -> Value {
    let mut invitation = an_invitation();
    *invitation.pointer_mut(pointer).expect("existe") = value;
    invitation
}

fn is_admitted(invitation: &Value) -> bool {
    Invitation::read(invitation.to_string().as_bytes(), GOOGLE).is_ok()
}

#[test]
fn an_invitation_as_rfirma_writes_it_is_admitted() {
    let read = Invitation::read(an_invitation().to_string().as_bytes(), GOOGLE)
        .unwrap_or_else(|error| panic!("se admite: {error}"));

    assert_eq!(read.signers, ["GIL LOPEZ MARTA", "Ana Ruiz", "Luis Peña"]);
    assert_eq!(read.turns.len(), 8);
    assert_eq!(read.expires_at(), 1_773_738_000);
}

#[test]
fn only_https_urls_of_the_google_host_the_round_uses_are_admitted() {
    for url in [
        "http://www.googleapis.com/upload/x",
        "https://www.googleapis.com.evil.example/upload/x",
        "https://www.googleapis.com@evil.example/upload/x",
        "https://www.googleapis.com:8443/upload/x",
        "https://evil.example/https://www.googleapis.com/upload/x",
        "https://drive.google.com/upload/x",
        "//www.googleapis.com/upload/x",
        "file:///etc/passwd",
        "https://www.googleapis.com",
        "https://www.googleapis.com/upload/x\r\nHost: evil.example",
        "https://www.googleapis.com/upload/\u{202e}x",
        "",
    ] {
        for file in [
            "/turns/0/reservation/uploadUrl",
            "/turns/7/signature/uploadUrl",
        ] {
            assert!(!is_admitted(&with(file, json!(url))), "{url}");
        }
    }
    let endless = format!("{GOOGLE}/upload/{}", "x".repeat(5000));
    assert!(!is_admitted(&with(
        "/turns/0/reservation/uploadUrl",
        json!(endless)
    )));
}

#[test]
fn an_invitation_out_of_shape_is_not_admitted() {
    let many = |how_many: usize| json!(vec!["Ana Ruiz"; how_many]);
    let twice = an_invitation()["turns"][0].clone();
    let short_of_turns = json!(an_invitation()["turns"].as_array().expect("lista")[..7]);
    for (pointer, value) in [
        ("/version", json!(2)),
        ("/documentName", json!("")),
        ("/documentName", json!("x".repeat(2000))),
        ("/sha256", json!("5468")),
        ("/sha256", json!("Z".repeat(64))),
        ("/original", json!("../secreto")),
        ("/original", json!(an_id(1))),
        ("/signers", many(1)),
        ("/signers", many(11)),
        ("/signers/1", json!("  ")),
        ("/signers/1", json!("x".repeat(2000))),
        ("/signers/1", json!({"nombre": "Ana"})),
        ("/organizer", json!(3)),
        ("/organizer", json!(-1)),
        ("/createdAt", json!("ayer")),
        ("/reservationSeconds", json!(0)),
        ("/reservationSeconds", json!(604_800)),
        ("/turns", json!([])),
        ("/turns", short_of_turns),
        ("/turns/1", twice),
        ("/turns/3/signature/id", json!("corto")),
    ] {
        assert!(
            !is_admitted(&with(pointer, value.clone())),
            "{pointer} = {value}"
        );
    }
}

#[test]
fn what_is_not_an_invitation_or_is_too_large_is_not_admitted() {
    let padded = format!("{}{}", an_invitation(), " ".repeat(LARGEST_INVITATION));
    for content in ["", "null", "[]", "{", padded.as_str()] {
        assert!(Invitation::read(content.as_bytes(), GOOGLE).is_err());
    }
}

#[test]
fn a_rejection_does_not_repeat_what_the_invitation_said() {
    for pointer in [
        "/organizer",
        "/createdAt",
        "/version",
        "/turns/0/reservation/uploadUrl",
    ] {
        let invitation = with(pointer, json!("Ana Ruiz https://evil.example"));
        let error = Invitation::read(invitation.to_string().as_bytes(), GOOGLE)
            .err()
            .expect("no se admite");

        assert_eq!(error.situation(), Situation::LinkGone);
        assert!(!error.detail().contains("Ana"), "{}", error.detail());
        assert!(!error.detail().contains("evil"), "{}", error.detail());
    }
}
