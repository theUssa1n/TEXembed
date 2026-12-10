//! Loads real catalogs when `TEXEMBED_SAMPLES` points at a folder of PC
//! `.textures` / `.streamtex` files (searched recursively). Skipped otherwise,
//! so the suite still passes on machines without the game files.
//!
//! For every file it checks that loading works, every entry has sane header
//! values, and that saving without edits reproduces the original bytes.

use std::fs;
use std::path::{Path, PathBuf};

use texembed::{
    load_streamtex_file, load_textures_file, save_streamtex_file, save_textures_file, FileType,
};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect(&path, out);
        } else if matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("textures" | "streamtex")
        ) {
            out.push(path);
        }
    }
}

#[test]
fn real_catalogs_load_and_round_trip() {
    let Some(root) = std::env::var_os("TEXEMBED_SAMPLES") else {
        eprintln!("TEXEMBED_SAMPLES not set; skipping");
        return;
    };
    let mut files = Vec::new();
    collect(Path::new(&root), &mut files);
    assert!(!files.is_empty(), "no sample files found");

    let out_dir = std::env::temp_dir().join(format!("texembed-samples-{}", std::process::id()));
    fs::create_dir_all(&out_dir).unwrap();

    let mut total_textures = 0usize;
    let mut volumes = 0usize;
    let mut cubes = 0usize;
    for path in &files {
        let original = fs::read(path).unwrap();
        let loaded = match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("textures") => load_textures_file(path.clone()),
            _ => load_streamtex_file(path.clone()),
        }
        .unwrap_or_else(|e| panic!("{} failed to load: {e}", path.display()));

        for dds in &loaded.dds_list {
            assert!(
                dds.width > 0 && dds.height > 0,
                "{}: empty size",
                path.display()
            );
            assert!(
                dds.bytes.len() >= 128 && &dds.bytes[0..4] == b"DDS ",
                "{}: not a DDS",
                path.display()
            );
            total_textures += 1;
            let caps2 = u32::from_le_bytes(dds.bytes[112..116].try_into().unwrap());
            if caps2 & 0x0020_0000 != 0 {
                volumes += 1;
            }
            if caps2 & 0x200 != 0 {
                cubes += 1;
            }
        }

        let copy = out_dir.join(path.file_name().unwrap());
        match loaded.file_type {
            FileType::Textures => save_textures_file(&loaded, &copy).unwrap(),
            FileType::Streamtex => save_streamtex_file(&loaded, &copy).unwrap(),
        }
        assert!(
            fs::read(&copy).unwrap() == original,
            "{}: saving without edits changed the file",
            path.display()
        );
        eprintln!("ok {} ({} textures)", path.display(), loaded.dds_list.len());
    }
    eprintln!(
        "{} files, {total_textures} textures ({volumes} volume, {cubes} cube)",
        files.len()
    );
    let _ = fs::remove_dir_all(&out_dir);
}
