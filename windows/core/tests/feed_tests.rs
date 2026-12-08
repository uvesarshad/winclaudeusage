use cub_core::feed::*;
use cub_core::settings::FeedPersist;
use serde_json::{json, Value};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn feed(name: &str) -> Feed {
    parse_feed(&fixture(name))
}

// ---------- is_safe_url ----------

#[test]
fn safe_urls_accepted() {
    for u in [
        "https://github.com",
        "https://github.com/OWNER/repo/releases",
        "https://raw.githubusercontent.com/OWNER/repo/main/latest.json",
        "https://claudeusagebar.com/",
        "https://www.claudeusagebar.com/x?y=1#z",
        "https://GITHUB.COM/x",
        "https://GitHub.Com",
        "HTTPS://github.com/x",
        "https://github.com:443/x",
        "https://user:pw@github.com/x",
        "https://github.com?x",
        "https://github.com#x",
    ] {
        assert!(is_safe_url(u), "{u} should be safe");
    }
}

#[test]
fn unsafe_urls_rejected() {
    for u in [
        "https://github.com@evil.com",
        "https://github.com@evil.com/x",
        "https://evilgithub.com",
        "https://github.com.evil.com",
        "http://github.com",
        "ftp://github.com",
        "javascript:alert(1)",
        "github.com",
        "//github.com",
        "",
        "https://",
        "https://evil.com\\@github.com",
        "https://evil.com\\.github.com",
        "https://evil.com#@github.com",
        "https://evil.com?@github.com",
        "https://.github.com",
        "https://github.com.",
        "https://github.com:abc/",
        "https://evil%2Ecom@github.com.evil.com",
        "https://git%68ub.com",
        "https://[::1]/",
        "https://github.com /x",
        "https://github.com\n",
        "https://githubusercontent.com.evil.com",
    ] {
        assert!(!is_safe_url(u), "{u:?} should be unsafe");
    }
}

// ---------- is_newer ----------

#[test]
fn version_compare() {
    assert!(is_newer("1.0.1", "1.0"));
    assert!(is_newer("1.10", "1.9"));
    assert!(is_newer("2", "1.99.99"));
    assert!(!is_newer("1.0", "1.0.0"));
    assert!(!is_newer("1.0.0", "1.0"));
    assert!(!is_newer("1.2", "1.3"));
    assert!(!is_newer("1.2", "1.2"));
    // Non-numeric parts are 0.
    assert!(!is_newer("1.2.x", "1.2"));
    assert!(is_newer("1.2.1", "1.2.beta"));
    assert!(!is_newer("abc", "0"));
    // Empty parts are skipped like Swift's split.
    assert!(!is_newer("1..2", "1.2"));
}

// ---------- parse_buttons / parse_feed ----------

#[test]
fn update_only_fixture() {
    let f = feed("feed_update_only.json");
    assert!(f.message.is_none());
    let u = f.update.unwrap();
    assert_eq!(u.version, "1.2.0");
    assert_eq!(u.body, "Faster refresh and a new history graph.");
    assert_eq!(u.buttons.len(), 3);
    assert_eq!(u.buttons[0].action.as_deref(), Some("install"));
    assert_eq!(u.buttons[0].style.as_deref(), Some("primary"));
    assert_eq!(u.buttons[0].url, None);
    assert!(u.buttons[1]
        .url
        .as_deref()
        .unwrap()
        .starts_with("https://github.com/"));
    assert_eq!(u.buttons[2].action.as_deref(), Some("dismiss"));
}

#[test]
fn message_only_fixture() {
    let f = feed("feed_message_only.json");
    assert!(f.update.is_none());
    let m = f.message.unwrap();
    assert_eq!(m.id, "2026-12-survey");
    assert_eq!(m.heading.as_deref(), Some("Quick question"));
    assert!(m.notify);
    assert_eq!(m.notif_title, "We'd love your feedback");
    assert_eq!(m.notif_body, "Two-minute survey inside.");
    assert_eq!(m.buttons.len(), 2);
}

#[test]
fn both_fixture_defaults() {
    let f = feed("feed_both.json");
    let u = f.update.unwrap();
    assert_eq!(u.buttons.len(), 2, "legacy download_url builds two buttons");
    let m = f.message.unwrap();
    assert_eq!(m.heading, None);
    assert!(m.notify);
    assert_eq!(m.notif_title, "Heads up");
    assert_eq!(m.notif_body, "claude.ai changed its usage page.");
    assert!(m.buttons.is_empty());
}

#[test]
fn legacy_download_url() {
    let u = feed("feed_legacy_download.json").update.unwrap();
    assert_eq!(
        u.buttons,
        vec![
            BannerButton {
                label: "Download".into(),
                url: Some(
                    "https://github.com/OWNER/ClaudeUsageBar/releases/download/v1.1.0/ClaudeUsageBar-setup.exe"
                        .into()
                ),
                action: None,
                style: Some("primary".into()),
            },
            BannerButton {
                label: "Later".into(),
                url: None,
                action: Some("dismiss".into()),
                style: None,
            },
        ]
    );
}

#[test]
fn unsafe_urls_fixture() {
    let f = feed("feed_unsafe_urls.json");
    let labels: Vec<_> = f
        .update
        .unwrap()
        .buttons
        .into_iter()
        .map(|b| b.label)
        .collect();
    assert_eq!(labels, vec!["Upper host", "Close"]);
    let m = f.message.unwrap();
    assert!(!m.notify);
    // All buttons dropped → [] (no fallback to download_url).
    assert!(m.buttons.is_empty());
    assert_eq!(m.title, "");
    assert_eq!(m.notif_title, "ClaudeUsageBar");
    assert_eq!(m.notif_body, "");
}

#[test]
fn unsafe_legacy_download_url_gives_no_buttons() {
    let j = json!({"download_url": "http://github.com/x"});
    assert!(parse_buttons(&j).is_empty());
    assert!(parse_buttons(&json!({})).is_empty());
}

#[test]
fn buttons_with_non_object_entry_fall_back_to_legacy() {
    let j = json!({"buttons": ["nope"], "download_url": "https://github.com/x"});
    assert_eq!(parse_buttons(&j).len(), 2);
}

#[test]
fn non_string_or_empty_url_counts_as_absent() {
    let j = json!({"buttons": [
        {"label": "A", "url": 5},
        {"label": "B", "url": ""},
        {"label": 7}
    ]});
    let b = parse_buttons(&j);
    assert_eq!(b.len(), 2);
    assert!(b.iter().all(|b| b.url.is_none()));
}

#[test]
fn update_needs_all_three_strings() {
    assert!(parse_feed(&json!({"version": "2.0", "title": "t"}))
        .update
        .is_none());
    assert!(
        parse_feed(&json!({"version": 2, "title": "t", "description": "d"}))
            .update
            .is_none()
    );
    assert!(
        parse_feed(&json!({"version": "2", "title": "t", "description": "d"}))
            .update
            .is_some()
    );
}

#[test]
fn message_needs_non_empty_id() {
    assert!(parse_feed(&json!({"message": {"id": "", "title": "x"}}))
        .message
        .is_none());
    assert!(parse_feed(&json!({"message": {"title": "x"}}))
        .message
        .is_none());
    assert!(parse_feed(&json!({"message": "x"})).message.is_none());
    let m = parse_feed(&json!({"message": {"id": "a", "notification": {"title": "N"}}}))
        .message
        .unwrap();
    assert_eq!(m.notif_title, "N");
    assert_eq!(m.notif_body, "");
}

// ---------- apply_feed ----------

fn msg_feed(id: &str, notify: bool) -> Feed {
    parse_feed(
        &json!({"message": {"id": id, "title": format!("T {id}"), "body": "B", "notify": notify}}),
    )
}

fn update_feed(v: &str) -> Feed {
    parse_feed(&json!({"version": v, "title": format!("Title {v}"), "description": "d"}))
}

#[test]
fn first_run_seeds_message_silently() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    let t = apply_feed(&msg_feed("m1", true), "1.0.0", &mut p, &mut s, 100.0);
    assert!(t.is_empty());
    assert_eq!(p.last_shown_message_id.as_deref(), Some("m1"));
    assert_eq!(p.message_seen_id.as_deref(), Some("m1"));
    assert_eq!(p.message_seen_at, 100.0);
    assert!(s.announcement.is_some());
    // Same message again: still silent, seen time unchanged.
    let t = apply_feed(&msg_feed("m1", true), "1.0.0", &mut p, &mut s, 200.0);
    assert!(t.is_empty());
    assert_eq!(p.message_seen_at, 100.0);
}

#[test]
fn message_notifies_once_per_id() {
    let mut p = FeedPersist {
        last_shown_message_id: Some("m0".into()),
        ..Default::default()
    };
    let mut s = FeedState::default();
    let t = apply_feed(&msg_feed("m1", true), "1.0.0", &mut p, &mut s, 1.0);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].title, "T m1");
    assert_eq!(t[0].body, "B");
    assert!(apply_feed(&msg_feed("m1", true), "1.0.0", &mut p, &mut s, 2.0).is_empty());
    // notify:false marks it shown without a toast.
    assert!(apply_feed(&msg_feed("m2", false), "1.0.0", &mut p, &mut s, 3.0).is_empty());
    assert_eq!(p.last_shown_message_id.as_deref(), Some("m2"));
}

#[test]
fn update_notifies_once_per_version() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    let t = apply_feed(&update_feed("1.1.0"), "1.0.0", &mut p, &mut s, 10.0);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].title, "ClaudeUsageBar 1.1.0 is available");
    assert_eq!(t[0].body, "Title 1.1.0");
    assert_eq!(p.update_seen_version.as_deref(), Some("1.1.0"));
    assert_eq!(p.update_seen_at, 10.0);
    assert!(apply_feed(&update_feed("1.1.0"), "1.0.0", &mut p, &mut s, 20.0).is_empty());
    assert_eq!(p.update_seen_at, 10.0);
    let t = apply_feed(&update_feed("1.2.0"), "1.0.0", &mut p, &mut s, 30.0);
    assert_eq!(t.len(), 1);
    assert_eq!(p.update_seen_at, 30.0);
}

#[test]
fn not_newer_update_is_ignored() {
    let mut p = FeedPersist::default();
    let mut s = FeedState {
        available: update_feed("0.9").update,
        announcement: None,
    };
    let t = apply_feed(&update_feed("1.0.0"), "1.0.0", &mut p, &mut s, 10.0);
    assert!(t.is_empty());
    assert!(s.available.is_none());
    assert!(p.update_seen_version.is_none());
    assert_eq!(p.update_seen_at, 0.0);
}

#[test]
fn feed_without_channels_clears_state() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    apply_feed(&feed("feed_both.json"), "1.0.0", &mut p, &mut s, 1.0);
    assert!(s.available.is_some() && s.announcement.is_some());
    apply_feed(&Feed::default(), "1.0.0", &mut p, &mut s, 2.0);
    assert_eq!(s, FeedState::default());
}

#[test]
fn dismissed_message_stays_hidden() {
    let mut p = FeedPersist {
        dismissed_message_id: Some("m1".into()),
        ..Default::default()
    };
    let mut s = FeedState::default();
    apply_feed(&msg_feed("m1", true), "1.0.0", &mut p, &mut s, 1.0);
    assert!(s.announcement.is_none());
    apply_feed(&msg_feed("m2", true), "1.0.0", &mut p, &mut s, 2.0);
    assert!(s.announcement.is_some());
}

// ---------- visible_banner / dismiss_current ----------

#[test]
fn both_live_ties_go_to_update() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    apply_feed(&feed("feed_both.json"), "1.0.0", &mut p, &mut s, 50.0);
    assert_eq!(p.update_seen_at, p.message_seen_at);
    assert!(matches!(
        visible_banner(&s, &p),
        Some(BannerView::Update { .. })
    ));
}

#[test]
fn newest_first_seen_wins() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    apply_feed(&update_feed("1.1.0"), "1.0.0", &mut p, &mut s, 10.0);
    let mut both = update_feed("1.1.0");
    both.message = msg_feed("m1", true).message;
    apply_feed(&both, "1.0.0", &mut p, &mut s, 20.0);
    assert!(
        matches!(visible_banner(&s, &p), Some(BannerView::Message { ref id, .. }) if id == "m1")
    );
    // A newer update published later replaces the older message card.
    let mut both = update_feed("1.2.0");
    both.message = msg_feed("m1", true).message;
    apply_feed(&both, "1.0.0", &mut p, &mut s, 30.0);
    assert!(
        matches!(visible_banner(&s, &p), Some(BannerView::Update { ref version, .. }) if version == "1.2.0")
    );
}

#[test]
fn dismiss_then_other_shows() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    apply_feed(&feed("feed_both.json"), "1.0.0", &mut p, &mut s, 50.0);
    // Update on top (tie); dismiss it → message shows.
    dismiss_current(&mut s, &mut p);
    assert_eq!(p.dismissed_update_version.as_deref(), Some("1.3.0"));
    assert!(s.available.is_none());
    assert!(matches!(
        visible_banner(&s, &p),
        Some(BannerView::Message { .. })
    ));
    // Dismiss the message → nothing.
    dismiss_current(&mut s, &mut p);
    assert_eq!(p.dismissed_message_id.as_deref(), Some("msg-1"));
    assert!(visible_banner(&s, &p).is_none());
    // Refetch: both stay hidden.
    apply_feed(&feed("feed_both.json"), "1.0.0", &mut p, &mut s, 60.0);
    assert!(
        s.available.is_some(),
        "a dismissed update is still available"
    );
    assert!(s.announcement.is_none());
    assert!(visible_banner(&s, &p).is_none());
}

#[test]
fn dismiss_message_first_then_update_shows() {
    let mut p = FeedPersist {
        update_seen_version: Some("1.3.0".into()),
        update_seen_at: 1.0,
        ..Default::default()
    };
    let mut s = FeedState::default();
    apply_feed(&feed("feed_both.json"), "1.0.0", &mut p, &mut s, 5.0);
    assert!(matches!(
        visible_banner(&s, &p),
        Some(BannerView::Message { .. })
    ));
    dismiss_current(&mut s, &mut p);
    assert!(s.announcement.is_none());
    assert!(p.dismissed_update_version.is_none());
    assert!(matches!(
        visible_banner(&s, &p),
        Some(BannerView::Update { .. })
    ));
}

#[test]
fn banner_view_carries_fields() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    apply_feed(
        &feed("feed_message_only.json"),
        "1.0.0",
        &mut p,
        &mut s,
        1.0,
    );
    match visible_banner(&s, &p) {
        Some(BannerView::Message {
            id,
            heading,
            title,
            buttons,
            ..
        }) => {
            assert_eq!(id, "2026-12-survey");
            assert_eq!(heading.as_deref(), Some("Quick question"));
            assert_eq!(title, "Help shape the next release");
            assert_eq!(buttons.len(), 2);
        }
        other => panic!("unexpected {other:?}"),
    }
    let v = serde_json::to_value(visible_banner(&s, &p)).unwrap();
    assert_eq!(v["kind"], "message");
}

#[test]
fn dismiss_with_nothing_is_harmless() {
    let mut p = FeedPersist::default();
    let mut s = FeedState::default();
    dismiss_current(&mut s, &mut p);
    assert_eq!(p, FeedPersist::default());
}
