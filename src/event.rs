use crate::api::{self, SharedAuth};
use crate::app::*;
use crate::model::*;
use crate::ui;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub enum AppEvent {
    CalendarData(Vec<CalendarEvent>, Vec<StockDetail>),
    DetailData(Box<StockDetail>),
    SearchResults(Vec<SearchQuote>),
    ExchangeTickers(Vec<String>),
    Error(String),
}

pub fn run_event_loop(
    terminal: &mut ratatui::Terminal<ratatui::prelude::CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) {
    let rt = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");
    let (tx, rx) = mpsc::channel::<AppEvent>();
    let auth = api::new_shared_auth();

    // Load top 30 IDX tickers on startup
    app.loading = true;
    app.set_status("Loading IDX top 30...");
    {
        let tx2 = tx.clone();
        let auth2 = auth.clone();
        rt.spawn(async move {
            match api::fetch_exchange_tickers("id", 30, &auth2).await {
                Ok(tickers) => {
                    tx2.send(AppEvent::ExchangeTickers(tickers)).ok();
                }
                Err(e) => {
                    tx2.send(AppEvent::Error(format!("IDX load: {}", e))).ok();
                }
            }
        });
    }

    let mut last_refresh = Instant::now();
    let mut search_debounce: Option<Instant> = None;
    let mut last_search_query = String::new();

    loop {
        terminal.draw(|f| ui::draw(f, app)).ok();

        // Drain async results
        while let Ok(evt) = rx.try_recv() {
            match evt {
                AppEvent::CalendarData(events, details) => {
                    app.all_events = events;
                    app.stock_details = details;
                    app.apply_event_filter();
                    app.loading = false;
                    app.last_fetch_time = Some(Instant::now());
                    app.set_status(&format!("{} events loaded", app.all_events.len()));
                }
                AppEvent::DetailData(detail) => {
                    app.history_records = detail.earnings_history.clone();
                    app.history_symbol = detail.symbol.clone();
                    app.selected_detail = Some(*detail);
                    app.detail_loading = false;
                    app.detail_scroll = 0;
                }
                AppEvent::SearchResults(results) => {
                    app.search_results = results;
                    app.search_loading = false;
                    app.search_selected = 0;
                }
                AppEvent::ExchangeTickers(tickers) => {
                    let count = tickers.len();
                    app.watchlist = tickers;
                    app.save_watchlist();
                    app.set_status(&format!("{} IDX tickers loaded, fetching events...", count));
                    app.loading = true;
                    spawn_load_all(&rt, &tx, &auth, &app.watchlist);
                }
                AppEvent::Error(msg) => {
                    app.set_status(&msg);
                    app.loading = false;
                    app.detail_loading = false;
                    app.search_loading = false;
                }
            }
        }

        // Search debounce
        if let Some(debounce_time) = search_debounce {
            if debounce_time.elapsed() >= Duration::from_millis(300)
                && app.search_input.len() >= 2
                && app.search_input != last_search_query
            {
                search_debounce = None;
                last_search_query = app.search_input.clone();
                app.search_loading = true;
                let query = app.search_input.clone();
                let tx2 = tx.clone();
                let auth2 = auth.clone();
                rt.spawn(async move {
                    match api::search_tickers(&query, &auth2).await {
                        Ok(results) => {
                            tx2.send(AppEvent::SearchResults(results)).ok();
                        }
                        Err(e) => {
                            tx2.send(AppEvent::Error(format!("Search: {}", e))).ok();
                        }
                    }
                });
            }
        }

        // Auto-refresh
        if last_refresh.elapsed() >= app.refresh_interval
            && !app.loading
            && !app.watchlist.is_empty()
        {
            app.loading = true;
            spawn_load_all(&rt, &tx, &auth, &app.watchlist);
            last_refresh = Instant::now();
        }

        // Poll keyboard
        if event::poll(Duration::from_millis(50)).unwrap_or(false) {
            if let Ok(Event::Key(key)) = event::read() {
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && key.code == KeyCode::Char('c')
                {
                    app.should_quit = true;
                }

                match app.screen {
                    Screen::List => {
                        handle_list_key(app, key.code, &rt, &tx, &auth);
                    }
                    Screen::History => {
                        handle_history_key(app, key.code);
                    }
                    Screen::Detail => {
                        handle_detail_key(app, key.code);
                    }
                    Screen::Search => {
                        handle_search_key(
                            app,
                            key.code,
                            &rt,
                            &tx,
                            &auth,
                            &mut search_debounce,
                            &mut last_search_query,
                        );
                    }
                    Screen::Help => {
                        handle_help_key(app, key.code);
                    }
                }
            }
        }

        if app.should_quit {
            break;
        }
    }
}

fn handle_list_key(
    app: &mut App,
    key: KeyCode,
    rt: &tokio::runtime::Runtime,
    tx: &mpsc::Sender<AppEvent>,
    auth: &SharedAuth,
) {
    match key {
        KeyCode::Char('q') | KeyCode::Esc => {
            app.should_quit = true;
        }
        KeyCode::Char('j') | KeyCode::Down => app.list_next(),
        KeyCode::Char('k') | KeyCode::Up => app.list_prev(),
        KeyCode::Char('g') => app.list_top(),
        KeyCode::Char('G') => app.list_bottom(),
        KeyCode::Enter => {
            if let Some(evt) = app.filtered_events.get(app.list_selected) {
                let sym = evt.symbol.clone();
                spawn_load_detail(app, &sym, rt, tx, auth);
            }
        }
        KeyCode::Char('e') => {
            if let Some(evt) = app.filtered_events.get(app.list_selected) {
                let sym = evt.symbol.clone();
                if let Some(detail) = app.stock_details.iter().find(|d| d.symbol == sym) {
                    app.history_records = detail.earnings_history.clone();
                    app.history_symbol = sym;
                    app.history_selected = 0;
                    app.go_to(Screen::History);
                } else {
                    spawn_load_detail(app, &sym, rt, tx, auth);
                }
            }
        }
        KeyCode::Char('f') => app.cycle_filter(),
        KeyCode::Char('x') => app.remove_selected_from_watchlist(),
        KeyCode::Char('a') | KeyCode::Char('/') => {
            app.search_input.clear();
            app.search_results.clear();
            app.search_selected = 0;
            app.go_to(Screen::Search);
            app.input_mode = InputMode::Search;
        }
        KeyCode::Char('t') => app.cycle_theme(),
        KeyCode::Char('r') => {
            if !app.watchlist.is_empty() {
                app.loading = true;
                spawn_load_all(rt, tx, auth, &app.watchlist);
            }
        }
        KeyCode::Char('?') => app.go_to(Screen::Help),
        _ => {}
    }
}

fn handle_history_key(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Char('q') | KeyCode::Esc => app.go_back(),
        KeyCode::Char('j') | KeyCode::Down => {
            if !app.history_records.is_empty() {
                app.history_selected =
                    (app.history_selected + 1).min(app.history_records.len() - 1);
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            app.history_selected = app.history_selected.saturating_sub(1);
        }
        _ => {}
    }
}

fn handle_detail_key(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Char('q') | KeyCode::Esc => app.go_back(),
        KeyCode::Char('j') | KeyCode::Down => app.detail_scroll += 1,
        KeyCode::Char('k') | KeyCode::Up => {
            app.detail_scroll = app.detail_scroll.saturating_sub(1);
        }
        _ => {}
    }
}

fn handle_search_key(
    app: &mut App,
    key: KeyCode,
    rt: &tokio::runtime::Runtime,
    tx: &mpsc::Sender<AppEvent>,
    auth: &SharedAuth,
    debounce: &mut Option<Instant>,
    last_query: &mut String,
) {
    match key {
        KeyCode::Esc => {
            app.input_mode = InputMode::Normal;
            app.go_back();
        }
        KeyCode::Char(c) => {
            app.search_input.push(c);
            *debounce = Some(Instant::now());
        }
        KeyCode::Backspace => {
            app.search_input.pop();
            if app.search_input.is_empty() {
                app.search_results.clear();
                *last_query = String::new();
            } else {
                *debounce = Some(Instant::now());
            }
        }
        KeyCode::Down | KeyCode::Tab => {
            if !app.search_results.is_empty() {
                app.search_selected =
                    (app.search_selected + 1).min(app.search_results.len() - 1);
            }
        }
        KeyCode::Up | KeyCode::BackTab => {
            app.search_selected = app.search_selected.saturating_sub(1);
        }
        KeyCode::Enter => {
            let sym = app
                .search_results
                .get(app.search_selected)
                .and_then(|r| r.symbol.clone());
            if let Some(sym) = sym {
                app.add_to_watchlist(&sym);
                app.input_mode = InputMode::Normal;
                app.go_back();
                // Trigger reload
                app.loading = true;
                spawn_load_all(rt, tx, auth, &app.watchlist);
            }
        }
        _ => {}
    }
}

fn handle_help_key(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Char('q') | KeyCode::Esc | KeyCode::Char('?') => app.go_back(),
        _ => {}
    }
}

fn spawn_load_all(
    rt: &tokio::runtime::Runtime,
    tx: &mpsc::Sender<AppEvent>,
    auth: &SharedAuth,
    watchlist: &[String],
) {
    let symbols = watchlist.to_vec();
    let tx2 = tx.clone();
    let auth2 = auth.clone();
    rt.spawn(async move {
        let results = api::fetch_all_events(&symbols, &auth2).await;

        let mut all_events = Vec::new();
        let mut all_details = Vec::new();
        let mut errors = Vec::new();

        for (result, symbol) in results {
            match result {
                Ok(detail) => {
                    all_events.extend(detail.upcoming_events.clone());
                    all_details.push(detail);
                }
                Err(e) => {
                    errors.push(format!("{}: {}", symbol, e));
                }
            }
        }

        all_events.sort_by_key(|e| e.date);

        if !errors.is_empty() && all_details.is_empty() {
            tx2.send(AppEvent::Error(format!(
                "Failed: {}",
                errors.join(", ")
            )))
            .ok();
        }

        tx2.send(AppEvent::CalendarData(all_events, all_details))
            .ok();
    });
}

fn spawn_load_detail(
    app: &mut App,
    symbol: &str,
    rt: &tokio::runtime::Runtime,
    tx: &mpsc::Sender<AppEvent>,
    auth: &SharedAuth,
) {
    app.detail_loading = true;
    app.selected_detail = None;
    app.go_to(Screen::Detail);

    let sym = symbol.to_string();
    let tx2 = tx.clone();
    let auth2 = auth.clone();
    rt.spawn(async move {
        match api::fetch_calendar_data(&sym, &auth2).await {
            Ok(mut detail) => {
                // Also fetch chart
                if let Ok(prices) = api::fetch_chart(&sym, &auth2).await {
                    detail.price_history = prices;
                }
                tx2.send(AppEvent::DetailData(Box::new(detail))).ok();
            }
            Err(e) => {
                tx2.send(AppEvent::Error(format!("{}: {}", sym, e))).ok();
            }
        }
    });
}
