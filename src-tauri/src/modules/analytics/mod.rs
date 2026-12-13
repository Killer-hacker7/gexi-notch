use serde::{Deserialize, Serialize};

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform;

const CRED_TARGET: &str = "Gexi:analytics:api_key";
const CONFIG_KEY: &str = "analytics_config";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AnalyticsConfig {
    pub provider: String,
    pub site_id: String,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalyticsStats {
    pub provider: String,
    pub site_id: String,
    pub live_visitors: Option<i64>,
    pub daily_visitors: Option<i64>,
    pub daily_pageviews: Option<i64>,
}

pub fn load_config(db: &Db) -> anyhow::Result<AnalyticsConfig> {
    let mut cfg: AnalyticsConfig = db.with_conn(|conn| {
        let json: Option<String> = conn
            .query_row(
                "SELECT value FROM cache WHERE key = ?1",
                [CONFIG_KEY],
                |r| r.get(0),
            )
            .ok();
        match json {
            Some(s) => Ok(serde_json::from_str(&s)?),
            None => Ok(AnalyticsConfig {
                provider: "plausible".to_string(),
                site_id: String::new(),
                has_api_key: false,
            }),
        }
    })?;
    cfg.has_api_key = platform::read_credential(CRED_TARGET).is_some();
    Ok(cfg)
}

pub fn save_config(
    db: &Db,
    provider: &str,
    site_id: &str,
    api_key: Option<&str>,
) -> anyhow::Result<AnalyticsConfig> {
    let clean_provider = match provider.trim().to_ascii_lowercase().as_str() {
        "datafast" => "datafast".to_string(),
        _ => "plausible".to_string(),
    };
    let clean_site = site_id.trim().to_string();

    if let Some(key) = api_key {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            platform::delete_credential(CRED_TARGET)?;
        } else {
            platform::save_credential(CRED_TARGET, trimmed)?;
        }
    }

    let cfg = AnalyticsConfig {
        provider: clean_provider,
        site_id: clean_site,
        has_api_key: platform::read_credential(CRED_TARGET).is_some(),
    };
    let json = serde_json::to_string(&cfg)?;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO cache (key, value, fetched_at) VALUES (?1, ?2, 0)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![CONFIG_KEY, json],
        )?;
        Ok(())
    })?;
    Ok(cfg)
}

pub async fn fetch_stats(db: &Db, online_allowed: bool) -> anyhow::Result<AnalyticsStats> {
    if !online_allowed {
        anyhow::bail!("Online tools are turned off");
    }
    let cfg = load_config(db)?;
    if cfg.site_id.is_empty() {
        anyhow::bail!("Add a site ID in Analytics first");
    }
    let api_key = platform::read_credential(CRED_TARGET)
        .ok_or_else(|| anyhow::anyhow!("Add an API key (stored in Windows Credential Manager)"))?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    if cfg.provider == "datafast" {
        let url = format!(
            "https://datafa.st/api/v1/analytics/overview?websiteId={}",
            crate::modules::links::encode_query_component(&cfg.site_id)
        );
        let val: serde_json::Value = client
            .get(&url)
            .bearer_auth(&api_key)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        return Ok(AnalyticsStats {
            provider: cfg.provider,
            site_id: cfg.site_id,
            live_visitors: val.get("realtimeVisitors").and_then(|v| v.as_i64()),
            daily_visitors: val.get("visitors").and_then(|v| v.as_i64()),
            daily_pageviews: val.get("pageviews").and_then(|v| v.as_i64()),
        });
    }

    let site_q = crate::modules::links::encode_query_component(&cfg.site_id);
    let rt_url = format!("https://plausible.io/api/v1/stats/realtime/visitors?site_id={site_q}");
    let live_visitors: Option<i64> = client
        .get(&rt_url)
        .bearer_auth(&api_key)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .ok();

    let agg_url = format!(
        "https://plausible.io/api/v1/stats/aggregate?site_id={site_q}&period=day&metrics=visitors,pageviews"
    );
    let agg: serde_json::Value = client
        .get(&agg_url)
        .bearer_auth(&api_key)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(AnalyticsStats {
        provider: cfg.provider,
        site_id: cfg.site_id,
        live_visitors,
        daily_visitors: agg
            .pointer("/results/visitors/value")
            .and_then(|v| v.as_i64()),
        daily_pageviews: agg
            .pointer("/results/pageviews/value")
            .and_then(|v| v.as_i64()),
    })
}

pub struct AnalyticsModule;

impl Module for AnalyticsModule {
    fn id(&self) -> &'static str {
        "analytics"
    }

    fn name(&self) -> &'static str {
        "Analytics"
    }

    fn description(&self) -> &'static str {
        "Plausible and DataFast live site figures"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn analytics_respects_online_tools_off() {
        let dir = std::env::temp_dir().join(format!("gexi_an_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        assert!(fetch_stats(&db, false).await.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
