//! Marées: scrape marée.info, cache, harmoniques, prédiction vs 10 jours
//! Ports: Concarneau (93), Brest (82), Saint-Malo (52), Roscoff (72)
//!
//! Usage:
//!   cargo run [port]              # Télécharge si besoin, puis calcule
//!   cargo run [port] --cache-only # Utilise uniquement le cache
//!   cargo run --features ui -- [port] --ui  # Interface graphique

use maree_harmoniques::{cache, harmonics, scraper};

const VALIDATION_DAYS: usize = 10;
const NUM_DAYS: usize = 730; // 2 ans
const MIN_DAYS: usize = 30; // minimum pour analyse harmonique

fn port_from_arg(arg: Option<&str>) -> (&str, &str) {
    match arg {
        Some("brest") | Some("82") => ("82", "Brest"),
        Some("concarneau") | Some("93") | None => ("93", "Concarneau"),
        Some("saint-malo") | Some("saintmalo") | Some("52") => ("52", "Saint-Malo"),
        Some("roscoff") | Some("72") => ("72", "Roscoff"),
        Some(id) => (id, id),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cache_only = args.iter().any(|a| a == "--cache-only" || a == "-c");
    let run_ui = args.iter().any(|a| a == "--ui" || a == "-u");
    let port_arg = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .map(String::as_str);

    #[cfg(feature = "ui")]
    if run_ui {
        let (port_id, port_name) = port_from_arg(port_arg);
        if let Err(e) = maree_harmoniques::ui::run_ui(port_id, port_name) {
            eprintln!("Erreur UI: {}", e);
            std::process::exit(1);
        }
        return;
    }

    #[cfg(not(feature = "ui"))]
    if run_ui {
        eprintln!("UI non disponible. Compilez avec: cargo run --features ui -- [port] --ui");
        std::process::exit(1);
    }

    let (port_id, port_name) = port_from_arg(port_arg);
    println!("=== Harmoniques marée {} ===\n", port_name);

    let today = chrono::Local::now().date_naive();
    let start_date = today - chrono::Duration::days(NUM_DAYS as i64);

    let day_data = match cache::load_cache(port_id) {
        Some(c) if cache_only || c.days.len() >= NUM_DAYS => {
            let n = if cache_only { c.days.len() } else { NUM_DAYS };
            let days: Vec<_> = c.days.iter().rev().take(n).cloned().collect();
            let days: Vec<_> = days.into_iter().rev().collect();
            if cache_only {
                println!("Mode cache uniquement: {} jours disponibles", days.len());
            }
            println!("Cache: {} jours chargés ({})", days.len(), days.first().map(|d| d.date.to_string()).unwrap_or_default());
            days
        }
        _ if cache_only => {
            eprintln!("Cache vide ou inexistant. Lancez sans --cache-only pour télécharger.");
            std::process::exit(1);
        }
        _ => {
            let existing_cache = cache::load_cache(port_id);
            let existing_count = existing_cache.as_ref().map(|c| c.days.len()).unwrap_or(0);
            if existing_count > 0 {
                println!("Cache existant: {} jours (sera fusionné avec les nouvelles données)", existing_count);
            }
            println!("Scraping marée.info ({} ({}), {} jours)...", port_name, port_id, NUM_DAYS);
            let mut log = Vec::new();
            match scraper::fetch_tides(port_id, start_date, NUM_DAYS as u32, Some(&mut log)) {
                Ok(new_days) => {
                    let cache = cache::merge_with_cache(existing_cache, new_days, port_id);
                    if cache.days.len() < existing_count && existing_count > 0 {
                        eprintln!("⚠ Fusion a réduit le cache ({} → {} jours). Conservation du cache existant.", existing_count, cache.days.len());
                        if let Some(c) = cache::load_cache(port_id) {
                            cache::save_cache(&c, port_id).expect("Échec sauvegarde cache");
                            let days: Vec<_> = c.days.iter().rev().take(NUM_DAYS).cloned().collect();
                            days.into_iter().rev().collect()
                        } else {
                            cache::save_cache(&cache, port_id).expect("Échec sauvegarde cache");
                            let days: Vec<_> = cache.days.iter().rev().take(NUM_DAYS).cloned().collect();
                            days.into_iter().rev().collect()
                        }
                    } else {
                        cache::save_cache(&cache, port_id).expect("Échec sauvegarde cache");
                        println!("Cache sauvegardé: {} jours", cache.days.len());
                        let days: Vec<_> = cache.days.iter().rev().take(NUM_DAYS).cloned().collect();
                        days.into_iter().rev().collect()
                    }
                }
                Err(e) => {
                    for line in &log {
                        eprintln!("  {}", line);
                    }
                    eprintln!("Échec du scraping: {}", e);
                    if let Some(c) = existing_cache {
                        eprintln!("Utilisation du cache existant ({} jours).", c.days.len());
                        let days: Vec<_> = c.days.iter().rev().take(NUM_DAYS).cloned().collect();
                        days.into_iter().rev().collect()
                    } else {
                        panic!("Échec du scraping: {}. Pas de cache disponible.", e);
                    }
                }
            }
        }
    };

    if day_data.len() < MIN_DAYS {
        eprintln!("Pas assez de données: {} jours (minimum {})", day_data.len(), MIN_DAYS);
        std::process::exit(1);
    }

    let mut day_data = day_data;
    scraper::fix_is_high_from_global_sequence(&mut day_data);

    let msl = scraper::mean_sea_level(&day_data);
    let current_week: Vec<_> = day_data.iter().rev().take(7).cloned().collect();
    let current_week: Vec<_> = current_week.into_iter().rev().collect();
    let (ok, msg) = scraper::validate_alternation_above_below_msl(&current_week, msl);
    if !ok {
        eprintln!("⚠ Alternance PM/BM (semaine courante): {}", msg);
    }

    let (nb_gaps, gap_details) = scraper::verify_tide_intervals(&current_week);
    if nb_gaps > 0 {
        eprintln!("⚠ {} gap(s) > 7.5h (marées manquantes, intervalle typique ~6h):", nb_gaps);
        for line in &gap_details {
            eprintln!("{}", line);
        }
    }

    let train_days = day_data.len().saturating_sub(VALIDATION_DAYS);
    let validation_days = (day_data.len() - train_days).min(VALIDATION_DAYS);

    let train_data: Vec<_> = day_data.iter().take(train_days).cloned().collect();
    let points = scraper::interpolate_hourly(&train_data);

    let analysis = harmonics::analyze(&points, train_days).expect("Échec analyse harmonique");

    // Moyenne empirique des données (référence)
    let empirical_mean: f64 = {
        let sum: f64 = train_data.iter().flat_map(|d| d.events.iter().map(|e| e.height_m)).sum();
        let n: usize = train_data.iter().map(|d| d.events.len()).sum();
        sum / n.max(1) as f64
    };
    let interp_mean = points.iter().map(|(_, h)| h).sum::<f64>() / points.len().max(1) as f64;

    println!("\n--- Analyse harmonique ---");
    println!("Entraînement: {} jours", train_days);
    println!("Z0 (moindres carrés) = {:.3} m", analysis.mean_level);
    println!("Moyenne empirique (BM/PM) = {:.3} m", empirical_mean);
    println!("Moyenne interpolée = {:.3} m", interp_mean);
    println!("RMSE (entraînement) = {:.3} m", analysis.rmse);
    println!("Constituants ({}):", analysis.constituents.len());
    for c in &analysis.constituents {
        println!("  {:6}  amplitude = {:.4} m   phase = {:.1}°", c.name, c.amplitude_m, c.phase_deg);
    }

    let t0 = points[0].0;
    let mut sum_sq = 0.0;
    let mut n = 0;
    for day in day_data.iter().skip(train_days).take(validation_days) {
        for ev in &day.events {
            let t = scraper::event_timestamp_hours(ev);
            let t_rel = t - t0;
            let pred = harmonics::predict_height(&analysis.mean_level, &analysis.constituents, t_rel);
            sum_sq += (ev.height_m - pred).powi(2);
            n += 1;
        }
    }
    let rmse_val = if n > 0 { (sum_sq / n as f64).sqrt() } else { f64::NAN };

    println!("\n--- Comparaison prédiction vs {} jours suivants ---", validation_days);
    println!("RMSE (validation) = {:.3} m sur {} points", rmse_val, n);
    println!("\nDétail par jour:");
    for day in day_data.iter().skip(train_days).take(validation_days) {
        let mut day_sq = 0.0;
        let mut day_n = 0;
        for ev in &day.events {
            let t = scraper::event_timestamp_hours(ev);
            let pred = harmonics::predict_height(&analysis.mean_level, &analysis.constituents, t - t0);
            day_sq += (ev.height_m - pred).powi(2);
            day_n += 1;
        }
        let day_rmse = if day_n > 0 { (day_sq / day_n as f64).sqrt() } else { 0.0 };
        println!("  {} : RMSE = {:.3} m", day.date, day_rmse);
    }
}
