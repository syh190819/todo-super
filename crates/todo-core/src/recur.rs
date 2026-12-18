//! Simple, predictable recurrence rules.
//!
//! Supported: `daily`, `weekly`, `monthly`, `yearly`, `weekdays`,
//! and `every:N:days|weeks|months` for custom intervals.

use chrono::{Datelike, Duration, NaiveDate};

/// Next due date after completing a task that was due on `due`.
/// Falls back to "next occurrence after today" when the task had no due date,
/// so a repeating chore never piles up in the past.
pub fn next_due(due: Option<&str>, rule: &str) -> Option<String> {
    let today = chrono::Local::now().date_naive();
    let rule = rule.trim().to_lowercase();
    let base = due
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .unwrap_or(today);
    // If the task was completed late, advance repeatedly so the new due date is
    // in the future rather than still overdue.
    let mut candidate = step(base, &rule)?;
    let mut guard = 0;
    while candidate <= today && guard < 400 {
        candidate = step(candidate, &rule)?;
        guard += 1;
    }
    Some(candidate.format("%Y-%m-%d").to_string())
}

fn step(d: NaiveDate, rule: &str) -> Option<NaiveDate> {
    match rule {
        "daily" => Some(d + Duration::days(1)),
        "weekly" => Some(d + Duration::weeks(1)),
        "monthly" => add_months(d, 1),
        "yearly" => add_months(d, 12),
        "weekdays" => {
            let mut c = d + Duration::days(1);
            while c.weekday().num_days_from_monday() >= 5 {
                c += Duration::days(1);
            }
            Some(c)
        }
        other => {
            // every:N:unit
            let parts: Vec<&str> = other.split(':').collect();
            if parts.len() == 3 && parts[0] == "every" {
                let n: i64 = parts[1].parse().ok()?;
                match parts[2] {
                    "days" | "day" => Some(d + Duration::days(n.max(1))),
                    "weeks" | "week" => Some(d + Duration::weeks(n.max(1))),
                    "months" | "month" => add_months(d, n.max(1) as i32),
                    "years" | "year" => add_months(d, (n.max(1) * 12) as i32),
                    _ => None,
                }
            } else {
                None
            }
        }
    }
}

fn add_months(d: NaiveDate, months: i32) -> Option<NaiveDate> {
    use chrono::Datelike;
    let total = d.year() * 12 + d.month0() as i32 + months;
    let year = total.div_euclid(12);
    let month0 = total.rem_euclid(12);
    let month = month0 as u32 + 1;
    let mut day = d.day();
    // Clamp to the last valid day of the target month (e.g. Jan 31 -> Feb 28).
    loop {
        if let Some(out) = NaiveDate::from_ymd_opt(year, month, day) {
            return Some(out);
        }
        if day == 1 {
            return None;
        }
        day -= 1;
    }
}

/// Human wording used by the UI.
pub fn describe(rule: &str) -> String {
    match rule {
        "daily" => "每天".into(),
        "weekly" => "每周".into(),
        "monthly" => "每月".into(),
        "yearly" => "每年".into(),
        "weekdays" => "每个工作日".into(),
        other => {
            let parts: Vec<&str> = other.split(':').collect();
            if parts.len() == 3 && parts[0] == "every" {
                let unit = match parts[2] {
                    "days" | "day" => "天",
                    "weeks" | "week" => "周",
                    "months" | "month" => "个月",
                    "years" | "year" => "年",
                    _ => "",
                };
                format!("每{} {}", parts[1], unit)
            } else {
                other.to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_advances_past_today() {
        let tomorrow = (chrono::Local::now().date_naive() + Duration::days(1))
            .format("%Y-%m-%d")
            .to_string();
        let got = next_due(Some(&tomorrow), "daily").unwrap();
        assert!(got > tomorrow);
    }

    #[test]
    fn month_end_clamps() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let n = add_months(d, 1).unwrap();
        assert_eq!(n.format("%Y-%m-%d").to_string(), "2026-02-28");
    }

    #[test]
    fn weekdays_skips_weekend() {
        let friday = NaiveDate::from_ymd_opt(2026, 3, 6).unwrap(); // Fri
        let n = step(friday, "weekdays").unwrap();
        assert_eq!(n.weekday().num_days_from_monday(), 0); // Monday
    }
}
