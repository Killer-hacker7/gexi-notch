use serde::Serialize;

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform;

#[derive(Debug, Clone, Serialize)]
pub struct LinkItem {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub tags: String,
}

pub fn list_links(db: &Db) -> anyhow::Result<Vec<LinkItem>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare("SELECT id, title, url, tags FROM links ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(LinkItem {
                id: row.get(0)?,
                title: row.get(1)?,
                url: row.get(2)?,
                tags: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

pub fn add_link(db: &Db, title: &str, url: &str, tags: &str) -> anyhow::Result<()> {
    let clean_url = url.trim();
    if !clean_url.starts_with("http://") && !clean_url.starts_with("https://") {
        anyhow::bail!("URL must start with http:// or https://");
    }
    let clean_title = if title.trim().is_empty() {
        clean_url
    } else {
        title.trim()
    };
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO links (title, url, tags) VALUES (?1, ?2, ?3)",
            rusqlite::params![clean_title, clean_url, tags.trim()],
        )?;
        Ok(())
    })
}

pub fn delete_link(db: &Db, id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM links WHERE id = ?1", [id])?;
        Ok(())
    })
}

pub fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.trim().as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn build_search_url(engine: &str, query: &str) -> anyhow::Result<String> {
    let encoded = encode_query_component(query);
    if encoded.is_empty() {
        anyhow::bail!("Search query cannot be empty");
    }
    let url = match engine {
        "google" => format!("https://www.google.com/search?q={encoded}"),
        "youtube" => format!("https://www.youtube.com/results?search_query={encoded}"),
        "github" => format!("https://github.com/search?q={encoded}"),
        "stackoverflow" => format!("https://stackoverflow.com/search?q={encoded}"),
        _ => anyhow::bail!("Unknown search engine: {engine}"),
    };
    Ok(url)
}

pub fn open_url(url: &str) -> anyhow::Result<()> {
    platform::open_url_in_browser(url)
}

pub struct LinksModule;

impl Module for LinksModule {
    fn id(&self) -> &'static str {
        "links"
    }

    fn name(&self) -> &'static str {
        "Links"
    }

    fn description(&self) -> &'static str {
        "Saved links and quick web search"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_urls_and_links_db_work() {
        assert_eq!(
            build_search_url("github", "tauri rust").expect("github url"),
            "https://github.com/search?q=tauri+rust"
        );
        assert_eq!(
            build_search_url("stackoverflow", "c++ & rust").expect("so url"),
            "https://stackoverflow.com/search?q=c%2B%2B+%26+rust"
        );

        let dir = std::env::temp_dir().join(format!("gexi_links_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        add_link(&db, "Docs", "https://tauri.app", "dev").expect("add_link");
        let links = list_links(&db).expect("list_links");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].title, "Docs");

        delete_link(&db, links[0].id).expect("delete_link");
        assert!(list_links(&db).expect("list_links").is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
