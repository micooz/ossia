use super::*;

fn requests() -> Snapshot {
    serde_json::from_value(json!({
        "enabled":true,
        "pending":[
            {"id":"expired","name":"Phone","code":"100101","expiresAt":500},
            {"id":"pair","name":"iPad Air","code":"012345","expiresAt":900}
        ],
        "copies":[{"id":"once","name":"Browser","address":"192.168.1.5","title":"Prelude","expiresAt":800}]
    })).unwrap()
}

#[test]
fn serialized_requests_omit_expired_entries_and_choose_the_earliest_deadline() {
    let list = requests();
    let first = list.live(500).min_by_key(|r| r.expires_at).unwrap();
    assert_eq!(first.id, "once");
    assert_eq!(
        first.decision(true),
        json!({"action":"approveCopy","value":"once"})
    );
    assert_eq!(first.decision(false)["action"], "denyCopy");
    let copy = first.prompt(UiLanguage::EnUs, UiTheme::Dark);
    assert!(copy.body.contains("Prelude") && copy.body.contains("192.168.1.5"));
    assert!(copy.body.contains("source files and version history"));
    assert_eq!(copy.allow, "Allow once");
    let next = list.live(800).next().unwrap();
    assert_eq!(next.decision(true)["action"], "approve");
    assert_eq!(next.decision(false)["action"], "deny");
    let pair = next.prompt(UiLanguage::ZhCn, UiTheme::Light);
    assert!(pair.body.contains("iPad Air") && pair.body.contains("012 345"));
    assert!(pair.body.contains("标注与绘画"));
    assert_eq!(pair.deny, "拒绝");
    assert_eq!(list.live(900).count(), 0);
}

#[test]
fn stale_answers_cannot_approve_another_client_or_a_restarted_server() {
    let mut list = requests();
    let cancelled = Arc::new(AtomicBool::new(false));
    let active = Active {
        instance: "server".into(),
        request: list.pending[1].clone(),
        cancelled: cancelled.clone(),
        answer: oneshot::channel().1,
    };
    assert!(active.valid("server", &list, 600));
    assert!(!active.valid("restart", &list, 600));
    assert!(!active.valid("server", &list, 900));
    list.enabled = false;
    assert!(!active.valid("server", &list, 600));
    list.enabled = true;
    list.pending[1].kind = Kind::Pair {
        code: "999999".into(),
    };
    assert!(!active.valid("server", &list, 600));
    list.pending.clear();
    assert!(!active.valid("server", &list, 600));
    drop(active);
    assert!(cancelled.load(Ordering::Acquire));
}

#[test]
fn request_labels_cannot_add_instructions_or_reverse_the_verification_code() {
    assert_eq!(label("Studio\n\u{202e}Mac\u{2066}"), "StudioMac");
    assert!(label(&"谱".repeat(200)).ends_with('…'));
}
