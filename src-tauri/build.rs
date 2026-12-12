// Every app command gets its own `allow-<command>` permission, so the
// capability in `capabilities/main.json` grants exactly what the UI uses.
const COMMANDS: &[&str] = &[
    "get_snapshot",
    "validate_app",
    "create_app",
    "update_app",
    "delete_app",
    "build_app",
    "cancel_build",
    "launch_app",
    "reveal_app",
    "reveal_path",
    "read_build_log",
    "update_settings",
    "get_cache_size",
    "clear_build_cache",
    "app_data_paths",
    "app_problems",
    "old_copies",
    "read_extension",
    "export_app",
    "import_app_file",
    "take_opened_file",
    "remove_old_copy",
    "reset_app_data",
    "read_icon_preview",
    "app_changelog",
    "quit_app",
    "fetch_site_icon",
];

fn main() {
    runtime_version();
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}

/// The runtime's version, as `NATIVY_RUNTIME_VERSION`: its package version
/// and a hash of its source, `0.1.0+1a2b3c4d`. Each app records the version
/// it was made from, and Nativy offers **Update apps** when it differs, so
/// any change to the runtime is offered without anyone raising a number
/// (REWRITE_PLAN.md §13 item 18).
///
/// Hashed: every file under `runtime/` but build output (`target`, `gen`)
/// and the notes (`*.md`, `LICENSE`), by path and content, with carriage
/// returns dropped so a checkout with CRLF endings hashes the same.
fn runtime_version() {
    use std::path::{Path, PathBuf};

    const SKIPPED_FOLDERS: &[&str] = &["target", "gen", "node_modules", ".pake"];

    /// Collects the files under `dir`; true when no skipped folder is inside
    /// it, so cargo may watch the whole folder.
    fn walk(dir: &Path, files: &mut Vec<PathBuf>, watch: &mut Vec<PathBuf>) -> bool {
        let mut entries: Vec<_> = std::fs::read_dir(dir).expect("the runtime's folder").flatten().map(|e| e.path()).collect();
        entries.sort();
        let mut clean = true;
        for path in entries {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if path.is_dir() {
                if SKIPPED_FOLDERS.contains(&name.as_str()) || !walk(&path, files, watch) {
                    clean = false;
                }
            } else {
                if !name.ends_with(".md") && name != "LICENSE" {
                    files.push(path.clone());
                }
                watch.push(path);
            }
        }
        if clean {
            watch.push(dir.to_path_buf());
        }
        clean
    }

    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("runtime");
    let (mut files, mut watch) = (Vec::new(), Vec::new());
    walk(&runtime, &mut files, &mut watch);

    // FNV-1a, 64 bits: enough to tell one runtime from another.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for file in &files {
        let relative = file.strip_prefix(&runtime).unwrap().to_string_lossy().replace('\\', "/");
        add(relative.as_bytes());
        add(&[0]);
        let content: Vec<u8> = std::fs::read(file).expect("a runtime file").into_iter().filter(|&b| b != b'\r').collect();
        add(&content);
        add(&[0]);
    }

    let manifest = std::fs::read_to_string(runtime.join("src-tauri").join("Cargo.toml")).expect("the runtime's Cargo.toml");
    let package = &manifest[manifest.find("[package]").expect("a [package] table")..];
    let version = package
        .lines()
        .find_map(|line| line.trim().strip_prefix("version = \"")?.split('"').next())
        .expect("the runtime's version");

    println!("cargo:rustc-env=NATIVY_RUNTIME_VERSION={version}+{:08x}", hash >> 32);
    for path in watch {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
