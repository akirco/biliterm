use super::store::path_in;
use super::*;
use crate::keys;
use biliterm_core::model::page::Page;

fn request(page: Page, page_no: u32, keyword: &str, tab: PageTab) -> PageRequest {
    PageRequest {
        page,
        page_no,
        keyword: keyword.to_string(),
        tab,
    }
}

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("biliterm-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn stores_reloads_and_expires_a_page() {
    let dir = test_dir("basic");
    let cache = Cache::in_dir(dir.clone());

    let req = request(Page::Popular, 2, "", PageTab::None);
    assert!(cache.load_page(&req).is_none());

    let card = Card {
        id: ContentId::bilibili("BV1xx411c7mD", 1),
        author_id: AuthorId::bilibili(2),
        title: "标题".to_string(),
        author: "up".to_string(),
        cover: "https://example.com/c.jpg".to_string(),
        play: Some(10_000),
        duration: 10,
    };
    cache.store_page(&req, &Loaded::Cards(vec![card.into()]));

    let back = cache
        .load_page(&req)
        .expect("a stored page should load back");
    match back {
        Loaded::Cards(cards) => assert_eq!(cards[0].title, "标题"),
        _ => panic!("wrong variant"),
    }
    assert!(cache.load_entry("popular-2").is_some());

    let page = cache.load_entry("popular-2").unwrap();
    let stale = CachedPage { at: 0, ..page };
    cache.write_entry("popular-2", &stale);
    assert!(cache.load_page(&req).is_none());
    assert!(!path_in(&dir, "popular-2").exists());

    let cards_key = Cache::user_key(&AuthorId::bilibili(42), 1);
    assert_eq!(cards_key, "user-bilibili-42-1");
    cache.store_cards(&cards_key, 1, &[]);
    assert_eq!(
        cache.load_cards(&cards_key).map(|cards| cards.len()),
        Some(0)
    );
    assert_eq!(Cache::folder_key(7, 3), "folder-7-3");

    cache.store_thread(
        9,
        &[MessageLine {
            outgoing: true,
            text: "在吗".to_string(),
        }],
    );
    let lines = cache.load_thread(9).expect("the log should load back");
    assert_eq!(lines.len(), 1);
    assert!(lines[0].outgoing);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_cache_lifetime_starts_at_an_hour() {
    let cache = Cache::in_dir(test_dir("ttl"));
    assert_eq!(cache.ttl(), Duration::from_secs(60 * 60));
}

#[test]
fn a_bvid_cannot_escape_the_cache_directory() {
    assert_eq!(
        keys::video_key(&ContentId::bilibili("BV1xx411c7mD", 1)),
        "video-bilibili-BV1xx411c7mD"
    );
    assert_eq!(
        keys::video_key(&ContentId::bilibili("../../etc/passwd", 1)),
        "video-bilibili-etcpasswd"
    );
    assert!(!keys::video_key(&ContentId::bilibili("../x", 1)).contains('/'));
}

#[test]
fn closing_a_video_resets_its_ttl() {
    let dir = test_dir("video");
    let cache = Cache::in_dir(dir.clone());

    let key = keys::video_key(&ContentId::bilibili("BV1xx411c7mD", 1));
    let page = CachedPage {
        loaded: Loaded::Cards(Vec::new()),
        at: now().saturating_sub(cache.ttl().as_secs() + 30),
        page_no: 0,
        keyword: String::new(),
        tab: PageTab::None,
    };
    write_in(&dir, &key, &page);
    cache.reset_video_expiry(&ContentId::bilibili("BV1xx411c7mD", 1));
    let back = cache.load_entry(&key).expect("restart should keep it");
    assert!(
        cache.is_fresh(back.at),
        "the TTL should start again after the reset"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_a_video_stops_the_clock_only_while_it_is_fresh() {
    let dir = test_dir("touch");
    let cache = Cache::in_dir(dir.clone());

    let key = keys::video_key(&ContentId::bilibili("BV1xx411c7mD", 1));
    let page = CachedPage {
        loaded: Loaded::Cards(Vec::new()),
        at: now().saturating_sub(240),
        page_no: 0,
        keyword: String::new(),
        tab: PageTab::None,
    };
    write_in(&dir, &key, &page);
    cache.extend_video_if_fresh(&ContentId::bilibili("BV1xx411c7mD", 1));
    let back: CachedPage = read_in(&dir, &key).expect("the entry is kept");
    assert!(
        back.at > page.at,
        "a fresh entry should get a new start time"
    );

    write_in(&dir, &key, &CachedPage { at: 0, ..page });
    cache.extend_video_if_fresh(&ContentId::bilibili("BV1xx411c7mD", 1));
    let back: CachedPage = read_in(&dir, &key).expect("the file is still there");
    assert_eq!(back.at, 0, "an expired entry should not be revived");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn trending_searches_are_cached_with_the_same_lifetime() {
    let dir = test_dir("trending");
    let cache = Cache::in_dir(dir.clone());
    cache.store_trending(&["甲".to_string(), "乙".to_string()]);
    assert_eq!(
        cache.load_trending(),
        Some(vec!["甲".to_string(), "乙".to_string()])
    );
    cache.remove_trending();
    assert!(cache.load_trending().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
