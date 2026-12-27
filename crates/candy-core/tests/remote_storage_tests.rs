use candy_core::state::media_state::compute_remote_fingerprint;
use candy_core::storage::bookmark_repo::StoredRemoteBookmark;
use candy_core::storage::db::LibraryDb;
use std::fs;

#[test]
fn remote_fingerprint_and_sqlite_v2_bookmarks_crud() {
    let (sz1, h1) = compute_remote_fingerprint("webdav://nas/Movies/A.mkv", Some(4_294_967_296));
    let (sz2, h2) = compute_remote_fingerprint("webdav://nas/Movies/B.mkv", Some(4_294_967_296));
    assert_eq!(sz1, 4_294_967_296);
    assert_eq!(sz2, 4_294_967_296);
    assert_ne!(h1, 0);
    assert_ne!(h1, h2);

    let tmp_dir = std::env::temp_dir().join(format!("candy_bookmark_db_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();
    let db_path = tmp_dir.join("library.db");

    let db = LibraryDb::open(&db_path).expect("open db");
    let bm = StoredRemoteBookmark {
        id: "nas-main".into(),
        label: "Living Room NAS".into(),
        protocol: "webdav".into(),
        endpoint: "webdav://192.168.1.50:5005/Movies".into(),
        username: Some("media".into()),
        created_at: 1_700_000_000,
        last_used: 1_700_000_100,
    };
    db.upsert_remote_bookmark(&bm).expect("upsert");

    let list = db.list_remote_bookmarks().expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].label, "Living Room NAS");

    db.touch_remote_bookmark("nas-main", 1_700_000_500)
        .expect("touch");
    let updated = db.list_remote_bookmarks().expect("list updated");
    assert_eq!(updated[0].last_used, 1_700_000_500);

    assert!(db.delete_remote_bookmark("nas-main").expect("delete"));
    assert!(db.list_remote_bookmarks().expect("empty").is_empty());

    drop(db);
    let _ = fs::remove_dir_all(&tmp_dir);
}
