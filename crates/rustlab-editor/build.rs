//! Recover the standard prelude from the build toolchain for offline fallback.
//! No compiler executable, registry or project needs to be opened by the UI
//! when the learner has explicitly disabled the analyzer.
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
use syn::{Item, UseTree, Visibility};

fn exports(tree: &UseTree, parent: &str, names: &mut BTreeSet<String>) {
    match tree {
        UseTree::Name(item) => {
            let name = item.ident.to_string();
            names.insert(if name == "self" {
                parent.to_string()
            } else {
                name
            });
        }
        UseTree::Rename(item) => {
            names.insert(item.rename.to_string());
        }
        UseTree::Group(group) => {
            for child in &group.items {
                exports(child, parent, names)
            }
        }
        UseTree::Path(item) => exports(&item.tree, &item.ident.to_string(), names),
        UseTree::Glob(_) => {}
    }
}

fn library() -> Option<PathBuf> {
    let root = Command::new(env::var_os("RUSTC")?)
        .args(["--print", "sysroot"])
        .output()
        .ok()?;
    let root = String::from_utf8(root.stdout).ok()?;
    let path = Path::new(root.trim()).join("lib/rustlib/src/rust/library");
    path.is_dir().then_some(path)
}

fn build_index(root: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for relative in ["std/src/prelude/v1.rs", "core/src/prelude/mod.rs"] {
        let file = root.join(relative);
        println!("cargo:rerun-if-changed={}", file.display());
        let Some(syntax) = fs::read_to_string(file)
            .ok()
            .and_then(|s| syn::parse_file(&s).ok())
        else {
            continue;
        };
        let mut items = syntax.items;
        if relative.starts_with("core/") {
            items = items
                .into_iter()
                .filter_map(|item| match item {
                    Item::Mod(m) if m.ident == "rust_2024" => m.content.map(|(_, items)| items),
                    _ => None,
                })
                .flatten()
                .collect();
        }
        for item in items {
            if let Item::Use(import) = item
                && matches!(import.vis, Visibility::Public(_))
                && !import
                    .attrs
                    .iter()
                    .any(|a| a.path().is_ident("unstable") || a.path().is_ident("deprecated"))
            {
                exports(&import.tree, "", &mut names);
            }
        }
    }
    // Only identify macros which are actually exported by the prelude.
    // The source files may use compiler-only syntax outside the declarations.
    for relative in [
        "std/src/macros.rs",
        "alloc/src/macros.rs",
        "core/src/macros/mod.rs",
    ] {
        let file = root.join(relative);
        println!("cargo:rerun-if-changed={}", file.display());
        if let Ok(text) = fs::read_to_string(file) {
            for line in text.lines() {
                if let Some(def) = line.trim_start().strip_prefix("macro_rules! ")
                    && let Some(name) = def.split_whitespace().next()
                    && names.remove(name)
                {
                    names.insert(format!("{name}!"));
                }
            }
        }
    }
    names.retain(|name| name.starts_with(char::is_uppercase) || name.ends_with('!'));
    names
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let names = library().map(|dir| build_index(&dir)).unwrap_or_default();
    if names.is_empty() {
        println!(
            "cargo:warning=rust-src unavailable, offline completion will use file declarations and language keywords"
        );
    }
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("prelude.txt");
    fs::write(path, names.into_iter().collect::<Vec<_>>().join("\n")).unwrap();
}
