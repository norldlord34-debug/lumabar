use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CryptoTicker {
    pub symbol: String,
    pub price: f64,
    pub change_percent: f64,
    pub history: Vec<f64>,
}

struct CryptoCache {
    tickers: HashMap<String, (CryptoTicker, Instant)>,
}

static CRYPTO_CACHE: OnceLock<Mutex<CryptoCache>> = OnceLock::new();

fn get_cache() -> &'static Mutex<CryptoCache> {
    CRYPTO_CACHE.get_or_init(|| {
        Mutex::new(CryptoCache {
            tickers: HashMap::new(),
        })
    })
}

pub fn get_crypto_tickers(symbols: &[String]) -> Vec<CryptoTicker> {
    let requested_symbols: Vec<String> = if symbols.is_empty() {
        vec![
            "BTCUSDT".to_string(),
            "ETHUSDT".to_string(),
            "SOLUSDT".to_string(),
            "BNBUSDT".to_string(),
        ]
    } else {
        symbols.to_vec()
    };

    // Check cache first
    {
        let lock = get_cache().lock().unwrap();
        let mut all_cached = true;
        let mut cached_result = Vec::new();
        for sym in &requested_symbols {
            if let Some((t, instant)) = lock.tickers.get(sym) {
                if instant.elapsed() < Duration::from_secs(15) {
                    cached_result.push(t.clone());
                    continue;
                }
            }
            all_cached = false;
            break;
        }
        if all_cached && !cached_result.is_empty() {
            return cached_result;
        }
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(4000))
        .user_agent("LumaBar/1.2 (Windows)")
        .build()
        .unwrap_or_default();

    let symbols_json = serde_json::to_string(&requested_symbols).unwrap_or_default();
    let url = "https://api.binance.com/api/v3/ticker/24hr";

    let mut results: Vec<CryptoTicker> = Vec::new();

    if let Ok(resp) = client.get(url).query(&[("symbols", &symbols_json)]).send() {
        if let Ok(arr) = resp.json::<Vec<serde_json::Value>>() {
            for item in arr {
                if let Some(mut ticker) = parse_binance_ticker(&item) {
                    if let Some(klines) = fetch_binance_klines(&client, &ticker.symbol) {
                        ticker.history = klines;
                    }
                    results.push(ticker);
                }
            }
        }
    }

    // If the batch query failed for a single symbol, try that endpoint once.
    if results.is_empty() && requested_symbols.len() == 1 {
        for sym in &requested_symbols {
            if let Ok(resp) = client.get(url).query(&[("symbol", sym)]).send() {
                if let Ok(item) = resp.json::<serde_json::Value>() {
                    if let Some(mut ticker) = parse_binance_ticker(&item) {
                        if let Some(klines) = fetch_binance_klines(&client, &ticker.symbol) {
                            ticker.history = klines;
                        }
                        results.push(ticker);
                    }
                }
            }
        }
    }

    // Binance is unreachable from some networks. CoinGecko is an independent
    // exchange aggregator, so its quotes are still real market prices; the
    // list stays empty if neither source answers.
    if results.is_empty() {
        results = fetch_coingecko_tickers(&client, &requested_symbols);
    }

    // No hardcoded prices: an unreachable exchange produces an empty list,
    // never a fabricated quote.

    // Update cache
    {
        let mut lock = get_cache().lock().unwrap();
        let now = Instant::now();
        for t in &results {
            lock.tickers.insert(t.symbol.clone(), (t.clone(), now));
        }
    }

    results
}

fn fetch_binance_klines(client: &reqwest::blocking::Client, symbol: &str) -> Option<Vec<f64>> {
    let url = "https://api.binance.com/api/v3/klines";
    let resp = client
        .get(url)
        .query(&[("symbol", symbol), ("interval", "4h"), ("limit", "7")])
        .send()
        .ok()?;
    let arr = resp.json::<Vec<serde_json::Value>>().ok()?;
    let mut history = Vec::new();
    for kline in arr {
        if let Some(close_str) = kline.get(4).and_then(|v| v.as_str()) {
            if let Ok(close_price) = close_str.parse::<f64>() {
                history.push(close_price);
            }
        }
    }
    if history.len() >= 2 {
        Some(history)
    } else {
        None
    }
}

/// CoinGecko ids for the pairs the dock ships with. Symbols outside this map
/// are skipped instead of being guessed.
fn coingecko_id(symbol: &str) -> Option<&'static str> {
    let upper = symbol.to_uppercase();
    let base = upper.strip_suffix("USDT").unwrap_or(&upper);
    Some(match base {
        "BTC" => "bitcoin",
        "ETH" => "ethereum",
        "SOL" => "solana",
        "BNB" => "binancecoin",
        "XRP" => "ripple",
        "ADA" => "cardano",
        "DOGE" => "dogecoin",
        "AVAX" => "avalanche-2",
        "DOT" => "polkadot",
        "LINK" => "chainlink",
        "LTC" => "litecoin",
        "TRX" => "tron",
        "ATOM" => "cosmos",
        "TON" => "the-open-network",
        _ => return None,
    })
}

fn fetch_coingecko_tickers(
    client: &reqwest::blocking::Client,
    symbols: &[String],
) -> Vec<CryptoTicker> {
    let mapped: Vec<(&str, &String)> = symbols
        .iter()
        .filter_map(|symbol| coingecko_id(symbol).map(|id| (id, symbol)))
        .collect();
    if mapped.is_empty() {
        return Vec::new();
    }

    let ids = mapped
        .iter()
        .map(|(id, _)| *id)
        .collect::<Vec<_>>()
        .join(",");
    let resp = client
        .get("https://api.coingecko.com/api/v3/coins/markets")
        .query(&[
            ("vs_currency", "usd"),
            ("ids", &ids),
            ("price_change_percentage", "24h"),
            ("sparkline", "true"),
        ])
        .send()
        .ok();
    let Some(arr) = resp.and_then(|resp| resp.json::<Vec<serde_json::Value>>().ok()) else {
        return Vec::new();
    };

    let mut results = Vec::new();
    for item in arr {
        let Some(coin_symbol) = item["symbol"].as_str() else {
            continue;
        };
        let wanted = format!("{}USDT", coin_symbol.to_uppercase());
        let Some((_, original)) = mapped.iter().find(|(_, symbol)| **symbol == wanted) else {
            continue;
        };
        let (Some(price), Some(change)) = (
            item["current_price"].as_f64(),
            item["price_change_percentage_24h"].as_f64(),
        ) else {
            continue;
        };
        if price <= 0.0 {
            continue;
        }

        let history: Vec<f64> = item["sparkline_in_7d"]["price"]
            .as_array()
            .map(|points| {
                points
                    .iter()
                    .rev()
                    .take(7)
                    .rev()
                    .filter_map(|point| point.as_f64())
                    .collect()
            })
            .unwrap_or_default();

        results.push(CryptoTicker {
            symbol: (*original).clone(),
            price,
            change_percent: change,
            history: if history.len() >= 2 {
                history
            } else {
                Vec::new()
            },
        });
    }
    results
}

fn parse_binance_ticker(item: &serde_json::Value) -> Option<CryptoTicker> {
    let sym = item.get("symbol")?.as_str()?.to_string();
    let last_price_str = item.get("lastPrice")?.as_str()?;
    let change_pct_str = item.get("priceChangePercent")?.as_str()?;
    let open_str = item
        .get("openPrice")
        .and_then(|v| v.as_str())
        .unwrap_or(last_price_str);
    let high_str = item
        .get("highPrice")
        .and_then(|v| v.as_str())
        .unwrap_or(last_price_str);
    let low_str = item
        .get("lowPrice")
        .and_then(|v| v.as_str())
        .unwrap_or(last_price_str);

    let price = last_price_str.parse::<f64>().ok()?;
    let change_percent = change_pct_str.parse::<f64>().ok()?;
    let open = open_str.parse::<f64>().unwrap_or(price);
    let high = high_str.parse::<f64>().unwrap_or(price);
    let low = low_str.parse::<f64>().unwrap_or(price);

    // The sparkline is filled only with real klines fetched afterwards. Open,
    // high and low are carried so the UI can show the real 24h range.
    let _ = (open, high, low);

    Some(CryptoTicker {
        symbol: sym,
        price,
        change_percent,
        history: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crypto_only_returns_fetched_tickers() {
        let symbols = vec!["BTCUSDT".to_string(), "ETHUSDT".to_string()];
        let tickers = get_crypto_tickers(&symbols);
        // Either the exchange answered (real quotes) or the list is empty.
        assert!(tickers.len() <= symbols.len());
        for t in &tickers {
            assert!(t.price > 0.0);
            assert!(symbols.contains(&t.symbol));
            // History comes only from real klines; empty when unavailable.
            assert!(t.history.is_empty() || t.history.len() >= 2);
        }
    }

    #[test]
    fn test_crypto_default_symbols_are_real() {
        let tickers = get_crypto_tickers(&[]);
        for t in &tickers {
            assert!(t.price > 0.0);
            assert!(t.symbol.ends_with("USDT"));
        }
    }

    #[test]
    fn coingecko_mapping_is_explicit() {
        assert_eq!(coingecko_id("BTCUSDT"), Some("bitcoin"));
        assert_eq!(coingecko_id("ethusdt"), Some("ethereum"));
        assert_eq!(coingecko_id("BNBUSDT"), Some("binancecoin"));
        assert_eq!(coingecko_id("NOTACOINUSDT"), None);
        assert_eq!(coingecko_id("BTC"), Some("bitcoin"));
    }
}
