//! On-demand, bounded HTTPS requests. Credentials never enter URLs or settings.
use serde_json::{Value, json};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use windows_sys::Win32::Networking::WinHttp::*;
type Reply<T> = Result<T, String>;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn handle(ptr: *mut c_void) -> Reply<Handle> {
    if ptr.is_null() {
        Err("Could not connect".into())
    } else {
        Ok(Handle(ptr))
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn request(host: &str, path: &str, header: &str, body: &str) -> Reply<Value> {
    if header.contains(['\r', '\n']) {
        return Err("Invalid credential".into());
    }
    unsafe {
        let session = handle(WinHttpOpen(
            wide("Ember/1.0").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 10000, 25000);
        let server = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let method = wide(if body.is_empty() { "GET" } else { "POST" });
        let req = handle(WinHttpOpenRequest(
            server.0,
            method.as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            4,
        ) == 0
        {
            return Err("Network policy unavailable".into());
        }
        let headers = wide(&format!(
            "Accept: application/json\r\nContent-Type: application/json\r\n{header}"
        ));
        if WinHttpSendRequest(
            req.0,
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            body.as_ptr().cast(),
            body.len() as u32,
            body.len() as u32,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err("Connection failed. Check network.".into());
        }
        let mut status = 0u32;
        let mut len = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            null_mut(),
        ) == 0
            || status != 200
        {
            return Err(match status {
                401 | 403 => "Check access or renew credentials".into(),
                429 => "Rate limit reached. Try later.".into(),
                _ => format!("Service unavailable (HTTP {status})"),
            });
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return Err("Download interrupted".into());
            }
            if n == 0 {
                break;
            }
            if bytes.len() + n as usize > 256 * 1024 {
                return Err("Response too large".into());
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        serde_json::from_slice(&bytes).map_err(|_| "Unexpected response".into())
    }
}
fn field<'a>(v: &'a Value, p: &str) -> Reply<&'a str> {
    v.pointer(p)
        .and_then(Value::as_str)
        .ok_or_else(|| "Missing response data".into())
}
fn number(v: &Value, p: &str) -> Reply<f64> {
    v.pointer(p)
        .and_then(Value::as_f64)
        .ok_or_else(|| "Missing response data".into())
}
fn credential(name: &str) -> Reply<String> {
    std::env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty() && s.len() < 8192)
        .ok_or_else(|| format!("Set {name} and restart Ember."))
}
pub fn gemini(prompt: &str, target: &str, context: &[(String, String)]) -> Reply<String> {
    let key = credential("GEMINI_API_KEY")?;
    let model = std::env::var("EMBER_GEMINI_MODEL").unwrap_or_else(|_| "gemini-3.5-flash".into());
    if !model
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    {
        return Err("Invalid model name".into());
    }
    let mut turns = Vec::new();
    if target.is_empty() {
        for (q, a) in context {
            turns.push(json!({"role":"user","parts":[{"text":q}]}));
            turns.push(json!({"role":"model","parts":[{"text":a}]}));
        }
    }
    let instruction = if target.is_empty() {
        "Give a concise answer suitable for a small desktop panel.".into()
    } else {
        format!(
            "Detect the source language and translate the user's text to {target}. Return only the translation."
        )
    };
    turns.push(json!({"role":"user","parts":[{"text":prompt}]}));
    let body=json!({"system_instruction":{"parts":[{"text":instruction}]},"contents":turns,"generationConfig":{"maxOutputTokens":2048}}).to_string();
    let v = request(
        "generativelanguage.googleapis.com",
        &format!("/v1beta/models/{model}:generateContent"),
        &format!("x-goog-api-key: {key}"),
        &body,
    )?;
    let parts = v
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .ok_or("No answer returned")?;
    let answer = parts
        .iter()
        .filter(|p| p["thought"] != true)
        .filter_map(|p| p["text"].as_str())
        .collect::<String>();
    if answer.is_empty() {
        Err("No answer returned".into())
    } else {
        Ok(answer)
    }
}
pub fn currency(expr: &str) -> Reply<String> {
    let clean = expr.trim().trim_end_matches('=').trim().to_uppercase();
    let split = clean
        .find(|c: char| c.is_ascii_alphabetic())
        .ok_or("Use 100 USD to EUR =")?;
    let amount = clean[..split]
        .trim()
        .parse::<f64>()
        .map_err(|_| "Invalid amount")?;
    let codes: Vec<_> = clean[split..].split_whitespace().collect();
    if !amount.is_finite()
        || codes.len() != 3
        || codes[1] != "TO"
        || ![codes[0], codes[2]]
            .iter()
            .all(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase()))
    {
        return Err("Use 100 USD to EUR =".into());
    }
    let v = request(
        "api.frankfurter.dev",
        &format!("/v2/rate/{}/{}", codes[0], codes[2]),
        "",
        "",
    )?;
    Ok(format!(
        "{:.2} {}  ·  {}",
        amount * number(&v, "/rate")?,
        codes[2],
        field(&v, "/date")?
    ))
}
fn coordinates(city: usize) -> (f64, f64) {
    [
        (51.51, -0.13),
        (40.71, -74.01),
        (1.35, 103.82),
        (35.68, 139.7),
        (-33.87, 151.21),
        (34.05, -118.24),
        (48.86, 2.35),
        (51.48, 0.),
        (-6.21, 106.85),
        (3.14, 101.69),
        (14.6, 120.98),
        (21.42, 39.83),
    ][city]
}
pub fn weather(city: usize) -> Reply<(String, String)> {
    let (lat, lon) = coordinates(city);
    let data = request(
        "api.open-meteo.com",
        &format!("/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code"),
        "",
        "",
    )?;
    let weather = match number(&data, "/current/weather_code")? as u32 {
        0 => "Clear",
        1..=3 => "Cloudy",
        45 | 48 => "Fog",
        51..=67 | 80..=82 => "Rain",
        71..=77 | 85 | 86 => "Snow",
        _ => "Storm",
    };
    Ok((
        format!("{:.0}°C", number(&data, "/current/temperature_2m")?),
        weather.into(),
    ))
}

// Approximation using the solar declination and equation of time.
// https://praytimes.org/docs/calculation, MWL angles, single shadow Asr.
// Search in UTC so early dawn and late dusk can cross the UTC day boundary.
pub fn next_prayer(city: usize, now: i64) -> Option<(OffsetDateTime, &'static str)> {
    let (lat, lon) = coordinates(city);
    let lat = lat.to_radians();
    let today = now.div_euclid(86400);
    for day in today - 1..=today + 2 {
        let d = day as f64 - 10957.0 - lon / 360.;
        let anomaly = (357.529 + 0.98560028 * d).to_radians();
        let mean = (280.459 + 0.98564736 * d).rem_euclid(360.);
        let ecliptic = (mean + 1.915 * anomaly.sin() + 0.020 * (2. * anomaly).sin()).to_radians();
        let tilt = (23.439 - 0.00000036 * d).to_radians();
        let dec = (tilt.sin() * ecliptic.sin()).asin();
        let asc = (tilt.cos() * ecliptic.sin())
            .atan2(ecliptic.cos())
            .to_degrees();
        let eq = (mean - asc + 180.).rem_euclid(360.) - 180.;
        let noon = 720. - 4. * (lon + eq);
        let angle = |alt: f64| {
            let cos_h = (alt.to_radians().sin() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos());
            cos_h.acos().to_degrees() * 4.
        };
        let sunset = angle(-0.833);
        let twilight = |degrees: f64| {
            let minutes = angle(-degrees);
            let cap = sunset + (1440. - 2. * sunset) * degrees / 60.;
            if minutes.is_finite() {
                minutes.min(cap)
            } else {
                cap
            }
        };
        let asr = (1. + (lat - dec).abs().tan()).recip().atan().to_degrees();
        for (name, delta) in [
            ("Fajr", -twilight(18.)),
            ("Dhuhr", 0.),
            ("Asr", angle(asr)),
            ("Maghrib", sunset),
            ("Isha", twilight(17.)),
        ] {
            let t = day * 86400 + ((noon + delta).round() as i64) * 60;
            if t > now {
                return Some((OffsetDateTime::from_unix_timestamp(t).ok()?, name));
            }
        }
    }
    None
}

pub fn calendar() -> Reply<Vec<(u64, String)>> {
    let token = credential("EMBER_CALENDAR_TOKEN")?;
    let now = OffsetDateTime::now_utc();
    let start = now.format(&Rfc3339).map_err(|_| "Clock error")?;
    let end = (now + time::Duration::days(7))
        .format(&Rfc3339)
        .map_err(|_| "Clock error")?;
    let data = request(
        "www.googleapis.com",
        &format!(
            "/calendar/v3/calendars/primary/events?timeMin={start}&timeMax={end}&singleEvents=true&orderBy=startTime&maxResults=48&fields=items(start,summary)"
        ),
        &format!("Authorization: Bearer {token}"),
        "",
    )?;
    events(&data)
}
fn events(v: &Value) -> Reply<Vec<(u64, String)>> {
    let mut items = Vec::new();
    for event in v["items"]
        .as_array()
        .ok_or("Calendar data unavailable")?
        .iter()
        .take(48)
    {
        let ms = if let Some(time) = event["start"]["dateTime"].as_str() {
            OffsetDateTime::parse(time, &Rfc3339)
                .ok()
                .and_then(|d| u64::try_from(d.unix_timestamp() * 1000).ok())
        } else {
            event["start"]["date"]
                .as_str()
                .and_then(|s| crate::tasks::parse(&format!("{s} 00:00")))
        };
        if let Some(ms) = ms {
            items.push((
                ms,
                event["summary"]
                    .as_str()
                    .unwrap_or("Busy")
                    .chars()
                    .take(120)
                    .collect(),
            ))
        }
    }
    Ok(items)
}
pub fn math(input: &str) -> Reply<String> {
    let input = input.trim().trim_end_matches('=').trim();
    if input.is_empty() || input.len() > 240 {
        return Err("Enter a calculation".into());
    }
    let s: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    fn expr(s: &[u8], pos: &mut usize, min: u8) -> Option<f64> {
        let mut value = match *s.get(*pos)? {
            b'(' => {
                *pos += 1;
                let n = expr(s, pos, 0)?;
                if s.get(*pos) != Some(&b')') {
                    return None;
                }
                *pos += 1;
                n
            }
            b'-' => {
                *pos += 1;
                -expr(s, pos, 3)?
            }
            b'+' => {
                *pos += 1;
                expr(s, pos, 3)?
            }
            _ => {
                let start = *pos;
                while s
                    .get(*pos)
                    .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
                {
                    *pos += 1
                }
                std::str::from_utf8(&s[start..*pos])
                    .ok()?
                    .parse::<f64>()
                    .ok()?
            }
        };
        while let Some(&op) = s.get(*pos) {
            let prec = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                b'^' => 3,
                b'%' => 5,
                _ => break,
            };
            if prec < min {
                break;
            }
            *pos += 1;
            if op == b'%' {
                value /= 100.;
                continue;
            }
            let rhs = expr(s, pos, prec + u8::from(op != b'^'))?;
            value = match op {
                b'+' => value + rhs,
                b'-' => value - rhs,
                b'*' => value * rhs,
                b'/' => value / rhs,
                _ => value.powf(rhs),
            };
        }
        value.is_finite().then_some(value)
    }
    let mut pos = 0;
    let result = expr(&s, &mut pos, 0)
        .filter(|_| pos == s.len())
        .ok_or("Check calculation")?;
    Ok(format!("{result:.10}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uses public network services with fixed sample inputs"]
    fn public_services() {
        let rates = currency("100usd to eur =");
        let weather = weather(2);
        let prayer = next_prayer(2, OffsetDateTime::now_utc().unix_timestamp());
        println!("Rate {rates:?}, weather {weather:?}, prayer {prayer:?}");
        crate::tests::sample_surface();
        let bytes = crate::tests::RENDER_PEAK.get();
        println!("Private working set after service calls: {bytes} bytes");
        assert!(bytes < 15_000_000);
        assert!(rates.is_ok() && weather.is_ok() && prayer.is_some());
    }
    #[test]
    fn prayer_estimates() {
        let now = OffsetDateTime::parse("2026-12-17T12:00:00+08:00", &Rfc3339)
            .unwrap()
            .unix_timestamp();
        let (noon, name) = next_prayer(2, now).unwrap();
        assert_eq!(name, "Dhuhr");
        // Singapore is about 16 degrees west of the UTC+8 meridian.
        // Solar noon on this date falls close to 13:01 local time.
        assert!((299..=303).contains(&(u16::from(noon.hour()) * 60 + u16::from(noon.minute()))));
        for city in 0..crate::hub::CITIES.len() {
            let mut cursor = now;
            for _ in 0..5 {
                let next = next_prayer(city, cursor).unwrap().0.unix_timestamp();
                assert!(next > cursor && next <= cursor + 86400);
                cursor = next;
            }
        }
    }
    #[test]
    fn expressions() {
        assert_eq!(math("(5+2)*30% =").unwrap(), "2.1");
        assert_eq!(math("2+3*4").unwrap(), "14");
        assert_eq!(math("-2^2").unwrap(), "-4");
        assert!(math("1/0").is_err());
        assert!(math("9+").is_err());
    }
    #[test]
    fn calendar_times() {
        let v = json!({"items":[{"summary":"Lunch","start":{"dateTime":"2027-01-14T13:00:00+08:00"}},{"start":{"date":"2027-01-15"}}]});
        let e = events(&v).unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].1, "Lunch");
    }
}
