use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct RateCache {
    rates: HashMap<String, (f64, Instant)>,
}

static FOREX_CACHE: OnceLock<Mutex<RateCache>> = OnceLock::new();

fn get_cache() -> &'static Mutex<RateCache> {
    FOREX_CACHE.get_or_init(|| {
        Mutex::new(RateCache {
            rates: HashMap::new(),
        })
    })
}

pub fn get_exchange_rate(base: &str, target: &str) -> serde_json::Value {
    let base_clean = base.trim().to_uppercase();
    let target_clean = target.trim().to_uppercase();

    if base_clean == target_clean {
        return serde_json::json!({
            "base": base_clean,
            "target": target_clean,
            "rate": 1.0
        });
    }

    let cache_key = format!("{}_{}", base_clean, target_clean);

    // Check cache first
    {
        let lock = get_cache().lock().unwrap();
        if let Some((rate, time)) = lock.rates.get(&cache_key) {
            if time.elapsed() < Duration::from_secs(3600) {
                return serde_json::json!({
                    "base": base_clean,
                    "target": target_clean,
                    "rate": *rate
                });
            }
        }
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(3500))
        .user_agent("LumaBar/1.2 (Windows)")
        .build()
        .unwrap_or_default();

    let url = format!("https://open.er-api.com/v6/latest/{}", base_clean);
    if let Ok(resp) = client.get(&url).send() {
        if let Ok(json) = resp.json::<serde_json::Value>() {
            if let Some(rates) = json.get("rates").and_then(|r| r.as_object()) {
                let mut lock = get_cache().lock().unwrap();
                let now = Instant::now();
                for (cur, val) in rates {
                    if let Some(rate_num) = val.as_f64() {
                        let k = format!("{}_{}", base_clean, cur.to_uppercase());
                        lock.rates.insert(k, (rate_num, now));
                    }
                }

                if let Some(rate_num) = rates.get(&target_clean).and_then(|v| v.as_f64()) {
                    return serde_json::json!({
                        "base": base_clean,
                        "target": target_clean,
                        "rate": rate_num
                    });
                }
            }
        }
    }

    // No hardcoded rates: an unreachable provider yields an explicit error so
    // the widget can stay empty instead of showing a stale fake quote.
    serde_json::json!({
        "base": base_clean,
        "target": target_clean,
        "rate": serde_json::Value::Null,
        "error": "exchange rate provider unreachable"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exchange_rate_contract() {
        let res = get_exchange_rate("USD", "EUR");
        assert_eq!(res["base"], "USD");
        assert_eq!(res["target"], "EUR");
        // Either a real live rate or an explicit error; never a fixed table.
        match res["rate"].as_f64() {
            Some(rate) => assert!(rate > 0.0),
            None => assert!(res["error"].is_string()),
        }
    }

    #[test]
    fn test_same_currency_is_one() {
        let res = get_exchange_rate("usd", "USD");
        assert_eq!(res["rate"], 1.0);
    }
}
