use serde::Serialize;
use std::path::Path;

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

#[derive(Debug, Clone, Serialize)]
pub struct ShelfItem {
    pub id: i64,
    pub shelf_id: i64,
    pub path: String,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Shelf {
    pub id: i64,
    pub name: String,
    pub items: Vec<ShelfItem>,
}

pub fn list_shelves(db: &Db) -> anyhow::Result<Vec<Shelf>> {
    db.with_conn(|conn| {
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM shelves", [], |r| r.get(0))?;
        if count == 0 {
            conn.execute("INSERT INTO shelves (name) VALUES ('Shelf 1')", [])?;
        }

        let mut s_stmt = conn.prepare("SELECT id, name FROM shelves ORDER BY id ASC")?;
        let shelves_raw: Vec<(i64, String)> = s_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(Result::ok)
            .collect();

        let mut i_stmt = conn.prepare(
            "SELECT id, shelf_id, path, position
             FROM shelf_items
             WHERE shelf_id = ?1
             ORDER BY position ASC, id ASC",
        )?;

        let mut out = Vec::with_capacity(shelves_raw.len());
        for (id, name) in shelves_raw {
            let items: Vec<ShelfItem> = i_stmt
                .query_map([id], |r| {
                    let path: String = r.get(2)?;
                    let file_name = Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    Ok(ShelfItem {
                        id: r.get(0)?,
                        shelf_id: r.get(1)?,
                        path,
                        name: file_name,
                        position: r.get(3)?,
                    })
                })?
                .filter_map(Result::ok)
                .collect();
            out.push(Shelf { id, name, items });
        }
        Ok(out)
    })
}

pub fn create_shelf(db: &Db, name: &str) -> anyhow::Result<i64> {
    let clean = name.trim();
    if clean.is_empty() {
        anyhow::bail!("Shelf name cannot be empty");
    }
    db.with_conn(|conn| {
        conn.execute("INSERT INTO shelves (name) VALUES (?1)", [clean])?;
        Ok(conn.last_insert_rowid())
    })
}

pub fn delete_shelf(db: &Db, id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM shelves WHERE id = ?1", [id])?;
        Ok(())
    })
}

pub fn add_files(db: &Db, shelf_id: i64, paths: &[String]) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        let mut next_pos: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM shelf_items WHERE shelf_id = ?1",
            [shelf_id],
            |r| r.get(0),
        )?;
        for p in paths {
            let trimmed = p.trim();
            if trimmed.is_empty() {
                continue;
            }
            let exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM shelf_items WHERE shelf_id = ?1 AND path = ?2)",
                rusqlite::params![shelf_id, trimmed],
                |r| r.get(0),
            )?;
            if !exists {
                conn.execute(
                    "INSERT INTO shelf_items (shelf_id, path, position) VALUES (?1, ?2, ?3)",
                    rusqlite::params![shelf_id, trimmed, next_pos],
                )?;
                next_pos += 1;
            }
        }
        Ok(())
    })
}

pub fn remove_item(db: &Db, item_id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM shelf_items WHERE id = ?1", [item_id])?;
        Ok(())
    })
}

/// Converts an image file to `target_ext` (`png`, `jpg`, `webp`, `bmp`, `gif`),
/// writing a new file next to the original without modifying the original (FS-02).
pub fn convert_image(source_path: &str, target_ext: &str) -> anyhow::Result<String> {
    let src = Path::new(source_path);
    if !src.is_file() {
        anyhow::bail!("Source file not found");
    }

    let ext_lower = target_ext.trim().to_ascii_lowercase();
    let format = match ext_lower.as_str() {
        "png" => image::ImageFormat::Png,
        "jpg" | "jpeg" => image::ImageFormat::Jpeg,
        "webp" => image::ImageFormat::WebP,
        "bmp" => image::ImageFormat::Bmp,
        "gif" => image::ImageFormat::Gif,
        _ => anyhow::bail!("Unsupported target format: {target_ext}"),
    };

    let parent = src.parent().unwrap_or_else(|| Path::new("."));
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "converted".to_string());

    let mut dest = parent.join(format!("{stem}.{ext_lower}"));
    if dest.exists() {
        dest = parent.join(format!("{stem}_converted.{ext_lower}"));
        let mut idx = 2u32;
        while dest.exists() {
            dest = parent.join(format!("{stem}_converted_{idx}.{ext_lower}"));
            idx += 1;
        }
    }

    let img = image::open(src)?;
    if format == image::ImageFormat::Jpeg {
        img.to_rgb8().save_with_format(&dest, format)?;
    } else {
        img.save_with_format(&dest, format)?;
    }
    Ok(dest.to_string_lossy().to_string())
}

pub struct ShelfModule;

impl Module for ShelfModule {
    fn id(&self) -> &'static str {
        "shelf"
    }

    fn name(&self) -> &'static str {
        "Shelves"
    }

    fn description(&self) -> &'static str {
        "Multiple drag-and-drop file shelves"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelves_store_and_remove_files() {
        let dir = std::env::temp_dir().join(format!("gexi_shelf_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let shelves = list_shelves(&db).expect("list_shelves");
        assert_eq!(shelves.len(), 1);
        let sid = shelves[0].id;

        add_files(
            &db,
            sid,
            &[
                "C:\\temp\\a.txt".to_string(),
                "C:\\temp\\b.png".to_string(),
                "C:\\temp\\a.txt".to_string(),
            ],
        )
        .expect("add_files");

        let after = list_shelves(&db).expect("list after");
        assert_eq!(after[0].items.len(), 2);
        assert_eq!(after[0].items[0].name, "a.txt");

        remove_item(&db, after[0].items[0].id).expect("remove_item");
        let after_del = list_shelves(&db).expect("list after del");
        assert_eq!(after_del[0].items.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn convert_image_writes_new_file_and_preserves_original() {
        let dir = std::env::temp_dir().join(format!("gexi_img_conv_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let src = dir.join("sample.png");
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([124, 108, 255, 255]));
        img.save(&src).expect("save sample png");
        let orig_bytes = std::fs::read(&src).expect("read orig");

        let out_path = convert_image(&src.to_string_lossy(), "jpg").expect("convert to jpg");
        assert!(Path::new(&out_path).is_file());
        assert_ne!(out_path, src.to_string_lossy());
        assert_eq!(std::fs::read(&src).expect("read orig after"), orig_bytes);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
