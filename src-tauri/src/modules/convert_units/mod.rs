use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

const CURRENCY_CACHE_KEY: &str = "currency_rates_usd";
const CACHE_TTL_SECS: i64 = 12 * 3600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrencyRates {
    pub base: String,
    pub date: String,
    pub rates: BTreeMap<String, f64>,
    pub fetched_at: i64,
    pub from_cache: bool,
}

#[derive(Debug, Deserialize)]
struct FrankfurterResp {
    base: String,
    date: String,
    rates: BTreeMap<String, f64>,
}

pub fn convert_unit(category: &str, value: f64, from: &str, to: &str) -> anyhow::Result<f64> {
    if category == "temperature" {
        let celsius = match from {
            "C" => value,
            "F" => (value - 32.0) * 5.0 / 9.0,
            "K" => value - 273.15,
            _ => anyhow::bail!("Unsupported temperature unit: {from}"),
        };
        return match to {
            "C" => Ok(celsius),
            "F" => Ok(celsius * 9.0 / 5.0 + 32.0),
            "K" => Ok(celsius + 273.15),
            _ => anyhow::bail!("Unsupported temperature unit: {to}"),
        };
    }

    let factor_from = unit_factor(category, from)?;
    let factor_to = unit_factor(category, to)?;
    Ok(value * factor_from / factor_to)
}

fn unit_factor(category: &str, unit: &str) -> anyhow::Result<f64> {
    let f = match (category, unit) {
        ("length", "mm") => 0.001,
        ("length", "cm") => 0.01,
        ("length", "m") => 1.0,
        ("length", "km") => 1000.0,
        ("length", "in") => 0.0254,
        ("length", "ft") => 0.3048,
        ("length", "yd") => 0.9144,
        ("length", "mi") => 1609.344,

        ("weight", "g") => 0.001,
        ("weight", "kg") => 1.0,
        ("weight", "oz") => 0.028_349_523_125,
        ("weight", "lb") => 0.453_592_37,

        ("data", "B") => 1.0,
        ("data", "KB") => 1024.0,
        ("data", "MB") => 1024.0 * 1024.0,
        ("data", "GB") => 1024.0 * 1024.0 * 1024.0,
        ("data", "TB") => 1024.0 * 1024.0 * 1024.0 * 1024.0,

        ("speed", "m/s") => 1.0,
        ("speed", "km/h") => 1.0 / 3.6,
        ("speed", "mph") => 0.44704,

        _ => anyhow::bail!("Unsupported unit '{unit}' in category '{category}'"),
    };
    Ok(f)
}

pub fn load_cached_rates(db: &Db) -> anyhow::Result<Option<CurrencyRates>> {
    db.with_conn(|conn| {
        let row: Option<(String, i64)> = conn
            .query_row(
                "SELECT value, fetched_at FROM cache WHERE key = ?1",
                [CURRENCY_CACHE_KEY],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();

        match row {
            Some((json_str, fetched_at)) => {
                let mut parsed: CurrencyRates = serde_json::from_str(&json_str)?;
                parsed.fetched_at = fetched_at;
                parsed.from_cache = true;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    })
}

pub async fn get_currency_rates(
    db: &Db,
    online_allowed: bool,
    force_refresh: bool,
) -> anyhow::Result<CurrencyRates> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let cached = load_cached_rates(db)?;
    if !online_allowed {
        return cached.ok_or_else(|| {
            anyhow::anyhow!("Online tools are turned off and no cached currency rates exist")
        });
    }

    if !force_refresh {
        if let Some(ref c) = cached {
            if now - c.fetched_at < CACHE_TTL_SECS {
                return Ok(c.clone());
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let resp: FrankfurterResp = client
        .get("https://api.frankfurter.app/latest?from=USD")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut rates = resp.rates;
    rates.insert(resp.base.clone(), 1.0);

    let result = CurrencyRates {
        base: resp.base,
        date: resp.date,
        rates,
        fetched_at: now,
        from_cache: false,
    };

    let serialized = serde_json::to_string(&result)?;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO cache (key, value, fetched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, fetched_at = excluded.fetched_at",
            rusqlite::params![CURRENCY_CACHE_KEY, serialized, now],
        )?;
        Ok(())
    })?;

    Ok(result)
}

pub struct ConvertUnitsModule;

impl Module for ConvertUnitsModule {
    fn id(&self) -> &'static str {
        "convert_units"
    }

    fn name(&self) -> &'static str {
        "Convert"
    }

    fn description(&self) -> &'static str {
        "Unit and offline-cached currency converter"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_conversions_are_accurate() {
        let km = convert_unit("length", 1.0, "mi", "km").expect("mi to km");
        assert!((km - 1.609344).abs() < 1e-6);

        let f = convert_unit("temperature", 100.0, "C", "F").expect("C to F");
        assert!((f - 212.0).abs() < 1e-6);
    }

    #[tokio::test]
    async fn offline_mode_uses_cache_and_never_calls_network() {
        let dir = std::env::temp_dir().join(format!("gexi_curr_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let err = get_currency_rates(&db, false, true).await;
        assert!(
            err.is_err(),
            "must not call network when online_tools is off"
        );

        let mut map = BTreeMap::new();
        map.insert("USD".to_string(), 1.0);
        map.insert("EUR".to_string(), 0.92);
        let cached = CurrencyRates {
            base: "USD".to_string(),
            date: "2026-12-12".to_string(),
            rates: map,
            fetched_at: 100,
            from_cache: true,
        };
        let json = serde_json::to_string(&cached).expect("serialize");
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cache (key, value, fetched_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![CURRENCY_CACHE_KEY, json, 100],
            )?;
            Ok(())
        })
        .expect("insert cache");

        let loaded = get_currency_rates(&db, false, true)
            .await
            .expect("should return cached rates offline");
        assert!(loaded.from_cache);
        assert_eq!(loaded.date, "2026-12-12");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
