//! AI usage telemetry using **only** the credentials the user provides and
//! **only** public provider APIs.
//!
//! The original binary read other applications' local session databases,
//! decrypted them with DPAPI and queried Anthropic while impersonating a
//! first-party CLI client. None of that exists here. When a provider exposes no
//! public usage API, or the supplied key lacks permission, the widget reports it
//! instead of showing invented token counts.

use crate::settings::{load_settings, save_settings};
use serde_json::json;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const KNOWN_PROVIDERS: &[&str] = &[
    "deepseek",
    "openai",
    "anthropic",
    "gemini",
    "glm",
    "grok",
    "cursor",
];

fn disconnected() -> serde_json::Value {
    json!({
        "status": "disconnected",
        "plan": null,
        "rows": [],
        "billing": null,
        "message": null
    })
}

fn connected_empty(provider: &str, plan: Option<&str>, message: &str) -> serde_json::Value {
    json!({
        "status": "ok",
        "plan": plan,
        "rows": [],
        "billing": null,
        "message": message,
        "activeProviderStatus": "connected",
        "provider": provider
    })
}

pub fn ai_usage_connect(provider: &str, key: &str) -> serde_json::Value {
    let prov = provider.trim().to_lowercase();
    let trimmed = key.trim().to_string();

    if prov.is_empty() || !KNOWN_PROVIDERS.contains(&prov.as_str()) {
        return json!({
            "status": "error",
            "message": format!("unknown provider '{}'", provider)
        });
    }
    if trimmed.is_empty() {
        return json!({
            "status": "error",
            "message": "an API key is required"
        });
    }

    save_settings(|s| {
        s.ai_keys.insert(prov.clone(), trimmed.clone());
    });

    ai_usage(&prov, true)
}

pub fn ai_usage_disconnect(provider: &str) -> serde_json::Value {
    let prov = provider.trim().to_lowercase();
    save_settings(|s| {
        s.ai_keys.remove(&prov);
    });
    disconnected()
}

pub fn ai_usage(provider: &str, _force: bool) -> serde_json::Value {
    let prov = provider.trim().to_lowercase();
    let settings = load_settings();

    let key = settings
        .ai_keys
        .get(&prov)
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());

    let key = match key {
        Some(k) => k,
        None => return disconnected(),
    };

    match prov.as_str() {
        "deepseek" => deepseek_usage(&key),
        "openai" => openai_usage(&key),
        "anthropic" => connected_empty(
            &prov,
            None,
            "Anthropic does not expose account usage through a public API key endpoint",
        ),
        _ => connected_empty(
            &prov,
            None,
            "this provider does not expose usage data through a public API",
        ),
    }
}

fn http_client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("lumabar/1.2.29")
        .build()
        .ok()
}

fn deepseek_usage(key: &str) -> serde_json::Value {
    let client = match http_client() {
        Some(c) => c,
        None => {
            return json!({
                "status": "error",
                "rows": [],
                "message": "could not create HTTP client"
            })
        }
    };

    let response = client
        .get("https://api.deepseek.com/user/balance")
        .header("Authorization", format!("Bearer {}", key))
        .header("Accept", "application/json")
        .send();

    let response = match response {
        Ok(r) => r,
        Err(err) => {
            return json!({
                "status": "error",
                "rows": [],
                "message": format!("deepseek request failed: {}", err)
            })
        }
    };

    if !response.status().is_success() {
        return json!({
            "status": "error",
            "rows": [],
            "message": format!("deepseek returned HTTP {}", response.status().as_u16())
        });
    }

    let data: serde_json::Value = match response.json() {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "status": "error",
                "rows": [],
                "message": format!("could not parse deepseek response: {}", err)
            })
        }
    };

    let mut rows = Vec::new();
    if let Some(infos) = data["balance_infos"].as_array() {
        for info in infos {
            let currency = info["currency"].as_str().unwrap_or("");
            let symbol = match currency {
                "USD" => "$",
                "CNY" => "¥",
                _ => "",
            };
            if let Some(total) = info["total_balance"].as_str() {
                rows.push(json!({
                    "label": if currency.is_empty() { "Balance".to_string() } else { format!("Balance {}", currency) },
                    "usedPercent": null,
                    "value": format!("{}{}", symbol, total),
                    "resetsAtMs": null,
                    "note": "total_balance"
                }));
            }
            if let Some(granted) = info["granted_balance"].as_str() {
                if granted != "0.00" && !granted.is_empty() {
                    rows.push(json!({
                        "label": "Granted",
                        "usedPercent": null,
                        "value": format!("{}{}", symbol, granted),
                        "resetsAtMs": null,
                        "note": currency
                    }));
                }
            }
        }
    }

    json!({
        "status": if data["is_available"].as_bool().unwrap_or(false) { "ok" } else { "error" },
        "plan": "API",
        "rows": rows,
        "billing": null,
        "message": if rows.is_empty() { json!("no balance reported") } else { serde_json::Value::Null },
        "activeProviderStatus": "connected",
        "provider": "deepseek"
    })
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn start_of_month_unix() -> u64 {
    // 31 days back is enough for the monthly window and avoids a date library.
    unix_now().saturating_sub(31 * 24 * 3600)
}

fn openai_usage(key: &str) -> serde_json::Value {
    let client = match http_client() {
        Some(c) => c,
        None => {
            return json!({
                "status": "error",
                "rows": [],
                "message": "could not create HTTP client"
            })
        }
    };

    let response = client
        .get("https://api.openai.com/v1/organization/usage/completions")
        .query(&[
            ("start_time", start_of_month_unix().to_string()),
            ("bucket_width", "1d".to_string()),
            ("limit", "31".to_string()),
        ])
        .header("Authorization", format!("Bearer {}", key))
        .header("Accept", "application/json")
        .send();

    let response = match response {
        Ok(r) => r,
        Err(err) => {
            return json!({
                "status": "error",
                "rows": [],
                "message": format!("openai request failed: {}", err)
            })
        }
    };

    let status_code = response.status().as_u16();
    if status_code == 401 || status_code == 403 {
        return json!({
            "status": "ok",
            "plan": null,
            "rows": [],
            "billing": null,
            "message": "organization usage requires an admin key (sk-admin-...)",
            "activeProviderStatus": "connected",
            "provider": "openai"
        });
    }
    if !response.status().is_success() {
        return json!({
            "status": "error",
            "rows": [],
            "message": format!("openai returned HTTP {}", status_code)
        });
    }

    let data: serde_json::Value = match response.json() {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "status": "error",
                "rows": [],
                "message": format!("could not parse openai response: {}", err)
            })
        }
    };

    let mut monthly_tokens: u64 = 0;
    let mut daily_tokens: u64 = 0;
    let mut last_bucket_date: Option<String> = None;

    if let Some(buckets) = data["data"].as_array() {
        for (index, bucket) in buckets.iter().enumerate() {
            let mut bucket_tokens: u64 = 0;
            if let Some(results) = bucket["results"].as_array() {
                for item in results {
                    let input = item["input_tokens"].as_u64().unwrap_or(0);
                    let output = item["output_tokens"].as_u64().unwrap_or(0);
                    let cached = item["input_cached_tokens"].as_u64().unwrap_or(0);
                    bucket_tokens += input + output + cached;
                }
            }
            monthly_tokens += bucket_tokens;
            if index + 1 == buckets.len() {
                daily_tokens = bucket_tokens;
                if let Some(ts) = bucket["start_time"].as_u64() {
                    last_bucket_date = Some(ts.to_string());
                }
            }
        }
    }

    let mut rows = Vec::new();
    if monthly_tokens > 0 {
        rows.push(json!({
            "label": "Today",
            "usedPercent": null,
            "value": format!("{}\u{202f}k tokens", daily_tokens / 1000),
            "resetsAtMs": null,
            "note": last_bucket_date
        }));
        rows.push(json!({
            "label": "Last 31 days",
            "usedPercent": null,
            "value": format!("{}\u{202f}k tokens", monthly_tokens / 1000),
            "resetsAtMs": null,
            "note": null
        }));
    }

    json!({
        "status": "ok",
        "plan": null,
        "dailyTokens": daily_tokens,
        "monthlyTokens": monthly_tokens,
        "rows": rows,
        "billing": null,
        "message": if rows.is_empty() { json!("no usage reported for this period") } else { serde_json::Value::Null },
        "activeProviderStatus": "connected",
        "provider": "openai"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_without_key_is_disconnected() {
        let _ = ai_usage_disconnect("deepseek_unit_disc");
        let res = ai_usage("deepseek_unit_disc", false);
        assert_eq!(res["status"], "disconnected");
        assert_eq!(res["rows"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_unknown_provider_is_rejected() {
        let res = ai_usage_connect("not_a_provider", "sk-test");
        assert_eq!(res["status"], "error");
    }

    #[test]
    fn test_empty_key_is_rejected() {
        let res = ai_usage_connect("deepseek", "   ");
        assert_eq!(res["status"], "error");
    }

    #[test]
    fn test_no_provider_reports_synthetic_token_counts() {
        // Any provider call must either return real values or an explicit
        // message; it must never invent daily/monthly token counts.
        let providers = ["anthropic", "gemini", "glm", "grok", "cursor"];
        for p in providers {
            let _ = ai_usage_connect(p, "unit-test-key-not-valid");
            let res = ai_usage(p, false);
            assert!(
                res["dailyTokens"].is_null() || res["dailyTokens"].as_u64().is_some(),
                "provider {} returned an invalid dailyTokens value",
                p
            );
            if res["status"] == "ok" && res["dailyTokens"].is_null() {
                assert!(
                    res["message"].is_string(),
                    "provider {} must explain the empty widget",
                    p
                );
            }
            let _ = ai_usage_disconnect(p);
        }
    }

    #[test]
    fn test_disconnect_clears_key() {
        let _ = ai_usage_connect("deepseek_unit_disc2", "sk-unit-test");
        let res = ai_usage_disconnect("deepseek_unit_disc2");
        assert_eq!(res["status"], "disconnected");
        assert_eq!(
            ai_usage("deepseek_unit_disc2", false)["status"],
            "disconnected"
        );
    }
}
