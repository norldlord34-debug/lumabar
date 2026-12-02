use crate::settings::{load_settings, save_settings};
use serde_json::json;
use std::time::Duration;

pub fn leetcode_get_username() -> serde_json::Value {
    let s = load_settings();
    match s.leetcode_username {
        Some(ref u) if !u.trim().is_empty() => json!(u.trim()),
        _ => serde_json::Value::Null,
    }
}

pub fn leetcode_set_username(username: &str) -> serde_json::Value {
    let trimmed = username.trim().to_string();
    save_settings(|s| {
        if trimmed.is_empty() {
            s.leetcode_username = None;
        } else {
            s.leetcode_username = Some(trimmed.clone());
        }
    });
    serde_json::Value::Null
}

/// Real LeetCode profile, or an explicit error.
///
/// There is no offline profile: without a username the widget says so, and a
/// failed query returns the failure instead of a fabricated 312-solved account.
pub fn leetcode_fetch_stats() -> serde_json::Value {
    let s = load_settings();
    let username = match s.leetcode_username {
        Some(ref u) if !u.trim().is_empty() => u.trim().to_string(),
        _ => {
            return json!({
                "status": "not_configured",
                "username": serde_json::Value::Null,
                "ranking": serde_json::Value::Null,
                "totalSolved": 0,
                "easySolved": 0,
                "mediumSolved": 0,
                "hardSolved": 0,
                "today": 0,
                "week": 0,
                "streak": 0,
                "weeks": [],
                "message": "Set a LeetCode username to load real statistics"
            })
        }
    };

    match query_leetcode_graphql(&username) {
        Ok(stats) => stats,
        Err(err) => json!({
            "status": "error",
            "username": username,
            "ranking": serde_json::Value::Null,
            "totalSolved": 0,
            "easySolved": 0,
            "mediumSolved": 0,
            "hardSolved": 0,
            "today": 0,
            "week": 0,
            "streak": 0,
            "weeks": [],
            "message": format!("LeetCode request failed: {}", err)
        }),
    }
}

fn query_leetcode_graphql(username: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()?;

    let query = r#"
        query getUserProfile($username: String!) {
            matchedUser(username: $username) {
                username
                profile {
                    ranking
                }
                submitStats {
                    acSubmissionNum {
                        difficulty
                        count
                    }
                }
                userCalendar {
                    streak
                    totalActiveDays
                    submissionCalendar
                }
            }
        }
    "#;

    let body = json!({
        "query": query,
        "variables": { "username": username }
    });

    let resp = client
        .post("https://leetcode.com/graphql")
        .header("Content-Type", "application/json")
        .header("User-Agent", "lumabar/1.2.29")
        .header("Referer", "https://leetcode.com")
        .json(&body)
        .send()?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()).into());
    }

    let data: serde_json::Value = resp.json()?;
    let matched = data["data"]["matchedUser"]
        .as_object()
        .ok_or("user not found")?;

    let ranking = matched["profile"]["ranking"].as_u64();
    let mut total_solved = 0u64;
    let mut easy_solved = 0u64;
    let mut medium_solved = 0u64;
    let mut hard_solved = 0u64;

    if let Some(subs) = matched["submitStats"]["acSubmissionNum"].as_array() {
        for s in subs {
            let diff = s["difficulty"].as_str().unwrap_or("");
            let cnt = s["count"].as_u64().unwrap_or(0);
            match diff {
                "All" => total_solved = cnt,
                "Easy" => easy_solved = cnt,
                "Medium" => medium_solved = cnt,
                "Hard" => hard_solved = cnt,
                _ => {}
            }
        }
    }

    let streak = matched["userCalendar"]["streak"].as_u64().unwrap_or(0);
    let total_active_days = matched["userCalendar"]["totalActiveDays"]
        .as_u64()
        .unwrap_or(0);

    // Only the calendar the API returns is used; no generated weeks.
    let mut weeks: Vec<Vec<u64>> = Vec::new();
    let mut today = 0u64;
    let mut week_total = 0u64;

    if let Some(cal_str) = matched["userCalendar"]["submissionCalendar"].as_str() {
        if let Ok(cal_map) = serde_json::from_str::<std::collections::HashMap<String, u64>>(cal_str)
        {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let day_secs = 86400u64;
            let current_day_idx = now / day_secs;

            for w in (0..13).rev() {
                let mut week_days = Vec::new();
                for d in 0..7 {
                    let day_offset = w * 7 + (6 - d);
                    let target_day = current_day_idx.saturating_sub(day_offset);
                    let mut count = 0u64;
                    for (ts_str, cnt) in &cal_map {
                        if let Ok(ts) = ts_str.parse::<u64>() {
                            if ts / day_secs == target_day {
                                count += *cnt;
                            }
                        }
                    }
                    if w == 0 {
                        week_total += count;
                        if d == 6 {
                            today = count;
                        }
                    }
                    week_days.push(count);
                }
                weeks.push(week_days);
            }
        }
    }

    Ok(json!({
        "status": "ok",
        "username": username,
        "ranking": ranking,
        "totalSolved": total_solved,
        "easySolved": easy_solved,
        "mediumSolved": medium_solved,
        "hardSolved": hard_solved,
        "today": today,
        "week": week_total,
        "streak": streak,
        "totalActiveDays": total_active_days,
        "weeks": weeks,
        "message": serde_json::Value::Null
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Both tests write the shared settings file; without this they race and a
    /// "no username" run can pick up the username the other test just set.
    static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_missing_username_is_reported_not_invented() {
        let _guard = SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        leetcode_set_username("");
        let stats = leetcode_fetch_stats();
        assert_eq!(stats["status"], "not_configured");
        assert_eq!(stats["totalSolved"], 0);
        assert_eq!(stats["weeks"].as_array().unwrap().len(), 0);
        assert!(stats["ranking"].is_null());
    }

    #[test]
    fn test_set_and_get_username() {
        let _guard = SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        leetcode_set_username("unit_test_user");
        assert_eq!(leetcode_get_username(), json!("unit_test_user"));
        leetcode_set_username("");
        assert!(leetcode_get_username().is_null());
    }
}
