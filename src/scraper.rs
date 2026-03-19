//! Scraper pour récupérer les prédictions de marée depuis marée.info
//! Ex: Saint-Malo https://maree.info/52, Concarneau https://maree.info/93
//!
//! Utilise l'API interne /do/load-maree-jours.php (appelée par le JS du site) avec session
//! cookie, car la page HTML initiale ignore le paramètre d= et affiche toujours la semaine courante.

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Paris;
use regex::Regex;
use serde::{Deserialize, Serialize};

const BASE_URL: &str = "https://maree.info";

/// Heures depuis epoch Unix. marée.info affiche l'heure locale France (Paris).
/// On convertit correctement Paris → UTC pour l'analyse harmonique.
pub fn event_timestamp_hours(ev: &TideEvent) -> f64 {
    let dt_utc = Paris
        .from_local_datetime(&ev.datetime)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|| ev.datetime.and_utc());
    dt_utc.timestamp() as f64 / 3600.0
}

/// Un point de marée (pleine mer ou basse mer)
/// height_m = hauteur d'eau en m (colonne Hauteur du tableau principal, pas Marnage/1/12/1/4/1/2)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TideEvent {
    pub datetime: NaiveDateTime,
    pub height_m: f64,
    pub is_high: bool, // true = PM, false = BM
    pub coefficient: Option<u8>,
}

/// Données de marée pour une journée
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayTideData {
    pub date: NaiveDate,
    pub events: Vec<TideEvent>,
}

/// Récupère les prédictions de marée depuis marée.info
/// URL format: https://maree.info/{port_id}?d=YYYYMMDD
/// Une requête par semaine (7 jours/page). maree.info affiche des semaines Jeu–Mer.
/// On aligne les requêtes sur le jeudi pour éviter les semaines en doublon.
pub fn fetch_tides(
    port_id: &str,
    start_date: NaiveDate,
    num_days: u32,
    mut log: Option<&mut Vec<String>>,
) -> Result<Vec<DayTideData>, String> {
    use std::collections::HashMap;

    let mut push_log = |msg: &str| {
        let line = format!(
            "[{}] {}",
            chrono::Local::now().format("%H:%M:%S"),
            msg
        );
        if let Some(ref mut l) = log {
            l.push(line.clone());
        }
        if log.is_some() {
            println!("  {}", line);
        }
    };

    push_log(&format!("Chargement: {} jours (API load-maree-jours.php)", num_days));
    let mut seen: HashMap<NaiveDate, DayTideData> = HashMap::new();
    let num_weeks = ((num_days + 6) / 7).max(1) as i64;
    let end_date = start_date + chrono::Duration::days(num_days as i64);
    push_log(&format!("start_date={} end_date={} num_weeks={}", start_date, end_date, num_weeks));

    // Aligner sur jeudi (weekday 3) : maree.info affiche des semaines Jeu–Mer
    let weekday = start_date.weekday().num_days_from_monday();
    let days_to_thursday = (3 - weekday + 7) % 7;
    let first_thursday = start_date + chrono::Duration::days(days_to_thursday as i64);

    let client = reqwest::blocking::Client::builder()
        .user_agent(random_user_agent(BASE_URL))
        .cookie_store(true)
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    // Établir la session (requis pour l'API)
    let _ = client
        .get(format!("{}/{}", BASE_URL, port_id))
        .send();

    for week_offset in 0..num_weeks {
        let date = first_thursday + chrono::Duration::days(week_offset * 7);
        let week_end = date + chrono::Duration::days(6);
        let yyyymmdd = date.format("%Y%m%d").to_string();
        let api_url = format!("{}/do/load-maree-jours.php?p={}&d={}&j=0", BASE_URL, port_id, yyyymmdd);
        push_log(&format!(
            "Semaine {}/{}: {} — {} (Jeu–Mer)",
            week_offset + 1,
            num_weeks,
            date.format("%Y-%m-%d"),
            week_end.format("%Y-%m-%d")
        ));
        match fetch_maree_api(&client, &api_url) {
            Ok(html) => match parse_tide_table(&html, date, 7) {
                Ok(days) => {
                    let range = days
                        .first()
                        .zip(days.last())
                        .map(|(a, b)| format!("{} — {}", a.date, b.date))
                        .unwrap_or_else(|| "—".to_string());
                    push_log(&format!("  → OK: {} jours parsés ({})", days.len(), range));
                    for d in days {
                        seen.insert(d.date, d);
                    }
                }
                Err(e) => push_log(&format!("  → Erreur parse: {}", e)),
            },
            Err(e) => push_log(&format!("  → Erreur HTTP: {}", e)),
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    let mut all: Vec<_> = seen
        .into_iter()
        .filter(|(d, _)| *d >= start_date && *d <= end_date)
        .map(|(_, v)| v)
        .collect();
    all.sort_by_key(|d| d.date);
    push_log(&format!("Total: {} jours uniques", all.len()));

    if all.is_empty() {
        return Err("Aucune donnée récupérée.".to_string());
    }
    Ok(all)
}

fn random_user_agent(url: &str) -> &'static str {
    const UA: &[&str] = &[
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:121.0) Gecko/20100101 Firefox/121.0",
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Safari/605.1.15",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/119.0.0.0 Safari/537.36 Edg/119.0.0.0",
    ];
    let hash = url.bytes().fold(0u64, |a, b| a.wrapping_add(b as u64));
    let idx = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64)
        .wrapping_add(hash)
        % UA.len() as u64;
    UA[idx as usize]
}

/// Récupère les données via l'API load-maree-jours.php (utilisée par le JS du site).
/// Extrait le HTML du tableau depuis la réponse JavaScript (e.innerHTML="...").
fn fetch_maree_api(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
    let response = client.get(url).send().map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}: {}", response.status(), url));
    }
    let body = response.text().map_err(|e| e.to_string())?;
    if body.contains("session terminée") {
        return Err("Session expirée".to_string());
    }
    // Extraire le HTML de e.innerHTML="..."; (échappements \" dans la chaîne)
    let inner_re = Regex::new(r#"e\.innerHTML\s*=\s*"((?:[^"\\]|\\.)*)""#).unwrap();
    let html_escaped = inner_re
        .captures(&body)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .ok_or_else(|| "Pas de innerHTML dans la réponse API".to_string())?;
    let html = html_escaped.replace("\\\"", "\"").replace("\\\\", "\\");
    Ok(html)
}

/// Parse le tableau HTML des marées
pub(crate) fn parse_tide_table(
    html: &str,
    reference_date: chrono::NaiveDate,
    max_days: usize,
) -> Result<Vec<DayTideData>, String> {
    parse_from_raw_text(html, reference_date, max_days)
}

fn build_tide_events(
    date: &chrono::NaiveDate,
    times: &[NaiveTime],
    heights: &[f64],
    coeffs: &[u8],
) -> Vec<TideEvent> {
    let mut events = Vec::new();
    for (i, (&time, &height)) in times.iter().zip(heights.iter()).enumerate() {
        let datetime = NaiveDateTime::new(*date, time);
        // PM = pleine mer (max local), BM = basse mer (min local)
        // Le premier événement peut être PM ou BM selon le jour
        let is_high = is_local_max(heights, i);
        let coef = coeffs.get(i / 2).copied();
        events.push(TideEvent {
            datetime,
            height_m: height,
            is_high,
            coefficient: coef,
        });
    }
    events
}

fn is_local_max(heights: &[f64], i: usize) -> bool {
    let h = heights[i];
    let prev = if i > 0 { heights[i - 1] } else { heights.get(i + 1).copied().unwrap_or(h) };
    let next = heights.get(i + 1).copied().unwrap_or_else(|| heights.get(i.wrapping_sub(1)).copied().unwrap_or(h));
    h >= prev && h >= next && (h > prev || h > next)
}

/// Corrige is_high (PM/BM) en utilisant la séquence globale triée par temps.
/// Évite deux PM consécutives au passage entre deux jours (ex: samedi 18h → dimanche 00h).
pub fn fix_is_high_from_global_sequence(days: &mut [DayTideData]) {
    #[derive(Clone, Copy)]
    struct Index {
        day: usize,
        ev: usize,
    }
    let mut indices: Vec<(f64, Index)> = Vec::new();
    for (day_idx, day) in days.iter().enumerate() {
        for (ev_idx, ev) in day.events.iter().enumerate() {
            indices.push((event_timestamp_hours(ev), Index { day: day_idx, ev: ev_idx }));
        }
    }
    indices.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let heights: Vec<f64> = indices
        .iter()
        .map(|(_, idx)| days[idx.day].events[idx.ev].height_m)
        .collect();

    for (i, &(_, idx)) in indices.iter().enumerate() {
        let h = heights[i];
        let prev = if i > 0 { heights[i - 1] } else { heights.get(i + 1).copied().unwrap_or(h) };
        let next = heights.get(i + 1).copied().unwrap_or_else(|| heights.get(i.saturating_sub(1)).copied().unwrap_or(h));
        let is_high = h >= prev && h >= next && (h > prev || h > next);
        days[idx.day].events[idx.ev].is_high = is_high;
    }
}

/// Parse le tableau des marées depuis le HTML brut
/// Tableau principal uniquement (id="MareeJours"): Heure | Hauteur | Coeff.
/// Certains jours ont 3 ou 4 événements (ex: samedi dernier jour de la semaine = 3)
fn parse_from_raw_text(
    html: &str,
    reference_date: chrono::NaiveDate,
    max_days: usize,
) -> Result<Vec<DayTideData>, String> {
    let table_html = html
        .split("id=\"MareeJours\"")
        .nth(1)
        .and_then(|s| s.split("</table>").next())
        .unwrap_or(html);

    let time_re = Regex::new(r"(\d{1,2})h(\d{2})").unwrap();
    let height_re = Regex::new(r"(\d+[,.]?\d*)\s*m").unwrap();
    // d=YYYYMMDD or d=YYYYMMDDX (API: X=0..6 = day index in week)
    let date_in_row_re = Regex::new(r"d=(\d{4})(\d{2})(\d{2})(\d?)").unwrap();
    let day_label_b_re = Regex::new(r"(?:Jeu|Ven|Sam|Dim|Lun|Mar|Mer)\.?(?:<br>)?<b>(\d{1,2})</b>").unwrap();
    let day_label_dot_re = Regex::new(r"\.(\d{1,2})\b").unwrap();

    let mut result = Vec::new();
    let html_base_date = extract_first_date_from_html(html);

    for row in table_html.split("<tr").skip(1) {
        if result.len() >= max_days {
            break;
        }
        let row = row.split("</tr>").next().unwrap_or(row);

        let base = html_base_date.unwrap_or(reference_date);
        let row_date = date_in_row_re
            .captures(row)
            .and_then(|cap| {
                let y: i32 = cap.get(1)?.as_str().parse().ok()?;
                let m: u32 = cap.get(2)?.as_str().parse().ok()?;
                let d: u32 = cap.get(3)?.as_str().parse().ok()?;
                let base_date = chrono::NaiveDate::from_ymd_opt(y, m, d)?;
                let idx: i64 = cap.get(4).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
                base_date.checked_add_signed(chrono::Duration::days(idx))
            })
            .or_else(|| {
                day_label_b_re
                    .captures(row)
                    .or_else(|| day_label_dot_re.captures(row))
                    .and_then(|cap| cap.get(1)?.as_str().parse::<u32>().ok())
                    .and_then(|d| chrono::NaiveDate::from_ymd_opt(base.year(), base.month(), d))
            })
            .unwrap_or(base);

        let times: Vec<NaiveTime> = time_re
            .captures_iter(row)
            .filter_map(|cap| {
                let h: u32 = cap.get(1)?.as_str().parse().ok()?;
                let m: u32 = cap.get(2)?.as_str().parse().ok()?;
                NaiveTime::from_hms_opt(h, m, 0)
            })
            .collect();

        let heights: Vec<f64> = height_re
            .captures_iter(row)
            .filter_map(|cap| cap.get(1)?.as_str().replace(',', ".").parse().ok())
            .filter(|h| *h > 0.15 && *h < 15.0)
            .collect();

        if times.len() >= 2 && times.len() == heights.len() {
            let mut events = build_tide_events(&row_date, &times, &heights, &[]);
            events.sort_by_key(|e| e.datetime);
            result.push(DayTideData {
                date: row_date,
                events,
            });
        }
    }

    // Cross-check: if table dates don't match requested week (e.g. maree.info returns current
    // week for historical requests), reassign dates from reference_date + row index.
    let week_end = reference_date + chrono::Duration::days(6);
    if let (Some(first), Some(last)) = (result.first(), result.last()) {
        if first.date < reference_date || last.date > week_end {
            for (i, day) in result.iter_mut().enumerate() {
                if let Some(d) = reference_date.checked_add_signed(chrono::Duration::days(i as i64)) {
                    for ev in &mut day.events {
                        ev.datetime = NaiveDateTime::new(d, ev.datetime.time());
                    }
                    day.date = d;
                }
            }
        }
    }

    fix_is_high_from_global_sequence(&mut result);
    Ok(result)
}

fn extract_first_date_from_html(html: &str) -> Option<chrono::NaiveDate> {
    // 1. Chercher d=YYYYMMDD dans les liens
    if let Some(cap) = Regex::new(r"d=(\d{4})(\d{2})(\d{2})").unwrap().captures(html) {
        let y: i32 = cap.get(1)?.as_str().parse().ok()?;
        let m: u32 = cap.get(2)?.as_str().parse().ok()?;
        let d: u32 = cap.get(3)?.as_str().parse().ok()?;
        return chrono::NaiveDate::from_ymd_opt(y, m, d);
    }
    // 2. Chercher "17 Mars 2026" ou "Mardi 17 Mars 2026" dans le header
    let months = [
        ("janvier", 1), ("février", 2), ("mars", 3), ("avril", 4),
        ("mai", 5), ("juin", 6), ("juillet", 7), ("août", 8), ("septembre", 9),
        ("octobre", 10), ("novembre", 11), ("décembre", 12),
    ];
    let html_lower = html.to_lowercase();
    for (name, month) in months {
        if let Some(cap) = Regex::new(&format!(r"(\d{{1,2}})\s+{}\s+(\d{{4}})", name))
            .unwrap()
            .captures(&html_lower)
        {
            let d: u32 = cap.get(1)?.as_str().parse().ok()?;
            let y: i32 = cap.get(2)?.as_str().parse().ok()?;
            if let Some(date) = chrono::NaiveDate::from_ymd_opt(y, month, d) {
                return Some(date);
            }
        }
    }
    None
}

/// Interpole les hauteurs entre BM et PM (règle des douzièmes)
/// 6 segments de durée égale. Hauteurs cumulatives aux frontières:
///   BM → BM+1/12 → BM+3/12 → BM+6/12 → BM+9/12 → BM+11/12 → PM
/// Inclut aussi les segments entre jours (ex: 21 mars 18h09 → 22 mars 00h30)
pub fn interpolate_hourly(day_data: &[DayTideData]) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    let cumul_frac: [f64; 7] = [0.0, 1.0 / 12.0, 3.0 / 12.0, 6.0 / 12.0, 9.0 / 12.0, 11.0 / 12.0, 12.0 / 12.0];

    let mut all_events: Vec<&TideEvent> = Vec::new();
    for day in day_data {
        for ev in &day.events {
            all_events.push(ev);
        }
    }
    all_events.sort_by(|a, b| {
        event_timestamp_hours(a)
            .partial_cmp(&event_timestamp_hours(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for w in all_events.windows(2) {
        let t0 = event_timestamp_hours(w[0]);
        let t1 = event_timestamp_hours(w[1]);
        let h0 = w[0].height_m;
        let h1 = w[1].height_m;

        let duration_h = t1 - t0;
        let marnage = h1 - h0;
        if duration_h <= 0.0 {
            continue;
        }

        let seg_duration = duration_h / 6.0;

        for i in 0..6 {
            let t_seg_start = t0 + i as f64 * seg_duration;
            let t_seg_end = t0 + (i + 1) as f64 * seg_duration;
            let h_seg_start = h0 + marnage * cumul_frac[i];
            let h_seg_end = h0 + marnage * cumul_frac[i + 1];

            let n_pts = (seg_duration * 4.0).ceil().max(1.0) as i32;
            for j in 0..=n_pts {
                let frac = if n_pts > 0 { j as f64 / n_pts as f64 } else { 0.0 };
                let t = t_seg_start + (t_seg_end - t_seg_start) * frac;
                let h = h_seg_start + (h_seg_end - h_seg_start) * frac;
                points.push((t, h));
            }
        }
    }

    points
}

/// Calcule le niveau moyen (Z0) à partir des données scrapées.
/// MSL ≈ moyenne des hauteurs (ou (min+max)/2 pour une approximation).
pub fn mean_sea_level(day_data: &[DayTideData]) -> f64 {
    let heights: Vec<f64> = day_data
        .iter()
        .flat_map(|d| d.events.iter().map(|e| e.height_m))
        .collect();
    if heights.is_empty() {
        return 0.0;
    }
    let sum: f64 = heights.iter().sum();
    sum / heights.len() as f64
}

/// Retourne tous les événements triés par heure (timestamp croissant).
pub fn events_sorted_by_time(day_data: &[DayTideData]) -> Vec<&TideEvent> {
    let mut all: Vec<&TideEvent> = day_data.iter().flat_map(|d| d.events.iter()).collect();
    all.sort_by(|a, b| {
        event_timestamp_hours(a)
            .partial_cmp(&event_timestamp_hours(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    all
}

/// Vérifie les intervalles entre marées (typiquement ~6h). Signale les gaps > 7.5h.
/// Retourne (nb_gaps, détails).
pub fn verify_tide_intervals(day_data: &[DayTideData]) -> (usize, Vec<String>) {
    let events = events_sorted_by_time(day_data);
    let mut gaps = Vec::new();
    for w in events.windows(2) {
        let t0 = event_timestamp_hours(w[0]);
        let t1 = event_timestamp_hours(w[1]);
        let duration_h = t1 - t0;
        if duration_h > 7.5 {
            gaps.push(format!(
                "  Gap {:.1}h: {} → {} ({:.2}m → {:.2}m)",
                duration_h,
                w[0].datetime,
                w[1].datetime,
                w[0].height_m,
                w[1].height_m
            ));
        }
    }
    (gaps.len(), gaps)
}

/// Vérifie que les événements alternent PM/BM quand le temps augmente.
/// PM = au-dessus du MSL, BM = en-dessous. Utilise is_high (corrigé par séquence globale).
pub fn validate_alternation_above_below_msl(
    day_data: &[DayTideData],
    msl: f64,
) -> (bool, String) {
    let events = events_sorted_by_time(day_data);
    if events.len() < 2 {
        return (true, String::new());
    }
    for w in events.windows(2) {
        let above0 = w[0].is_high; // PM = above MSL
        let above1 = w[1].is_high;
        if above0 == above1 {
            return (
                false,
                format!(
                    "Pas d'alternance: {} ({:.2}m {}) et {} ({:.2}m {}) sont {} du MSL ({:.2}m)",
                    w[0].datetime,
                    w[0].height_m,
                    if w[0].is_high { "PM" } else { "BM" },
                    w[1].datetime,
                    w[1].height_m,
                    if w[1].is_high { "PM" } else { "BM" },
                    if above0 { "au-dessus" } else { "en-dessous" },
                    msl
                ),
            );
        }
    }
    (true, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[allow(dead_code)]
    const SAMPLE_HTML: &str = r#"
<div>18 mars 2026</div>
<table><tbody>
<tr id="header"><td>Date</td><td>Heure</td><td>Hauteur</td></tr>
<tr><td><a href="?d=20260318">Mer.18</a></td><td>04h1010h2416h3022h39</td><td>5,05m0,95m4,96m0,90m</td></tr>
<tr><td><a href="?d=20260319">Jeu.19</a></td><td>04h4410h5817h0223h14</td><td>5,28m0,74m5,14m0,72m</td></tr>
<tr><td><a href="?d=20260320">Ven.20</a></td><td>05h1911h3417h3523h51</td><td>5,41m0,64m5,23m0,64m</td></tr>
<tr><td><a href="?d=20260321">Sam.21</a></td><td>05h5512h1018h09</td><td>5,40m0,67m5,20m</td></tr>
<tr><td><a href="?d=20260322">Dim.22</a></td><td>00h3006h3212h4918h45</td><td>0,70m5,25m0,82m5,06m</td></tr>
</tbody></table>
"#;

    fn sample_html_with_maree_jours() -> String {
        format!(
            r#"<div>18 mars 2026</div>
<table><tbody id="MareeJours">
<tr><td>Header</td></tr>
<tr><td><a href="?d=20260318">Mer.18</a></td><td>04h1010h2416h3022h39</td><td>5,05m0,95m4,96m0,90m</td></tr>
<tr><td><a href="?d=20260319">Jeu.19</a></td><td>04h4410h5817h0223h14</td><td>5,28m0,74m5,14m0,72m</td></tr>
<tr><td><a href="?d=20260320">Ven.20</a></td><td>05h1911h3417h3523h51</td><td>5,41m0,64m5,23m0,64m</td></tr>
<tr><td><a href="?d=20260321">Sam.21</a></td><td>05h5512h1018h09</td><td>5,40m0,67m5,20m</td></tr>
<tr><td><a href="?d=20260322">Dim.22</a></td><td>00h3006h3212h4918h45</td><td>0,70m5,25m0,82m5,06m</td></tr>
</tbody></table>"#
        )
    }

    /// HTML sans d= dans les liens (comme maree.info réel) - teste le fallback current_date
    fn sample_html_without_d_in_links() -> String {
        r#"<div>18 mars 2026</div>
<table><tbody id="MareeJours">
<tr><td>Header</td></tr>
<tr><td><a href="https://maree.info/93">Mer.18</a></td><td>04h1010h2416h3022h39</td><td>5,05m0,95m4,96m0,90m</td></tr>
<tr><td><a href="https://maree.info/93">Jeu.19</a></td><td>04h4410h5817h0223h14</td><td>5,28m0,74m5,14m0,72m</td></tr>
<tr><td><a href="https://maree.info/93">Sam.21</a></td><td>05h5512h1018h09</td><td>5,40m0,67m5,20m</td></tr>
<tr><td><a href="https://maree.info/93">Dim.22</a></td><td>00h3006h3212h4918h45</td><td>0,70m5,25m0,82m5,06m</td></tr>
</tbody></table>"#.to_string()
    }

    #[test]
    fn test_parse_tide_table() {
        let html = sample_html_with_maree_jours();
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
        let days = parse_tide_table(&html, ref_date, 7).expect("parse should succeed");
        assert!(!days.is_empty(), "should parse at least one day");
        assert!(days.len() >= 5, "should parse 5 days, got {}", days.len());
        let total_events: usize = days.iter().map(|d| d.events.len()).sum();
        assert!(total_events >= 18, "should have many events (4+4+4+3+4=19), got {}", total_events);
    }

    #[test]
    fn test_mean_sea_level() {
        let html = sample_html_with_maree_jours();
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
        let days = parse_tide_table(&html, ref_date, 7).unwrap();
        let msl = mean_sea_level(&days);
        assert!(msl > 1.0 && msl < 5.0, "MSL should be between 1 and 5m for Concarneau, got {}", msl);
    }

    #[test]
    fn test_alternation_above_below_msl() {
        let html = sample_html_with_maree_jours();
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
        let days = parse_tide_table(&html, ref_date, 7).unwrap();
        let msl = mean_sea_level(&days);
        let (ok, msg) = validate_alternation_above_below_msl(&days, msl);
        assert!(ok, "Events should alternate above/below MSL when time increases: {}", msg);
    }

    #[test]
    fn test_events_sorted_by_time() {
        let html = sample_html_with_maree_jours();
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
        let days = parse_tide_table(&html, ref_date, 7).unwrap();
        let events = events_sorted_by_time(&days);
        for w in events.windows(2) {
            let t0 = event_timestamp_hours(w[0]);
            let t1 = event_timestamp_hours(w[1]);
            assert!(t1 >= t0, "Events should be sorted by time");
        }
    }

    #[test]
    fn test_tide_intervals_around_6h() {
        let html = sample_html_with_maree_jours();
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
        let days = parse_tide_table(&html, ref_date, 7).unwrap();
        let (nb_gaps, gaps) = verify_tide_intervals(&days);
        assert_eq!(nb_gaps, 0, "Intervalles entre marées devraient être ~6h, pas de gap > 7.5h. Gaps: {:?}", gaps);
    }

    #[test]
    fn test_parse_without_d_in_links_alternation() {
        let html = sample_html_without_d_in_links();
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
        let days = parse_tide_table(&html, ref_date, 7).unwrap();
        let msl = mean_sea_level(&days);
        let (ok, msg) = validate_alternation_above_below_msl(&days, msl);
        assert!(ok, "Alternation with current_date fallback: {}", msg);
    }

    /// Exemple réel du gap: 14 mars PM 19h44 → 15 mars BM 04h05.
    /// maree.info omet la BM de nuit entre les deux.
    #[test]
    fn test_gap_missing_overnight_bm() {
        let html = r#"<div>14 mars 2026</div>
<table id="MareeJours">
<tr><td>Header</td></tr>
<tr><td><a href="?d=20260313">Ven.13</a></td><td>03h5010h0516h1022h20</td><td>5,10m0,90m4,95m0,85m</td></tr>
<tr><td><a href="?d=20260314">Sam.14</a></td><td>04h0510h2016h3019h44</td><td>5,15m0,75m5,10m0,70m</td></tr>
<tr><td><a href="?d=20260315">Dim.15</a></td><td>04h0510h3017h0023h15</td><td>0,65m5,20m0,80m5,00m</td></tr>
</table>"#;
        let ref_date = NaiveDate::from_ymd_opt(2026, 3, 13).unwrap();
        let days = parse_tide_table(html, ref_date, 7).unwrap();
        let (nb_gaps, gaps) = verify_tide_intervals(&days);
        assert!(nb_gaps > 0, "Devrait détecter un gap > 7.5h (14 mars 19h44 → 15 mars 04h05)");
        eprintln!("Gap détecté:");
        for g in &gaps {
            eprintln!("{}", g);
        }
    }
}
