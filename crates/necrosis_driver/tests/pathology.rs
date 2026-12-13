use std::{fs, path::Path, process::Command};

fn generate(root: &Path, target: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .args(["doc", target])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn read_pages(root: &Path) -> String {
    let folder = root.join("target/doc");
    let assets = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .unwrap();
    fs::read_dir(assets)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "html"))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect()
}

#[test]
fn bundled_reference_has_std_exports_and_real_anatomy_and_theme_previews() {
    let temp = tempfile::tempdir().unwrap();
    generate(temp.path(), "std");
    let index = fs::read_to_string(temp.path().join("target/doc/index.html")).unwrap();
    for entry in [
        "std::io",
        "read_line",
        "println",
        "Option",
        "Iterator",
        "std::ui::anatomy",
        "Clamp",
        "space.md",
    ] {
        assert!(index.contains(entry), "{entry}");
    }
    let pages = read_pages(temp.path());
    for entry in [
        "title='Field preview'",
        "<input",
        "aria-label=\"label\"",
        "title='ink preview'",
        "@media (prefers-color-scheme: dark)",
        "title='type.body preview'",
        "font-size:",
    ] {
        assert!(pages.contains(entry), "{entry}");
    }
}

#[test]
fn attached_comments_are_escaped_and_the_surface_itself_is_rendered() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("view.nc"), "/// Disconnected\n\n/// A <safe> surface\n/// with two lines.\nsurface Card() { Text(\"actual card\") }").unwrap();
    generate(temp.path(), "view.nc");
    let pages = read_pages(temp.path());
    assert!(pages.contains("A &lt;safe&gt; surface\nwith two lines."));
    assert!(!pages.contains("Disconnected"));
    assert!(pages.contains(">actual card</span>"));
}

#[test]
fn rebuilding_replaces_old_pages_and_preserves_the_last_good_index_on_error() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = root.join("view.nc");
    fs::write(&file, "surface Old() { Text(\"old page\") }").unwrap();
    generate(root, "view.nc");
    fs::write(&file, "surface New() { Text(\"new page\") }").unwrap();
    generate(root, "view.nc");
    let folder = root.join("target/doc");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    let previous = fs::read(folder.join("index.html")).unwrap();
    fs::write(file, "surface Incomplete(").unwrap();
    assert!(!Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .args(["doc", "view.nc"])
        .current_dir(root)
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read(folder.join("index.html")).unwrap(), previous);
    let pages = read_pages(root);
    assert!(pages.contains("new page"));
    assert!(!pages.contains("old page"));
}
