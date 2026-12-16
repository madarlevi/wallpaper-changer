use std::fs;
use std::path::Path;
use wallpaper_changer::config::{LooseImages, Selection};
use wallpaper_changer::scan::{ROOT_GROUP, is_image, scan_mode};

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"x").unwrap();
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    touch(&r.join("Avatar/1.png"));
    touch(&r.join("Avatar/2.JPG"));
    touch(&r.join("Avatar/notes.txt"));
    touch(&r.join("Avatar/extra/3.webp"));
    touch(&r.join("Éhezők viadala/a.jpeg"));
    touch(&r.join(".hidden/x.png"));
    fs::create_dir_all(r.join("Üres")).unwrap();
    touch(&r.join("loose1.png"));
    touch(&r.join("loose2.bmp"));
    touch(&r.join("readme.md"));
    dir
}

#[test]
fn groups_are_subfolders() {
    let dir = fixture();
    let groups = scan_mode(dir.path(), &Selection::default()).unwrap();
    let keys: Vec<&str> = groups.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(keys, [ROOT_GROUP, "Avatar", "Éhezők viadala", "Üres"]);

    let avatar = groups.iter().find(|g| g.key == "Avatar").unwrap();
    assert_eq!(
        avatar.images.len(),
        3,
        "recursive and case-insensitive: {:?}",
        avatar.images
    );
    assert!(
        groups
            .iter()
            .find(|g| g.key == "Üres")
            .unwrap()
            .images
            .is_empty()
    );
    assert_eq!(
        groups
            .iter()
            .find(|g| g.key == ROOT_GROUP)
            .unwrap()
            .images
            .len(),
        2
    );
}

#[test]
fn non_recursive_skips_nested_folders() {
    let dir = fixture();
    let sel = Selection {
        recursive: false,
        ..Selection::default()
    };
    let groups = scan_mode(dir.path(), &sel).unwrap();
    let avatar = groups.iter().find(|g| g.key == "Avatar").unwrap();
    assert_eq!(avatar.images.len(), 2);
}

#[test]
fn loose_images_each_own_group() {
    let dir = fixture();
    let sel = Selection {
        loose_images: LooseImages::EachOwnGroup,
        ..Selection::default()
    };
    let groups = scan_mode(dir.path(), &sel).unwrap();
    assert!(
        groups
            .iter()
            .any(|g| g.key == "loose1.png" && g.images.len() == 1)
    );
    assert!(groups.iter().any(|g| g.key == "loose2.bmp"));
    assert!(!groups.iter().any(|g| g.key == ROOT_GROUP));
}

#[test]
fn loose_images_ignored() {
    let dir = fixture();
    let sel = Selection {
        loose_images: LooseImages::Ignore,
        ..Selection::default()
    };
    let groups = scan_mode(dir.path(), &sel).unwrap();
    assert!(
        !groups
            .iter()
            .any(|g| g.key == ROOT_GROUP || g.key.starts_with("loose"))
    );
}

#[test]
fn extension_filter_is_configurable() {
    let dir = fixture();
    let sel = Selection {
        extensions: vec!["png".into()],
        ..Selection::default()
    };
    let groups = scan_mode(dir.path(), &sel).unwrap();
    let avatar = groups.iter().find(|g| g.key == "Avatar").unwrap();
    assert_eq!(avatar.images.len(), 1);
}

#[test]
fn images_are_sorted() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["c.png", "a.png", "b.png"] {
        touch(&dir.path().join("G").join(name));
    }
    let groups = scan_mode(dir.path(), &Selection::default()).unwrap();
    let names: Vec<_> = groups[0]
        .images
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["a.png", "b.png", "c.png"]);
}

#[test]
fn missing_folder_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(scan_mode(&dir.path().join("nope"), &Selection::default()).is_err());
}

#[test]
fn is_image_checks_extension() {
    let exts = vec!["png".to_string(), "jpg".to_string()];
    assert!(is_image(Path::new("a.PNG"), &exts));
    assert!(is_image(Path::new("dir/a.jpg"), &exts));
    assert!(!is_image(Path::new("a.png.txt"), &exts));
    assert!(!is_image(Path::new("png"), &exts));
}
