use crate::wmo::{format_temp, format_temp_short, parse_coordinates, weather_description, weather_icon};
use lorena_common::{CoreResult, LorenaPaths, read_json_optional, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CACHE_TTL_MS: u64 = 600_000; // 10 minutos

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLocation {
    pub name: String,
    #[serde(default)]
    pub detail: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HourlySlot {
    pub hour: String,
    pub code: i32,
    pub is_day: bool,
    pub icon: String,
    pub temp_c: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WeatherCache {
    temp_c: f64,
    #[serde(default)]
    feels_like_c: f64,
    #[serde(default)]
    temp_max_c: f64,
    #[serde(default)]
    temp_min_c: f64,
    #[serde(default)]
    humidity: i32,
    #[serde(default)]
    wind_kmh: i32,
    #[serde(default)]
    weather_code: i32,
    #[serde(default = "default_true")]
    is_day: bool,
    #[serde(default)]
    hourly_forecast: Vec<HourlySlot>,
    #[serde(default)]
    last_updated_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WeatherPersistedState {
    #[serde(default)]
    manual_mode: bool,
    #[serde(default = "default_location_name")]
    location_name: String,
    #[serde(default)]
    location_detail: String,
    #[serde(default)]
    latitude: f64,
    #[serde(default)]
    longitude: f64,
    #[serde(default)]
    has_coordinates: bool,
    #[serde(default = "default_unit")]
    unit: String,
    #[serde(default)]
    saved_locations: Vec<SavedLocation>,
    #[serde(default)]
    cache: Option<WeatherCache>,
}

impl Default for WeatherPersistedState {
    fn default() -> Self {
        Self {
            manual_mode: false,
            location_name: default_location_name(),
            location_detail: String::new(),
            latitude: 0.0,
            longitude: 0.0,
            has_coordinates: false,
            unit: default_unit(),
            saved_locations: Vec::new(),
            cache: None,
        }
    }
}

/// Snapshot pasivo publicado en `$XDG_RUNTIME_DIR/lorena-core/weather.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    pub manual_mode: bool,
    pub location_name: String,
    pub location_detail: String,
    pub latitude: f64,
    pub longitude: f64,
    pub has_coordinates: bool,
    pub unit: String,
    pub saved_locations: Vec<SavedLocation>,
    pub loading: bool,
    pub has_data: bool,
    pub error_message: String,
    pub temp_c: f64,
    pub feels_like_c: f64,
    pub temp_max_c: f64,
    pub temp_min_c: f64,
    pub humidity: i32,
    pub wind_kmh: i32,
    pub weather_code: i32,
    pub is_day: bool,
    pub hourly_forecast: Vec<HourlySlot>,
    pub last_updated_ms: u64,
    pub icon: String,
    pub condition_text: String,
    pub temp_text: String,
    pub feels_like_text: String,
    pub high_low_text: String,
}

#[derive(Debug, Deserialize)]
struct IpWhoResponse {
    success: Option<bool>,
    city: Option<String>,
    region: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoForecast {
    current: Option<OpenMeteoCurrent>,
    daily: Option<OpenMeteoDaily>,
    hourly: Option<OpenMeteoHourly>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    time: Option<String>,
    temperature_2m: Option<f64>,
    relative_humidity_2m: Option<f64>,
    apparent_temperature: Option<f64>,
    is_day: Option<i32>,
    weather_code: Option<i32>,
    wind_speed_10m: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoDaily {
    temperature_2m_max: Option<Vec<f64>>,
    temperature_2m_min: Option<Vec<f64>>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoHourly {
    time: Option<Vec<String>>,
    temperature_2m: Option<Vec<f64>>,
    weather_code: Option<Vec<i32>>,
    is_day: Option<Vec<i32>>,
}

#[derive(Debug, Deserialize)]
struct GeocodingResponse {
    results: Option<Vec<GeocodingItem>>,
}

#[derive(Debug, Deserialize)]
struct GeocodingItem {
    name: String,
    admin1: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
    latitude: f64,
    longitude: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub results: Vec<SavedLocation>,
    pub error: String,
}

pub struct WeatherEngine {
    paths: LorenaPaths,
    client: reqwest::Client,
}

impl WeatherEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("lorena-core/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { paths, client }
    }

    fn load_state(&self) -> WeatherPersistedState {
        read_json_optional::<WeatherPersistedState>(&self.paths.weather_state_file()).unwrap_or_default()
    }

    fn save_and_publish(
        &self,
        state: &WeatherPersistedState,
        loading: bool,
        error_message: &str,
    ) -> CoreResult<WeatherSnapshot> {
        let _ = write_json_atomic(&self.paths.weather_state_file(), state);
        let snap = build_snapshot(state, loading, error_message);
        write_json_atomic(&self.paths.runtime_weather_file(), &snap)?;
        Ok(snap)
    }

    pub async fn refresh(&self, force: bool) -> CoreResult<WeatherSnapshot> {
        let mut state = self.load_state();
        let now = now_ms();

        if !force
            && let Some(ref cache) = state.cache
            && now.saturating_sub(cache.last_updated_ms) < CACHE_TTL_MS
        {
            return self.save_and_publish(&state, false, "");
        }

        if (!state.has_coordinates || (!state.manual_mode && force))
            && let Err(err_msg) = self.detect_auto_into(&mut state).await
            && !state.has_coordinates
        {
            return self.save_and_publish(&state, false, &err_msg);
        }

        self.fetch_forecast_into(&mut state).await
    }

    pub async fn toggle_unit(&self) -> CoreResult<WeatherSnapshot> {
        let mut state = self.load_state();
        state.unit = if state.unit == "C" { "F".to_string() } else { "C".to_string() };
        self.save_and_publish(&state, false, "")
    }

    pub async fn use_auto_location(&self) -> CoreResult<WeatherSnapshot> {
        let mut state = self.load_state();
        state.manual_mode = false;
        state.has_coordinates = false;
        if let Err(err_msg) = self.detect_auto_into(&mut state).await {
            return self.save_and_publish(&state, false, &err_msg);
        }
        self.fetch_forecast_into(&mut state).await
    }

    pub async fn select_manual_location(
        &self,
        name: &str,
        detail: &str,
        latitude: f64,
        longitude: f64,
    ) -> CoreResult<WeatherSnapshot> {
        let mut state = self.load_state();
        state.manual_mode = true;
        state.location_name = if name.trim().is_empty() { "Manual".to_string() } else { name.trim().to_string() };
        state.location_detail = detail.trim().to_string();
        state.latitude = latitude;
        state.longitude = longitude;
        state.has_coordinates = true;

        let mut updated = vec![SavedLocation {
            name: state.location_name.clone(),
            detail: state.location_detail.clone(),
            latitude,
            longitude,
        }];
        for prev in &state.saved_locations {
            if (prev.latitude - latitude).abs() < 0.01 && (prev.longitude - longitude).abs() < 0.01 {
                continue;
            }
            updated.push(prev.clone());
            if updated.len() >= 4 {
                break;
            }
        }
        state.saved_locations = updated;
        self.fetch_forecast_into(&mut state).await
    }

    pub async fn search_locations(&self, raw_query: &str) -> SearchResponse {
        let q = raw_query.trim();
        if q.len() < 2 {
            return SearchResponse { results: Vec::new(), error: String::new() };
        }

        if let Some((lat, lon)) = parse_coordinates(q) {
            return SearchResponse {
                results: vec![SavedLocation {
                    name: format!("{lat:.2}, {lon:.2}"),
                    detail: "Coordenadas exactas".to_string(),
                    latitude: lat,
                    longitude: lon,
                }],
                error: String::new(),
            };
        }

        let resp = self
            .client
            .get("https://geocoding-api.open-meteo.com/v1/search")
            .query(&[("name", q), ("count", "5"), ("language", "es"), ("format", "json")])
            .send()
            .await;

        let Ok(resp) = resp else {
            return SearchResponse {
                results: Vec::new(),
                error: "Sin conexión al buscador".to_string(),
            };
        };

        if !resp.status().is_success() {
            return SearchResponse {
                results: Vec::new(),
                error: "Sin conexión al buscador".to_string(),
            };
        }

        match resp.json::<GeocodingResponse>().await {
            Ok(data) => {
                let items = data.results.unwrap_or_default();
                let mapped: Vec<SavedLocation> = items
                    .into_iter()
                    .map(|r| {
                        let mut parts = Vec::new();
                        if let Some(ref a1) = r.admin1
                            && !a1.is_empty()
                            && a1 != &r.name
                        {
                            parts.push(a1.as_str());
                        }
                        if let Some(ref cc) = r.country_code
                            && !cc.is_empty()
                        {
                            parts.push(cc.as_str());
                        } else if let Some(ref c) = r.country
                            && !c.is_empty()
                        {
                            parts.push(c.as_str());
                        }
                        SavedLocation {
                            name: r.name,
                            detail: parts.join(", "),
                            latitude: r.latitude,
                            longitude: r.longitude,
                        }
                    })
                    .collect();
                let error = if mapped.is_empty() {
                    format!("Sin resultados para \"{q}\"")
                } else {
                    String::new()
                };
                SearchResponse { results: mapped, error }
            }
            Err(_) => SearchResponse {
                results: Vec::new(),
                error: "Error leyendo ciudades".to_string(),
            },
        }
    }

    async fn detect_auto_into(&self, state: &mut WeatherPersistedState) -> Result<(), String> {
        let resp = self
            .client
            .get("https://ipwho.is/")
            .send()
            .await
            .map_err(|_| "No se pudo detectar ubicación (usa 󰍎 manual)".to_string())?;

        if !resp.status().is_success() {
            return Err("No se pudo detectar ubicación (usa 󰍎 manual)".to_string());
        }

        let data = resp
            .json::<IpWhoResponse>()
            .await
            .map_err(|_| "No se pudo detectar ubicación (usa 󰍎 manual)".to_string())?;

        if data.success == Some(false) {
            return Err("No se pudo detectar ubicación (usa 󰍎 manual)".to_string());
        }

        let (Some(lat), Some(lon)) = (data.latitude, data.longitude) else {
            return Err("No se pudo detectar ubicación (usa 󰍎 manual)".to_string());
        };

        state.location_name = data
            .city
            .filter(|s| !s.is_empty())
            .or_else(|| data.region.filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "Local".to_string());
        state.location_detail = data
            .country_code
            .filter(|s| !s.is_empty())
            .or_else(|| data.country.filter(|s| !s.is_empty()))
            .unwrap_or_default();
        state.latitude = lat;
        state.longitude = lon;
        state.has_coordinates = true;
        Ok(())
    }

    async fn fetch_forecast_into(&self, state: &mut WeatherPersistedState) -> CoreResult<WeatherSnapshot> {
        let lat_str = format!("{:.4}", state.latitude);
        let lon_str = format!("{:.4}", state.longitude);

        let resp = self
            .client
            .get("https://api.open-meteo.com/v1/forecast")
            .query(&[
                ("latitude", lat_str.as_str()),
                ("longitude", lon_str.as_str()),
                (
                    "current",
                    "temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,wind_speed_10m",
                ),
                ("hourly", "temperature_2m,weather_code,is_day"),
                ("daily", "temperature_2m_max,temperature_2m_min"),
                ("forecast_days", "2"),
                ("timezone", "auto"),
            ])
            .send()
            .await;

        let Ok(resp) = resp else {
            return self.save_and_publish(state, false, "Sin conexión con Open-Meteo");
        };

        if !resp.status().is_success() {
            return self.save_and_publish(state, false, "Sin conexión con Open-Meteo");
        }

        let Ok(data) = resp.json::<OpenMeteoForecast>().await else {
            return self.save_and_publish(state, false, "Error procesando datos de clima");
        };

        let cur = data.current.as_ref();
        let temp_c = cur.and_then(|c| c.temperature_2m).unwrap_or(0.0);
        let feels_like_c = cur.and_then(|c| c.apparent_temperature).unwrap_or(temp_c);
        let humidity = cur.and_then(|c| c.relative_humidity_2m).map(|v| v.round() as i32).unwrap_or(0);
        let wind_kmh = cur.and_then(|c| c.wind_speed_10m).map(|v| v.round() as i32).unwrap_or(0);
        let weather_code = cur.and_then(|c| c.weather_code).unwrap_or(0);
        let is_day = cur.and_then(|c| c.is_day).map(|v| v == 1).unwrap_or(true);

        let temp_max_c = data
            .daily
            .as_ref()
            .and_then(|d| d.temperature_2m_max.as_ref())
            .and_then(|v| v.first().copied())
            .unwrap_or(temp_c);
        let temp_min_c = data
            .daily
            .as_ref()
            .and_then(|d| d.temperature_2m_min.as_ref())
            .and_then(|v| v.first().copied())
            .unwrap_or(temp_c);

        let cur_time_prefix = cur
            .and_then(|c| c.time.as_deref())
            .map(|t| t.get(..13).unwrap_or(t))
            .unwrap_or("");

        let hourly_forecast = build_hourly_slots(data.hourly.as_ref(), cur_time_prefix);

        state.cache = Some(WeatherCache {
            temp_c,
            feels_like_c,
            temp_max_c,
            temp_min_c,
            humidity,
            wind_kmh,
            weather_code,
            is_day,
            hourly_forecast,
            last_updated_ms: now_ms(),
        });

        tracing::debug!(location = %state.location_name, temp_c, "weather.json actualizado");
        self.save_and_publish(state, false, "")
    }
}

fn build_hourly_slots(hourly: Option<&OpenMeteoHourly>, cur_time_prefix: &str) -> Vec<HourlySlot> {
    let Some(h) = hourly else { return Vec::new() };
    let (Some(times), Some(temps), Some(codes)) = (&h.time, &h.temperature_2m, &h.weather_code) else {
        return Vec::new();
    };

    let start_idx = if !cur_time_prefix.is_empty() {
        times
            .iter()
            .position(|iso| iso.get(..13).unwrap_or(iso.as_str()) >= cur_time_prefix)
            .unwrap_or(0)
    } else {
        0
    };

    let mut slots = Vec::with_capacity(4);
    for offset in [3usize, 6, 9, 12] {
        let idx = start_idx + offset;
        let (Some(iso), Some(&temp_c), Some(&code)) = (times.get(idx), temps.get(idx), codes.get(idx)) else {
            break;
        };
        let hhmm = iso.get(11..16).unwrap_or(iso.as_str()).to_string();
        let is_day = h.is_day.as_ref().and_then(|v| v.get(idx)).map(|&d| d == 1).unwrap_or(true);
        slots.push(HourlySlot {
            hour: hhmm,
            code,
            is_day,
            icon: weather_icon(code, is_day).to_string(),
            temp_c,
        });
    }
    slots
}

fn build_snapshot(state: &WeatherPersistedState, loading: bool, error_message: &str) -> WeatherSnapshot {
    let unit = if state.unit == "F" { "F" } else { "C" };
    if let Some(ref c) = state.cache {
        WeatherSnapshot {
            manual_mode: state.manual_mode,
            location_name: state.location_name.clone(),
            location_detail: state.location_detail.clone(),
            latitude: state.latitude,
            longitude: state.longitude,
            has_coordinates: state.has_coordinates,
            unit: unit.to_string(),
            saved_locations: state.saved_locations.clone(),
            loading,
            has_data: true,
            error_message: error_message.to_string(),
            temp_c: c.temp_c,
            feels_like_c: c.feels_like_c,
            temp_max_c: c.temp_max_c,
            temp_min_c: c.temp_min_c,
            humidity: c.humidity,
            wind_kmh: c.wind_kmh,
            weather_code: c.weather_code,
            is_day: c.is_day,
            hourly_forecast: c.hourly_forecast.clone(),
            last_updated_ms: c.last_updated_ms,
            icon: weather_icon(c.weather_code, c.is_day).to_string(),
            condition_text: weather_description(c.weather_code).to_string(),
            temp_text: format_temp(c.temp_c, unit),
            feels_like_text: format_temp(c.feels_like_c, unit),
            high_low_text: format!(
                "H: {}  L: {}",
                format_temp_short(c.temp_max_c, unit),
                format_temp_short(c.temp_min_c, unit)
            ),
        }
    } else {
        WeatherSnapshot {
            manual_mode: state.manual_mode,
            location_name: state.location_name.clone(),
            location_detail: state.location_detail.clone(),
            latitude: state.latitude,
            longitude: state.longitude,
            has_coordinates: state.has_coordinates,
            unit: unit.to_string(),
            saved_locations: state.saved_locations.clone(),
            loading,
            has_data: false,
            error_message: error_message.to_string(),
            temp_c: 0.0,
            feels_like_c: 0.0,
            temp_max_c: 0.0,
            temp_min_c: 0.0,
            humidity: 0,
            wind_kmh: 0,
            weather_code: 0,
            is_day: true,
            hourly_forecast: Vec::new(),
            last_updated_ms: 0,
            icon: weather_icon(0, true).to_string(),
            condition_text: "Sin datos".to_string(),
            temp_text: "--°".to_string(),
            feels_like_text: "--°".to_string(),
            high_low_text: "H: --°  L: --°".to_string(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_unit() -> String {
    "C".to_string()
}

fn default_location_name() -> String {
    "Ubicando...".to_string()
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_four_hourly_slots_from_current_time() {
        let hourly = OpenMeteoHourly {
            time: Some(
                (0..24).map(|h| format!("2026-12-17T{h:02}:00")).collect(),
            ),
            temperature_2m: Some((0..24).map(|h| 10.0 + h as f64).collect()),
            weather_code: Some(vec![0; 24]),
            is_day: Some(vec![1; 24]),
        };
        let slots = build_hourly_slots(Some(&hourly), "2026-12-17T08");
        assert_eq!(slots.len(), 4);
        assert_eq!(slots[0].hour, "11:00");
        assert_eq!(slots[3].hour, "20:00");
    }
}
