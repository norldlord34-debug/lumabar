//! Stock watchlist backed by Finnhub's public quote endpoint.
//!
//! The API key is supplied by the user (the widget asks for it), stored through
//! the same DPAPI-protected settings file as every other credential, and never
//! returned to the frontend. Without a key the widget gets an explicit
//! disconnected status; with a key each symbol either has a real quote or its
//! own error entry. No price is ever synthesized.

use crate::settings::{load_settings, save_settings};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MAX_WATCHLIST: usize = 5;
const CACHE_TTL: Duration = Duration::from_secs(60);
const FINNHUB_BASE: &str = "https://finnhub.io/api/v1";

#[derive(Clone, Copy)]
struct Quote {
    price: f64,
    change: f64,
    change_pct: f64,
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Quote)>>> = Mutex::new(None);

fn normalize_symbols(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for symbol in raw {
        let symbol = symbol.trim().to_uppercase();
        if symbol.is_empty()
            || symbol.len() > 12
            || !symbol
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            continue;
        }
        if !out.contains(&symbol) {
            out.push(symbol);
        }
        if out.len() >= MAX_WATCHLIST {
            break;
        }
    }
    out
}

fn default_symbols() -> Vec<String> {
    vec!["AAPL".to_string()]
}

fn stored_key() -> Option<String> {
    load_settings()
        .stocks_api_key
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

pub fn status() -> Value {
    status_value()
}

fn status_value() -> Value {
    let settings = load_settings();
    let connected = settings
        .stocks_api_key
        .as_deref()
        .map(str::trim)
        .map(|key| !key.is_empty())
        .unwrap_or(false);
    let watchlist = normalize_symbols(&settings.stocks_watchlist);
    let primary = settings
        .stocks_primary
        .filter(|primary| watchlist.iter().any(|symbol| symbol == primary))
        .or_else(|| watchlist.first().cloned())
        .unwrap_or_default();

    json!({
        "connected": connected,
        "primary": primary,
        "watchlist": watchlist,
        "maxWatchlist": MAX_WATCHLIST
    })
}

fn error(message: impl Into<String>) -> Value {
    let mut value = status_value();
    if let Some(object) = value.as_object_mut() {
        object.insert("connected".to_string(), json!(false));
        object.insert("error".to_string(), json!(message.into()));
    }
    value
}

fn http_client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("lumabar/1.2.31")
        .build()
        .ok()
}

fn parse_quote(value: &Value) -> Result<Quote, String> {
    let price = value["c"].as_f64().ok_or("quote has no current price")?;
    if price <= 0.0 {
        return Err("symbol has no live quote".to_string());
    }
    let change = value["d"].as_f64().unwrap_or(0.0);
    let change_pct = value["dp"].as_f64().unwrap_or(0.0);
    Ok(Quote {
        price,
        change,
        change_pct,
    })
}

fn fetch_quote_at(
    client: &reqwest::blocking::Client,
    base: &str,
    key: &str,
    symbol: &str,
) -> Result<Quote, String> {
    let response = client
        .get(format!("{}/quote", base.trim_end_matches('/')))
        .query(&[("symbol", symbol), ("token", key)])
        .header("Accept", "application/json")
        .send()
        .map_err(|err| format!("Finnhub request failed: {}", err))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("Finnhub returned HTTP {}", status.as_u16()));
    }
    let value: Value = response
        .json()
        .map_err(|err| format!("could not parse Finnhub response: {}", err))?;
    parse_quote(&value)
}

fn fetch_quote(
    client: &reqwest::blocking::Client,
    key: &str,
    symbol: &str,
) -> Result<Quote, String> {
    fetch_quote_at(client, FINNHUB_BASE, key, symbol)
}

fn cached_quote(
    client: &reqwest::blocking::Client,
    key: &str,
    symbol: &str,
    force: bool,
) -> Result<(Quote, bool), String> {
    if !force {
        if let Ok(lock) = CACHE.lock() {
            if let Some(cache) = lock.as_ref() {
                if let Some((at, quote)) = cache.get(symbol) {
                    if at.elapsed() < CACHE_TTL {
                        return Ok((*quote, true));
                    }
                }
            }
        }
    }

    let quote = fetch_quote(client, key, symbol)?;
    if let Ok(mut lock) = CACHE.lock() {
        lock.get_or_insert_with(HashMap::new)
            .insert(symbol.to_string(), (Instant::now(), quote));
    }
    Ok((quote, false))
}

pub fn connect(api_key: &str, symbols: &[String]) -> Result<Value, String> {
    connect_at(api_key, symbols, FINNHUB_BASE)
}

/// Same contract as [`connect`], with the API origin injectable so a test can
/// prove that a 401 is rejected without touching Finnhub.
fn connect_at(api_key: &str, symbols: &[String], base: &str) -> Result<Value, String> {
    let key = api_key.trim().to_string();
    if key.is_empty() {
        return Err("a Finnhub API key is required".to_string());
    }
    let watchlist = normalize_symbols(symbols);
    if watchlist.is_empty() {
        return Err("at least one valid ticker is required".to_string());
    }
    let client = http_client().ok_or_else(|| "could not create the HTTP client".to_string())?;
    // Validate before claiming the account is connected. An invalid key or an
    // offline machine must not paint a connected widget; the command layer turns
    // this Err into an IPC rejection so the widget can display `connectError`.
    fetch_quote_at(&client, base, &key, &watchlist[0])
        .map_err(|message| format!("Could not validate Finnhub API key: {}", message))?;

    let watchlist_for_save = watchlist.clone();
    let primary = watchlist[0].clone();
    save_settings(|settings| {
        settings.stocks_api_key = Some(key.clone());
        settings.stocks_watchlist = watchlist_for_save.clone();
        settings.stocks_primary = Some(primary.clone());
    });
    Ok(status_value())
}

pub fn disconnect() -> Value {
    save_settings(|settings| {
        settings.stocks_api_key = None;
    });
    status_value()
}

pub fn set_watchlist(symbols: &[String]) -> Value {
    let watchlist = normalize_symbols(symbols);
    if watchlist.is_empty() {
        return error("at least one valid ticker is required");
    }
    let first = watchlist[0].clone();
    save_settings(|settings| {
        settings.stocks_watchlist = watchlist.clone();
        let primary_is_listed = settings
            .stocks_primary
            .as_ref()
            .map(|primary| {
                settings
                    .stocks_watchlist
                    .iter()
                    .any(|symbol| symbol == primary)
            })
            .unwrap_or(false);
        if !primary_is_listed {
            settings.stocks_primary = Some(first.clone());
        }
    });
    status_value()
}

pub fn set_primary(symbol: &str) -> Value {
    let symbol = symbol.trim().to_uppercase();
    if symbol.is_empty() {
        return error("a ticker is required");
    }
    let mut watchlist = normalize_symbols(&load_settings().stocks_watchlist);
    if watchlist.is_empty() {
        watchlist = default_symbols();
    }
    if !watchlist.iter().any(|item| item == &symbol) {
        if watchlist.len() >= MAX_WATCHLIST {
            watchlist.pop();
        }
        watchlist.insert(0, symbol.clone());
    }
    save_settings(|settings| {
        settings.stocks_watchlist = watchlist.clone();
        settings.stocks_primary = Some(symbol.clone());
    });
    status_value()
}

pub fn snapshot(force: bool) -> Value {
    let key = match stored_key() {
        Some(key) => key,
        None => return json!([]),
    };
    let settings = load_settings();
    let mut watchlist = normalize_symbols(&settings.stocks_watchlist);
    if watchlist.is_empty() {
        watchlist = default_symbols();
    }
    let client = match http_client() {
        Some(client) => client,
        None => return json!([]),
    };

    let mut rows = Vec::with_capacity(watchlist.len());
    for symbol in watchlist {
        match cached_quote(&client, &key, &symbol, force) {
            Ok((quote, cached)) => rows.push(json!({
                "ticker": symbol,
                "price": quote.price,
                "change": quote.change,
                "changePct": quote.change_pct,
                "cached": cached,
                "error": serde_json::Value::Null
            })),
            Err(message) => rows.push(json!({
                "ticker": symbol,
                "price": serde_json::Value::Null,
                "change": serde_json::Value::Null,
                "changePct": serde_json::Value::Null,
                "cached": false,
                "error": message
            })),
        }
    }
    Value::Array(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn symbols_are_normalized_and_deduplicated() {
        let symbols = normalize_symbols(&[
            " aapl ".to_string(),
            "AAPL".to_string(),
            "msft".to_string(),
            "".to_string(),
            "bad symbol".to_string(),
        ]);
        assert_eq!(symbols, vec!["AAPL", "MSFT"]);
    }

    #[test]
    fn watchlist_is_capped() {
        let symbols: Vec<String> = (0..10).map(|i| format!("T{}", i)).collect();
        assert_eq!(normalize_symbols(&symbols).len(), MAX_WATCHLIST);
    }

    #[test]
    fn quote_requires_a_positive_price() {
        assert!(parse_quote(&json!({"c": 0, "d": 0, "dp": 0})).is_err());
        let quote = parse_quote(&json!({"c": 191.2, "d": 1.5, "dp": 0.79})).unwrap();
        assert!((quote.price - 191.2).abs() < f64::EPSILON);
        assert!((quote.change_pct - 0.79).abs() < f64::EPSILON);
    }

    #[test]
    fn invalid_key_is_rejected_before_saving() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock Finnhub");
        let address = listener.local_addr().expect("mock address");
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().expect("accept mock request");
            let mut request = [0u8; 2048];
            let _ = socket.read(&mut request);
            let _ = socket.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        });

        let before = load_settings().stocks_api_key;
        let result = connect_at(
            "invalid-finnhub-key",
            &["AAPL".to_string()],
            &format!("http://{}", address),
        );
        let error = result.expect_err("a 401 must reject the connect, not resolve it");
        assert!(error.contains("401"), "unexpected error: {}", error);
        server.join().expect("mock server");

        // The rejected key must not be persisted as if the account worked.
        let after = load_settings().stocks_api_key;
        assert_ne!(after.as_deref(), Some("invalid-finnhub-key"));
        assert_eq!(after, before);
    }

    #[test]
    fn disconnected_status_is_explicit() {
        let saved = load_settings();
        save_settings(|settings| settings.stocks_api_key = None);
        let status = status_value();
        assert_eq!(status["connected"], false);
        assert_eq!(status["maxWatchlist"], MAX_WATCHLIST);
        save_settings(|settings| settings.stocks_api_key = saved.stocks_api_key.clone());
    }
}
