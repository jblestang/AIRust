//! Analyse harmonique des marées - identification des constituants
//! Formule: h(t) = Z0 + Σ H_i * cos(ω_i * t - K_i)
//! On estime H_i (amplitude) et K_i (phase) par moindres carrés

use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

/// Vitesses en °/h (NOAA/IHO). Période = 360 / speed
mod speeds {
    // Semi-diurnes
    pub const M2: f64 = 28.984_104;
    pub const S2: f64 = 30.0;
    pub const N2: f64 = 28.439_730;
    pub const K2: f64 = 30.082_137;
    pub const NU2: f64 = 28.512_583;
    pub const MU2: f64 = 27.968_208;
    pub const TWO_N2: f64 = 27.895_355;
    pub const L2: f64 = 29.528_479;
    pub const T2: f64 = 29.958_933;
    pub const LAM2: f64 = 29.455_625;
    pub const R2: f64 = 30.041_067;
    pub const TWO_SM2: f64 = 31.015_896;
    // Diurnes
    pub const K1: f64 = 15.041_069;
    pub const O1: f64 = 13.943_036;
    pub const P1: f64 = 14.958_931;
    pub const J1: f64 = 15.585_443;
    pub const OO1: f64 = 16.139_101;
    pub const Q1: f64 = 13.398_661;
    pub const TWO_Q1: f64 = 12.854_286;
    pub const RHO: f64 = 13.471_515;
    pub const M1: f64 = 14.496_694;
    pub const S1: f64 = 15.0;
    // Shallow water
    pub const M3: f64 = 43.476_156;
    pub const M4: f64 = 57.968_208;
    pub const S4: f64 = 60.0;
    pub const MN4: f64 = 57.423_832;
    pub const MS4: f64 = 58.984_104;
    pub const M6: f64 = 86.952_312;
    pub const S6: f64 = 90.0;
    pub const M8: f64 = 115.936_416;
    pub const MK3: f64 = 44.025_173;
    pub const TWO_MK3: f64 = 42.927_140;
    // Long period
    pub const MM: f64 = 0.544_375;
    pub const MF: f64 = 1.098_033;
    pub const MSF: f64 = 1.015_896;
    pub const SSA: f64 = 0.082_137;
    pub const SA: f64 = 0.041_069;
    // Shallow water supplémentaires
    pub const MK4: f64 = 59.066_241;
    pub const TWO_MN6: f64 = 86.407_938;
    pub const TWO_MS6: f64 = 88.952_312;
    pub const TWO_SM6: f64 = 91.454_833;
    pub const THREE_MK7: f64 = 100.126_190;
    pub const THREE_MK8: f64 = 115.923_416;
    pub const FOUR_MK9: f64 = 131.720_583;
    pub const M10: f64 = 144.957_017;
    pub const SO1: f64 = 16.056_964;
    pub const TWO_KO1: f64 = 15.123_139;
    pub const PSI1: f64 = 15.082_135;
    pub const THETA1: f64 = 15.512_590;
    pub const SIGMA1: f64 = 12.927_140;
    // Constituants additionnels (vitesses uniques) pour modèle 100
    pub const OQ2: f64 = 27.341_696;
    pub const EPS2: f64 = 28.478_665;
    pub const CHI1: f64 = 14.569_547;
    pub const PI1: f64 = 14.917_865;
    pub const BET1: f64 = 14.414_689;
    pub const M11: f64 = 159.193_017;
    pub const M12: f64 = 173.429_033;
    pub const TAU1: f64 = 14.025_173;
    pub const M14: f64 = 202.901_417;
    pub const M16: f64 = 231.773_833;
    pub const M18: f64 = 260.774_250;
    pub const M20: f64 = 289.719_067;
    pub const M22: f64 = 318.663_883;
    pub const M24: f64 = 347.608_700;
    pub const S3: f64 = 45.0;
    pub const S5: f64 = 75.0;
    pub const S7: f64 = 105.0;
    pub const S8: f64 = 120.0;
    pub const S9: f64 = 135.0;
    pub const S10: f64 = 150.0;
    pub const N4: f64 = 56.879_460;
    pub const N6: f64 = 85.319_190;
    pub const N8: f64 = 113.758_920;
    pub const K4: f64 = 60.164_274;
    pub const K6: f64 = 90.246_411;
    pub const K8: f64 = 120.328_548;
    pub const K10: f64 = 150.410_685;
    pub const MSN2: f64 = 27.423_834;
    pub const MSN8: f64 = 115.210_668;
    pub const MSN10: f64 = 144.013_398;
    // Long period additionnels
    pub const THREE_SA: f64 = 0.123_206;
    pub const TWO_MM: f64 = 1.088_750;
    pub const THREE_MM: f64 = 1.633_125;
    pub const TWO_MF: f64 = 2.196_066;
    pub const TWO_MSF: f64 = 2.031_792;
    pub const THREE_MF: f64 = 3.294_099;
    pub const TWO_SSA: f64 = 0.164_274;
    pub const THREE_SSA: f64 = 0.246_411;
    pub const TWO_MK4: f64 = 118.132_482;
    pub const THREE_MK4: f64 = 177.198_723;
    pub const SK6: f64 = 89.066_241;
    pub const SK8: f64 = 119.066_241;
    pub const M26: f64 = 376.553_517;
    pub const M28: f64 = 405.498_333;
    pub const M30: f64 = 434.443_150;
    pub const S12: f64 = 180.0;
    pub const S14: f64 = 210.0;
    pub const S16: f64 = 240.0;
    pub const S18: f64 = 270.0;
    pub const S20: f64 = 300.0;
}

/// Un constituant harmonique avec amplitude (m) et phase (degrés)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarmonicConstituent {
    pub name: String,
    pub amplitude_m: f64,
    pub phase_deg: f64,
    pub speed_deg_per_hour: f64,
}

/// Résultat de l'analyse harmonique
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarmonicAnalysis {
    pub mean_level: f64,
    pub constituents: Vec<HarmonicConstituent>,
    pub rmse: f64,
    pub n_points: usize,
}

/// Constituants principaux (5) - pour données courtes
pub fn constituents_basic() -> Vec<(&'static str, f64)> {
    vec![
        ("M2", speeds::M2),
        ("S2", speeds::S2),
        ("N2", speeds::N2),
        ("K1", speeds::K1),
        ("O1", speeds::O1),
    ]
}

/// Constituants étendus (25) - pour 30+ jours
pub fn constituents_extended() -> Vec<(&'static str, f64)> {
    vec![
        ("M2", speeds::M2),
        ("S2", speeds::S2),
        ("N2", speeds::N2),
        ("K2", speeds::K2),
        ("NU2", speeds::NU2),
        ("MU2", speeds::MU2),
        ("2N2", speeds::TWO_N2),
        ("L2", speeds::L2),
        ("T2", speeds::T2),
        ("LAM2", speeds::LAM2),
        ("R2", speeds::R2),
        ("2SM2", speeds::TWO_SM2),
        ("K1", speeds::K1),
        ("O1", speeds::O1),
        ("P1", speeds::P1),
        ("J1", speeds::J1),
        ("OO1", speeds::OO1),
        ("Q1", speeds::Q1),
        ("2Q1", speeds::TWO_Q1),
        ("RHO", speeds::RHO),
        ("M4", speeds::M4),
        ("S4", speeds::S4),
        ("MN4", speeds::MN4),
        ("MS4", speeds::MS4),
        ("M6", speeds::M6),
        ("S6", speeds::S6),
    ]
}

/// Constituants complets (35) - pour 90+ jours, inclut long period
pub fn constituents_full() -> Vec<(&'static str, f64)> {
    let mut ext = constituents_extended();
    ext.extend_from_slice(&[
        ("M3", speeds::M3),
        ("M8", speeds::M8),
        ("MK3", speeds::MK3),
        ("2MK3", speeds::TWO_MK3),
        ("M1", speeds::M1),
        ("S1", speeds::S1),
        ("MM", speeds::MM),
        ("MF", speeds::MF),
        ("MSF", speeds::MSF),
        ("SSA", speeds::SSA),
        ("SA", speeds::SA),
    ]);
    ext
}

/// Constituants maximaux (49) - pour 180+ jours
pub fn constituents_maximal() -> Vec<(&'static str, f64)> {
    let mut ext = constituents_full();
    ext.extend_from_slice(&[
        ("MK4", speeds::MK4),
        ("2MN6", speeds::TWO_MN6),
        ("2MS6", speeds::TWO_MS6),
        ("2SM6", speeds::TWO_SM6),
        ("3MK7", speeds::THREE_MK7),
        ("3MK8", speeds::THREE_MK8),
        ("4MK9", speeds::FOUR_MK9),
        ("M10", speeds::M10),
        ("SO1", speeds::SO1),
        ("2KO1", speeds::TWO_KO1),
        ("PSI1", speeds::PSI1),
        ("THETA1", speeds::THETA1),
        ("SIGMA1", speeds::SIGMA1),
    ]);
    ext
}

/// Constituants 100 - pour 180+ jours, modèle étendu
pub fn constituents_100() -> Vec<(&'static str, f64)> {
    let mut ext = constituents_maximal();
    ext.extend_from_slice(&[
        ("OQ2", speeds::OQ2),
        ("EPS2", speeds::EPS2),
        ("CHI1", speeds::CHI1),
        ("PI1", speeds::PI1),
        ("BET1", speeds::BET1),
        ("TAU1", speeds::TAU1),
        ("M11", speeds::M11),
        ("M12", speeds::M12),
        ("M14", speeds::M14),
        ("M16", speeds::M16),
        ("M18", speeds::M18),
        ("M20", speeds::M20),
        ("M22", speeds::M22),
        ("M24", speeds::M24),
        ("M26", speeds::M26),
        ("M28", speeds::M28),
        ("M30", speeds::M30),
        ("S3", speeds::S3),
        ("S5", speeds::S5),
        ("S7", speeds::S7),
        ("S8", speeds::S8),
        ("S9", speeds::S9),
        ("S10", speeds::S10),
        ("S12", speeds::S12),
        ("S14", speeds::S14),
        ("S16", speeds::S16),
        ("S18", speeds::S18),
        ("S20", speeds::S20),
        ("N4", speeds::N4),
        ("N6", speeds::N6),
        ("N8", speeds::N8),
        ("K4", speeds::K4),
        ("K6", speeds::K6),
        ("K8", speeds::K8),
        ("K10", speeds::K10),
        ("MSN2", speeds::MSN2),
        ("MSN8", speeds::MSN8),
        ("MSN10", speeds::MSN10),
        ("3SA", speeds::THREE_SA),
        ("2MM", speeds::TWO_MM),
        ("3MM", speeds::THREE_MM),
        ("2MF", speeds::TWO_MF),
        ("2MSF", speeds::TWO_MSF),
        ("3MF", speeds::THREE_MF),
        ("2SSA", speeds::TWO_SSA),
        ("3SSA", speeds::THREE_SSA),
        ("2MK4", speeds::TWO_MK4),
        ("3MK4", speeds::THREE_MK4),
        ("SK6", speeds::SK6),
        ("SK8", speeds::SK8),
    ]);
    ext
}

/// Analyse harmonique par moindres carrés
/// points: (t_heures, hauteur_m) où t est en heures depuis une epoch
/// train_days: nombre de jours (< 30: 5, 30-89: 25, 90-179: 35, 180+: 100 const)
pub fn analyze(points: &[(f64, f64)], train_days: usize) -> Result<HarmonicAnalysis, String> {
    if points.len() < 10 {
        return Err("Pas assez de points pour l'analyse (min 10)".to_string());
    }

    let constituents = if train_days >= 180 {
        constituents_100()
    } else if train_days >= 90 {
        constituents_full()
    } else if train_days >= 30 {
        constituents_extended()
    } else {
        constituents_basic()
    };

    let n = points.len();
    let n_const = constituents.len();
    // Inconnues: Z0, et pour chaque constituant: A*cos(K) et A*sin(K) => 2*2 = 4
    // h = Z0 + Σ [x_i*cos(ωt) + y_i*sin(ωt)] avec A_i = sqrt(x_i²+y_i²), K_i = atan2(y_i,x_i)
    let n_params = 1 + 2 * n_const;

    let mut a = DMatrix::zeros(n, n_params);
    let mut h = DVector::zeros(n);

    let t0 = points[0].0; // Référence

    for (i, &(t, height)) in points.iter().enumerate() {
        let tau = t - t0; // Temps relatif en heures
        h[i] = height;

        a[(i, 0)] = 1.0; // Z0
        for (j, &(_, speed)) in constituents.iter().enumerate() {
            let angle_deg = speed * tau;
            let angle_rad = angle_deg.to_radians();
            a[(i, 1 + 2 * j)] = angle_rad.cos();
            a[(i, 1 + 2 * j + 1)] = angle_rad.sin();
        }
    }

    // Moindres carrés: (A^T A) x = A^T h
    let at = a.transpose();
    let ata = &at * &a;
    let ath = &at * &h;

    let x = ata
        .try_inverse()
        .ok_or("Matrice singulière - données insuffisantes")?
        * ath;

    // Extraire Z0 et les constituants
    let mean_level = x[0];

    let mut result_constituents = Vec::new();
    for (j, &(name, speed)) in constituents.iter().enumerate() {
        let x_c = x[1 + 2 * j];
        let y_c = x[1 + 2 * j + 1];
        let amplitude = (x_c * x_c + y_c * y_c).sqrt();
        let phase_deg = y_c.atan2(x_c).to_degrees();
        result_constituents.push(HarmonicConstituent {
            name: name.to_string(),
            amplitude_m: amplitude,
            phase_deg: phase_deg.rem_euclid(360.0),
            speed_deg_per_hour: speed,
        });
    }

    // RMSE
    let mut sum_sq = 0.0;
    for (_i, &(t, height)) in points.iter().enumerate() {
        let pred = predict_height(&mean_level, &result_constituents, t - t0);
        sum_sq += (height - pred).powi(2);
    }
    let rmse = (sum_sq / n as f64).sqrt();

    Ok(HarmonicAnalysis {
        mean_level,
        constituents: result_constituents,
        rmse,
        n_points: n,
    })
}

/// Prédit la hauteur à l'instant t (heures depuis t0)
pub fn predict_height(
    mean_level: &f64,
    constituents: &[HarmonicConstituent],
    t_hours: f64,
) -> f64 {
    let mut h = *mean_level;
    for c in constituents {
        let angle_rad = (c.speed_deg_per_hour * t_hours).to_radians() - c.phase_deg.to_radians();
        h += c.amplitude_m * angle_rad.cos();
    }
    h
}

/// Compare l'amplitude (max-min) des données scrapées avec la prédiction harmonique.
/// Retourne (amplitude_scraped, amplitude_predicted, mean_daily_range_scraped, mean_daily_range_predicted).
pub fn crosscheck_amplitude(
    day_data: &[crate::scraper::DayTideData],
    mean_level: &f64,
    constituents: &[HarmonicConstituent],
    t0_h: f64,
) -> (f64, f64, f64, f64) {
    let mut scraped_heights = Vec::new();
    let mut scraped_daily_ranges = Vec::new();
    for day in day_data {
        let heights: Vec<f64> = day.events.iter().map(|e| e.height_m).collect();
        if !heights.is_empty() {
            let day_min = heights.iter().cloned().fold(f64::INFINITY, f64::min);
            let day_max = heights.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            scraped_daily_ranges.push(day_max - day_min);
            scraped_heights.extend(heights);
        }
    }
    let amp_scraped = if scraped_heights.is_empty() {
        0.0
    } else {
        scraped_heights.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - scraped_heights.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    let mean_range_scraped = if scraped_daily_ranges.is_empty() {
        0.0
    } else {
        scraped_daily_ranges.iter().sum::<f64>() / scraped_daily_ranges.len() as f64
    };

    let (t_start, t_end) = if day_data.is_empty() {
        (0.0, 0.0)
    } else {
        let first = day_data.first().unwrap().events.first().map(|e| {
            crate::scraper::event_timestamp_hours(e) - t0_h
        }).unwrap_or(0.0);
        let last = day_data.last().unwrap().events.last().map(|e| {
            crate::scraper::event_timestamp_hours(e) - t0_h
        }).unwrap_or(0.0);
        (first, last)
    };
    let pred_curve = predict_curve(mean_level, constituents, t_start, t_end, 0.25);
    let pred_heights: Vec<f64> = pred_curve.iter().map(|(_, h)| *h).collect();
    let amp_predicted = if pred_heights.is_empty() {
        0.0
    } else {
        pred_heights.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - pred_heights.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    let mut pred_daily_ranges = Vec::new();
    let hours_per_day = 24.0;
    let mut t = t_start;
    while t < t_end {
        let day_curve = predict_curve(mean_level, constituents, t, t + hours_per_day, 0.25);
        let day_heights: Vec<f64> = day_curve.iter().map(|(_, h)| *h).collect();
        if !day_heights.is_empty() {
            let day_min = day_heights.iter().cloned().fold(f64::INFINITY, f64::min);
            let day_max = day_heights.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            pred_daily_ranges.push(day_max - day_min);
        }
        t += hours_per_day;
    }
    let mean_range_predicted = if pred_daily_ranges.is_empty() {
        0.0
    } else {
        pred_daily_ranges.iter().sum::<f64>() / pred_daily_ranges.len() as f64
    };

    (amp_scraped, amp_predicted, mean_range_scraped, mean_range_predicted)
}

/// Génère une courbe de prédiction sur une plage de temps
pub fn predict_curve(
    mean_level: &f64,
    constituents: &[HarmonicConstituent],
    t_start_h: f64,
    t_end_h: f64,
    step_h: f64,
) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    let mut t = t_start_h;
    while t <= t_end_h {
        let h = predict_height(mean_level, constituents, t);
        points.push((t, h));
        t += step_h;
    }
    points
}
