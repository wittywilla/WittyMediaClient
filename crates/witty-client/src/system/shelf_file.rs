//! The rows for an Apple TV's home screen, written where its extension reads them: a folder the two share. It holds the
//! rows as `shelf.json` and their pictures in `shelf/`, and nothing that signs in anywhere.

use std::path::Path;

use super::Shelf;

const ROWS: &str = "shelf.json";
const PICTURES: &str = "shelf";

/// Puts these rows and their pictures, from `pictures`, into `shared`. No rows: what was there goes.
pub fn write(shared: &Path, pictures: Option<&Path>, rows: &[Shelf]) -> std::io::Result<()> {
    let kept = shared.join(PICTURES);
    // The old pictures go first: they may be of titles this person no longer has, or of somebody else's.
    match std::fs::remove_dir_all(&kept) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    if rows.iter().all(|row| row.items.is_empty()) {
        return match std::fs::remove_file(shared.join(ROWS)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(&kept)?;
    for item in rows.iter().flat_map(|row| &row.items) {
        // A picture is a plain name in the app's own folder, and never a way out of it.
        let plain = !item.picture.is_empty() && !item.picture.contains(['/', '\\']) && !item.picture.starts_with('.');
        if let Some(from) = pictures.filter(|_| plain) {
            // One that isn't there leaves its title without a picture.
            let _ = std::fs::copy(from.join(&item.picture), kept.join(&item.picture));
        }
    }
    // Written beside and moved over, so the extension never reads half of it.
    let beside = shared.join("shelf.json.new");
    std::fs::write(&beside, serde_json::to_vec(rows)?)?;
    std::fs::rename(beside, shared.join(ROWS))
}

#[cfg(test)]
mod tests {
    use super::super::ShelfItem;
    use super::*;

    #[test]
    fn rows_are_written_with_their_pictures_and_signing_out_takes_both_away() {
        let top = std::env::temp_dir().join(format!("witty-shelf-{}", std::process::id()));
        let (shared, pictures) = (top.join("shared"), top.join("app"));
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(pictures.join("1.img"), b"picture").unwrap();
        std::fs::write(top.join("secret"), b"not a picture").unwrap();
        let item = |picture: &str| ShelfItem { id: "1".into(), picture: picture.into(), ..ShelfItem::default() };
        let rows = [Shelf { kind: "new".into(), title: "New".into(), items: vec![item("1.img"), item("../secret")] }];
        write(&shared, Some(&pictures), &rows).unwrap();
        assert!(shared.join("shelf/1.img").is_file() && shared.join("shelf.json").is_file());
        assert_eq!(std::fs::read_dir(shared.join("shelf")).unwrap().count(), 1);
        write(&shared, Some(&pictures), &[]).unwrap();
        assert!(!shared.join("shelf.json").exists() && !shared.join("shelf").exists());
        let _ = std::fs::remove_dir_all(&top);
    }
}
