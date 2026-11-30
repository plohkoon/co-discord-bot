//! Frontend assets: the `<head>` tags that load the React app, and the asset
//! version Inertia uses to notice a deploy.
//!
//! In development the tags point at the Vite dev server, which serves modules
//! with hot reload. In production they come from Vite's build manifest
//! (`frontend/dist/.vite/manifest.json`), which maps the entry point to its
//! content-hashed output files.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The Vite entry point, as named in `frontend/vite.config.ts`.
const ENTRY: &str = "src/app.tsx";

#[derive(Debug, Clone)]
pub enum AssetSource {
    /// Load modules from a running Vite dev server, e.g. `http://localhost:5173`.
    DevServer(String),
    /// Serve the production build from this directory (Vite's `outDir`).
    Build(PathBuf),
}

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error(
        "no frontend build at {0}: run `just build` (or `cd frontend && bun run build`), \
         or set VITE_DEV_SERVER to use the Vite dev server"
    )]
    MissingManifest(PathBuf),
    #[error("could not read Vite manifest {path}: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid Vite manifest: {0}")]
    Invalid(#[from] serde_json::Error),
    #[error("Vite manifest has no entry for {ENTRY}")]
    MissingEntry,
}

/// Resolved once at startup and shared by every page render.
#[derive(Debug)]
pub struct Assets {
    /// Tags placed in the document `<head>`.
    pub head_tags: String,
    /// Inertia asset version. Changes whenever the built entry's hash does, so
    /// open tabs do a full reload after a deploy instead of running stale JS.
    pub version: String,
    /// Directory of static files served at the site root (icons, built assets).
    pub static_dir: PathBuf,
}

impl Assets {
    pub fn load(source: &AssetSource) -> Result<Self, AssetError> {
        match source {
            AssetSource::DevServer(url) => Ok(Self::dev_server(url)),
            AssetSource::Build(dir) => Self::build(dir),
        }
    }

    fn dev_server(url: &str) -> Self {
        let url = url.trim_end_matches('/');
        // @vitejs/plugin-react's preamble: without it, React Fast Refresh
        // refuses to run on a page whose HTML Vite didn't serve itself.
        let head_tags = format!(
            r#"<script type="module">
import RefreshRuntime from "{url}/@react-refresh"
RefreshRuntime.injectIntoGlobalHook(window)
window.$RefreshReg$ = () => {{}}
window.$RefreshSig$ = () => (type) => type
window.__vite_plugin_react_preamble_installed__ = true
</script>
<script type="module" src="{url}/@vite/client"></script>
<script type="module" src="{url}/{ENTRY}"></script>"#
        );
        Self {
            head_tags,
            version: "development".into(),
            // Vite serves `frontend/public` itself, but only on its own origin;
            // pages are on ours, so serve the same files here too.
            static_dir: PathBuf::from("frontend/public"),
        }
    }

    fn build(dir: &Path) -> Result<Self, AssetError> {
        let path = dir.join(".vite/manifest.json");
        let text = std::fs::read_to_string(&path).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                AssetError::MissingManifest(dir.to_path_buf())
            } else {
                AssetError::Unreadable {
                    path: path.clone(),
                    source,
                }
            }
        })?;
        let manifest: Manifest = serde_json::from_str(&text)?;
        let entry = manifest.get(ENTRY).ok_or(AssetError::MissingEntry)?;

        let mut head_tags = String::new();
        for css in manifest.stylesheets(ENTRY) {
            let _ = writeln!(head_tags, r#"<link rel="stylesheet" href="/{css}">"#);
        }
        for chunk in manifest.imported_files(ENTRY) {
            let _ = writeln!(head_tags, r#"<link rel="modulepreload" href="/{chunk}">"#);
        }
        let _ = write!(
            head_tags,
            r#"<script type="module" src="/{}"></script>"#,
            entry.file
        );

        Ok(Self {
            head_tags,
            version: entry.file.clone(),
            static_dir: dir.to_path_buf(),
        })
    }
}

#[derive(Debug, Deserialize)]
struct Chunk {
    file: String,
    #[serde(default)]
    css: Vec<String>,
    #[serde(default)]
    imports: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(transparent)]
struct Manifest(HashMap<String, Chunk>);

impl Manifest {
    fn get(&self, key: &str) -> Option<&Chunk> {
        self.0.get(key)
    }

    /// Every chunk statically imported by `key`, transitively.
    fn imports(&self, key: &str) -> BTreeSet<&str> {
        let mut seen = BTreeSet::new();
        let mut stack = vec![key];
        while let Some(current) = stack.pop() {
            for import in self
                .get(current)
                .map(|c| c.imports.as_slice())
                .unwrap_or_default()
            {
                if seen.insert(import.as_str()) {
                    stack.push(import);
                }
            }
        }
        seen
    }

    fn imported_files(&self, key: &str) -> Vec<&str> {
        self.imports(key)
            .into_iter()
            .filter_map(|k| self.get(k))
            .map(|c| c.file.as_str())
            .collect()
    }

    /// CSS for the entry and everything it imports, in a stable order.
    fn stylesheets(&self, key: &str) -> BTreeSet<&str> {
        std::iter::once(key)
            .chain(self.imports(key))
            .filter_map(|k| self.get(k))
            .flat_map(|c| c.css.iter().map(String::as_str))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_tags_come_from_the_manifest() {
        let dir = std::env::temp_dir().join(format!("co-web-assets-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".vite")).unwrap();
        std::fs::write(
            dir.join(".vite/manifest.json"),
            r#"{
              "src/app.tsx": {"file": "assets/app-AbC.js", "isEntry": true,
                              "css": ["assets/app-XyZ.css"], "imports": ["_vendor.js"]},
              "_vendor.js": {"file": "assets/vendor-123.js", "css": ["assets/vendor-456.css"]}
            }"#,
        )
        .unwrap();

        let assets = Assets::load(&AssetSource::Build(dir.clone())).unwrap();

        assert_eq!(assets.version, "assets/app-AbC.js");
        assert!(
            assets
                .head_tags
                .contains(r#"<link rel="stylesheet" href="/assets/app-XyZ.css">"#)
        );
        assert!(
            assets
                .head_tags
                .contains(r#"<link rel="stylesheet" href="/assets/vendor-456.css">"#)
        );
        assert!(
            assets
                .head_tags
                .contains(r#"<link rel="modulepreload" href="/assets/vendor-123.js">"#)
        );
        assert!(
            assets
                .head_tags
                .contains(r#"<script type="module" src="/assets/app-AbC.js">"#)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_build_says_how_to_make_one() {
        let err = Assets::load(&AssetSource::Build("/nonexistent".into())).unwrap_err();
        assert!(err.to_string().contains("just build"));
    }
}
