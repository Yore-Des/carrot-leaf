//! The other popups: settings, cookies, history, following, picking playlist videos,
//! supported sites, searching what was said, a file picker and the theme picker.

use super::convert::{inner, panel};
use super::draw::{bold, fg, wrap, Align, Painter};
use super::fmt::{human_size, short_path};
use super::theme;
use super::widgets::{action_buttons, chip, loading_dots, toggle, Edit, ListState, TextInput};
use super::{Cx, Dialog, Msg, Out, Res};
use crate::config::Settings;
use crate::engine::options::{template_error, template_preview, time_text, TEMPLATE_FIELDS};
use crate::engine::{deps, desktop};
use crate::library::{self, Followed, HistoryEntry};
use crate::transcripts::{self, Hit, Transcript};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::any::Any;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

fn press(k: &KeyEvent) -> bool {
    matches!(k.code, KeyCode::Enter | KeyCode::Char(' '))
}

fn title(p: &mut Painter, x: u16, y: u16, w: u16, main: &str, rest: &str) {
    let t = p.t;
    let esc_w = 12u16;
    let show_esc = w > 30;
    let left_w = if show_esc { w.saturating_sub(esc_w + 2) } else { w };
    p.line(x, y, left_w, Line::from(vec![Span::styled(main.to_string(), bold(t.text)), Span::styled(format!("  {rest}"), fg(t.muted))]), Align::Left);
    if show_esc {
        p.line(x, y, w, Line::from(Span::styled("esc to close", fg(t.muted))), Align::Right);
        p.click(Rect::new(x + w.saturating_sub(esc_w), y, esc_w, 1), "modal:close");
    }
}

fn help_line(p: &mut Painter, x: u16, y: u16, w: u16, keys: &[(&str, &str)]) {
    let t = p.t;
    let spans: Vec<Span<'static>> = keys.iter().flat_map(|(k, l)| [Span::styled(k.to_string(), bold(t.primary)), Span::styled(format!(" {l}  "), fg(t.text))]).collect();
    p.line(x, y, w, Line::from(spans), Align::Left);
}

/// A one-row filled field: panel, warmer while typing.
fn field(p: &mut Painter, x: u16, y: u16, w: u16, input: &TextInput, focused: bool, id: &str) {
    let t = p.t;
    let bg = if focused { t.primary.over(t.bg, 0.25) } else { t.panel };
    p.fill(Rect::new(x, y, w, 1), bg);
    input.draw(p, x + 1, y, w.saturating_sub(2), bg, t.text, focused);
    p.click(Rect::new(x, y, w, 1), id.to_string());
}

/// A list framed like the dialog panels.
fn framed_list(p: &mut Painter, r: Rect, list: &ListState, rows: Vec<Line<'static>>, focused: bool, id: &str) {
    framed_rows(p, r, list, rows.len(), focused, id, |i| rows[i].clone());
}

/// `framed_list` for long lists: `row` is asked only for the rows that show.
fn framed_rows(p: &mut Painter, r: Rect, list: &ListState, n: usize, focused: bool, id: &str, row: impl Fn(usize) -> Line<'static>) {
    let t = p.t;
    p.border(r, true, if focused { t.primary } else { t.panel }, "", fg(t.panel));
    list.draw_with(p, Rect::new(r.x + 1, r.y + 1, r.width.saturating_sub(2), r.height.saturating_sub(2)), n, focused, id, row);
}

// ---------- settings ----------

const PARALLEL: [(&str, i64); 4] = [("One at a time", 1), ("2 at once", 2), ("3 at once", 3), ("4 at once", 4)];
const FRAGMENTS: [(&str, i64); 4] = [("1× stream", 1), ("4× streams", 4), ("8× streams", 8), ("16× streams", 16)];
const QUICK_PRESETS: [(&str, &str); 6] = [
    ("MP4 · best", ""),
    ("MP4 · 1080p", "mp4:1080"),
    ("MP4 · 720p", "mp4:720"),
    ("MKV · best", "mkv:best"),
    ("MP3 · best", "mp3:best"),
    ("M4A · best", "m4a:best"),
];
const RATE_LIMITS: [(&str, &str); 5] = [
    ("Unlimited", ""),
    ("5 MB/s", "5M"),
    ("10 MB/s", "10M"),
    ("25 MB/s", "25M"),
    ("50 MB/s", "50M"),
];
pub const BROWSERS: [(&str, &str); 8] = [
    ("Chrome", "chrome"),
    ("Firefox", "firefox"),
    ("Safari", "safari"),
    ("Edge", "edge"),
    ("Brave", "brave"),
    ("Opera", "opera"),
    ("Vivaldi", "vivaldi"),
    ("Chromium", "chromium"),
];

#[derive(Clone, Copy, PartialEq)]
enum SF {
    Folder,
    Browse,
    Template,
    Parallel,
    Fragments,
    Quick,
    Rate,
    Clipboard,
    Notify,
    Transcripts,
    HwAccel,
    Archive,
    Cookies,
    Save,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dropdown {
    Parallel,
    Fragments,
    Quick,
    Rate,
    Cookies,
}

pub struct SettingsDialog {
    s: Settings,
    folder: TextInput,
    template: TextInput,
    parallel: usize,
    fragments: usize,
    quick: usize,
    rate: usize,
    cookies: usize,
    open: Option<Dropdown>,
    menu_index: usize,
    clipboard: bool,
    notify: bool,
    keep: bool,
    hw_accel: bool,
    skip_downloaded: bool,
    error: String,
    focus: SF,
}

impl SettingsDialog {
    pub fn new(s: &Settings) -> Self {
        let parallel = PARALLEL.iter().position(|p| p.1 == s.parallel_downloads).unwrap_or(0);
        let fragments = FRAGMENTS.iter().position(|f| f.1 == s.concurrent_fragments).unwrap_or(1);
        let quick = QUICK_PRESETS.iter().position(|q| q.1 == s.quick_preset).unwrap_or(0);
        let rate = RATE_LIMITS.iter().position(|r| r.1 == s.rate_limit).unwrap_or(0);
        let cookies = BROWSERS.iter().position(|b| b.1 == s.cookies_browser).map(|i| i + 1).unwrap_or(0);
        SettingsDialog {
            folder: TextInput::new(&s.download_dir, ""),
            template: TextInput::new(&s.filename_template, ""),
            parallel,
            fragments,
            quick,
            rate,
            cookies,
            open: None,
            menu_index: 0,
            clipboard: s.watch_clipboard,
            notify: s.notify_when_done,
            keep: s.keep_transcripts,
            hw_accel: s.hw_accel,
            skip_downloaded: s.skip_downloaded,
            error: String::new(),
            focus: SF::Folder,
            s: s.clone(),
        }
    }
    fn order(&self) -> Vec<SF> {
        vec![
            SF::Folder,
            SF::Browse,
            SF::Template,
            SF::Parallel,
            SF::Fragments,
            SF::Quick,
            SF::Rate,
            SF::Clipboard,
            SF::Notify,
            SF::Transcripts,
            SF::HwAccel,
            SF::Archive,
            SF::Cookies,
            SF::Save,
            SF::Cancel,
        ]
    }
    fn cookie_label(&self) -> &'static str {
        if self.cookies == 0 { "Off" } else { BROWSERS[self.cookies - 1].0 }
    }
    fn dropdown_items(&self, dd: Dropdown) -> Vec<&'static str> {
        match dd {
            Dropdown::Parallel => PARALLEL.iter().map(|p| p.0).collect(),
            Dropdown::Fragments => FRAGMENTS.iter().map(|f| f.0).collect(),
            Dropdown::Quick => QUICK_PRESETS.iter().map(|q| q.0).collect(),
            Dropdown::Rate => RATE_LIMITS.iter().map(|r| r.0).collect(),
            Dropdown::Cookies => std::iter::once("Off").chain(BROWSERS.iter().map(|b| b.0)).collect(),
        }
    }
    fn dropdown_selected(&self, dd: Dropdown) -> usize {
        match dd {
            Dropdown::Parallel => self.parallel,
            Dropdown::Fragments => self.fragments,
            Dropdown::Quick => self.quick,
            Dropdown::Rate => self.rate,
            Dropdown::Cookies => self.cookies,
        }
    }
    fn open_dropdown(&mut self, dd: Dropdown) {
        self.open = Some(dd);
        self.menu_index = self.dropdown_selected(dd);
    }
    fn toggle_dropdown(&mut self, dd: Dropdown) {
        if self.open == Some(dd) {
            self.open = None;
        } else {
            self.open_dropdown(dd);
        }
    }
    fn commit_dropdown(&mut self, dd: Dropdown, idx: usize) {
        match dd {
            Dropdown::Parallel if idx < PARALLEL.len() => self.parallel = idx,
            Dropdown::Fragments if idx < FRAGMENTS.len() => self.fragments = idx,
            Dropdown::Quick if idx < QUICK_PRESETS.len() => self.quick = idx,
            Dropdown::Rate if idx < RATE_LIMITS.len() => self.rate = idx,
            Dropdown::Cookies if idx <= BROWSERS.len() => self.cookies = idx,
            _ => {}
        }
        self.open = None;
    }
    fn browse_start(&self) -> PathBuf {
        let raw = self.folder.value.trim();
        if !raw.is_empty() {
            let p = crate::config::expand_user(raw);
            if p.is_dir() {
                return p;
            }
            if let Some(parent) = p.parent().filter(|parent| parent.is_dir()) {
                return parent.to_path_buf();
            }
        }
        dirs::home_dir().unwrap_or_default()
    }
    fn save(&mut self) -> Out {
        let raw = self.folder.value.trim().to_string();
        if raw.is_empty() {
            self.error = "Choose a folder.".into();
            return Out::None;
        }
        let path = crate::config::expand_user(&raw);
        if let Err(e) = std::fs::create_dir_all(&path) {
            self.error = format!("Can't use that folder: {e}");
            return Out::None;
        }
        let template = self.template.value.trim().to_string();
        if !template_error(&template).is_empty() {
            self.focus = SF::Template;
            return Out::None;
        }
        let mut s = self.s.clone();
        s.download_dir = path.to_string_lossy().into();
        s.cookies_browser = if self.cookies == 0 { String::new() } else { BROWSERS[self.cookies - 1].1.into() };
        s.filename_template = template;
        s.parallel_downloads = PARALLEL[self.parallel].1;
        s.concurrent_fragments = FRAGMENTS[self.fragments].1;
        s.quick_preset = QUICK_PRESETS[self.quick].1.into();
        s.rate_limit = RATE_LIMITS[self.rate].1.into();
        s.watch_clipboard = self.clipboard;
        s.notify_when_done = self.notify;
        s.keep_transcripts = self.keep;
        s.hw_accel = self.hw_accel;
        s.skip_downloaded = self.skip_downloaded;
        Out::Close(Some(Res::Settings(Box::new(s))))
    }
    fn activate(&mut self, f: SF, back: bool) -> Out {
        let step = |cur: usize, len: usize| if back { (cur + len - 1) % len } else { (cur + 1) % len };
        match f {
            SF::Browse => return Out::Push(Box::new(FilePicker::new(self.browse_start(), true))),
            SF::Parallel => self.parallel = step(self.parallel, PARALLEL.len()),
            SF::Fragments => self.fragments = step(self.fragments, FRAGMENTS.len()),
            SF::Quick => self.quick = step(self.quick, QUICK_PRESETS.len()),
            SF::Rate => self.rate = step(self.rate, RATE_LIMITS.len()),
            SF::Cookies => self.cookies = step(self.cookies, BROWSERS.len() + 1),
            SF::Clipboard => self.clipboard = !self.clipboard,
            SF::Notify => self.notify = !self.notify,
            SF::Transcripts => self.keep = !self.keep,
            SF::HwAccel => self.hw_accel = !self.hw_accel,
            SF::Archive => self.skip_downloaded = !self.skip_downloaded,
            SF::Save => return self.save(),
            SF::Cancel => return Out::Close(None),
            _ => {}
        }
        Out::None
    }
}

const COOKIE_NOTE: &str = "Reads that browser's YouTube login for age-restricted or members-only videos. macOS may show a Keychain prompt.";

fn select(p: &mut Painter, x: u16, y: u16, w: u16, label: &str, focused: bool, open: bool, id: &str) {
    let t = p.t;
    let bg = if focused || open { t.primary.over(t.bg, 0.25) } else { t.panel };
    p.fill(Rect::new(x, y, w, 1), bg);
    p.text(x + 1, y, w.saturating_sub(4), label, Style::new().fg(t.text.color()).bg(bg.color()));
    let arrow = if open { "▲" } else { "▼" };
    let arrow_style = if focused || open { bold(t.primary).bg(bg.color()) } else { Style::new().fg(t.muted.color()).bg(bg.color()) };
    p.text(x + w.saturating_sub(2), y, 1, arrow, arrow_style);
    p.click(Rect::new(x, y, w, 1), id.to_string());
}

fn draw_dropdown_menu(p: &mut Painter, bounds: Rect, x: u16, trigger_y: u16, w: u16, items: &[&str], selected: usize, active: usize) {
    let t = p.t;
    if w < 6 || bounds.height < 4 || items.is_empty() {
        return;
    }
    let menu_h = (items.len() as u16 + 2).min(bounds.height.saturating_sub(1));
    let below = bounds.bottom().saturating_sub(trigger_y + 1);
    let menu_y = if below >= menu_h {
        trigger_y + 1
    } else if trigger_y.saturating_sub(bounds.y) >= menu_h {
        trigger_y - menu_h
    } else {
        bounds.bottom().saturating_sub(menu_h).max(bounds.y)
    };
    let rect = Rect::new(x, menu_y, w, menu_h);
    p.clear(rect, t.panel);
    p.border(rect, true, t.primary, "", fg(t.primary));
    p.click(rect, "dd:frame");

    let vis = (menu_h.saturating_sub(2)) as usize;
    let offset = if active >= vis { active + 1 - vis } else { 0 };
    let inner_x = rect.x + 1;
    let inner_w = rect.width.saturating_sub(2);
    for (row, i) in (offset..(offset + vis).min(items.len())).enumerate() {
        let ry = rect.y + 1 + row as u16;
        let is_active = i == active;
        let is_selected = i == selected;
        let bg = if is_active { t.primary } else { t.panel };
        p.fill(Rect::new(inner_x, ry, inner_w, 1), bg);
        let check = if is_selected { " ✓ " } else { "   " };
        let (check_style, label_style) = if is_active {
            (bold(t.bg).bg(bg.color()), bold(t.bg).bg(bg.color()))
        } else if is_selected {
            (bold(t.primary).bg(bg.color()), bold(t.text).bg(bg.color()))
        } else {
            (Style::new().fg(t.muted.color()).bg(bg.color()), Style::new().fg(t.text.color()).bg(bg.color()))
        };
        let line = Line::from(vec![Span::styled(check, check_style), Span::styled(items[i].to_string(), label_style)]);
        p.line(inner_x, ry, inner_w, line, Align::Left);
        p.click(Rect::new(inner_x, ry, inner_w, 1), format!("dd:{i}"));
    }
}

fn settings_label(p: &mut Painter, x: u16, y: u16, w: u16, text: &str) {
    p.line(x, y, w, Line::from(Span::styled(text.to_string(), fg(p.t.muted))), Align::Right);
}

fn settings_divider(p: &mut Painter, x: u16, y: u16, w: u16) {
    p.text(x, y, w, &p.t.look.rule.repeat(w as usize), fg(p.t.panel));
}

fn settings_buttons(p: &mut Painter, x: u16, y: u16, w: u16, focused: Option<usize>) {
    let t = p.t;
    let gap = 2u16;
    let bw = 16u16.min(w.saturating_sub(gap) / 2);
    let total = bw * 2 + gap;
    let bx = x + w.saturating_sub(total) / 2;
    for (i, (label, id, primary)) in [("Save", "save", true), ("Cancel", "cancel", false)].into_iter().enumerate() {
        let rx = bx + i as u16 * (bw + gap);
        let is_focus = focused == Some(i);
        let (fill, text) = match (primary, is_focus, id == "cancel") {
            (true, true, _) => (t.primary_l2, t.bg),
            (true, false, _) => (t.primary, t.bg),
            (false, true, true) => (t.error.over(t.bg, 0.7), t.bg),
            (false, true, false) => (t.panel_l2, t.fg),
            (false, false, _) => (t.panel, t.fg),
        };
        let r = Rect::new(rx, y, bw, 1);
        p.fill(r, fill);
        p.line(rx, y, bw, Line::from(Span::styled(label, bold(text).bg(fill.color()))), Align::Center);
        p.click(r, id.to_string());
    }
}

impl SettingsDialog {
    fn grid(w: u16) -> (u16, u16) {
        let label_w = 15u16.min(w.saturating_sub(24));
        let ctrl_w = w.saturating_sub(label_w + 2);
        (label_w, ctrl_w)
    }
}

impl Dialog for SettingsDialog {
    fn width(&self) -> u16 {
        82
    }
    fn content_height(&self, w: u16) -> u16 {
        let (_, cw) = Self::grid(w);
        let free_row = if self.error.is_empty() && crate::config::free_space(&crate::config::expand_user(self.folder.value.trim())).is_none() { 0 } else { 1 };
        let problem = template_error(&self.template.value);
        let preview = if !problem.is_empty() {
            1
        } else {
            1 + wrap(vec![Span::raw(self.fields_text())], cw as usize).len().min(3) as u16
        };
        let cookie_note = wrap(vec![Span::raw(COOKIE_NOTE)], cw as usize).len().min(3) as u16;
        // Header (3) + Storage (1 + free_row + 1 + 1 + preview + 3) + Behavior (1 + 1 + 1 + 1 + 5 + 3) + Cookies (1 + cookie_note + 1) + Buttons (1)
        3 + (1 + free_row + 1 + 1 + preview + 3) + 12 + (1 + cookie_note + 1) + 1
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let (label_w, cw) = Self::grid(w);
        let cx = x + label_w + 2;
        let dim = fg(t.muted.over(t.bg, 0.6));
        let mut y = r.y;
        let mut fy = y;

        // Clicking empty space inside the dialog dismisses any open dropdown.
        p.click(r, "bg");

        // Header
        p.text(x, y, w, "Settings", bold(t.text));
        p.line(x, y, w, Line::from(Span::styled("esc to close", fg(t.muted))), Align::Right);
        p.click(Rect::new(x + w.saturating_sub(12), y, 12.min(w), 1), "cancel");
        y += 1;
        settings_divider(p, x, y, w);
        y += 2;

        // Group 1: Storage
        settings_label(p, x, y, label_w, "Save to");
        let bw = 10u16;
        field(p, cx, y, cw.saturating_sub(bw + 1), &self.folder, self.focus == SF::Folder, "folder");
        let browse_style = if self.focus == SF::Browse {
            Style::new().fg(t.bg.color()).bg(t.primary.color()).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(t.fg.color()).bg(t.panel.color())
        };
        p.text(cx + cw.saturating_sub(bw), y, bw, "  Browse  ", browse_style);
        p.click(Rect::new(cx + cw.saturating_sub(bw), y, bw, 1), "browse");
        if matches!(self.focus, SF::Folder | SF::Browse) {
            fy = y;
        }
        y += 1;
        if !self.error.is_empty() {
            p.text(cx, y, cw, &self.error, fg(t.error));
            y += 1;
        } else if let Some(bytes) = crate::config::free_space(&crate::config::expand_user(self.folder.value.trim())) {
            p.text(cx, y, cw, &format!("{} free on this disk", human_size(bytes as f64)), dim);
            y += 1;
        }
        y += 1;

        settings_label(p, x, y, label_w, "Filename");
        field(p, cx, y, cw, &self.template, self.focus == SF::Template, "template");
        if self.focus == SF::Template {
            fy = y;
        }
        y += 1;
        let problem = template_error(&self.template.value);
        if !problem.is_empty() {
            p.text(cx, y, cw, &problem, fg(t.error));
            y += 1;
        } else {
            p.line(cx, y, cw, Line::from(vec![Span::styled("→ ", dim), Span::styled(template_preview(&self.template.value, "mp4"), fg(t.text))]), Align::Left);
            y += 1;
            y += p.para(cx, y, cw, vec![Span::styled(self.fields_text(), dim)], 3);
        }
        y += 1;
        settings_divider(p, x, y, w);
        y += 2;

        // Group 2: Behavior (two symmetrical 50/50 selector pairs + options)
        let half = cw.saturating_sub(2) / 2;
        let rx2 = cx + half + 2;
        let rw2 = cw.saturating_sub(half + 2);

        let parallel_y = y;
        settings_label(p, x, y, label_w, "Downloads run");
        select(p, cx, y, half, PARALLEL[self.parallel].0, self.focus == SF::Parallel, self.open == Some(Dropdown::Parallel), "parallel");
        select(p, rx2, y, rw2, FRAGMENTS[self.fragments].0, self.focus == SF::Fragments, self.open == Some(Dropdown::Fragments), "fragments");
        if matches!(self.focus, SF::Parallel | SF::Fragments) {
            fy = y;
        }
        y += 2;

        let quick_y = y;
        settings_label(p, x, y, label_w, "Quick / limit");
        select(p, cx, y, half, QUICK_PRESETS[self.quick].0, self.focus == SF::Quick, self.open == Some(Dropdown::Quick), "quick");
        select(p, rx2, y, rw2, RATE_LIMITS[self.rate].0, self.focus == SF::Rate, self.open == Some(Dropdown::Rate), "rate");
        if matches!(self.focus, SF::Quick | SF::Rate) {
            fy = y;
        }
        y += 2;

        settings_label(p, x, y, label_w, "Options");
        toggle(p, cx, y, cw, "Offer links I copy when I come back to Carrot", self.clipboard, self.focus == SF::Clipboard, "clipboard");
        if self.focus == SF::Clipboard {
            fy = y;
        }
        y += 1;
        toggle(p, cx, y, cw, "Notify me when downloads finish in the background", self.notify, self.focus == SF::Notify, "notify");
        if self.focus == SF::Notify {
            fy = y;
        }
        y += 1;
        toggle(p, cx, y, cw, "Keep captions so I can search what was said (press /)", self.keep, self.focus == SF::Transcripts, "keep");
        if self.focus == SF::Transcripts {
            fy = y;
        }
        y += 1;
        let hw_label = match deps::cached_hw_h264_label() {
            Some(name) => format!("Hardware-accelerated conversion ({name})"),
            None => "Hardware-accelerated conversion (auto-detect GPU)".into(),
        };
        toggle(p, cx, y, cw, &hw_label, self.hw_accel, self.focus == SF::HwAccel, "hw_accel");
        if self.focus == SF::HwAccel {
            fy = y;
        }
        y += 1;
        toggle(p, cx, y, cw, "Skip videos already downloaded (archive)", self.skip_downloaded, self.focus == SF::Archive, "archive");
        if self.focus == SF::Archive {
            fy = y;
        }
        y += 2;
        settings_divider(p, x, y, w);
        y += 2;

        // Group 3: Browser cookies
        let cookies_y = y;
        settings_label(p, x, y, label_w, "Browser cookies");
        select(p, cx, y, cw, self.cookie_label(), self.focus == SF::Cookies, self.open == Some(Dropdown::Cookies), "cookies");
        if self.focus == SF::Cookies {
            fy = y;
        }
        y += 1;
        y += p.para(cx, y, cw, vec![Span::styled(COOKIE_NOTE, dim)], 3);
        y += 1;

        // Footer buttons
        let focused = match self.focus {
            SF::Save => Some(0),
            SF::Cancel => Some(1),
            _ => None,
        };
        if focused.is_some() {
            fy = y;
        }
        settings_buttons(p, x, y, w, focused);

        // Floating dropdown popover painted last so it overlays cleanly without resizing.
        if let Some(dd) = self.open {
            let items = self.dropdown_items(dd);
            let (mx, trigger_y, mw) = match dd {
                Dropdown::Parallel => (cx, parallel_y, half),
                Dropdown::Fragments => (rx2, parallel_y, rw2),
                Dropdown::Quick => (cx, quick_y, half),
                Dropdown::Rate => (rx2, quick_y, rw2),
                Dropdown::Cookies => (cx, cookies_y, cw),
            };
            draw_dropdown_menu(p, r, mx, trigger_y, mw, &items, self.dropdown_selected(dd), self.menu_index);
            fy = trigger_y;
        }
        fy
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        let order = self.order();
        let i = order.iter().position(|f| *f == self.focus).unwrap_or(0);
        if let Some(dd) = self.open {
            let n = self.dropdown_items(dd).len();
            match k.code {
                KeyCode::Esc => {
                    self.open = None;
                    return Out::None;
                }
                KeyCode::Tab => {
                    self.open = None;
                    self.focus = order[(i + 1) % order.len()];
                    return Out::None;
                }
                KeyCode::BackTab => {
                    self.open = None;
                    self.focus = order[(i + order.len() - 1) % order.len()];
                    return Out::None;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.menu_index = self.menu_index.saturating_sub(1);
                    return Out::None;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.menu_index = (self.menu_index + 1).min(n.saturating_sub(1));
                    return Out::None;
                }
                KeyCode::Home => {
                    self.menu_index = 0;
                    return Out::None;
                }
                KeyCode::End => {
                    self.menu_index = n.saturating_sub(1);
                    return Out::None;
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.commit_dropdown(dd, self.menu_index);
                    return Out::None;
                }
                _ => return Out::None,
            }
        }
        match k.code {
            KeyCode::Esc => return Out::Close(None),
            KeyCode::Tab => {
                self.focus = order[(i + 1) % order.len()];
                return Out::None;
            }
            KeyCode::BackTab => {
                self.focus = order[(i + order.len() - 1) % order.len()];
                return Out::None;
            }
            _ => {}
        }
        let dd_for = |f: SF| match f {
            SF::Parallel => Some(Dropdown::Parallel),
            SF::Fragments => Some(Dropdown::Fragments),
            SF::Quick => Some(Dropdown::Quick),
            SF::Rate => Some(Dropdown::Rate),
            SF::Cookies => Some(Dropdown::Cookies),
            _ => None,
        };
        if let Some(dd) = dd_for(self.focus) {
            match k.code {
                KeyCode::Left => return self.activate(self.focus, true),
                KeyCode::Right => return self.activate(self.focus, false),
                KeyCode::Up | KeyCode::Down | KeyCode::Enter | KeyCode::Char(' ') => self.open_dropdown(dd),
                _ => {}
            }
            return Out::None;
        }
        match self.focus {
            SF::Folder => {
                if self.folder.key(k) == Edit::Submitted {
                    return self.save();
                }
            }
            SF::Template => {
                if self.template.key(k) == Edit::Submitted {
                    return self.save();
                }
            }
            f if press(k) => return self.activate(f, false),
            _ => {}
        }
        Out::None
    }
    fn paste(&mut self, text: &str, _cx: &mut Cx) -> Out {
        self.open = None;
        match self.focus {
            SF::Folder => self.folder.insert(text.trim()),
            SF::Template => self.template.insert(text.trim()),
            _ => {}
        }
        Out::None
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        if id == "dd:frame" {
            return Out::None;
        }
        if let Some(i) = id.strip_prefix("dd:").and_then(|s| s.parse::<usize>().ok()) {
            if let Some(dd) = self.open {
                self.commit_dropdown(dd, i);
            }
            return Out::None;
        }
        if id == "bg" {
            self.open = None;
            return Out::None;
        }
        let dd_hit = match id {
            "parallel" => Some((SF::Parallel, Dropdown::Parallel)),
            "fragments" => Some((SF::Fragments, Dropdown::Fragments)),
            "quick" => Some((SF::Quick, Dropdown::Quick)),
            "rate" => Some((SF::Rate, Dropdown::Rate)),
            "cookies" => Some((SF::Cookies, Dropdown::Cookies)),
            _ => None,
        };
        if let Some((sf, dd)) = dd_hit {
            self.focus = sf;
            self.toggle_dropdown(dd);
            return Out::None;
        }
        self.open = None;
        let f = match id {
            "folder" => SF::Folder,
            "template" => SF::Template,
            "browse" => SF::Browse,
            "clipboard" => SF::Clipboard,
            "notify" => SF::Notify,
            "keep" => SF::Transcripts,
            "hw_accel" => SF::HwAccel,
            "archive" => SF::Archive,
            "save" => SF::Save,
            "cancel" => SF::Cancel,
            _ => return Out::None,
        };
        self.focus = f;
        if matches!(f, SF::Folder | SF::Template) {
            return Out::None;
        }
        self.activate(f, false)
    }
    fn child(&mut self, res: Res, _cx: &mut Cx) -> Out {
        if let Res::File(path) = res {
            self.folder.set(&path.to_string_lossy());
            self.error.clear();
            self.focus = SF::Folder;
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

impl SettingsDialog {
    fn fields_text(&self) -> String {
        let fields: Vec<String> = TEMPLATE_FIELDS.iter().map(|(f, _)| format!("{{{f}}}")).collect();
        format!("{}  · use / for folders", fields.join(" "))
    }
}

// ---------- directory tree / file picker ----------

pub struct DirTree {
    pub dir: PathBuf,
    folders_only: bool,
    entries: Vec<(String, PathBuf, bool)>,
    pub list: ListState,
}

impl DirTree {
    pub fn new(dir: PathBuf, folders_only: bool) -> Self {
        let mut t = DirTree { dir: dir.clone(), folders_only, entries: vec![], list: ListState::default() };
        t.open(dir);
        t
    }
    fn open(&mut self, dir: PathBuf) {
        let mut entries = vec![];
        if let Some(parent) = dir.parent() {
            entries.push(("..".to_string(), parent.to_path_buf(), true));
        }
        let mut found: Vec<(String, PathBuf, bool)> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let name = e.file_name().to_string_lossy().to_string();
                        if name.starts_with('.') {
                            return None;
                        }
                        let path = e.path();
                        // The folder listing already says which are folders; only links need a look.
                        let is_dir = match e.file_type() {
                            Ok(t) if !t.is_symlink() => t.is_dir(),
                            _ => path.is_dir(),
                        };
                        if self.folders_only && !is_dir {
                            return None;
                        }
                        Some((name, path, is_dir))
                    })
                    .collect()
            })
            .unwrap_or_default();
        found.sort_by_cached_key(|(name, _, is_dir)| (!is_dir, name.to_lowercase()));
        entries.extend(found);
        self.entries = entries;
        self.dir = dir;
        self.list = ListState::default();
    }
    /// A key. Returns a file picked (folders are navigated into rather than returned immediately).
    pub fn key(&mut self, k: &KeyEvent) -> Option<PathBuf> {
        if self.list.key(k, self.entries.len(), None) {
            return None;
        }
        if matches!(k.code, KeyCode::Enter | KeyCode::Right | KeyCode::Char(' ')) {
            let (_, path, is_dir) = self.entries.get(self.list.index)?.clone();
            if is_dir {
                self.open(path);
                return None;
            }
            return Some(path);
        }
        if matches!(k.code, KeyCode::Left | KeyCode::Backspace) {
            if let Some(parent) = self.dir.parent().map(|p| p.to_path_buf()) {
                self.open(parent);
            }
        }
        None
    }
    pub fn draw(&self, p: &mut Painter, r: Rect, focused: bool) {
        let t = p.t;
        p.border(r, true, if focused { t.primary } else { t.panel }, &short_path(&self.dir.to_string_lossy()), bold(if focused { t.primary } else { t.muted }));
        let row = |i: usize| {
            let (name, _, is_dir) = &self.entries[i];
            if *is_dir {
                Line::from(vec![Span::styled("📁 ", fg(t.text)), Span::styled(name.clone(), bold(t.text))])
            } else {
                Line::from(vec![Span::styled("📄 ", fg(t.text)), Span::styled(name.clone(), fg(t.text))])
            }
        };
        self.list.draw_with(p, Rect::new(r.x + 1, r.y + 1, r.width.saturating_sub(2), r.height.saturating_sub(2)), self.entries.len(), focused, "tree", row);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PickerFocus {
    Tree,
    Choose,
    Cancel,
}

pub struct FilePicker {
    tree: DirTree,
    focus: PickerFocus,
}

impl FilePicker {
    pub fn new(start: PathBuf, folders_only: bool) -> Self {
        FilePicker { tree: DirTree::new(start, folders_only), focus: PickerFocus::Tree }
    }
}

impl Dialog for FilePicker {
    fn width(&self) -> u16 {
        74
    }
    fn height(&self) -> Option<u16> {
        Some(28)
    }
    fn content_height(&self, _w: u16) -> u16 {
        24
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        if self.tree.folders_only {
            title(p, r.x, r.y, r.width, "Choose a folder", "enter opens · left goes up · esc closes");
            let tree_h = r.height.saturating_sub(4);
            self.tree.draw(p, Rect::new(r.x, r.y + 2, r.width, tree_h), self.focus == PickerFocus::Tree);
            let by = r.y + r.height.saturating_sub(1);
            let gap = 2u16;
            let bw = 19u16.min(r.width.saturating_sub(gap) / 2);
            let total = bw * 2 + gap;
            let bx = r.x + r.width.saturating_sub(total) / 2;
            for (i, (label, id, primary, is_focus)) in [
                ("Use this folder", "choose", true, self.focus == PickerFocus::Choose),
                ("Cancel", "cancel", false, self.focus == PickerFocus::Cancel),
            ]
            .into_iter()
            .enumerate()
            {
                let rx = bx + i as u16 * (bw + gap);
                let (fill, text) = match (primary, is_focus, id == "cancel") {
                    (true, true, _) => (t.primary_l2, t.bg),
                    (true, false, _) => (t.primary, t.bg),
                    (false, true, true) => (t.error.over(t.bg, 0.7), t.bg),
                    (false, true, false) => (t.panel_l2, t.fg),
                    (false, false, _) => (t.panel, t.fg),
                };
                let br = Rect::new(rx, by, bw, 1);
                p.fill(br, fill);
                p.line(rx, by, bw, Line::from(Span::styled(label, bold(text).bg(fill.color()))), Align::Center);
                p.click(br, id);
            }
        } else {
            title(p, r.x, r.y, r.width, "Pick a file", "enter opens a folder or picks a file · esc closes");
            self.tree.draw(p, Rect::new(r.x, r.y + 2, r.width, r.height.saturating_sub(2)), true);
        }
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        if k.code == KeyCode::Esc {
            return Out::Close(None);
        }
        if self.tree.folders_only {
            match k.code {
                KeyCode::Tab => {
                    self.focus = match self.focus {
                        PickerFocus::Tree => PickerFocus::Choose,
                        PickerFocus::Choose => PickerFocus::Cancel,
                        PickerFocus::Cancel => PickerFocus::Tree,
                    };
                    return Out::None;
                }
                KeyCode::BackTab => {
                    self.focus = match self.focus {
                        PickerFocus::Tree => PickerFocus::Cancel,
                        PickerFocus::Choose => PickerFocus::Tree,
                        PickerFocus::Cancel => PickerFocus::Choose,
                    };
                    return Out::None;
                }
                _ => {}
            }
            match self.focus {
                PickerFocus::Choose if press(k) => return Out::Close(Some(Res::File(self.tree.dir.clone()))),
                PickerFocus::Cancel if press(k) => return Out::Close(None),
                PickerFocus::Tree => {
                    let _ = self.tree.key(k);
                }
                _ => {}
            }
            return Out::None;
        }
        match self.tree.key(k) {
            Some(path) => Out::Close(Some(Res::File(path))),
            None => Out::None,
        }
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        if id == "choose" {
            return Out::Close(Some(Res::File(self.tree.dir.clone())));
        }
        if id == "cancel" {
            return Out::Close(None);
        }
        if let Some(i) = id.strip_prefix("tree:").and_then(|i| i.parse().ok()) {
            self.focus = PickerFocus::Tree;
            if self.tree.list.index == i {
                return self.key(&KeyEvent::from(KeyCode::Enter), _cx);
            }
            self.tree.list.index = i;
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

// ---------- cookies ----------

pub struct Cookies {
    list: ListState,
    on_cancel: bool,
}

impl Cookies {
    pub fn new() -> Self {
        Cookies { list: ListState::default(), on_cancel: false }
    }
}

impl Dialog for Cookies {
    fn width(&self) -> u16 {
        60
    }
    fn content_height(&self, w: u16) -> u16 {
        2 + wrap(vec![Span::raw(COOKIES_TEXT)], w as usize).len() as u16 + 1 + 10 + 1 + 3
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let mut y = r.y;
        p.text(x, y, w, "Sign in with your browser", bold(t.text));
        y += 2;
        y += p.para(x, y, w, vec![Span::styled(COOKIES_TEXT, fg(t.text))], 6);
        p.text(x, y, w, "On a Mac you may see a Keychain prompt.", fg(t.muted.over(t.bg, 0.6)));
        y += 1;
        let rows = BROWSERS.iter().map(|b| Line::from(Span::styled(b.0.to_string(), fg(t.text)))).collect();
        framed_list(p, Rect::new(x, y, w, 10), &self.list, rows, !self.on_cancel, "browser");
        y += 11;
        action_buttons(p, x, y, w, &[("Cancel", "cancel", false)], if self.on_cancel { Some(0) } else { None });
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        match k.code {
            KeyCode::Esc => Out::Close(None),
            KeyCode::Tab | KeyCode::BackTab => {
                self.on_cancel = !self.on_cancel;
                Out::None
            }
            KeyCode::Enter if self.on_cancel => Out::Close(None),
            KeyCode::Enter => Out::Close(Some(Res::Browser(BROWSERS[self.list.index].1.into()))),
            _ => {
                self.list.key(k, BROWSERS.len(), None);
                Out::None
            }
        }
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        if id == "cancel" {
            return Out::Close(None);
        }
        if let Some(i) = id.strip_prefix("browser:").and_then(|i| i.parse::<usize>().ok()) {
            return Out::Close(Some(Res::Browser(BROWSERS[i].1.into())));
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

const COOKIES_TEXT: &str = "Pick the browser where you're signed in to the site. Carrot Leaf will use its cookies for this and future downloads (change it any time in Settings).";

// ---------- history ----------

pub struct History {
    entries: Vec<HistoryEntry>,
    shown: Vec<usize>,
    search: TextInput,
    list: ListState,
    in_search: bool,
}

impl History {
    pub fn new() -> Self {
        let mut entries = library::history_load();
        entries.reverse(); // newest first
        let mut h = History { entries, shown: vec![], search: TextInput::new("", "Search by title or format"), list: ListState::default(), in_search: false };
        h.fill();
        h
    }
    fn fill(&mut self) {
        let q = self.search.value.trim().to_lowercase();
        self.shown = (0..self.entries.len()).filter(|&i| q.is_empty() || self.entries[i].title.to_lowercase().contains(&q) || self.entries[i].label.to_lowercase().contains(&q)).collect();
        self.list = ListState::default();
    }
    fn current(&self) -> Option<&HistoryEntry> {
        self.shown.get(self.list.index).map(|&i| &self.entries[i])
    }
    fn existing(&self, cx: &mut Cx) -> Option<HistoryEntry> {
        let Some(e) = self.current() else {
            cx.toasts.bell();
            return None;
        };
        if !e.exists() {
            cx.toasts.warn("That file has been moved or deleted.");
            return None;
        }
        Some(e.clone())
    }
}

impl Dialog for History {
    fn width(&self) -> u16 {
        92
    }
    fn height(&self) -> Option<u16> {
        Some(34)
    }
    fn content_height(&self, _w: u16) -> u16 {
        30
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        p.text(x, r.y, w, "History", bold(t.text));
        field(p, x, r.y + 2, w, &self.search, self.in_search, "search");
        help_line(p, x, r.y + 3, w, &[("enter", "open"), ("o", "show in folder"), ("r", "get again"), ("y", "copy link"), ("del", "forget")]);
        let lr = Rect::new(x, r.y + 4, w, r.height.saturating_sub(4));
        if self.shown.is_empty() {
            let msg = if self.entries.is_empty() { "Nothing yet. Downloads and conversions show up here." } else { "Nothing matches." };
            p.text(x, lr.y, w, msg, fg(t.muted.over(t.bg, 0.6)));
            return r.y;
        }
        let dim = fg(t.muted.over(t.bg, 0.6));
        let row = |i: usize| {
            let e = &self.entries[self.shown[i]];
            let gone = !e.exists();
            Line::from(vec![
                Span::styled(if e.kind == "convert" { "⟳ " } else { "↓ " }, dim),
                Span::styled(e.title.clone(), if gone { dim.add_modifier(Modifier::CROSSED_OUT) } else { bold(t.text) }),
                Span::raw("  "),
                Span::styled(e.label.clone(), dim),
                Span::raw("  "),
                Span::styled(if gone { "moved or deleted".to_string() } else { e.when_text() }, dim),
            ])
        };
        framed_rows(p, lr, &self.list, self.shown.len(), !self.in_search, "h", row);
        r.y
    }
    fn key(&mut self, k: &KeyEvent, cx: &mut Cx) -> Out {
        if k.code == KeyCode::Esc {
            return Out::Close(None);
        }
        if matches!(k.code, KeyCode::Tab | KeyCode::BackTab) {
            self.in_search = !self.in_search;
            return Out::None;
        }
        if self.in_search {
            match self.search.key(k) {
                Edit::Changed => self.fill(),
                Edit::Submitted => self.in_search = false,
                _ => {}
            }
            return Out::None;
        }
        if self.list.key(k, self.shown.len(), None) {
            return Out::None;
        }
        match k.code {
            KeyCode::Enter => {
                if let Some(e) = self.existing(cx) {
                    desktop::open_file(&e.path);
                }
            }
            KeyCode::Char('o') => {
                if let Some(e) = self.existing(cx) {
                    desktop::reveal(&e.path);
                }
            }
            KeyCode::Char('r') => match self.current() {
                Some(e) if e.is_link() => return Out::Close(Some(Res::Redownload(e.source.clone()))),
                _ => cx.toasts.warn("Only downloads can be fetched again."),
            },
            KeyCode::Char('y') => {
                if let Some(e) = self.current().cloned() {
                    if !desktop::write_clipboard(&e.source) {
                        osc52(&e.source);
                    }
                    cx.toasts.info(if e.is_link() { "Copied the link." } else { "Copied the file's path." });
                } else {
                    cx.toasts.bell();
                }
            }
            KeyCode::Delete | KeyCode::Backspace => {
                if let Some(&i) = self.shown.get(self.list.index) {
                    let e = self.entries.remove(i);
                    library::history_remove(&e);
                    let keep = self.list.index;
                    self.fill();
                    self.list.index = keep;
                    self.list.clamp(self.shown.len());
                }
            }
            KeyCode::Char(c) if !c.is_control() => {
                // Typing starts a search, as the field sits right above.
                self.in_search = true;
                self.search.insert(&c.to_string());
                self.fill();
            }
            _ => {}
        }
        Out::None
    }
    fn paste(&mut self, text: &str, _cx: &mut Cx) -> Out {
        self.in_search = true;
        self.search.insert(text.trim());
        self.fill();
        Out::None
    }
    fn click(&mut self, id: &str, cx: &mut Cx) -> Out {
        if id == "search" {
            self.in_search = true;
        } else if let Some(i) = id.strip_prefix("h:").and_then(|i| i.parse().ok()) {
            self.in_search = false;
            if self.list.index == i {
                return self.key(&KeyEvent::from(KeyCode::Enter), cx);
            }
            self.list.index = i;
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

/// Copy through the terminal itself (OSC 52), for when no clipboard tool is around.
fn osc52(text: &str) {
    use std::io::Write;
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = text.as_bytes();
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    let _ = write!(std::io::stdout(), "\x1b]52;c;{out}\x07");
    let _ = std::io::stdout().flush();
}

// ---------- following ----------

pub struct Following {
    items: Vec<Followed>,
    list: ListState,
    syncing: bool,
}

impl Following {
    pub fn new(syncing: bool) -> Self {
        let mut f = Following { items: vec![], list: ListState::default(), syncing };
        f.refresh(None);
        f
    }
    pub fn refresh(&mut self, syncing: Option<bool>) {
        if let Some(s) = syncing {
            self.syncing = s;
        }
        self.items = library::following_load();
        self.list.clamp(self.items.len());
    }
}

impl Dialog for Following {
    fn width(&self) -> u16 {
        92
    }
    fn height(&self) -> Option<u16> {
        Some(34)
    }
    fn content_height(&self, _w: u16) -> u16 {
        30
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let n = library::total_new(&self.items);
        let mut spans = vec![Span::styled("Following", bold(t.text))];
        if self.syncing {
            spans.push(Span::styled("  checking for new videos…", fg(t.muted.over(t.bg, 0.6))));
        } else if n > 0 {
            spans.push(Span::styled(format!("  {n} new"), bold(t.primary)));
        }
        p.line(x, r.y, w, Line::from(spans), Align::Left);
        if self.items.is_empty() {
            p.text(x, r.y + 2, w, "You're not following anything yet.", bold(t.text));
            p.para(x, r.y + 4, w, vec![Span::styled(FOLLOW_EMPTY, fg(t.muted.over(t.bg, 0.6)))], 5);
            return r.y;
        }
        help_line(p, x, r.y + 2, w, &[("enter", "get new"), ("a", "get all new"), ("s", "sync now"), ("del", "unfollow")]);
        let width = self.items.iter().map(|f| f.title.chars().count()).max().unwrap_or(0).min(28);
        let row = |i: usize| {
            let f = &self.items[i];
            let new = f.new.len();
            let (state, style) = if !f.error.is_empty() {
                ("couldn't check".to_string(), fg(t.error))
            } else if new > 0 {
                (format!("{new} new"), bold(t.text))
            } else {
                (format!("up to date · {}", f.checked_text()), fg(t.muted.over(t.bg, 0.6)))
            };
            let title: String = f.title.chars().take(width).collect();
            Line::from(vec![
                Span::styled(if new > 0 { "● " } else { "○ " }, if new > 0 { bold(t.text) } else { fg(t.muted) }),
                Span::styled(super::draw::pad(&title, width), bold(t.text)),
                Span::raw("  "),
                Span::styled(super::draw::pad(&state, 24), style),
                Span::styled(f.choice().label(), fg(t.muted.over(t.bg, 0.6))),
            ])
        };
        framed_rows(p, Rect::new(x, r.y + 3, w, r.height.saturating_sub(3)), &self.list, self.items.len(), true, "f", row);
        r.y
    }
    fn key(&mut self, k: &KeyEvent, cx: &mut Cx) -> Out {
        if self.list.key(k, self.items.len(), None) {
            return Out::None;
        }
        match k.code {
            KeyCode::Esc => Out::Close(None),
            KeyCode::Enter => match self.items.get(self.list.index) {
                Some(f) if !f.new.is_empty() => Out::Close(Some(Res::GetNew(vec![f.url.clone()]))),
                _ => {
                    cx.toasts.info("Nothing new there yet.");
                    Out::None
                }
            },
            KeyCode::Char('a') => {
                let urls: Vec<String> = self.items.iter().filter(|f| !f.new.is_empty()).map(|f| f.url.clone()).collect();
                if urls.is_empty() {
                    cx.toasts.info("Nothing new yet.");
                    return Out::None;
                }
                Out::Close(Some(Res::GetNew(urls)))
            }
            KeyCode::Char('s') => {
                if self.syncing {
                    return Out::None;
                }
                self.syncing = true;
                Out::Main(Res::SyncNow)
            }
            KeyCode::Delete | KeyCode::Backspace => {
                if let Some(f) = self.items.get(self.list.index).cloned() {
                    library::unfollow(&f.url);
                    cx.toasts.info(&format!("Stopped following {}.", f.title));
                    self.refresh(None);
                }
                Out::None
            }
            _ => Out::None,
        }
    }
    fn click(&mut self, id: &str, cx: &mut Cx) -> Out {
        if let Some(i) = id.strip_prefix("f:").and_then(|i| i.parse().ok()) {
            if self.list.index == i {
                return self.key(&KeyEvent::from(KeyCode::Enter), cx);
            }
            self.list.index = i;
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

const FOLLOW_EMPTY: &str = "Load a channel or playlist (or any video from one) and press a on its card. Carrot then checks for new videos each time it starts, and saves them the way you chose.";

// ---------- picking playlist videos ----------

pub struct PlaylistPick {
    title: String,
    rows: Vec<(String, String)>,
    /// Each video's length in seconds, for the total.
    secs: Vec<f64>,
    truncated: Option<(usize, i64)>,
    selected: BTreeSet<usize>,
    list: ListState,
    latest: TextInput,
    focus: usize, // 0 list, 1 latest, 2 done, 3 cancel
}

impl PlaylistPick {
    pub fn new(pl: &crate::engine::probe::PlaylistInfo, selected: &BTreeSet<usize>) -> Self {
        let mut latest = TextInput::new("", "N");
        latest.digits_only = true;
        PlaylistPick {
            title: pl.title.clone(),
            rows: pl.entries.iter().map(|e| (e.title.clone(), e.duration_text())).collect(),
            secs: pl.entries.iter().map(|e| e.duration.map(|d| d as f64).unwrap_or(0.0)).collect(),
            truncated: if pl.truncated() { Some((pl.entries.len(), pl.total.unwrap_or(0))) } else { None },
            selected: selected.clone(),
            list: ListState::default(),
            latest,
            focus: 0,
        }
    }
    fn toggle(&mut self, i: usize) {
        if !self.selected.remove(&i) {
            self.selected.insert(i);
        }
    }
    fn latest_changed(&mut self) {
        if let Ok(n) = self.latest.value.parse::<usize>() {
            self.selected = (0..n.min(self.rows.len())).collect();
        }
    }
}

impl Dialog for PlaylistPick {
    fn width(&self) -> u16 {
        92
    }
    fn height(&self) -> Option<u16> {
        Some(34)
    }
    fn content_height(&self, _w: u16) -> u16 {
        30
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let dim = fg(t.muted.over(t.bg, 0.6));
        // Header: title on the left, the shortcuts on the right (a and n are clickable).
        let hint = [("a", " all", "all"), ("n", " none", "none"), ("space", " tick", "")];
        let hint_w: u16 = hint.iter().map(|(k, l, _)| (k.len() + l.len()) as u16).sum::<u16>() + 3 * (hint.len() as u16 - 1);
        let room = w.saturating_sub(hint_w + 2);
        let name = super::draw::cut(&self.title, room.saturating_sub(13) as usize);
        p.line(x, r.y, room, Line::from(vec![Span::styled("Pick videos", bold(t.text)), Span::styled(format!("  {name}"), fg(t.muted))]), Align::Left);
        let mut hx = x + w - hint_w;
        for (k, l, id) in hint {
            p.text(hx, r.y, k.len() as u16, k, bold(t.primary));
            p.text(hx + k.len() as u16, r.y, l.len() as u16, l, fg(t.muted));
            if !id.is_empty() {
                p.click(Rect::new(hx, r.y, (k.len() + l.len()) as u16, 1), id);
            }
            hx += (k.len() + l.len()) as u16 + 3;
        }
        // The table: a frame, a column header, then rows. Columns: tick, number, title, length.
        let frame = Rect::new(x, r.y + 2, w, r.height.saturating_sub(2 + 4));
        let focused = self.focus == 0;
        p.border(frame, true, if focused { t.primary } else { t.panel }, "", fg(t.panel));
        let num_w = self.rows.len().to_string().len().max(1);
        let len_w = self.rows.iter().map(|(_, d)| super::draw::width(d)).max().unwrap_or(4).max(6);
        // Inside the frame: 1 column of list indent and 1 of scrollbar.
        let inner_w = frame.width.saturating_sub(2) as usize;
        let title_w = inner_w.saturating_sub(1 + 3 + num_w + 2 + 2 + len_w + 2);
        let cols = |a: &str, b: &str, c: &str| format!("   {a:>num_w$}  {c:<title_w$}  {b:>len_w$}");
        p.text(frame.x + 2, frame.y + 1, inner_w as u16 - 1, &cols("#", "length", "title"), dim);
        let row = |i: usize| {
            let (title, dur) = &self.rows[i];
            let on = self.selected.contains(&i);
            let name = super::draw::pad(&super::draw::cut(title, title_w), title_w);
            Line::from(vec![
                Span::styled(if on { " ✓ " } else { " · " }, if on { bold(t.primary) } else { dim }),
                Span::styled(format!("{:>num_w$}  ", i + 1), dim),
                Span::styled(name, if on { fg(t.text) } else { dim }),
                Span::styled(format!("  {dur:>len_w$}"), fg(t.muted)),
            ])
        };
        self.list.draw_with(p, Rect::new(frame.x + 1, frame.y + 2, frame.width.saturating_sub(2), frame.height.saturating_sub(3)), self.rows.len(), focused, "e", row);
        // Under the table: the "first N" filter, then the count and the buttons on one row.
        let mut y = frame.bottom() + 1;
        p.text(x, y, 15, "Only the first", fg(t.muted));
        field(p, x + 15, y, 8, &self.latest, self.focus == 1, "latest");
        p.text(x + 25, y, w.saturating_sub(25), "videos · newest first on a channel", dim);
        y += 2;
        let total: f64 = self.selected.iter().filter_map(|&i| self.secs.get(i)).sum();
        let mut spans = vec![Span::styled(self.selected.len().to_string(), bold(t.text)), Span::styled(format!(" of {} picked", self.rows.len()), fg(t.text))];
        if total > 0.0 {
            spans.push(Span::styled(format!("  ·  {}", long_duration(total)), fg(t.muted)));
        }
        if let Some((n, all)) = self.truncated {
            spans.push(Span::styled(format!("  ·  first {n} of {all} listed"), dim));
        }
        p.line(x, y, w, Line::from(spans), Align::Left);
        let done_w = super::draw::width("  Done  ") as u16;
        let cancel_w = super::draw::width("  Cancel  ") as u16;
        let bx = (x + w).saturating_sub(done_w + 2 + cancel_w);
        chip(p, bx, y, "Cancel", self.focus == 3, false, "cancel");
        let done = if self.focus == 2 { Style::new().fg(t.bg.color()).bg(t.primary_l2.color()) } else { Style::new().fg(t.bg.color()).bg(t.primary.color()) };
        p.text(bx + cancel_w + 2, y, done_w, "  Done  ", done.add_modifier(Modifier::BOLD));
        p.click(Rect::new(bx + cancel_w + 2, y, done_w, 1), "go");
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        let done = || Out::Close(Some(Res::Picked(self.selected.clone())));
        match k.code {
            KeyCode::Esc => return Out::Close(None),
            KeyCode::Tab => {
                self.focus = (self.focus + 1) % 4;
                return Out::None;
            }
            KeyCode::BackTab => {
                self.focus = (self.focus + 3) % 4;
                return Out::None;
            }
            _ => {}
        }
        match self.focus {
            0 => {
                if self.list.key(k, self.rows.len(), None) {
                    return Out::None;
                }
                match k.code {
                    KeyCode::Char(' ') => self.toggle(self.list.index),
                    KeyCode::Char('a') => self.selected = (0..self.rows.len()).collect(),
                    KeyCode::Char('n') => self.selected.clear(),
                    KeyCode::Enter => return done(),
                    _ => {}
                }
            }
            1 => match self.latest.key(k) {
                Edit::Changed => self.latest_changed(),
                Edit::Submitted => return done(),
                _ => {}
            },
            2 if press(k) => return done(),
            3 if press(k) => return Out::Close(None),
            _ => {}
        }
        Out::None
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        match id {
            "go" => return Out::Close(Some(Res::Picked(self.selected.clone()))),
            "all" => self.selected = (0..self.rows.len()).collect(),
            "none" => self.selected.clear(),
            "cancel" => return Out::Close(None),
            "latest" => self.focus = 1,
            _ => {
                if let Some(i) = id.strip_prefix("e:").and_then(|i| i.parse().ok()) {
                    self.focus = 0;
                    self.list.index = i;
                    self.toggle(i);
                }
            }
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

// ---------- a video inside a mix or playlist ----------

/// A small question: just this video, or pick from the mix/playlist it came with?
pub struct ListAsk {
    mix: bool,
    focus: usize, // 0 just this video, 1 pick from the list
}

impl ListAsk {
    pub fn new(mix: bool) -> Self {
        ListAsk { mix, focus: 0 }
    }
    fn what(&self) -> &'static str {
        if self.mix { "mix" } else { "playlist" }
    }
}

impl Dialog for ListAsk {
    fn width(&self) -> u16 {
        62
    }
    fn content_height(&self, w: u16) -> u16 {
        2 + wrap(vec![Span::raw(self.body())], w as usize).len() as u16 + 1 + 3 + 2
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let mut y = r.y;
        p.text(x, y, w, &format!("This video is part of a {}", self.what()), bold(t.text));
        y += 2;
        y += p.para(x, y, w, vec![Span::styled(self.body(), fg(t.text))], 4);
        y += 1;
        let pick = format!("Pick from the {}", self.what());
        action_buttons(p, x, y, w, &[("Just this video", "one", self.focus == 0), (&pick, "all", self.focus == 1)], Some(self.focus));
        y += 4;
        p.text(x, y, w, "←→ choose · enter · esc cancels", fg(t.muted.over(t.bg, 0.6)));
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        match k.code {
            KeyCode::Esc => Out::Close(None),
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab | KeyCode::Up | KeyCode::Down => {
                self.focus = 1 - self.focus;
                Out::None
            }
            KeyCode::Enter | KeyCode::Char(' ') => Out::Close(Some(Res::WholeList(self.focus == 1))),
            _ => Out::None,
        }
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        match id {
            "one" => Out::Close(Some(Res::WholeList(false))),
            "all" => Out::Close(Some(Res::WholeList(true))),
            _ => Out::None,
        }
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

impl ListAsk {
    fn body(&self) -> String {
        format!("Download just this one, or open the {} and tick the videos you want? Everything starts ticked.", self.what())
    }
}

// ---------- supported sites ----------

/// What the search box leaves of the list, worked out when either changes.
#[derive(Default)]
struct SitesView {
    /// Places in `all`.
    rows: Vec<usize>,
    text: String,
    supported: bool,
    letters: BTreeSet<char>,
    broken: usize,
}

pub struct Sites {
    all: Option<Vec<(String, bool)>>,
    view: SitesView,
    search: TextInput,
    list: ListState,
    in_list: bool,
}

impl Sites {
    pub fn new(tx: &Sender<Msg>) -> Self {
        super::work(
            tx,
            || {
                let out = std::process::Command::new(deps::yt_dlp()).arg("--list-extractors").output();
                let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
                let mut works: std::collections::BTreeMap<String, bool> = Default::default();
                for line in text.lines() {
                    let line = line.trim();
                    if line.is_empty() || line == "generic" {
                        continue;
                    }
                    let broken = line.ends_with("(CURRENTLY BROKEN)");
                    let name = line.trim_end_matches("(CURRENTLY BROKEN)").trim().split(':').next().unwrap_or("").to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let e = works.entry(name).or_insert(false);
                    *e = *e || !broken;
                }
                let mut v: Vec<(String, bool)> = works.into_iter().collect();
                v.sort_by_key(|a| a.0.to_lowercase());
                v
            },
            Msg::Sites,
        );
        let mut s = Sites { all: None, view: SitesView::default(), search: TextInput::new("", "Search sites, or paste a link to check it"), list: ListState::default(), in_list: false };
        s.refresh();
        s
    }
    fn is_link(q: &str) -> bool {
        q.contains('/') || q.starts_with("http:") || q.starts_with("https:") || q.starts_with("www.")
    }
    /// The site names a link's domain points at: "www.youtube.com/..." → youtube.
    fn matches_link(all: &[(String, bool)], q: &str) -> Vec<usize> {
        let q = q.trim();
        let rest = q.split("://").last().unwrap_or(q);
        let host = rest.split('/').next().unwrap_or("").to_lowercase();
        let labels: Vec<&str> = host.split('.').filter(|l| !["www", "m", "com", "org", "net", "tv", "co", "uk", "io", "be"].contains(l)).collect();
        let which = |keep: &dyn Fn(&str) -> bool| (0..all.len()).filter(|&i| keep(&all[i].0)).collect::<Vec<_>>();
        let mut out = which(&|n| labels.iter().any(|l| n.to_lowercase() == *l));
        if out.is_empty() {
            out = which(&|n| labels.iter().any(|l| l.len() > 3 && n.to_lowercase().starts_with(l)));
        }
        if host.contains("youtu.be") {
            out.extend(which(&|n| n == "youtube"));
        }
        out
    }
    /// Work out `view` again, after the list arrives or the search changes.
    fn refresh(&mut self) {
        let q = self.search.value.trim();
        let Some(all) = &self.all else {
            self.view = SitesView { text: "Loading yt-dlp's site list…".into(), ..Default::default() };
            return;
        };
        let (rows, text, supported) = Self::matching(all, q);
        self.view = SitesView {
            letters: rows.iter().map(|&i| site_letter(&all[i].0)).collect(),
            broken: rows.iter().filter(|&&i| !all[i].1).count(),
            rows,
            text,
            supported,
        };
    }
    fn matching(all: &[(String, bool)], q: &str) -> (Vec<usize>, String, bool) {
        if Self::is_link(q) {
            let m = Self::matches_link(all, q);
            let found = !m.is_empty();
            let text = if found { format!("✓ Supported  by {}", all[m[0]].0) } else { "No dedicated support. Carrot Leaf will still try: many pages with a plain video work.".into() };
            return (m, text, found);
        }
        let low = q.to_lowercase();
        let rows: Vec<usize> = (0..all.len()).filter(|&i| low.is_empty() || all[i].0.to_lowercase().contains(&low)).collect();
        let text = if q.is_empty() {
            "Type to filter. Sites marked broken may not work right now.".to_string()
        } else if !rows.is_empty() {
            format!("{} match{}", group(rows.len()), if rows.len() != 1 { "es" } else { "" })
        } else {
            format!("No site called “{q}”. Paste a link to check it directly.")
        };
        (rows, text, false)
    }
}

fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The rail's letter for a site name: A–Z, or # for anything else.
fn site_letter(name: &str) -> char {
    match name.chars().next().map(|c| c.to_ascii_uppercase()) {
        Some(c) if c.is_ascii_uppercase() => c,
        _ => '#',
    }
}

const RAIL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ#";
/// Rail columns: letters sit in pairs so all 27 fit beside a short list.
const RAIL_W: u16 = 6;

impl Sites {
    /// Move the highlight to the first site under `letter`, if any.
    fn jump(&mut self, letter: char) -> bool {
        let all = self.all.as_deref().unwrap_or(&[]);
        match self.view.rows.iter().position(|&i| site_letter(&all[i].0) == letter) {
            Some(i) => {
                self.list.index = i;
                self.list.show_at_top();
                self.in_list = true;
                true
            }
            None => false,
        }
    }
}

impl Dialog for Sites {
    fn width(&self) -> u16 {
        74
    }
    fn height(&self) -> Option<u16> {
        Some(34)
    }
    fn content_height(&self, _w: u16) -> u16 {
        30
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let dim = fg(t.muted.over(t.bg, 0.6));
        let total = self.all.as_ref().map(|a| a.len()).unwrap_or(0);
        title(p, x, r.y, w, "Supported sites", &if total > 0 { format!("{} sites via yt-dlp", group(total)) } else { "via yt-dlp".into() });
        // Search box.
        let focused = !self.in_list;
        p.border(Rect::new(x, r.y + 2, w, 3), false, if focused { t.primary } else { t.panel }, "", fg(t.panel));
        p.text(x + 2, r.y + 3, 1, "⌕", bold(if focused { t.primary } else { t.muted }));
        self.search.draw(p, x + 4, r.y + 3, w.saturating_sub(6), t.bg, t.text, focused);
        p.click(Rect::new(x + 1, r.y + 3, w.saturating_sub(2), 1), "search");
        let all = self.all.as_deref().unwrap_or(&[]);
        let SitesView { rows, text, supported: ok, letters: present, broken: n_broken } = &self.view;
        let q = self.search.value.trim();
        let style = if Self::is_link(q) && *ok {
            bold(t.success)
        } else if Self::is_link(q) && self.all.is_some() {
            bold(t.warning)
        } else {
            dim
        };
        p.text(x, r.y + 5, w, text, style);
        // The A–Z rail: letters with sites in the list are clickable; the current one is solid.
        let list_y = r.y + 7;
        let list_h = r.height.saturating_sub(7 + 2);
        let current = rows.get(self.list.index).map(|&i| site_letter(&all[i].0));
        for (i, c) in RAIL.chars().enumerate() {
            let (cx, cy) = (x + (i as u16 % 2) * 3, list_y + 1 + i as u16 / 2);
            if cy >= list_y + list_h {
                break;
            }
            let style = if Some(c) == current {
                Style::new().fg(t.bg.color()).bg(t.primary.color()).add_modifier(Modifier::BOLD)
            } else if present.contains(&c) {
                fg(t.text)
            } else {
                fg(t.muted.over(t.bg, 0.35))
            };
            p.text(cx, cy, 3, &format!(" {c} "), style);
            if present.contains(&c) {
                p.click(Rect::new(cx, cy, 3, 1), format!("rail:{c}"));
            }
        }
        let broken = fg(t.error);
        let row = |i: usize| {
            let (n, ok) = &all[rows[i]];
            let mut spans = vec![Span::styled(n.clone(), fg(t.text))];
            if !ok {
                spans.push(Span::styled("  ● broken", broken));
            }
            Line::from(spans)
        };
        framed_rows(p, Rect::new(x + RAIL_W + 1, list_y, w.saturating_sub(RAIL_W + 1), list_h), &self.list, rows.len(), self.in_list, "s", row);
        // Footer.
        let fy = list_y + list_h + 1;
        p.text(x, fy, w, "↑↓ move · a–z jump · tab search · esc close", dim);
        if *n_broken > 0 {
            let note = format!("{n_broken} marked broken");
            let nw = super::draw::width(&note) as u16;
            p.text((x + w).saturating_sub(nw), fy, nw, &note, dim);
        }
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        match k.code {
            KeyCode::Esc => return Out::Close(None),
            KeyCode::Tab | KeyCode::BackTab => {
                self.in_list = !self.in_list;
                return Out::None;
            }
            _ => {}
        }
        let n = self.view.rows.len();
        if self.in_list {
            if let KeyCode::Char(c) = k.code {
                let c = c.to_ascii_uppercase();
                if RAIL.contains(c) {
                    self.jump(c);
                    return Out::None;
                }
            }
            self.list.key(k, n, None);
        } else if !self.list.key(k, n, None) && self.search.key(k) == Edit::Changed {
            self.refresh();
            self.list = ListState::default();
        }
        Out::None
    }
    fn paste(&mut self, text: &str, _cx: &mut Cx) -> Out {
        self.in_list = false;
        self.search.insert(text.trim());
        self.refresh();
        self.list = ListState::default();
        Out::None
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        if id == "search" {
            self.in_list = false;
        } else if let Some(c) = id.strip_prefix("rail:").and_then(|c| c.chars().next()) {
            self.jump(c);
        } else if let Some(i) = id.strip_prefix("s:").and_then(|i| i.parse().ok()) {
            self.in_list = true;
            self.list.index = i;
        }
        Out::None
    }
    fn msg(&mut self, m: Msg, _cx: &mut Cx) -> Option<Msg> {
        let Msg::Sites(v) = m else { return Some(m) };
        self.all = Some(v);
        self.refresh();
        None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

// ---------- search what was said ----------

const CONTEXT: usize = 4;
const CLIP_AROUND: f64 = 15.0;

pub struct Search {
    library: Option<Vec<Transcript>>,
    hits: Vec<Hit>,
    input: TextInput,
    list: ListState,
    in_list: bool,
}

impl Search {
    pub fn new(tx: &Sender<Msg>) -> Self {
        super::work(tx, transcripts::load_all, Msg::Transcripts);
        Search { library: None, hits: vec![], input: TextInput::new("", "Words in any order, or \"an exact phrase\""), list: ListState::default(), in_list: false }
    }
    fn search(&mut self) {
        self.hits = transcripts::search(&self.input.value, self.library.as_deref().unwrap_or(&[]), 200);
        self.list = ListState::default();
    }
    fn current(&self) -> Option<(&Transcript, &Hit)> {
        let hit = self.hits.get(self.list.index)?;
        Some((&self.library.as_ref()?[hit.transcript], hit))
    }
    fn existing(&self, cx: &mut Cx) -> Option<(String, f64)> {
        let Some((tr, hit)) = self.current() else {
            cx.toasts.bell();
            return None;
        };
        if !std::path::Path::new(&tr.path).exists() {
            cx.toasts.warn("That file has been moved or deleted.");
            return None;
        }
        Some((tr.path.clone(), tr.cues[hit.index].start))
    }
}

impl Dialog for Search {
    fn width(&self) -> u16 {
        110
    }
    fn height(&self) -> Option<u16> {
        Some(40)
    }
    fn content_height(&self, _w: u16) -> u16 {
        36
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        let dim = fg(t.muted.over(t.bg, 0.6));
        p.text(x, r.y, w, "Search what was said", bold(t.text));
        field(p, x, r.y + 2, w, &self.input, !self.in_list, "input");
        help_line(p, x, r.y + 3, w, &[("enter", "play from there"), ("c", "clip 30s around it"), ("o", "show in folder")]);
        let n = self.library.as_ref().map(|l| l.len()).unwrap_or(0);
        let status = if self.library.is_none() {
            "Loading…".to_string()
        } else if n == 0 {
            "Nothing to search yet. Videos you download from now on are added, as long as they have captions (most YouTube videos do).".into()
        } else if self.input.value.trim().is_empty() {
            format!("Searching {n} video{}.", if n != 1 { "s" } else { "" })
        } else if self.hits.is_empty() {
            format!("Not said in any of your {n} videos.")
        } else {
            // Hits come grouped by video.
            let videos = self.hits.chunk_by(|a, b| a.transcript == b.transcript).count();
            format!("{} moment{} in {videos} video{}.", self.hits.len(), if self.hits.len() != 1 { "s" } else { "" }, if videos != 1 { "s" } else { "" })
        };
        let bottom = r.y + r.height;
        p.para(x, bottom.saturating_sub(2), w, vec![Span::styled(status, dim)], 2);
        if self.hits.is_empty() {
            return r.y;
        }
        let lib = self.library.as_ref().unwrap();
        let ph = bottom.saturating_sub(2).saturating_sub(r.y + 5);
        let lw = w * 2 / 5;
        let row = |i: usize| {
            let h = &self.hits[i];
            let tr = &lib[h.transcript];
            Line::from(vec![Span::styled(format!("{:>7}", time_text(Some(tr.cues[h.index].start))), bold(t.text)), Span::raw("  "), Span::styled(tr.title.clone(), fg(t.text))])
        };
        framed_rows(p, Rect::new(x, r.y + 5, lw, ph), &self.list, self.hits.len(), self.in_list, "hit", row);
        // The transcript around the hit.
        if let Some((tr, hit)) = self.current() {
            let cx = x + lw + 2;
            let cw = w.saturating_sub(lw + 2);
            let mut y = r.y + 5;
            y += p.para(cx, y, cw, vec![Span::styled(tr.title.clone(), bold(t.text))], 2) + 1;
            let words = transcripts::needles(&self.input.value);
            let lo = hit.index.saturating_sub(CONTEXT);
            let hi = (hit.index + CONTEXT + 1).min(tr.cues.len());
            for i in lo..hi {
                let cue = &tr.cues[i];
                let here = i == hit.index;
                let mut spans = vec![Span::styled(format!("{:>7}  ", time_text(Some(cue.start))), if here { bold(t.text) } else { dim })];
                if here {
                    spans.extend(highlight(&cue.text, &words, fg(t.text), bold(t.text).add_modifier(Modifier::REVERSED)));
                } else {
                    spans.push(Span::styled(cue.text.clone(), dim));
                }
                let lines = wrap(spans, cw as usize);
                for l in lines {
                    if y >= bottom.saturating_sub(2) {
                        break;
                    }
                    p.line(cx, y, cw, l, Align::Left);
                    y += 1;
                }
            }
        }
        r.y
    }
    fn key(&mut self, k: &KeyEvent, cx: &mut Cx) -> Out {
        match k.code {
            KeyCode::Esc => return Out::Close(None),
            KeyCode::Tab | KeyCode::BackTab => {
                self.in_list = !self.in_list && !self.hits.is_empty();
                return Out::None;
            }
            _ => {}
        }
        if !self.in_list {
            match self.input.key(k) {
                Edit::Changed => self.search(),
                Edit::Submitted => self.in_list = !self.hits.is_empty(),
                Edit::Ignored => {
                    self.list.key(k, self.hits.len(), None);
                }
                Edit::None => {}
            }
            return Out::None;
        }
        if self.list.key(k, self.hits.len(), None) {
            return Out::None;
        }
        match k.code {
            KeyCode::Enter => {
                if let Some((path, at)) = self.existing(cx) {
                    if !desktop::play_at(&path, at) {
                        cx.toasts.info(&format!("Opened it. Skip to {}.", time_text(Some(at))));
                    }
                }
            }
            KeyCode::Char('c') => {
                if let Some((path, at)) = self.existing(cx) {
                    return Out::Close(Some(Res::ClipFile(path, (at - CLIP_AROUND).max(0.0), at + CLIP_AROUND)));
                }
            }
            KeyCode::Char('o') => {
                if let Some((path, _)) = self.existing(cx) {
                    desktop::reveal(&path);
                }
            }
            _ => {}
        }
        Out::None
    }
    fn paste(&mut self, text: &str, _cx: &mut Cx) -> Out {
        self.in_list = false;
        self.input.insert(text.trim());
        self.search();
        Out::None
    }
    fn click(&mut self, id: &str, cx: &mut Cx) -> Out {
        if id == "input" {
            self.in_list = false;
        } else if let Some(i) = id.strip_prefix("hit:").and_then(|i| i.parse().ok()) {
            self.in_list = true;
            if self.list.index == i {
                return self.key(&KeyEvent::from(KeyCode::Enter), cx);
            }
            self.list.index = i;
        }
        Out::None
    }
    fn msg(&mut self, m: Msg, _cx: &mut Cx) -> Option<Msg> {
        let Msg::Transcripts(lib) = m else { return Some(m) };
        self.library = Some(lib);
        self.search();
        None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

/// `text` with every case-insensitive occurrence of `words` in `hi`.
fn highlight(text: &str, words: &[String], normal: Style, hi: Style) -> Vec<Span<'static>> {
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return vec![Span::styled(text.to_string(), normal)];
    }
    let mut marks = vec![false; text.len()];
    for w in words.iter().filter(|w| !w.is_empty()) {
        let w = w.to_lowercase();
        let mut from = 0;
        while let Some(i) = lower[from..].find(&w) {
            let s = from + i;
            for m in marks.iter_mut().skip(s).take(w.len()) {
                *m = true;
            }
            from = s + w.len().max(1);
        }
    }
    let mut out = vec![];
    let mut cur = String::new();
    let mut cur_on = false;
    for (i, ch) in text.char_indices() {
        let on = marks[i];
        if on != cur_on && !cur.is_empty() {
            out.push(Span::styled(std::mem::take(&mut cur), if cur_on { hi } else { normal }));
        }
        cur_on = on;
        cur.push(ch);
    }
    if !cur.is_empty() {
        out.push(Span::styled(cur, if cur_on { hi } else { normal }));
    }
    out
}

// ---------- themes ----------

pub struct Themes {
    list: ListState,
}

impl Themes {
    pub fn new(current: &str) -> Self {
        Themes { list: ListState::new(theme::themes().iter().position(|t| t.name == current).unwrap_or(0)) }
    }
}

impl Dialog for Themes {
    fn width(&self) -> u16 {
        100
    }
    fn content_height(&self, _w: u16) -> u16 {
        2 + PREVIEW_H + 2
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        title(p, r.x, r.y, r.width, "Themes", "");
        let list_w = 30.min(r.width / 2);
        let n = theme::themes().len() as u16;
        let rows = theme::themes()
            .iter()
            .map(|th| Line::from(vec![Span::styled("■ ", fg(th.primary)), Span::styled(th.label.to_string(), fg(t.text)), Span::styled(if th.dark { "" } else { "  light" }, fg(t.muted))]))
            .collect();
        framed_list(p, Rect::new(r.x, r.y + 2, list_w, n + 2), &self.list, rows, true, "th");
        // The app already wears the highlighted theme, so the preview just draws in it.
        let px = r.x + list_w + 2;
        preview(p, Rect::new(px, r.y + 2, r.width.saturating_sub(list_w + 2), PREVIEW_H));
        p.text(r.x, r.y + 2 + PREVIEW_H + 1, r.width, "↑↓ try · enter keeps · esc goes back", fg(t.muted.over(t.bg, 0.6)));
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        match k.code {
            KeyCode::Esc => Out::Close(None),
            KeyCode::Enter => Out::Close(Some(Res::Theme(theme::themes()[self.list.index].name.into()))),
            _ => {
                if self.list.key(k, theme::themes().len(), None) {
                    return Out::Main(Res::Theme(theme::themes()[self.list.index].name.into()));
                }
                Out::None
            }
        }
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        if let Some(i) = id.strip_prefix("th:").and_then(|i| i.parse::<usize>().ok()) {
            if i == self.list.index {
                return Out::Close(Some(Res::Theme(theme::themes()[i].name.into())));
            }
            self.list.index = i;
            return Out::Main(Res::Theme(theme::themes()[i].name.into()));
        }
        Out::None
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

const PREVIEW_H: u16 = 21;

/// `13 h 05 m`, or `22 min` under an hour.
fn long_duration(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    if m >= 60 { format!("{} h {:02} m", m / 60, m % 60) } else { format!("{m} min") }
}

/// A small sample of the main screen in the current theme: logo, tabs, link box, a
/// progress bar, the palette and the theme's line style.
fn preview(p: &mut Painter, r: Rect) {
    let t = p.t;
    if r.width < 36 {
        return;
    }
    p.border(r, true, t.panel_l1, "preview", fg(t.muted));
    let (x, w) = (r.x + 3, r.width - 6);
    let mut y = r.y + 2;
    // Logo.
    for line in super::logo::render(w as usize, &super::mascot::logo_shades(t), super::mascot::logo_shadow(t)) {
        p.line(x, y, w, line, Align::Center);
        y += 1;
    }
    y += 1;
    // Tabs.
    let mut tx = x;
    for (label, active) in [("Download", true), ("Convert files", false)] {
        let text = match (t.look.tabs, active) {
            (theme::TabStyle::Bracket, true) => format!("[ {label} ]"),
            (theme::TabStyle::Bracket, false) => format!("  {label}  "),
            _ => format!(" {label} "),
        };
        let tw = super::draw::width(&text) as u16;
        let style = match (t.look.tabs, active) {
            (_, false) => fg(t.muted),
            (theme::TabStyle::Chip, true) => Style::new().fg(t.bg.color()).bg(t.primary.color()).add_modifier(Modifier::BOLD),
            (_, true) => bold(t.primary),
        };
        p.text(tx, y, tw, &text, style);
        if active && t.look.tabs == theme::TabStyle::Underline {
            p.text(tx, y + 1, tw, &"▔".repeat(tw as usize), fg(t.primary));
        }
        tx += tw + 2;
    }
    y += 2;
    // Link box.
    p.border(Rect::new(x, y, w, 3), false, t.primary, "url", bold(t.primary));
    p.text(x + 2, y + 1, 1, t.look.prompt, bold(t.primary));
    p.text(x + 4, y + 1, w.saturating_sub(6), "https://youtu.be/…", fg(t.muted));
    y += 4;
    // Progress.
    let bar_w = w.saturating_sub(6);
    super::widgets::block_bar(p, x, y, bar_w, Some(0.64), t.primary, t.panel);
    p.text(x + bar_w + 1, y, 5, " 64%", fg(t.text));
    y += 2;
    // Palette and style.
    let mut cx = x;
    for (c, name) in [(t.primary, "primary"), (t.accent, "accent"), (t.success, "done"), (t.warning, "warning"), (t.error, "error")] {
        p.text(cx, y, 2, "■", fg(c));
        p.text(cx + 2, y, 8, name, fg(t.muted));
        cx += 2 + name.len() as u16 + 2;
    }
    y += 1;
    let style = format!("{} lines · {} · {}", t.look.frame.name(), t.look.tabs.name(), t.look.logo.name());
    p.text(x, y, w, &style, fg(t.muted.over(t.bg, 0.6)));
}

// ---------- YouTube search ----------

static YT_SEARCH_TOKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub struct YouTubeSearch {
    token: u64,
    query: String,
    hits: Option<Result<Vec<crate::engine::probe::SearchHit>, String>>,
    list: ListState,
}

impl YouTubeSearch {
    pub fn new(query: String, cookies_browser: String, tx: &Sender<Msg>) -> Self {
        let token = YT_SEARCH_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let q = query.clone();
        super::work(
            tx,
            move || crate::engine::probe::search_youtube(&q, &cookies_browser, 10),
            move |result| Msg::SearchHits { token, result },
        );
        YouTubeSearch { token, query, hits: None, list: ListState::default() }
    }
    fn pick(&self) -> Out {
        if let Some(Ok(hits)) = &self.hits {
            if let Some(h) = hits.get(self.list.index) {
                return Out::Close(Some(Res::OpenUrl(h.url.clone())));
            }
        }
        Out::None
    }
}

impl Dialog for YouTubeSearch {
    fn width(&self) -> u16 {
        84
    }
    fn height(&self) -> Option<u16> {
        Some(22)
    }
    fn content_height(&self, _w: u16) -> u16 {
        18
    }
    fn animating(&self) -> bool {
        self.hits.is_none()
    }
    fn draw(&self, p: &mut Painter, r: Rect) -> u16 {
        let t = p.t;
        let (x, w) = (r.x, r.width);
        title(p, x, r.y, w, "YouTube search", &format!("“{}”", self.query));
        let body = Rect::new(x, r.y + 2, w, r.height.saturating_sub(4));
        match &self.hits {
            None => {
                loading_dots(p, x, body.y + 1);
                p.text(x + 8, body.y + 1, w.saturating_sub(8), "Searching YouTube…", fg(t.muted));
            }
            Some(Err(e)) => {
                p.para(x, body.y + 1, w, vec![Span::styled(format!("✗ {e}"), bold(t.error))], 4);
            }
            Some(Ok(hits)) => {
                let dur_w = 8usize;
                let chan_w = 20usize.min(w as usize / 4);
                let title_w = (w as usize).saturating_sub(dur_w + chan_w + 8);
                let rows: Vec<Line<'static>> = hits
                    .iter()
                    .map(|h| {
                        let title = super::draw::pad(&super::draw::cut(&h.title, title_w), title_w);
                        let chan = super::draw::pad(&super::draw::cut(&h.channel, chan_w), chan_w);
                        let dur = format!("{:>dur_w$}", h.duration_text());
                        Line::from(vec![
                            Span::styled(title, fg(t.text)),
                            Span::raw("  "),
                            Span::styled(chan, fg(t.muted)),
                            Span::raw("  "),
                            Span::styled(dur, fg(t.muted.over(t.bg, 0.7))),
                        ])
                    })
                    .collect();
                framed_list(p, body, &self.list, rows, true, "yt");
            }
        }
        help_line(p, x, r.bottom().saturating_sub(1), w, &[("enter", "load video"), ("esc", "close")]);
        r.y
    }
    fn key(&mut self, k: &KeyEvent, _cx: &mut Cx) -> Out {
        if k.code == KeyCode::Esc {
            return Out::Close(None);
        }
        let len = self.hits.as_ref().and_then(|r| r.as_ref().ok()).map(|v| v.len()).unwrap_or(0);
        if self.list.key(k, len, None) {
            return Out::None;
        }
        if k.code == KeyCode::Enter {
            return self.pick();
        }
        Out::None
    }
    fn click(&mut self, id: &str, _cx: &mut Cx) -> Out {
        if let Some(i) = id.strip_prefix("yt:").and_then(|s| s.parse().ok()) {
            if self.list.index == i {
                return self.pick();
            }
            self.list.index = i;
        }
        Out::None
    }
    fn msg(&mut self, m: Msg, _cx: &mut Cx) -> Option<Msg> {
        match m {
            Msg::SearchHits { token, result } if token == self.token => {
                self.hits = Some(result);
                self.list = ListState::default();
                None
            }
            m => Some(m),
        }
    }
    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

#[allow(dead_code)]
fn _unused(p: &mut Painter, r: Rect) {
    panel(p, r, "", false);
    let _ = inner(r);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;

    #[test]
    fn settings_dialog_renders_clean_two_column_grid() {
        let mut s = Settings::default();
        s.download_dir = "/home/me/Downloads".into();
        let d = SettingsDialog::new(&s);
        let area = Rect::new(0, 0, 90, 42);
        let mut buf = Buffer::empty(area);
        let mut clicks = vec![];
        super::super::draw_dialog(&mut buf, theme::by_name("carrot"), &mut clicks, 0, area, &d);

        let lines: Vec<String> = (0..area.height)
            .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect();
        let rendered = lines.join("\n");
        assert!(rendered.contains("Settings"));
        assert!(rendered.contains("esc to close"));
        assert!(rendered.contains("Save to"));
        assert!(rendered.contains("Filename"));
        assert!(rendered.contains("Downloads run"));
        assert!(rendered.contains("Quick / limit"));
        assert!(rendered.contains("Options"));
        assert!(rendered.contains("Browser cookies"));
        assert!(rendered.contains("Keychain prompt."));
        assert!(rendered.contains("Save"));
        assert!(rendered.contains("Cancel"));
        // Verify exact content height: Save/Cancel row should sit cleanly on the last content row.
        let save_row = lines.iter().position(|l| l.contains("Save") && l.contains("Cancel")).unwrap();
        let bottom_border = lines.iter().rposition(|l| l.contains('╰') || l.contains('└')).unwrap();
        assert_eq!(bottom_border - save_row, 2, "expected 1 blank padding row below Save/Cancel:\n{rendered}");
    }

    #[test]
    fn settings_browse_pushes_modal_without_resizing() {
        let mut d = SettingsDialog::new(&Settings::default());
        let h_before = d.content_height(76);
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut toasts = super::super::widgets::Toasts::default();
        let mut cx = Cx { tx: &tx, toasts: &mut toasts };

        let out = d.click("browse", &mut cx);
        assert!(matches!(out, Out::Push(_)), "Browse should push a child modal");
        assert_eq!(d.content_height(76), h_before, "Settings dialog height must not change");

        let _ = d.child(Res::File(PathBuf::from("/tmp/videos")), &mut cx);
        assert_eq!(d.folder.value, "/tmp/videos");
    }

    #[test]
    fn settings_dropdowns_open_overlay_and_select_items() {
        let mut d = SettingsDialog::new(&Settings::default());
        let h_before = d.content_height(76);
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut toasts = super::super::widgets::Toasts::default();
        let mut cx = Cx { tx: &tx, toasts: &mut toasts };

        // Click parallel dropdown to open popover menu.
        assert!(matches!(d.click("parallel", &mut cx), Out::None));
        assert_eq!(d.open, Some(Dropdown::Parallel));
        assert_eq!(d.content_height(76), h_before);

        // Render with popover open and verify options + upward arrow appear.
        let area = Rect::new(0, 0, 90, 36);
        let mut buf = Buffer::empty(area);
        let mut clicks = vec![];
        super::super::draw_dialog(&mut buf, theme::by_name("carrot"), &mut clicks, 0, area, &d);
        let rendered: String = (0..area.height)
            .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("▲"));
        assert!(rendered.contains("3 at once"));
        assert!(clicks.iter().any(|(_, id)| id == "dd:2"));

        // Click option 2 ("3 at once") commits and closes popover.
        let _ = d.click("dd:2", &mut cx);
        assert_eq!(d.open, None);
        assert_eq!(d.parallel, 2);

        // Open cookies dropdown via click, Esc closes menu only (not Settings).
        let _ = d.click("cookies", &mut cx);
        assert_eq!(d.open, Some(Dropdown::Cookies));
        assert!(matches!(d.key(&KeyEvent::from(KeyCode::Esc), &mut cx), Out::None));
        assert_eq!(d.open, None);

        // Open cookies via Enter, move down to Chrome, commit with Enter.
        let _ = d.key(&KeyEvent::from(KeyCode::Enter), &mut cx);
        assert_eq!(d.open, Some(Dropdown::Cookies));
        let _ = d.key(&KeyEvent::from(KeyCode::Down), &mut cx);
        let _ = d.key(&KeyEvent::from(KeyCode::Enter), &mut cx);
        assert_eq!(d.open, None);
        assert_eq!(d.cookie_label(), "Chrome");
    }
}
