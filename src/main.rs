#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use eframe::egui;
use egui::{Color32, Key, RichText, Sense};
use engine::{Engine, Outcome, format_number};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HyperCrunch")
            .with_inner_size([460.0, 560.0])
            .with_min_inner_size([280.0, 200.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("assets/icon.png is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native("HyperCrunch", options, Box::new(|_cc| Ok(Box::new(App::default()))))
}

struct Entry {
    input: String,
    output: Result<String, String>,
}

#[derive(Default)]
struct App {
    engine: Engine,
    history: Vec<Entry>,
    input: String,
    /// Position in the history while stepping through it with the arrow keys.
    recall: Option<usize>,
    /// What was typed before stepping into the history.
    draft: String,
    show_vars: bool,
    /// Move the text cursor to the end of the input on the next frame.
    cursor_to_end: bool,
}

const FONT: f32 = 17.0;

impl App {
    fn submit(&mut self) {
        let input = self.input.trim().to_string();
        if input.is_empty() {
            return;
        }
        let output = self.engine.eval(&input).map(|o| match o {
            Outcome::Value(v) => format_number(v),
            Outcome::Assigned(name, v) => format!("{name} = {}", format_number(v)),
            Outcome::Defined(name) => format!("{name} defined"),
        });
        // A failed line stays in the editor so it can be fixed.
        if output.is_ok() {
            self.input.clear();
        }
        self.history.push(Entry { input, output });
        self.recall = None;
    }

    fn set_input(&mut self, text: String) {
        self.input = text;
        self.cursor_to_end = true;
    }

    fn insert(&mut self, text: &str) {
        self.input.push_str(text);
        self.cursor_to_end = true;
    }

    /// Steps through earlier inputs: `back` is the up arrow.
    fn step_history(&mut self, back: bool) {
        let n = self.history.len();
        let next = match (self.recall, back) {
            (None, true) if n > 0 => Some(n - 1),
            (None, _) => return,
            (Some(0), true) => Some(0),
            (Some(i), true) => Some(i - 1),
            (Some(i), false) if i + 1 < n => Some(i + 1),
            (Some(_), false) => None,
        };
        if self.recall.is_none() {
            self.draft = self.input.clone();
        }
        self.recall = next;
        let text = match next {
            Some(i) => self.history[i].input.clone(),
            None => std::mem::take(&mut self.draft),
        };
        self.set_input(text);
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.engine.degrees, false, "Rad");
            ui.selectable_value(&mut self.engine.degrees, true, "Deg");
            ui.separator();
            ui.toggle_value(&mut self.show_vars, "Variables");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear").on_hover_text("Clear the history").clicked() {
                    self.history.clear();
                    self.recall = None;
                }
            });
        });
    }

    fn variables_panel(&mut self, ui: &mut egui::Ui) {
        let mut insert = None;
        let mut delete_var = None;
        let mut delete_fn = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.label(RichText::new("Variables").strong());
            if let Some(ans) = self.engine.ans {
                if row(ui, &format!("ans = {}", format_number(ans)), false) == Row::Insert {
                    insert = Some("ans".to_string());
                }
            }
            for (name, value) in &self.engine.vars {
                match row(ui, &format!("{name} = {}", format_number(*value)), true) {
                    Row::Insert => insert = Some(name.clone()),
                    Row::Delete => delete_var = Some(name.clone()),
                    Row::None => {}
                }
            }
            if self.engine.vars.is_empty() && self.engine.ans.is_none() {
                ui.weak("None yet. Try: x = 3");
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Functions").strong());
            for (name, f) in &self.engine.funcs {
                match row(ui, &f.source, true) {
                    Row::Insert => insert = Some(format!("{name}(")),
                    Row::Delete => delete_fn = Some(name.clone()),
                    Row::None => {}
                }
            }
            if self.engine.funcs.is_empty() {
                ui.weak("None yet. Try: f(x) = x^2");
            }
        });
        if let Some(text) = insert {
            self.insert(&text);
        }
        if let Some(name) = delete_var {
            self.engine.vars.remove(&name);
        }
        if let Some(name) = delete_fn {
            self.engine.funcs.remove(&name);
        }
    }

    fn history_view(&mut self, ui: &mut egui::Ui) {
        let mut set = None;
        let mut insert = None;
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            if self.history.is_empty() {
                ui.add_space(8.0);
                ui.weak("Type an expression and press Enter.");
                ui.weak("x = 3 stores a variable. ans is the last result.");
            }
            for entry in &self.history {
                let line = RichText::new(&entry.input).monospace().size(FONT).weak();
                let r = ui.add(egui::Label::new(line).sense(Sense::click()));
                if r.on_hover_text("Click to edit again").clicked() {
                    set = Some(entry.input.clone());
                }
                match &entry.output {
                    Ok(text) => {
                        let line = RichText::new(format!("= {text}")).monospace().size(FONT).strong();
                        let r = ui.add(egui::Label::new(line).sense(Sense::click()));
                        if r.on_hover_text("Click to insert").clicked() {
                            // `x = 3` inserts the name, a plain result inserts the number.
                            let value = text.split(" = ").next().unwrap_or(text);
                            if !text.ends_with(" defined") {
                                insert = Some(value.to_string());
                            }
                        }
                    }
                    Err(err) => {
                        ui.label(RichText::new(err).monospace().size(FONT).color(ui.visuals().error_fg_color));
                    }
                }
                ui.add_space(6.0);
            }
        });
        if let Some(text) = set {
            self.set_input(text);
        }
        if let Some(text) = insert {
            self.insert(&text);
        }
    }

    fn input_bar(&mut self, ui: &mut egui::Ui) {
        // Live result of what is being typed.
        let (preview, color) = if self.input.trim().is_empty() {
            (String::new(), Color32::TRANSPARENT)
        } else {
            match self.engine.preview(&self.input) {
                Ok(Some(v)) => (format!("= {}", format_number(v)), ui.visuals().weak_text_color()),
                Ok(None) => (String::new(), Color32::TRANSPARENT),
                Err(err) => (err, ui.visuals().weak_text_color()),
            }
        };
        ui.add_space(4.0);
        ui.label(RichText::new(preview).monospace().color(color));

        // The arrow keys step through the history; a single-line editor has no other use for them.
        let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp));
        let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown));
        if up {
            self.step_history(true);
        } else if down {
            self.step_history(false);
        }
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        if enter {
            self.submit();
        }

        let id = egui::Id::unique("input");
        let edit = egui::TextEdit::singleline(&mut self.input)
            .id(id)
            .font(egui::FontId::monospace(FONT + 2.0))
            .hint_text("Expression")
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(8, 6));
        let response = ui.add(edit);
        if response.changed() {
            self.recall = None;
        }
        if self.cursor_to_end {
            self.cursor_to_end = false;
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                let end = egui::text::CCursor::new(self.input.chars().count());
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                state.store(ui.ctx(), id);
            }
        }
        // The editor always has the keyboard: this is a calculator.
        response.request_focus();
        ui.add_space(4.0);
    }
}

#[derive(PartialEq)]
enum Row {
    None,
    Insert,
    Delete,
}

/// One line in the variables panel: click to insert, × to delete.
fn row(ui: &mut egui::Ui, text: &str, deletable: bool) -> Row {
    let mut result = Row::None;
    ui.horizontal(|ui| {
        if deletable && ui.small_button("×").on_hover_text("Delete").clicked() {
            result = Row::Delete;
        }
        let label = egui::Label::new(RichText::new(text).monospace()).truncate().sense(Sense::click());
        if ui.add(label).on_hover_text(text).clicked() {
            result = Row::Insert;
        }
    });
    result
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("input").show(ui, |ui| self.input_bar(ui));
        if self.show_vars {
            egui::Panel::right("variables")
                .default_size(170.0)
                .show(ui, |ui| self.variables_panel(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| self.history_view(ui));
    }
}
