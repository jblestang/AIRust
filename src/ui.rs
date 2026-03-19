//! UI: affichage données vs prédiction, une semaine à la fois avec scroll

use crate::cache;
use crate::harmonics;
use crate::scraper;
use chrono::{TimeZone, Timelike, Utc};
use egui_plot::{uniform_grid_spacer, CoordinatesFormatter, Corner, Line, Plot, PlotPoints, Points};

const DAYS_PER_WEEK: usize = 7;

pub struct TideApp {
    port_name: String,
    day_data: Vec<scraper::DayTideData>,
    analysis: harmonics::HarmonicAnalysis,
    t0_h: f64,
    week_index: usize,
}

impl TideApp {
    pub fn new(port_id: &str, port_name: &str) -> Result<Self, String> {
        let mut day_data = cache::load_cache(port_id)
            .ok_or("Cache vide. Lancez d'abord: cargo run [port]")?
            .days
            .clone();

        scraper::fix_is_high_from_global_sequence(&mut day_data);

        if day_data.len() < 30 {
            return Err(format!("Pas assez de données: {} jours (min 30)", day_data.len()));
        }

        let train_days = day_data.len().saturating_sub(10);
        let train_data: Vec<_> = day_data.iter().take(train_days).cloned().collect();
        let points = scraper::interpolate_hourly(&train_data);
        let analysis = harmonics::analyze(&points, train_days)?;
        let t0_h = points.first().map(|p| p.0).unwrap_or(0.0);
        let max_week = day_data.len().saturating_sub(1) / DAYS_PER_WEEK;

        Ok(Self {
            port_name: port_name.to_string(),
            day_data,
            analysis,
            t0_h,
            week_index: max_week, // default to most recent week
        })
    }

    fn max_week_index(&self) -> usize {
        self.day_data.len().saturating_sub(1) / DAYS_PER_WEEK
    }

    fn current_week_days(&self) -> &[scraper::DayTideData] {
        let start = self.week_index * DAYS_PER_WEEK;
        let end = (start + DAYS_PER_WEEK).min(self.day_data.len());
        &self.day_data[start..end]
    }

    /// Days for plot: previous day (if first day has early-morning events) + current week
    /// + next day (if last day has late events). Ensures interpolation covers 00:00–first event
    /// and last event–midnight (e.g. no gap on 24 Mar 00:00–01h58 when 24 Mar is first of week).
    fn days_for_plot(&self) -> Vec<scraper::DayTideData> {
        let days = self.current_week_days();
        let mut out: Vec<scraper::DayTideData> = Vec::new();

        // Include previous day if first day's first event is after midnight (covers 00:00–first event)
        if let Some(first_ev) = days.first().and_then(|d| d.events.first()) {
            let first_hour = first_ev.datetime.time().hour();
            if first_hour >= 1 {
                let prev_start = self.week_index * DAYS_PER_WEEK;
                if prev_start > 0 {
                    out.push(self.day_data[prev_start - 1].clone());
                }
            }
        }

        out.extend(days.to_vec());

        // Include next day if last day's last event is after 16h (covers overnight BM)
        let next_start = (self.week_index + 1) * DAYS_PER_WEEK;
        if next_start < self.day_data.len() {
            if let Some(last_ev) = days.last().and_then(|d| d.events.last()) {
                if last_ev.datetime.time().hour() >= 16 {
                    out.push(self.day_data[next_start].clone());
                }
            }
        }
        out
    }

    fn build_plot_data(&self) -> (Vec<[f64; 2]>, Vec<[f64; 2]>, Vec<[f64; 2]>) {
        let days = self.days_for_plot();

        let mut data_points = Vec::new();
        for day in &days {
            for ev in &day.events {
                let t = scraper::event_timestamp_hours(ev);
                data_points.push([t, ev.height_m]);
            }
        }
        let interp_points: Vec<[f64; 2]> = scraper::interpolate_hourly(&days)
            .into_iter()
            .map(|(t, h)| [t, h])
            .collect();

        let mut pred_points = Vec::new();
        let t_start = days
            .first()
            .and_then(|d| d.events.first())
            .map(|e| scraper::event_timestamp_hours(e) - 1.0)
            .unwrap_or(0.0);
        let t_end = days
            .last()
            .and_then(|d| d.events.last())
            .map(|e| scraper::event_timestamp_hours(e) + 1.0)
            .unwrap_or(t_start + 24.0 * 7.0);

        let step_h = 0.25;
        let mut t = t_start;
        while t <= t_end {
            let t_rel = t - self.t0_h;
            let h = harmonics::predict_height(
                &self.analysis.mean_level,
                &self.analysis.constituents,
                t_rel,
            );
            pred_points.push([t, h]);
            t += step_h;
        }

        (data_points, interp_points, pred_points)
    }
}

impl eframe::App for TideApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.heading(format!("Marées {} — Données vs Prédiction", self.port_name));
            ui.horizontal(|ui| {
                ui.label("Semaine:");
                let max = self.max_week_index();
                let week_label = if max > 0 {
                    format!("{}/{}", self.week_index + 1, max + 1)
                } else {
                    "1/1".to_string()
                };
                ui.label(&week_label);
                if ui.button("◀").clicked() && self.week_index > 0 {
                    self.week_index -= 1;
                }
                if ui.button("▶").clicked() && self.week_index < max {
                    self.week_index += 1;
                }
                if ui.add(egui::Slider::new(&mut self.week_index, 0..=max.max(1)).show_value(false)).changed() {
                    // slider handled
                }
            });
            if let (Some(first), Some(last)) = (
                self.current_week_days().first(),
                self.current_week_days().last(),
            ) {
                ui.label(format!("{} — {}", first.date, last.date));
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
            if scroll_delta != 0.0 {
                let max = self.max_week_index();
                if scroll_delta > 0.0 && self.week_index < max {
                    self.week_index += 1;
                } else if scroll_delta < 0.0 && self.week_index > 0 {
                    self.week_index -= 1;
                }
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
            ui.add_space(8.0);

            let (data_pts, interp_pts, pred_pts) = self.build_plot_data();
            if data_pts.is_empty() && pred_pts.is_empty() {
                ui.label("Aucune donnée pour cette semaine.");
                return;
            }

            let data_points = Points::new(PlotPoints::new(data_pts))
                .name("Données (BM/PM)")
                .color(egui::Color32::from_rgb(0, 120, 215))
                .radius(4.0);
            let interp_line = Line::new(PlotPoints::new(interp_pts))
                .name("Interpolé (règle des douzièmes)")
                .color(egui::Color32::from_rgb(0, 150, 100));
            let pred_line = Line::new(PlotPoints::new(pred_pts))
                .name("Prédiction")
                .color(egui::Color32::from_rgb(220, 80, 60));

            let plot = Plot::new("tide_plot")
                .height(400.0)
                .legend(egui_plot::Legend::default())
                .x_axis_label("Date / Heure")
                .y_axis_label("Hauteur (m)")
                .x_grid_spacer(uniform_grid_spacer(|_| [1.0, 6.0, 24.0]))
                .x_axis_formatter(move |mark, _range| {
                    let val = mark.value;
                    let secs = (val * 3600.0) as i64;
                    if let Some(dt) = Utc.timestamp_opt(secs, 0).single() {
                        format!("{} {}", dt.format("%d/%m"), dt.format("%Hh%M"))
                    } else {
                        format!("{:.0}", val)
                    }
                })
                .coordinates_formatter(
                    Corner::RightBottom,
                    CoordinatesFormatter::new(|value, _| {
                        let secs = (value.x * 3600.0) as i64;
                        let x_fmt = if let Some(dt) = Utc.timestamp_opt(secs, 0).single() {
                            format!("{} {}", dt.format("%y%m%d"), dt.format("%H:%M"))
                        } else {
                            format!("{:.1}h", value.x)
                        };
                        format!("{}\n{:.2} m", x_fmt, value.y)
                    }),
                );

            plot.show(ui, |plot_ui| {
                plot_ui.points(data_points);
                plot_ui.line(interp_line);
                plot_ui.line(pred_line);
            });
                });
        });
    }
}

pub fn run_ui(port_id: &str, port_name: &str) -> Result<(), eframe::Error> {
    let app = TideApp::new(port_id, port_name).map_err(|e| {
        eframe::Error::AppCreation(Box::new(std::io::Error::new(
            std::io::ErrorKind::Other,
            e,
        )))
    })?;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Marées — Données vs Prédiction",
        options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
}
