//! User-selected, read-only tool folders. Never a source of move authority.
use anyhow::{ensure, Result};
use std::{
    collections::{BTreeMap, HashSet},
    os::unix::fs::MetadataExt,
    path::Path,
};

pub fn slug(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && id != "all"
        && !id.starts_with("sk-")
}

pub fn validate(roots: &BTreeMap<String, String>) -> Result<()> {
    ensure!(
        roots.len() <= 64,
        "最多添加 64 个目录 · Up to 64 custom folders"
    );
    if roots.is_empty() {
        return Ok(());
    }
    let catalog = crate::harnesses::catalog();
    let mut seen = HashSet::new();
    for (id, path) in roots {
        ensure!(
            slug(id) && !catalog.iter().any(|h| h.id == id),
            "请使用未被占用的小写工具 ID · Choose a new lowercase tool ID"
        );
        let cli_dir = path.strip_prefix(&format!(".{id}/")).is_some_and(|dir| {
            matches!(dir, "logs" | "sessions" | "cache" | "tmp" | "worktrees")
                && !matches!(
                    id.as_str(),
                    "ssh"
                        | "gnupg"
                        | "aws"
                        | "azure"
                        | "kube"
                        | "docker"
                        | "git"
                        | "npm"
                        | "local"
                        | "cache"
                        | "config"
                        | "trash"
                )
        });
        let name = [
            "Library/Application Support/",
            "Library/Caches/",
            "Library/Logs/",
            ".config/",
            ".local/share/",
            ".cache/",
        ]
        .iter()
        .find_map(|prefix| path.strip_prefix(prefix));
        ensure!(
            cli_dir
                || name.is_some_and(|s| !s.is_empty()
                    && s.len() <= 120
                    && s.trim() == s
                    && !s.starts_with('.')
                    && !s.contains(['/', '\\', ':'])
                    && !s.chars().any(char::is_control)),
            "请选择工具的专属子目录 · Use a dedicated tool folder"
        );
        let lower = path.to_lowercase();
        ensure!(
            lower != "library/application support/afterrun"
                && !lower.starts_with("library/application support/com.apple.")
                && !matches!(
                    lower.as_str(),
                    ".config/gh"
                        | ".config/gcloud"
                        | ".config/git"
                        | ".config/ssh"
                        | ".config/aws"
                        | ".local/share/amp"
                        | "library/caches/go-build"
                        | "library/caches/chromium"
                        | "library/caches/ms-playwright"
                        | "library/caches/ms-playwright-mcp"
                )
                && seen.insert(lower.clone())
                && !catalog.iter().flat_map(|h| &h.roots).any(|r| {
                    let builtin = r.to_lowercase();
                    Path::new(&lower).starts_with(&builtin)
                        || Path::new(&builtin).starts_with(&lower)
                }),
            "已跟踪或受保护的目录 · Already tracked or protected"
        );
    }
    Ok(())
}

pub fn check_dir(home: &Path, relative: &str) -> Result<()> {
    let path = home.join(relative);
    let message="目录须已存在、属于当前用户且无符号链接 · Select an existing, owned, non-linked tool folder";
    let dir = crate::scan::directory(&path)
        .map_err(|_| anyhow::anyhow!(message))?
        .metadata()?;
    let user = home.metadata()?;
    ensure!(
        dir.dev() == user.dev() && dir.uid() == user.uid() && path.canonicalize()? == path,
        message
    );
    Ok(())
}
