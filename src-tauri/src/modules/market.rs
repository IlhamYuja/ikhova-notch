//! Tab Pasar: kurs mata uang (ke Rupiah), kripto, dan saham/indeks.
//! Data dari endpoint grafik publik Yahoo Finance (tanpa API key, tidak resmi):
//! bisa tertunda ±15 menit dan sewaktu-waktu berubah. Hanya simbol yang dikirim.
//! Hasil disimpan sementara 5 menit.

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use super::{net, store};

const TTL: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Watchlist {
    pub currencies: Vec<String>,
    pub crypto: Vec<String>,
    pub stocks: Vec<String>,
}

impl Default for Watchlist {
    fn default() -> Self {
        Self {
            currencies: ["USD", "EUR", "SGD", "SAR", "JPY"]
                .map(String::from)
                .to_vec(),
            crypto: ["BTC", "ETH", "SOL"].map(String::from).to_vec(),
            stocks: ["^JKSE", "BBCA.JK", "BBRI.JK", "TLKM.JK"]
                .map(String::from)
                .to_vec(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// Kode yang ditampilkan, mis. "USD", "BTC", "BBCA".
    pub code: String,
    pub name: String,
    pub price: f64,
    pub currency: String,
    /// Perubahan dari penutupan sebelumnya (%).
    pub change: f64,
    /// Harga dalam Rupiah (kurs dan kripto).
    pub idr: Option<f64>,
    /// Titik grafik hari ini.
    pub spark: Vec<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketState {
    pub currencies: Vec<Quote>,
    pub crypto: Vec<Quote>,
    pub stocks: Vec<Quote>,
    pub watch: Watchlist,
    /// ms sejak epoch saat data diambil.
    pub updated: i64,
}

#[derive(Default)]
pub struct Market {
    cache: Mutex<Option<(Instant, MarketState)>>,
}

fn load(app: &AppHandle) -> Watchlist {
    store::read(app, "market")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

/// Ambil satu simbol Yahoo (mis. "USDIDR=X", "BTC-USD", "BBCA.JK").
fn fetch(symbol: &str) -> Option<(String, f64, f64, String, Vec<f64>)> {
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{}?range=1d&interval=30m",
        super::weather::encode(symbol)
    );
    parse_chart(&net::get_string(&url).ok()?)
}

/// (nama, harga, perubahan %, mata uang, grafik)
pub fn parse_chart(body: &str) -> Option<(String, f64, f64, String, Vec<f64>)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let r = &json["chart"]["result"][0];
    let meta = &r["meta"];
    let price = meta["regularMarketPrice"].as_f64()?;
    let prev = meta["chartPreviousClose"]
        .as_f64()
        .or_else(|| meta["previousClose"].as_f64())
        .unwrap_or(price);
    let change = if prev > 0.0 {
        (price - prev) / prev * 100.0
    } else {
        0.0
    };
    let name = meta["shortName"]
        .as_str()
        .or_else(|| meta["longName"].as_str())
        .unwrap_or("")
        .to_string();
    let currency = meta["currency"].as_str().unwrap_or("").to_string();
    let spark = r["indicators"]["quote"][0]["close"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_f64()).collect())
        .unwrap_or_default();
    Some((name, price, change, currency, spark))
}

/// "bbca" → ["BBCA.JK", "BBCA"]; "^JKSE" / "AAPL.US" apa adanya.
pub fn stock_symbols(code: &str) -> Vec<String> {
    let c = code.trim().to_uppercase();
    if c.contains('.') || c.starts_with('^') || c.contains('-') || c.contains('=') {
        vec![c]
    } else {
        vec![format!("{c}.JK"), c]
    }
}

fn build(watch: &Watchlist) -> MarketState {
    let usd_idr = fetch("USDIDR=X").map(|q| q.1);
    let currencies = watch
        .currencies
        .iter()
        .filter_map(|c| {
            let c = c.trim().to_uppercase();
            let (name, price, change, _, spark) = if c == "USD" {
                fetch("USDIDR=X")?
            } else {
                fetch(&format!("{c}IDR=X"))?
            };
            Some(Quote {
                name: if name.is_empty() {
                    format!("{c}/IDR")
                } else {
                    name
                },
                idr: Some(price),
                currency: "IDR".into(),
                code: c,
                price,
                change,
                spark,
            })
        })
        .collect();
    let crypto = watch
        .crypto
        .iter()
        .filter_map(|c| {
            let c = c.trim().to_uppercase();
            let (name, price, change, currency, spark) = fetch(&format!("{c}-USD"))?;
            Some(Quote {
                name: name.trim_end_matches(" USD").to_string(),
                idr: usd_idr.map(|r| price * r),
                code: c,
                price,
                change,
                currency,
                spark,
            })
        })
        .collect();
    let stocks = watch
        .stocks
        .iter()
        .filter_map(|code| {
            stock_symbols(code).into_iter().find_map(|sym| {
                let (name, price, change, currency, spark) = fetch(&sym)?;
                let shown = sym
                    .trim_end_matches(".JK")
                    .trim_start_matches('^')
                    .to_string();
                Some(Quote {
                    code: shown,
                    name,
                    price,
                    change,
                    currency,
                    idr: None,
                    spark,
                })
            })
        })
        .collect();
    MarketState {
        currencies,
        crypto,
        stocks,
        watch: watch.clone(),
        updated: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0),
    }
}

#[tauri::command]
pub async fn market_get(
    app: AppHandle,
    state: tauri::State<'_, Market>,
    force: Option<bool>,
) -> Result<MarketState, String> {
    if !force.unwrap_or(false) {
        if let Some((at, s)) = state.cache.lock().ok().and_then(|c| c.clone()) {
            if at.elapsed() < TTL {
                return Ok(s);
            }
        }
    }
    let watch = load(&app);
    let fresh = tauri::async_runtime::spawn_blocking(move || build(&watch))
        .await
        .map_err(|e| e.to_string())?;
    if let Ok(mut c) = state.cache.lock() {
        *c = Some((Instant::now(), fresh.clone()));
    }
    Ok(fresh)
}

/// Ubah daftar pantauan: `kind` = "currencies" | "crypto" | "stocks".
#[tauri::command]
pub async fn market_set_watch(
    app: AppHandle,
    state: tauri::State<'_, Market>,
    kind: String,
    codes: Vec<String>,
) -> Result<MarketState, String> {
    let mut w = load(&app);
    let codes: Vec<String> = codes
        .into_iter()
        .map(|c| c.trim().to_uppercase())
        .filter(|c| !c.is_empty())
        .take(12)
        .collect();
    match kind.as_str() {
        "currencies" => w.currencies = codes,
        "crypto" => w.crypto = codes,
        "stocks" => w.stocks = codes,
        _ => return Err("Jenis tidak dikenal".into()),
    }
    store::write(
        &app,
        "market",
        &serde_json::to_value(&w).map_err(|e| e.to_string())?,
    )?;
    market_get(app, state, Some(true)).await
}

/// Ambil di latar belakang sekali setelah start agar tab Pasar langsung terisi.
pub fn start(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(20));
        let _ = tauri::async_runtime::block_on(async {
            use tauri::Manager;
            market_get(app.clone(), app.state::<Market>(), None).await
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yahoo_chart_and_symbols() {
        let body = r#"{"chart":{"result":[{"meta":{"currency":"IDR","shortName":"IDX COMPOSITE","regularMarketPrice":5236.0,"chartPreviousClose":5186.0},"indicators":{"quote":[{"close":[5190.0,null,5236.0]}]}}]}}"#;
        let (name, price, change, cur, spark) = parse_chart(body).unwrap();
        assert_eq!(
            (name.as_str(), price, cur.as_str()),
            ("IDX COMPOSITE", 5236.0, "IDR")
        );
        assert!((change - 0.964).abs() < 0.01);
        assert_eq!(spark, vec![5190.0, 5236.0]);
        assert_eq!(stock_symbols("bbca"), vec!["BBCA.JK", "BBCA"]);
        assert_eq!(stock_symbols("^jkse"), vec!["^JKSE"]);
    }
}
