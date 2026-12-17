use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use glob::{MatchOptions, Pattern};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, value};

const BASE: &str = "v_escape-base";
// The generator and runtime ship together. Patches share the same runtime API.
const BASE_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);

pub struct Manifest {
    path: PathBuf,
    doc: DocumentMut,
    original: String,
}

fn table<'a>(parent: &'a mut dyn TableLike, key: &str) -> Result<&'a mut dyn TableLike> {
    parent
        .entry(key)
        .or_insert_with(|| {
            let mut section = Table::new();
            section.set_implicit(matches!(key, "metadata" | "docs"));
            Item::Table(section)
        })
        .as_table_like_mut()
        .with_context(|| format!("Expected a table for {key}"))
}

impl Manifest {
    pub fn read(path: PathBuf) -> Result<Self> {
        let original = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read Cargo.toml at {}", path.display()))?;
        let doc = original
            .parse()
            .with_context(|| format!("Failed to parse Cargo.toml at {}", path.display()))?;
        Ok(Self {
            path,
            doc,
            original,
        })
    }

    pub fn save(self) -> Result<()> {
        let mut updated = self.doc.to_string();
        if self.original.contains("\r\n") {
            updated = updated.replace("\r\n", "\n").replace('\n', "\r\n");
        }
        if updated != self.original {
            fs::write(self.path, updated)?;
        }
        Ok(())
    }

    pub fn package_name(&self) -> Result<String> {
        let name = self
            .doc
            .get("package")
            .context("Expected a package section in Cargo.toml")?
            .as_table_like()
            .context("Expected a table for package")?
            .get("name")
            .context("Expected a name in package section")?
            .as_str()
            .context("Expected a name as str")?;
        Ok(name.to_owned())
    }

    // Cargo may not be able to load the crate yet (missing src/lib.rs or inherited dependency).
    fn parent_workspace(&self) -> Result<Option<Self>> {
        if self.doc.contains_key("workspace") {
            return Ok(None);
        }
        let dir = self
            .path
            .parent()
            .context("Missing crate directory")?
            .canonicalize()?;
        if let Some(path) = self.doc["package"].get("workspace").and_then(Item::as_str) {
            let root = Self::read(dir.join(path).join("Cargo.toml"))?;
            anyhow::ensure!(
                root.doc.contains_key("workspace"),
                "Missing [workspace] in {}",
                root.path.display()
            );
            return Ok(Some(root));
        }
        for ancestor in dir.ancestors().skip(1) {
            let path = ancestor.join("Cargo.toml");
            if !path.try_exists()? {
                continue;
            }
            let root = Self::read(path)?;
            let Some(workspace) = root.doc.get("workspace") else {
                continue;
            };
            let relative = dir.strip_prefix(ancestor)?;
            if matches_path(workspace, "members", relative)?
                && !matches_path(workspace, "exclude", relative)?
            {
                return Ok(Some(root));
            }
            break;
        }
        Ok(None)
    }

    pub fn configure(&mut self) -> Result<Option<Self>> {
        let dependencies = table(self.doc.as_table_mut(), "dependencies")?;
        let mut base = InlineTable::new();
        base.insert("workspace", true.into());
        let dep = dependencies.entry(BASE).or_insert(value(base));
        let inherited = dep.get("workspace").and_then(Item::as_bool) == Some(true);

        let package = table(self.doc.as_table_mut(), "package")?;
        let metadata = table(package, "metadata")?;
        let docs = table(metadata, "docs")?;
        table(docs, "rs")?
            .entry("all-features")
            .or_insert(value(true));

        let features = table(self.doc.as_table_mut(), "features")?;
        for (key, required) in [
            ("default", &["std", "string", "fmt", "bytes"][..]),
            ("std", &["v_escape-base/std", "alloc"]),
            ("alloc", &["v_escape-base/alloc"]),
            ("string", &["v_escape-base/string"]),
            ("fmt", &["v_escape-base/fmt"]),
            ("bytes", &["v_escape-base/bytes"]),
        ] {
            if key == "default" && features.contains_key(key) {
                continue;
            }
            let entries = features
                .entry(key)
                .or_insert(value(Array::new()))
                .as_array_mut()
                .with_context(|| format!("Expected an array for features.{key}"))?;
            for &feature in required {
                if !entries.iter().any(|entry| entry.as_str() == Some(feature)) {
                    entries.push(feature);
                }
            }
        }

        if !inherited {
            return Ok(None);
        }
        let mut parent = self.parent_workspace()?;
        let root = parent.as_mut().unwrap_or(self);
        let workspace = table(root.doc.as_table_mut(), "workspace")?;
        table(workspace, "dependencies")?
            .entry(BASE)
            .or_insert(value(BASE_VERSION));
        Ok(parent)
    }
}

fn matches_path(workspace: &Item, key: &str, path: &Path) -> Result<bool> {
    let Some(patterns) = workspace.get(key) else {
        return Ok(false);
    };
    for pattern in patterns.as_array().context("Expected workspace paths")? {
        let pattern = Pattern::new(
            pattern
                .as_str()
                .context("Expected a workspace path")?
                .trim_start_matches("./")
                .trim_end_matches('/'),
        )?;
        if pattern.matches_path_with(
            path,
            MatchOptions {
                require_literal_separator: true,
                ..MatchOptions::new()
            },
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}
