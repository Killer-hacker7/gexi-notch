use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

const WEATHER_CACHE_KEY: &str = "weather_forecast";
const WEATHER_TTL_SECS: i64 = 30 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyPoint {
    pub time: String,
    pub temp_c: f64,
    pub code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPoint {
    pub date: String,
    pub min_c: f64,
    pub max_c: f64,
    pub code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherForecast {
    pub city: String,
    pub current_temp_c: f64,
    pub wind_kmh: f64,
    pub weather_code: i32,
    pub hourly: Vec<HourlyPoint>,
    pub daily: Vec<DailyPoint>,
    pub fetched_at: i64,
    pub from_cache: bool,
    pub attribution: String,
}

#[derive(Debug, Deserialize)]
struct GeoResp {
    results: Option<Vec<GeoItem>>,
}

#[derive(Debug, Deserialize)]
struct GeoItem {
    name: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Debug, Deserialize)]
struct ForecastResp {
    current: CurrentBlock,
    hourly: HourlyBlock,
    daily: DailyBlock,
}

#[derive(Debug, Deserialize)]
struct CurrentBlock {
    temperature_2m: f64,
    wind_speed_10m: f64,
    weather_code: i32,
}

#[derive(Debug, Deserialize)]
struct HourlyBlock {
    time: Vec<String>,
    temperature_2m: Vec<f64>,
    weather_code: Vec<i32>,
}

#[derive(Debug, Deserialize)]
struct DailyBlock {
    time: Vec<String>,
    temperature_2m_min: Vec<f64>,
    temperature_2m_max: Vec<f64>,
    weather_code: Vec<i32>,
}

pub fn load_cached_weather(db: &Db) -> anyhow::Result<Option<WeatherForecast>> {
    db.with_conn(|conn| {
        let row: Option<(String, i64)> = conn
            .query_row(
                "SELECT value, fetched_at FROM cache WHERE key = ?1",
                [WEATHER_CACHE_KEY],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();

        match row {
            Some((json_str, fetched_at)) => {
                let mut parsed: WeatherForecast = serde_json::from_str(&json_str)?;
                parsed.fetched_at = fetched_at;
                parsed.from_cache = true;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    })
}

#[derive(Debug, Deserialize)]
struct IpGeoResp {
    city: Option<String>,
}

async fn detect_online_city(client: &reqwest::Client) -> Option<String> {
    let resp = client
        .get("https://get.geojs.io/v1/ip/geo.json")
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json::<IpGeoResp>()
        .await
        .ok()?;
    resp.city
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
}

#[cfg(test)]
pub async fn get_weather(
    db: &Db,
    city_query: Option<String>,
    online_allowed: bool,
    force_refresh: bool,
) -> anyhow::Result<WeatherForecast> {
    get_weather_with_default(db, city_query, None, online_allowed, force_refresh).await
}

pub trait WeatherProvider: Send + Sync {
    fn fetch_forecast<'a>(
        &'a self,
        client: &'a reqwest::Client,
        city_name: &'a str,
        now: i64,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = anyhow::Result<WeatherForecast>> + Send + 'a>,
    >;
}

/// Open-Meteo free-tier provider (non-commercial use only; swap this trait impl before commercial release).
pub struct OpenMeteoProvider;

impl WeatherProvider for OpenMeteoProvider {
    fn fetch_forecast<'a>(
        &'a self,
        client: &'a reqwest::Client,
        city_name: &'a str,
        now: i64,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = anyhow::Result<WeatherForecast>> + Send + 'a>,
    > {
        Box::pin(async move {
            let encoded_city = crate::modules::links::encode_query_component(city_name);
            let geo_url = format!(
                "https://geocoding-api.open-meteo.com/v1/search?name={encoded_city}&count=1&language=en&format=json"
            );
            let geo: GeoResp = client
                .get(&geo_url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;

            let place = geo
                .results
                .and_then(|mut r| r.drain(..).next())
                .ok_or_else(|| anyhow::anyhow!("City not found: {city_name}"))?;

            let forecast_url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min,weather_code&timezone=auto&forecast_days=5",
                place.latitude, place.longitude
            );
            let resp: ForecastResp = client
                .get(&forecast_url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;

            let hourly = resp
                .hourly
                .time
                .into_iter()
                .zip(resp.hourly.temperature_2m)
                .zip(resp.hourly.weather_code)
                .take(8)
                .map(|((time, temp_c), code)| HourlyPoint { time, temp_c, code })
                .collect();

            let daily = resp
                .daily
                .time
                .into_iter()
                .zip(resp.daily.temperature_2m_min)
                .zip(resp.daily.temperature_2m_max)
                .zip(resp.daily.weather_code)
                .map(|(((date, min_c), max_c), code)| DailyPoint {
                    date,
                    min_c,
                    max_c,
                    code,
                })
                .collect();

            Ok(WeatherForecast {
                city: place.name,
                current_temp_c: resp.current.temperature_2m,
                wind_kmh: resp.current.wind_speed_10m,
                weather_code: resp.current.weather_code,
                hourly,
                daily,
                fetched_at: now,
                from_cache: false,
                attribution: "Weather data by Open-Meteo.com (non-commercial)".to_string(),
            })
        })
    }
}

pub async fn get_weather_with_default(
    db: &Db,
    city_query: Option<String>,
    saved_city: Option<String>,
    online_allowed: bool,
    force_refresh: bool,
) -> anyhow::Result<WeatherForecast> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let cached = load_cached_weather(db)?;
    let requested_city = city_query
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty());

    if !online_allowed {
        return cached.ok_or_else(|| {
            anyhow::anyhow!("Online tools are turned off and no cached weather forecast exists")
        });
    }

    if !force_refresh && requested_city.is_none() {
        if let Some(ref c) = cached {
            if now - c.fetched_at < WEATHER_TTL_SECS {
                return Ok(c.clone());
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    let city_name = match requested_city
        .or(saved_city)
        .or_else(|| cached.as_ref().map(|c| c.city.clone()))
    {
        Some(c) => c,
        None => match detect_online_city(&client).await {
            Some(c) => c,
            None => crate::platform::detect_desktop_city().unwrap_or_else(|| "London".to_string()),
        },
    };

    let provider = OpenMeteoProvider;
    let forecast = provider.fetch_forecast(&client, &city_name, now).await?;

    let serialized = serde_json::to_string(&forecast)?;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO cache (key, value, fetched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, fetched_at = excluded.fetched_at",
            rusqlite::params![WEATHER_CACHE_KEY, serialized, now],
        )?;
        Ok(())
    })?;

    Ok(forecast)
}

pub struct WeatherModule;

impl Module for WeatherModule {
    fn id(&self) -> &'static str {
        "weather"
    }

    fn name(&self) -> &'static str {
        "Weather"
    }

    fn description(&self) -> &'static str {
        "Current, hourly, and daily forecast (Open-Meteo)"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn weather_offline_mode_uses_cache_and_blocks_network() {
        let dir = std::env::temp_dir().join(format!("gexi_weather_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        assert!(get_weather(&db, Some("Tokyo".into()), false, true)
            .await
            .is_err());

        let sample = WeatherForecast {
            city: "Tokyo".to_string(),
            current_temp_c: 14.5,
            wind_kmh: 8.2,
            weather_code: 1,
            hourly: vec![],
            daily: vec![],
            fetched_at: 100,
            from_cache: true,
            attribution: "Open-Meteo.com".to_string(),
        };
        let json = serde_json::to_string(&sample).expect("serialize");
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cache (key, value, fetched_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![WEATHER_CACHE_KEY, json, 100],
            )?;
            Ok(())
        })
        .expect("insert");

        let loaded = get_weather(&db, None, false, true)
            .await
            .expect("cached weather");
        assert!(loaded.from_cache);
        assert_eq!(loaded.city, "Tokyo");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
