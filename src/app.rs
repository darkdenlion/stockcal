use crate::config;
use crate::model::*;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    List,
    History,
    Detail,
    Search,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
}

pub struct App {
    // Navigation
    pub screen: Screen,
    pub prev_screen: Screen,
    pub input_mode: InputMode,
    pub should_quit: bool,
    pub status_message: Option<(String, Instant)>,

    // Theme
    pub theme_name: ThemeName,
    pub theme: Theme,

    // Events list
    pub all_events: Vec<CalendarEvent>,
    pub filtered_events: Vec<CalendarEvent>,
    pub list_selected: usize,
    pub event_filter: EventFilter,

    // Stock details
    pub stock_details: Vec<StockDetail>,
    pub selected_detail: Option<StockDetail>,
    pub detail_scroll: usize,
    pub detail_loading: bool,

    // Earnings history
    pub history_records: Vec<EarningsRecord>,
    pub history_selected: usize,
    pub history_symbol: String,

    // Search
    pub search_input: String,
    pub search_results: Vec<SearchQuote>,
    pub search_selected: usize,
    pub search_loading: bool,

    // Watchlist
    pub watchlist: Vec<String>,

    // Loading
    pub loading: bool,
    pub last_fetch_time: Option<Instant>,
    pub refresh_interval: Duration,

}

impl App {
    pub fn new(watchlist: Vec<String>) -> Self {
        Self {
            screen: Screen::List,
            prev_screen: Screen::List,
            input_mode: InputMode::Normal,
            should_quit: false,
            status_message: None,

            theme_name: ThemeName::Dark,
            theme: Theme::from_name(ThemeName::Dark),

            all_events: Vec::new(),
            filtered_events: Vec::new(),
            list_selected: 0,
            event_filter: EventFilter::All,

            stock_details: Vec::new(),
            selected_detail: None,
            detail_scroll: 0,
            detail_loading: false,

            history_records: Vec::new(),
            history_selected: 0,
            history_symbol: String::new(),

            search_input: String::new(),
            search_results: Vec::new(),
            search_selected: 0,
            search_loading: false,

            watchlist,
            loading: false,
            last_fetch_time: None,
            refresh_interval: Duration::from_secs(300),
        }
    }

    pub fn set_status(&mut self, msg: &str) {
        self.status_message = Some((msg.to_string(), Instant::now()));
    }

    pub fn status_text(&self) -> &str {
        if let Some((ref msg, ref time)) = self.status_message {
            if time.elapsed() < Duration::from_secs(5) {
                return msg;
            }
        }
        ""
    }

    pub fn go_to(&mut self, screen: Screen) {
        self.prev_screen = self.screen;
        self.screen = screen;
    }

    pub fn go_back(&mut self) {
        if self.screen == Screen::List {
            self.should_quit = true;
        } else {
            self.screen = self.prev_screen;
            self.input_mode = InputMode::Normal;
        }
    }

    // ── Event filtering ──

    pub fn apply_event_filter(&mut self) {
        self.filtered_events = self
            .all_events
            .iter()
            .filter(|e| match self.event_filter {
                EventFilter::All => true,
                EventFilter::Earnings => e.event_type == EventType::Earnings,
                EventFilter::Dividends => matches!(
                    e.event_type,
                    EventType::ExDividend | EventType::DividendPayment
                ),
            })
            .cloned()
            .collect();
        if self.list_selected >= self.filtered_events.len() {
            self.list_selected = self.filtered_events.len().saturating_sub(1);
        }
    }

    pub fn cycle_filter(&mut self) {
        self.event_filter = self.event_filter.next();
        self.apply_event_filter();
        self.set_status(&format!("Filter: {}", self.event_filter.label()));
    }

    // ── List navigation ──

    pub fn list_next(&mut self) {
        if !self.filtered_events.is_empty() {
            self.list_selected = (self.list_selected + 1).min(self.filtered_events.len() - 1);
        }
    }

    pub fn list_prev(&mut self) {
        self.list_selected = self.list_selected.saturating_sub(1);
    }

    pub fn list_top(&mut self) {
        self.list_selected = 0;
    }

    pub fn list_bottom(&mut self) {
        if !self.filtered_events.is_empty() {
            self.list_selected = self.filtered_events.len() - 1;
        }
    }

    // ── Watchlist ──

    pub fn add_to_watchlist(&mut self, symbol: &str) {
        let sym = symbol.to_uppercase();
        if !self.watchlist.contains(&sym) {
            self.watchlist.push(sym.clone());
            self.save_watchlist();
            self.set_status(&format!("Added {}", sym));
        }
    }

    pub fn remove_selected_from_watchlist(&mut self) {
        if let Some(evt) = self.filtered_events.get(self.list_selected) {
            let sym = evt.symbol.clone();
            self.watchlist.retain(|s| s != &sym);
            self.all_events.retain(|e| e.symbol != sym);
            self.stock_details.retain(|d| d.symbol != sym);
            self.apply_event_filter();
            self.save_watchlist();
            self.set_status(&format!("Removed {}", sym));
        }
    }

    pub fn save_watchlist(&self) {
        config::save_watchlist(&WatchlistFile {
            symbols: self.watchlist.clone(),
        });
    }

    // ── Theme ──

    pub fn cycle_theme(&mut self) {
        self.theme_name = self.theme_name.next();
        self.theme = Theme::from_name(self.theme_name);
        self.set_status(&format!("Theme: {}", self.theme_name.label()));
    }

    // ── Refresh info ──

    pub fn fetch_age_str(&self) -> String {
        match self.last_fetch_time {
            Some(t) => {
                let secs = t.elapsed().as_secs();
                if secs < 60 {
                    format!("{}s ago", secs)
                } else if secs < 3600 {
                    format!("{}m ago", secs / 60)
                } else {
                    format!("{}h ago", secs / 3600)
                }
            }
            None => "N/A".to_string(),
        }
    }
}
