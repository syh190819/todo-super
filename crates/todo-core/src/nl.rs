//! Natural-language quick add: turns "明天下午3点交报告 #工作 !!! @2h" into
//! a structured task draft. Chinese and English markers are both accepted.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

/// A parsed draft. `title` keeps the text with all recognised markers removed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedDraft {
    pub title: String,
    pub due: Option<String>,
    pub due_time: Option<String>,
    pub priority: i64,
    pub tags: Vec<String>,
    pub repeat: Option<String>,
    pub estimate_min: Option<i64>,
    pub project: Option<String>,
    /// Human-readable list of what the parser understood, for the live preview.
    pub hits: Vec<String>,
}

/// Parse free text into a draft. Never fails: unknown text stays in the title.
pub fn parse(input: &str, today: NaiveDate) -> ParsedDraft {
    let mut rest = input.to_string();
    let mut d = ParsedDraft::default();

    // 1. tags: #tag (allowing CJK), repeated.
    let mut tags = Vec::new();
    rest = strip_matches(rest, |s| {
        let bytes: Vec<char> = s.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == '#' {
                let mut j = i + 1;
                let mut tag = String::new();
                while j < bytes.len() && !bytes[j].is_whitespace() && bytes[j] != '#' {
                    tag.push(bytes[j]);
                    j += 1;
                }
                if !tag.is_empty() {
                    tags.push(tag);
                    i = j;
                    if i < bytes.len() && bytes[i] == ' ' {
                        i += 1;
                    }
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        out
    });
    if !tags.is_empty() {
        d.hits.push(format!("标签 {}", tags.join(" ")));
        d.tags = tags;
    }

    // 2. priority: !低 !中 !高 !急 (full-width ！ too), or bare ! / !! / !!!
    let chars: Vec<char> = rest.chars().collect();
    let mut out = String::with_capacity(rest.len());
    let mut kw_prio = 0i64;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '!' || c == '！' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() {
                let p = match chars[j] {
                    '低' => 1,
                    '中' => 2,
                    '高' => 3,
                    '急' => 4,
                    _ => 0,
                };
                if p > 0 {
                    kw_prio = p;
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    let bang = out.chars().filter(|c| *c == '!' || *c == '！').count() as i64;
    rest = out
        .chars()
        .filter(|c| *c != '!' && *c != '！')
        .collect::<String>()
        .trim()
        .to_string();
    let prio = if kw_prio > 0 {
        kw_prio
    } else if bang > 0 {
        (bang.min(3) + 1).min(4) // 1 bang = medium(2), 2 = high(3), 3+ = urgent(4)
    } else {
        0
    };
    if prio > 0 {
        d.priority = prio;
        d.hits.push(format!("优先级 {}", priority_label(d.priority)));
    }

    // 3. estimate: @30m / @2h / @90min
    let mut est = None;
    rest = strip_matches(rest, |s| {
        let mut out = String::new();
        let chars: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '@' {
                let mut j = i + 1;
                let mut num = String::new();
                while j < chars.len() && chars[j].is_ascii_digit() {
                    num.push(chars[j]);
                    j += 1;
                }
                if !num.is_empty() {
                    let unit: String = chars[j..]
                        .iter()
                        .take(3)
                        .collect::<String>()
                        .to_lowercase();
                    let n: i64 = num.parse().unwrap_or(0);
                    let mins = if unit.starts_with('h') {
                        n * 60
                    } else if unit.starts_with('m') || unit.starts_with("分") {
                        n
                    } else {
                        0
                    };
                    if mins > 0 {
                        est = Some(mins);
                        i = j + if unit.starts_with('h') || unit.starts_with('m') { 1 } else { 0 };
                        continue;
                    }
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    });
    if let Some(m) = est {
        d.estimate_min = Some(m);
        d.hits.push(format!("预计 {}", fmt_minutes(m)));
    }

    // 4. project: +清单 or ／清单 is ambiguous, so only "+name" is used.
    let mut proj = None;
    rest = strip_matches(rest, |s| {
        let mut out = String::new();
        let chars: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let at_word_start = i == 0 || chars[i - 1].is_whitespace();
            if chars[i] == '+' && at_word_start {
                let mut j = i + 1;
                let mut name = String::new();
                while j < chars.len() && !chars[j].is_whitespace() {
                    name.push(chars[j]);
                    j += 1;
                }
                if !name.is_empty() {
                    proj = Some(name);
                    i = j;
                    if i < chars.len() && chars[i] == ' ' {
                        i += 1;
                    }
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    });
    if let Some(p) = proj {
        d.hits.push(format!("清单 +{p}"));
        d.project = Some(p);
    }

    // 5. recurrence: 每天/每周/每月/每年/every day/week/month
    if let Some((rule, new_rest)) = take_repeat(&rest) {
        d.hits.push(format!("重复 {}", rule));
        d.repeat = Some(rule);
        rest = new_rest;
    }

    // 6. date & time
    if let Some((date, new_rest)) = take_date(&rest, today) {
        d.due = Some(date.format("%Y-%m-%d").to_string());
        d.hits.push(format!("日期 {}", date.format("%m月%d日")));
        rest = new_rest;
        if let Some((time, r2)) = take_time(&rest) {
            d.due_time = Some(time.clone());
            d.hits.push(format!("时间 {time}"));
            rest = r2;
        }
    }

    // 7. tidy up leftover punctuation and whitespace
    let title = rest
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| c == '，' || c == ',' || c == '、' || c == '-')
        .trim()
        .to_string();

    d.title = if title.is_empty() {
        input.trim().to_string()
    } else {
        title
    };
    d
}

fn strip_matches<F>(s: String, f: F) -> String
where
    F: FnOnce(&str) -> String,
{
    f(&s)
}

pub fn priority_label(p: i64) -> &'static str {
    match p {
        4 => "紧急",
        3 => "高",
        2 => "中",
        1 => "低",
        _ => "无",
    }
}

pub fn fmt_minutes(m: i64) -> String {
    if m >= 60 {
        let h = m / 60;
        let r = m % 60;
        if r == 0 {
            format!("{h}小时")
        } else {
            format!("{h}小时{r}分")
        }
    } else {
        format!("{m}分钟")
    }
}

fn take_repeat(s: &str) -> Option<(String, String)> {
    let table: &[(&str, &str)] = &[
        ("每天", "daily"),
        ("每日", "daily"),
        ("每周", "weekly"),
        ("每星期", "weekly"),
        ("每月", "monthly"),
        ("每年", "yearly"),
        ("工作日", "weekdays"),
        ("every day", "daily"),
        ("everyday", "daily"),
        ("daily", "daily"),
        ("every week", "weekly"),
        ("weekly", "weekly"),
        ("every month", "monthly"),
        ("monthly", "monthly"),
        ("every year", "yearly"),
        ("yearly", "yearly"),
    ];
    let lower = s.to_lowercase();
    for (needle, rule) in table {
        if let Some(pos) = lower.find(needle) {
            let mut out = String::new();
            out.push_str(&s[..pos]);
            out.push_str(&s[pos + needle.len()..]);
            return Some(((*rule).to_string(), out.trim().to_string()));
        }
    }
    None
}

fn take_date(s: &str, today: NaiveDate) -> Option<(NaiveDate, String)> {
    let lower = s.to_lowercase();

    let named: &[(&str, i64)] = &[
        ("今天", 0),
        ("今日", 0),
        ("明天", 1),
        ("明日", 1),
        ("后天", 2),
        ("昨天", -1),
        ("大后天", 3),
        ("today", 0),
        ("tomorrow", 1),
    ];
    for (needle, off) in named {
        if let Some(pos) = lower.find(needle) {
            let d = today + Duration::days(*off);
            return Some((d, cut(&s, pos, needle.len())));
        }
    }

    // 周一..周日 / 下周一
    let weekday_words: &[(&str, Weekday)] = &[
        ("周一", Weekday::Mon),
        ("周二", Weekday::Tue),
        ("周三", Weekday::Wed),
        ("周四", Weekday::Thu),
        ("周五", Weekday::Fri),
        ("周六", Weekday::Sat),
        ("周日", Weekday::Sun),
        ("周天", Weekday::Sun),
        ("星期一", Weekday::Mon),
        ("星期二", Weekday::Tue),
        ("星期三", Weekday::Wed),
        ("星期四", Weekday::Thu),
        ("星期五", Weekday::Fri),
        ("星期六", Weekday::Sat),
        ("星期天", Weekday::Sun),
        ("星期日", Weekday::Sun),
    ];
    for (needle, wd) in weekday_words {
        if let Some(pos) = lower.find(needle) {
            let mut d = today;
            let mut guard = 0;
            while d.weekday() != *wd && guard < 7 {
                d += Duration::days(1);
                guard += 1;
            }
            return Some((d, cut(&s, pos, needle.len())));
        }
    }

    // N天/N天后/N周后
    if let Some((n, pos, len)) = scan_number_unit(&lower, &["天后", "天之后", "天后"], "天") {
        return Some((today + Duration::days(n), cut(&s, pos, len)));
    }
    if let Some((n, pos, len)) = scan_number_unit(&lower, &["周后", "星期后"], "周") {
        return Some((today + Duration::weeks(n), cut(&s, pos, len)));
    }

    // 3月5日 / 3/5 / 2026-03-05
    if let Some((date, pos, len)) = scan_ymd(&lower, today) {
        return Some((date, cut(&s, pos, len)));
    }

    None
}

fn scan_number_unit(s: &str, suffixes: &[&str], _unit: &str) -> Option<(i64, usize, usize)> {
    for suf in suffixes {
        if let Some(idx) = s.find(suf) {
            let mut start = idx;
            let bytes: Vec<char> = s[..idx].chars().collect();
            let mut i = bytes.len();
            while i > 0 && bytes[i - 1].is_ascii_digit() {
                i -= 1;
            }
            if i < bytes.len() {
                let num: String = bytes[i..].iter().collect();
                if let Ok(n) = num.parse::<i64>() {
                    start = s[..idx].char_indices().nth(i).map(|(p, _)| p).unwrap_or(idx);
                    return Some((n, start, idx + suf.len() - start));
                }
            }
        }
    }
    None
}

fn scan_ymd(s: &str, today: NaiveDate) -> Option<(NaiveDate, usize, usize)> {
    // ISO 2026-03-05
    if let Some((start, end, date)) = find_iso_date(s) {
        return Some((date, start, end - start));
    }
    // 3月5日 / 3月5号
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let mut j = i;
            let mut m = String::new();
            while j < chars.len() && chars[j].is_ascii_digit() {
                m.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == '月' {
                let mut k = j + 1;
                let mut dnum = String::new();
                while k < chars.len() && chars[k].is_ascii_digit() {
                    dnum.push(chars[k]);
                    k += 1;
                }
                let bot = k < chars.len() && (chars[k] == '日' || chars[k] == '号');
                if !dnum.is_empty() && bot {
                    let month: u32 = m.parse().ok()?;
                    let day: u32 = dnum.parse().ok()?;
                    let year = if month < today.month() { today.year() + 1 } else { today.year() };
                    let date = NaiveDate::from_ymd_opt(year, month, day)?;
                    let start = char_to_byte(s, i);
                    let end = char_to_byte(s, k + 1);
                    return Some((date, start, end - start));
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    // 3/5 or 3-5
    let re = |sep: char| -> Option<(u32, u32, usize, usize)> {
        let chars: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_ascii_digit() {
                let mut j = i;
                let mut a = String::new();
                while j < chars.len() && chars[j].is_ascii_digit() {
                    a.push(chars[j]);
                    j += 1;
                }
                if j < chars.len() && chars[j] == sep {
                    let mut k = j + 1;
                    let mut b = String::new();
                    while k < chars.len() && chars[k].is_ascii_digit() {
                        b.push(chars[k]);
                        k += 1;
                    }
                    if !b.is_empty() {
                        // require word boundary after
                        let boundary = k >= chars.len() || !chars[k].is_ascii_digit();
                        if boundary {
                            let m: u32 = a.parse().ok()?;
                            let d: u32 = b.parse().ok()?;
                            if (1..=12).contains(&m) && (1..=31).contains(&d) {
                                return Some((m, d, char_to_byte(s, i), char_to_byte(s, k)));
                            }
                        }
                    }
                }
                i = j;
            } else {
                i += 1;
            }
        }
        None
    };
    if let Some((m, d, start, end)) = re('/') {
        let year = if m < today.month() { today.year() + 1 } else { today.year() };
        if let Some(date) = NaiveDate::from_ymd_opt(year, m, d) {
            return Some((date, start, end - start));
        }
    }
    None
}

fn find_iso_date(s: &str) -> Option<(usize, usize, NaiveDate)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 10 <= bytes.len() {
        if bytes[i].is_ascii_digit() {
            let cand = &s[i..i + 10];
            if let Ok(d) = NaiveDate::parse_from_str(cand, "%Y-%m-%d") {
                return Some((i, i + 10, d));
            }
        }
        i += 1;
    }
    None
}

fn take_time(s: &str) -> Option<(String, String)> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // 下午3点 / 晚上8点半 / 15:30 / 9am
        let mut j = i;
        let mut num = String::new();
        while j < chars.len() && chars[j].is_ascii_digit() {
            num.push(chars[j]);
            j += 1;
        }
        if !num.is_empty() {
            let mut h: i64 = num.parse().ok()?;
            let mut m = 0i64;
            let mut end = j;
            let mut matched = false;

            if j < chars.len() && chars[j] == ':' {
                let mut k = j + 1;
                let mut mm = String::new();
                while k < chars.len() && chars[k].is_ascii_digit() {
                    mm.push(chars[k]);
                    k += 1;
                }
                if !mm.is_empty() {
                    m = mm.parse().ok()?;
                    end = k;
                    matched = true;
                }
            } else if j < chars.len() && chars[j] == '点' {
                end = j + 1;
                matched = true;
                if end < chars.len() && chars[end] == '半' {
                    m = 30;
                    end += 1;
                } else if end < chars.len() && chars[end] == '刻' {
                    m = 15;
                    end += 1;
                } else {
                    let mut k = end;
                    let mut mm = String::new();
                    while k < chars.len() && chars[k].is_ascii_digit() {
                        mm.push(chars[k]);
                        k += 1;
                    }
                    if !mm.is_empty() {
                        m = mm.parse().ok()?;
                        end = k;
                        if end < chars.len() && chars[end] == '分' {
                            end += 1;
                        }
                    }
                }
            } else {
                let unit: String = chars[j..].iter().take(2).collect::<String>().to_lowercase();
                if unit == "am" || unit == "pm" {
                    if unit == "pm" && h < 12 {
                        h += 12;
                    }
                    end = j + 2;
                    matched = true;
                }
            }

            if matched {
                // apply 上午/下午/晚上/中午/凌晨 prefix right before the number
                let prefix_start = i.saturating_sub(2);
                let prefix: String = chars[prefix_start..i].iter().collect();
                if (prefix.contains("下午") || prefix.contains("晚上") || prefix.contains("傍晚"))
                    && h < 12
                {
                    h += 12;
                } else if prefix.contains("中午") && h < 11 {
                    h += 12;
                } else if prefix.contains("凌晨") && h == 12 {
                    h = 0;
                }
                if h >= 24 {
                    h -= 24;
                }
                if m >= 60 {
                    m = 0;
                }
                let time = format!("{h:02}:{m:02}");
                let start = char_to_byte(s, prefix_start);
                let stop = char_to_byte(s, end);
                let mut out = String::new();
                out.push_str(&s[..start]);
                out.push_str(&s[stop..]);
                return Some((time, out.trim().to_string()));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(p, _)| p)
        .unwrap_or(s.len())
}

fn cut(s: &str, byte_pos: usize, len: usize) -> String {
    let mut out = String::new();
    out.push_str(&s[..byte_pos]);
    out.push_str(&s[(byte_pos + len).min(s.len())..]);
    out.trim().to_string()
}

#[cfg(test)]
mod priority_tests {
    use super::*;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 18).unwrap()
    }

    #[test]
    fn chinese_priority_keywords() {
        for (kw, expected) in [("!低", 1), ("!中", 2), ("!高", 3), ("!急", 4), ("！急", 4)] {
            let d = parse(&format!("交报告 {kw}"), day());
            assert_eq!(d.priority, expected, "{kw}");
            assert_eq!(d.title, "交报告", "{kw}");
        }
    }

    #[test]
    fn bare_bangs_still_work() {
        assert_eq!(parse("交报告 !", day()).priority, 2);
        assert_eq!(parse("交报告 !!", day()).priority, 3);
        assert_eq!(parse("交报告 !!!", day()).priority, 4);
        assert_eq!(parse("交报告", day()).priority, 0);
    }
}
