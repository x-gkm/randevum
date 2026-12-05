use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

pub fn today() -> NaiveDate {
	chrono::Local::now().date_naive()
}

pub fn date(d: NaiveDate) -> String {
	d.format("%d %b %Y").to_string()
}

pub fn weekday_date(d: NaiveDate) -> String {
	d.format("%A, %d %B %Y").to_string()
}

pub fn time(t: NaiveDateTime) -> String {
	t.format("%H:%M").to_string()
}

/// `YYYY-MM-DD`, the value format of `<input type="date">`.
pub fn iso_date(d: NaiveDate) -> String {
	d.format("%Y-%m-%d").to_string()
}

pub fn parse_iso_date(s: &str) -> Option<NaiveDate> {
	NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// `HH:MM`, the value format of `<input type="time">`.
pub fn parse_time(s: &str) -> Option<NaiveTime> {
	NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

pub fn opt(s: &Option<String>) -> String {
	s.clone().unwrap_or_else(|| "—".into())
}

/// Turns an empty form field into `None`.
pub fn non_empty(s: &str) -> Option<String> {
	let s = s.trim();
	(!s.is_empty()).then(|| s.to_owned())
}

pub fn confirm(message: &str) -> bool {
	web_sys::window()
		.and_then(|w| w.confirm_with_message(message).ok())
		.unwrap_or(false)
}
