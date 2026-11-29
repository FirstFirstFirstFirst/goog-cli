use super::address::split_addresses;
use super::{DraftMessage, RepliedMessage};

const OWN: &str = "me@example.com";

fn replied(from: &str, to: &str, cc: Option<&str>) -> RepliedMessage {
    RepliedMessage {
        thread_id: "thread-123".into(),
        message_id_header: Some("<original@example.com>".into()),
        references: None,
        subject: "Plan".into(),
        from: Some(from.into()),
        reply_to: None,
        to: Some(to.into()),
        cc: cc.map(str::to_string),
    }
}

#[test]
fn split_addresses_keeps_commas_inside_quoted_names() {
    assert_eq!(
        split_addresses("\"Doe, Jane\" <jane@example.com>, bob@example.com,  "),
        ["\"Doe, Jane\" <jane@example.com>", "bob@example.com"]
    );
}

#[test]
fn reply_goes_to_the_sender_and_joins_the_thread() {
    let message =
        replied("Alice <alice@example.com>", OWN, None).address_reply(OWN, DraftMessage::default());

    assert_eq!(message.to, ["Alice <alice@example.com>"]);
    assert_eq!(message.subject, "Re: Plan");
    let thread = message.thread.unwrap();
    assert_eq!(thread.thread_id, "thread-123");
    assert_eq!(
        thread.in_reply_to.as_deref(),
        Some("<original@example.com>")
    );
}

#[test]
fn reply_to_own_message_goes_to_its_recipients() {
    let message = replied(
        "Me <me@example.com>",
        "bob@example.com, carol@example.com",
        None,
    )
    .address_reply(OWN, DraftMessage::default());

    assert_eq!(message.to, ["bob@example.com", "carol@example.com"]);
}

#[test]
fn reply_all_copies_other_recipients_without_own_address() {
    let message = replied(
        "Alice <alice@example.com>",
        "Me <ME@example.com>, bob@example.com",
        Some("carol@example.com, alice@example.com"),
    )
    .address_reply_all(OWN, DraftMessage::default());

    assert_eq!(message.to, ["Alice <alice@example.com>"]);
    assert_eq!(message.cc, ["bob@example.com", "carol@example.com"]);
}

#[test]
fn reply_all_to_own_message_keeps_its_to_and_cc() {
    let message = replied(
        OWN,
        "bob@example.com",
        Some("carol@example.com, me@example.com"),
    )
    .address_reply_all(
        OWN,
        DraftMessage {
            cc: vec!["dave@example.com".into()],
            ..DraftMessage::default()
        },
    );

    assert_eq!(message.to, ["bob@example.com"]);
    assert_eq!(message.cc, ["carol@example.com", "dave@example.com"]);
}

#[test]
fn reply_all_to_a_note_to_self_replies_to_self() {
    let message = replied(OWN, OWN, None).address_reply_all(OWN, DraftMessage::default());

    assert_eq!(message.to, [OWN]);
    assert!(message.cc.is_empty());
}
