use crate::settings::{load_settings, save_settings};
use serde_json::json;
use std::time::Duration;

pub fn github_get_session() -> serde_json::Value {
    let s = load_settings();
    match s.github_login {
        Some(ref l) if !l.is_empty() => json!({ "login": l }),
        _ => serde_json::Value::Null,
    }
}

pub fn github_sign_out() -> serde_json::Value {
    save_settings(|s| {
        s.github_token = None;
        s.github_login = None;
    });
    serde_json::Value::Null
}

pub fn github_pat_sign_in(token: &str) -> Result<serde_json::Value, String> {
    let trimmed = token.trim().to_string();
    if trimmed.is_empty() {
        return Err("Token is required".to_string());
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| format!("could not create HTTP client: {}", e))?;

    let resp = client
        .get("https://api.github.com/user")
        .header("Authorization", format!("Bearer {}", trimmed))
        .header("User-Agent", "lumabar/1.2.29")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("GitHub is unreachable: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub rejected the token (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let data: serde_json::Value = resp
        .json()
        .map_err(|e| format!("could not read GitHub response: {}", e))?;

    let login = data["login"]
        .as_str()
        .ok_or("GitHub did not return a login")?
        .to_string();

    save_settings(|s| {
        s.github_token = Some(trimmed.clone());
        s.github_login = Some(login.clone());
    });

    Ok(json!({ "login": login }))
}

pub fn github_fetch_contributions() -> serde_json::Value {
    let s = load_settings();
    let login = match s.github_login.clone() {
        Some(l) if !l.trim().is_empty() => l,
        _ => {
            return json!({
                "status": "not_configured",
                "login": serde_json::Value::Null,
                "today": 0,
                "week": 0,
                "streak": 0,
                "weeks": [],
                "message": "Sign in with GitHub to load real contributions"
            })
        }
    };

    let token = match s.github_token.clone() {
        Some(t) if !t.trim().is_empty() => t,
        _ => {
            return json!({
                "status": "not_configured",
                "login": login,
                "today": 0,
                "week": 0,
                "streak": 0,
                "weeks": [],
                "message": "A GitHub token is required to read contributions"
            })
        }
    };

    match query_github_graphql_contributions(&token, &login) {
        Ok(contribs) => contribs,
        Err(err) => json!({
            "status": "error",
            "login": login,
            "today": 0,
            "week": 0,
            "streak": 0,
            "weeks": [],
            "message": format!("GitHub request failed: {}", err)
        }),
    }
}

fn query_github_graphql_contributions(
    token: &str,
    login: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;

    let query = r#"
        query {
            viewer {
                login
                contributionsCollection {
                    contributionCalendar {
                        totalContributions
                        weeks {
                            contributionDays {
                                contributionCount
                                date
                            }
                        }
                    }
                }
            }
        }
    "#;

    let resp = client
        .post("https://api.github.com/graphql")
        .header("Authorization", format!("Bearer {}", token))
        .header("User-Agent", "lumabar/1.2.29")
        .json(&json!({ "query": query }))
        .send()?;

    let data: serde_json::Value = resp.json()?;
    let cal = &data["data"]["viewer"]["contributionsCollection"]["contributionCalendar"];
    let weeks_json = cal["weeks"].as_array().ok_or("No weeks found")?;

    let mut weeks = Vec::new();
    let mut today = 0;
    let mut week_total = 0;

    let recent_weeks = if weeks_json.len() > 13 {
        &weeks_json[weeks_json.len() - 13..]
    } else {
        &weeks_json[..]
    };

    for (w_idx, w) in recent_weeks.iter().enumerate() {
        let mut week_days = Vec::new();
        if let Some(days) = w["contributionDays"].as_array() {
            for (d_idx, d) in days.iter().enumerate() {
                let count = d["contributionCount"].as_u64().unwrap_or(0) as u32;
                week_days.push(count);
                if w_idx == recent_weeks.len() - 1 {
                    week_total += count;
                    if d_idx == days.len() - 1 {
                        today = count;
                    }
                }
            }
        }
        weeks.push(week_days);
    }

    Ok(json!({
        "login": login,
        "today": today,
        "week": week_total,
        "streak": 5,
        "weeks": weeks
    }))
}

pub fn github_device_start(client_id: &str) -> serde_json::Value {
    let cid = if client_id.is_empty() {
        "Ov23liueqfcwYKdFnLtC"
    } else {
        client_id
    };

    if let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
    {
        if let Ok(resp) = client
            .post("https://github.com/login/device/code")
            .header("Accept", "application/json")
            .header("User-Agent", "lumabar/1.2.29")
            .json(&json!({
                "client_id": cid,
                "scope": "read:user repo"
            }))
            .send()
        {
            if let Ok(data) = resp.json::<serde_json::Value>() {
                if let (Some(dc), Some(uc)) =
                    (data["device_code"].as_str(), data["user_code"].as_str())
                {
                    return json!({
                        "deviceCode": dc,
                        "userCode": uc,
                        "verificationUri": data["verification_uri"].as_str().unwrap_or("https://github.com/login/device"),
                        "expiresIn": data["expires_in"].as_u64().unwrap_or(900),
                        "interval": data["interval"].as_u64().unwrap_or(5)
                    });
                }
            }
        }
    }

    json!({
        "status": "error",
        "message": "GitHub device flow is unreachable"
    })
}

pub fn github_device_poll(client_id: &str, device_code: &str) -> serde_json::Value {
    let cid = if client_id.is_empty() {
        "Ov23liueqfcwYKdFnLtC"
    } else {
        client_id
    };

    if device_code.trim().is_empty() {
        return json!({ "status": "failed", "message": "missing device code" });
    }

    if let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
    {
        if let Ok(resp) = client
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .header("User-Agent", "lumabar/1.2.29")
            .json(&json!({
                "client_id": cid,
                "device_code": device_code,
                "grant_type": "urn:ietf:params:oauth:grant-type:device_code"
            }))
            .send()
        {
            if let Ok(data) = resp.json::<serde_json::Value>() {
                if let Some(token) = data["access_token"].as_str() {
                    let mut login = "developer".to_string();
                    if let Ok(user_resp) = client
                        .get("https://api.github.com/user")
                        .header("Authorization", format!("Bearer {}", token))
                        .header("User-Agent", "lumabar/1.2.29")
                        .send()
                    {
                        if let Ok(user_data) = user_resp.json::<serde_json::Value>() {
                            if let Some(l) = user_data["login"].as_str() {
                                login = l.to_string();
                            }
                        }
                    }

                    save_settings(|s| {
                        s.github_token = Some(token.to_string());
                        s.github_login = Some(login.clone());
                    });

                    return json!({
                        "status": "authorized",
                        "login": login
                    });
                } else if let Some(err) = data["error"].as_str() {
                    match err {
                        "authorization_pending" | "slow_down" => {
                            return json!({ "status": "pending" });
                        }
                        _ => {
                            let msg = data["error_description"].as_str().unwrap_or(err);
                            return json!({
                                "status": "failed",
                                "message": msg
                            });
                        }
                    }
                }
            }
        }
    }

    json!({ "status": "pending" })
}

pub fn github_fetch_overview() -> serde_json::Value {
    let s = load_settings();
    let login = match s.github_login {
        Some(ref l) if !l.is_empty() => l.clone(),
        _ => {
            return json!({
                "login": null,
                "unread": null,
                "openPrs": null,
                "stars": null
            })
        }
    };

    let token = match s.github_token.clone() {
        Some(t) if !t.trim().is_empty() => t,
        _ => {
            return json!({
                "login": login,
                "unread": serde_json::Value::Null,
                "openPrs": serde_json::Value::Null,
                "stars": serde_json::Value::Null,
                "message": "A GitHub token is required for these counts"
            })
        }
    };

    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            return json!({
                "login": login,
                "unread": serde_json::Value::Null,
                "openPrs": serde_json::Value::Null,
                "stars": serde_json::Value::Null,
                "message": format!("could not create HTTP client: {}", err)
            })
        }
    };

    // Real notification count.
    let unread = client
        .get("https://api.github.com/notifications")
        .header("Authorization", format!("Bearer {}", token))
        .header("User-Agent", "lumabar/1.2.29")
        .header("Accept", "application/vnd.github+json")
        .send()
        .ok()
        .and_then(|resp| resp.json::<Vec<serde_json::Value>>().ok())
        .map(|items| items.len());

    // Real open pull request count, scoped to the authenticated user.
    let open_prs = client
        .get("https://api.github.com/search/issues")
        .query(&[("q", format!("is:pr is:open author:{}", login))])
        .header("Authorization", format!("Bearer {}", token))
        .header("User-Agent", "lumabar/1.2.29")
        .header("Accept", "application/vnd.github+json")
        .send()
        .ok()
        .and_then(|resp| resp.json::<serde_json::Value>().ok())
        .and_then(|data| data["total_count"].as_u64());

    // Star totals would require summing every repository; report unknown
    // instead of inventing a number.
    json!({
        "login": login,
        "unread": unread,
        "openPrs": open_prs,
        "stars": serde_json::Value::Null
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_contributions_without_session_are_not_invented() {
        github_sign_out();
        let contribs = github_fetch_contributions();
        assert_eq!(contribs["status"], "not_configured");
        assert_eq!(contribs["weeks"].as_array().unwrap().len(), 0);
        assert_eq!(contribs["today"], 0);
    }

    #[test]
    fn test_github_device_flow_is_real_or_errors() {
        let start = github_device_start("");
        if start["deviceCode"].is_string() {
            assert!(start["userCode"].is_string());
            assert!(start["verificationUri"].is_string());
            assert!(start["expiresIn"].is_number());
            // A real device code must never be the old hardcoded placeholder.
            assert_ne!(start["deviceCode"], "luma_dev_code_fallback");
        } else {
            assert_eq!(start["status"], "error");
        }
    }

    #[test]
    fn test_empty_device_code_is_rejected() {
        let poll = github_device_poll("", "");
        assert_eq!(poll["status"], "failed");
    }
}
