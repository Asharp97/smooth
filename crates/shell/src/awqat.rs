//! Read Awqat Salaat WinUI's local schedule. No location or network request is needed.
use smooth_core::date::{Date, DAY};
use std::fs;
use std::path::PathBuf;

pub const NAME: &str = "Awqat Salaat WinUI";
pub const APP: &str = "Khiro.AwqatSalaatWinUI_343nwpyy1ep3t!App";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prayer {
    pub name: &'static str,
    pub at: i64,
}

pub fn next(times: &[Prayer], now: i64) -> Option<Prayer> {
    let future = &times[times.partition_point(|p| p.at <= now)..];
    future.iter().copied().find(|p| p.name != "Shuruq").filter(|p| p.at - now <= DAY)
}

fn parse(xml: &str) -> Option<Vec<Prayer>> {
    let setting = xml.split_once("name=\"ApiData\"")?.1.split_once("</setting>")?.0;
    let json = setting.split_once("<value>")?.1.split_once("</value>")?.0;
    let data: serde_json::Value = serde_json::from_str(&json.replace("&quot;", "\"").replace("&amp;", "&")).ok()?;
    let mut times = Vec::new();
    for entries in data["Times"].as_object()?.values() {
        for entry in entries.as_array()? {
            let Some(name) = ["Fajr", "Shuruq", "Dhuhr", "Asr", "Maghrib", "Isha"].into_iter().find(|&n| entry["Key"] == n) else { continue };
            let (date, time) = entry["Value"].as_str()?.split_once('T')?;
            let hour: u8 = time.get(0..2)?.parse().ok()?;
            let minute: u8 = time.get(3..5)?.parse().ok()?;
            if hour >= 24 || minute >= 60 || time.as_bytes().get(2) != Some(&b':') {
                return None;
            }
            let at = Date::parse(date)?.at(i64::from(hour) * 60 + i64::from(minute));
            times.push(Prayer { name, at });
        }
    }
    times.sort_by_key(|p| p.at);
    Some(times)
}

pub fn load() -> Option<Vec<Prayer>> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Packages\Khiro.AwqatSalaatWinUI_343nwpyy1ep3t\LocalCache\Local\Khiro");
    let file = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|d| d.file_name().to_string_lossy().starts_with("AwqatSalaat.WinUI_"))
        .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|v| v.path().join("user.config"))
        .filter(|f| f.is_file())
        .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())?;
    parse(&fs::read_to_string(file).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolls_from_isha_to_fajr_and_ignores_expired_data() {
        let sample = r#"<setting name="ApiData"><value>{"Times":{
            "today":[{"Key":"Isha","Value":"2026-01-31T19:30:00"}],
            "tomorrow":[{"Key":"Fajr","Value":"2026-02-01T06:10:00"},{"Key":"Shuruq","Value":"2026-02-01T07:30:00"},{"Key":"Dhuhr","Value":"2026-02-01T12:30:00"}]
        }}</value></setting>"#;
        let times = parse(sample).unwrap();
        let now = Date::new(2026, 1, 31).at(19 * 60 + 30);
        assert_eq!(next(&times, now - 1).unwrap().name, "Isha");
        assert_eq!(next(&times, now).unwrap().name, "Fajr");
        assert_eq!(next(&times, now + 11 * 3600).unwrap().name, "Dhuhr");
        assert_eq!(next(&times, now + DAY), None);
        assert!(parse(&sample.replace("06:10", "99:10")).is_none());
    }
}
