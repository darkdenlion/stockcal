use crate::app::*;
use crate::model::*;
use chrono::Local;
use ratatui::prelude::*;
use ratatui::widgets::*;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    frame.render_widget(
        Block::default().style(Style::default().bg(Color::Reset)),
        area,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(1)])
        .split(area);

    match app.screen {
        Screen::List => draw_event_list(frame, app, chunks[0]),
        Screen::History => draw_history(frame, app, chunks[0]),
        Screen::Detail => draw_detail(frame, app, chunks[0]),
        Screen::Search => {
            draw_event_list(frame, app, chunks[0]);
            draw_search_overlay(frame, app, chunks[0]);
        }
        Screen::Help => draw_help(frame, app, chunks[0]),
    }

    draw_status_bar(frame, app, chunks[1]);
}

fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;

    let keys = match app.screen {
        Screen::List => "j/k:Nav Enter:Detail e:History a:Add x:Remove f:Filter t:Theme r:Refresh ?:Help q:Quit",
        Screen::History => "j/k:Nav q:Back",
        Screen::Detail => "j/k:Scroll q:Back",
        Screen::Search => "Type to search  Tab/j/k:Nav  Enter:Add  Esc:Cancel",
        Screen::Help => "q/Esc:Back",
    };

    let status = app.status_text();
    let age = app.fetch_age_str();

    let mut parts = vec![
        format!(
            " stockcal | {} events | {} stocks | Filter:{} | {} | {}",
            app.filtered_events.len(),
            app.watchlist.len(),
            app.event_filter.label(),
            app.theme_name.label(),
            age,
        ),
    ];
    if app.loading {
        parts.push("Loading...".to_string());
    }
    if !status.is_empty() {
        parts.push(status.to_string());
    }
    parts.push(keys.to_string());

    let bar = Paragraph::new(parts.join(" | "))
        .style(Style::default().bg(theme.border).fg(theme.fg));
    frame.render_widget(bar, area);
}

fn draw_event_list(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let today = Local::now().date_naive();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    // Header
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " stockcal ",
            Style::default()
                .fg(theme.title)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("- ", Style::default().fg(theme.muted)),
        Span::styled(
            "Earnings & Events Calendar ",
            Style::default().fg(theme.fg),
        ),
        Span::styled(
            format!("({} events, {} stocks) ", app.filtered_events.len(), app.watchlist.len()),
            Style::default().fg(theme.muted),
        ),
        Span::styled(
            format!("Filter: {}", app.event_filter.label()),
            Style::default().fg(theme.accent),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(header, chunks[0]);

    if app.loading && app.filtered_events.is_empty() {
        let loading = Paragraph::new("  Loading events...")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.accent));
        frame.render_widget(loading, chunks[1]);
        return;
    }

    if app.filtered_events.is_empty() {
        let empty_msg = if app.watchlist.is_empty() {
            "  No stocks in watchlist. Press 'a' to search and add tickers."
        } else {
            "  No events found for your watchlist. Try a different filter (f) or refresh (r)."
        };
        let empty = Paragraph::new(empty_msg)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.muted));
        frame.render_widget(empty, chunks[1]);
        return;
    }

    // Table header
    let header_cells = ["Date", "Days", "Type", "Symbol", "Estimate"]
        .iter()
        .map(|h| {
            Cell::from(*h).style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )
        });
    let table_header = Row::new(header_cells).height(1);

    let visible_height = chunks[1].height.saturating_sub(3) as usize;
    let scroll_offset = if app.list_selected >= visible_height {
        app.list_selected.saturating_sub(visible_height - 1)
    } else {
        0
    };

    let rows: Vec<Row> = app
        .filtered_events
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(visible_height)
        .map(|(i, evt)| {
            let is_past = evt.date < today;
            let days_until = (evt.date - today).num_days();
            let days_str = if days_until == 0 {
                "Today".to_string()
            } else if days_until == 1 {
                "Tmrw".to_string()
            } else if days_until < 0 {
                format!("{}d ago", -days_until)
            } else {
                format!("in {}d", days_until)
            };

            let base_fg = if is_past { theme.muted } else { theme.fg };

            let row_style = if i == app.list_selected {
                Style::default().fg(theme.bg).bg(theme.accent)
            } else {
                Style::default().fg(base_fg)
            };

            let estimate_str = match (evt.event_type, evt.eps_estimate, evt.dividend_amount) {
                (EventType::Earnings, Some(est), _) => format!("EPS: {:.2}", est),
                (EventType::ExDividend, _, Some(div))
                | (EventType::DividendPayment, _, Some(div)) => format!("Div: {:.2}", div),
                _ => String::new(),
            };

            // Format date with weekday
            let date_str = evt.date.format("%b %d %a").to_string();

            Row::new(vec![
                Cell::from(date_str),
                Cell::from(days_str),
                Cell::from(evt.event_type.label()),
                Cell::from(evt.symbol.clone()),
                Cell::from(estimate_str),
            ])
            .style(row_style)
        })
        .collect();

    let widths = [
        Constraint::Length(12),  // Date
        Constraint::Length(8),   // Days until
        Constraint::Length(9),   // Type
        Constraint::Length(8),   // Symbol
        Constraint::Min(10),    // Estimate
    ];

    let table = Table::new(rows, widths).header(table_header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(table, chunks[1]);
}

fn draw_history(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " Earnings History ",
            Style::default()
                .fg(theme.title)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("[{}]", app.history_symbol),
            Style::default().fg(theme.accent),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(header, chunks[0]);

    if app.history_records.is_empty() {
        let empty = Paragraph::new("  No earnings history available.")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.muted));
        frame.render_widget(empty, chunks[1]);
        return;
    }

    let header_cells = ["Quarter", "EPS Est", "EPS Actual", "Surprise%"]
        .iter()
        .map(|h| {
            Cell::from(*h).style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )
        });
    let table_header = Row::new(header_cells).height(1);

    let rows: Vec<Row> = app
        .history_records
        .iter()
        .enumerate()
        .map(|(i, rec)| {
            let surprise_style = match rec.surprise_percent {
                Some(s) if s > 0.0 => Style::default().fg(theme.positive),
                Some(s) if s < 0.0 => Style::default().fg(theme.negative),
                _ => Style::default().fg(theme.fg),
            };

            let row_style = if i == app.history_selected {
                Style::default().fg(theme.bg).bg(theme.accent)
            } else {
                Style::default().fg(theme.fg)
            };

            Row::new(vec![
                Cell::from(rec.quarter.clone()),
                Cell::from(
                    rec.eps_estimate
                        .map(|v| format!("{:.2}", v))
                        .unwrap_or_else(|| "N/A".to_string()),
                ),
                Cell::from(
                    rec.eps_actual
                        .map(|v| format!("{:.2}", v))
                        .unwrap_or_else(|| "N/A".to_string()),
                ),
                Cell::from(
                    rec.surprise_percent
                        .map(|v| format!("{:+.1}%", v * 100.0))
                        .unwrap_or_else(|| "N/A".to_string()),
                )
                .style(surprise_style),
            ])
            .style(row_style)
        })
        .collect();

    let widths = [
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Min(12),
    ];

    let table = Table::new(rows, widths).header(table_header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(table, chunks[1]);
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;

    if app.detail_loading {
        let loading = Paragraph::new("  Loading stock details...")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.accent));
        frame.render_widget(loading, area);
        return;
    }

    let Some(ref detail) = app.selected_detail else {
        let msg = Paragraph::new("  No data")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.muted));
        frame.render_widget(msg, area);
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Length(7),
            Constraint::Min(5),
        ])
        .split(area);

    // Stock header
    let change_color = match detail.change_percent {
        Some(c) if c > 0.0 => theme.positive,
        Some(c) if c < 0.0 => theme.negative,
        _ => theme.fg,
    };

    let price_str = detail
        .price
        .map(|p| format!("{:.2}", p))
        .unwrap_or_else(|| "N/A".to_string());
    let change_str = detail
        .change_percent
        .map(|c| format!("{:+.2}%", c))
        .unwrap_or_default();
    let mc_str = detail
        .market_cap
        .map(format_number)
        .unwrap_or_default();

    let header_lines = vec![
        Line::from(vec![
            Span::styled(
                format!(" {} ", detail.symbol),
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(&detail.name, Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled(
                format!(" {} {} ", detail.currency, price_str),
                Style::default().fg(theme.fg),
            ),
            Span::styled(change_str, Style::default().fg(change_color)),
            Span::styled(
                format!("  | {} | MC: {}", detail.sector, mc_str),
                Style::default().fg(theme.muted),
            ),
        ]),
        Line::from(vec![Span::styled(
            format!(
                " P/E: {}  Fwd P/E: {}  EPS: {}  Div: {}",
                detail
                    .trailing_pe
                    .map(|v| format!("{:.1}", v))
                    .unwrap_or_else(|| "N/A".into()),
                detail
                    .forward_pe
                    .map(|v| format!("{:.1}", v))
                    .unwrap_or_else(|| "N/A".into()),
                detail
                    .eps
                    .map(|v| format!("{:.2}", v))
                    .unwrap_or_else(|| "N/A".into()),
                detail
                    .dividend_yield
                    .map(|v| format!("{:.2}%", v * 100.0))
                    .unwrap_or_else(|| "N/A".into()),
            ),
            Style::default().fg(theme.muted),
        )]),
    ];

    let header = Paragraph::new(header_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(header, chunks[0]);

    // Sparkline chart
    let sparkline_data: Vec<u64> = detail
        .price_history
        .iter()
        .map(|&v| (v * 100.0) as u64)
        .collect();
    if !sparkline_data.is_empty() {
        let spark = Sparkline::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" 1M Price ")
                    .title_style(Style::default().fg(theme.title))
                    .border_style(Style::default().fg(theme.border)),
            )
            .data(&sparkline_data)
            .style(Style::default().fg(theme.accent));
        frame.render_widget(spark, chunks[1]);
    } else {
        let no_chart = Paragraph::new("  No chart data")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" 1M Price ")
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.muted));
        frame.render_widget(no_chart, chunks[1]);
    }

    // Upcoming events for this stock
    let mut event_lines = vec![Line::from("")];
    let today = Local::now().date_naive();
    if detail.upcoming_events.is_empty() {
        event_lines.push(Line::from(Span::styled(
            "  No upcoming events",
            Style::default().fg(theme.muted),
        )));
    } else {
        for evt in &detail.upcoming_events {
            let days_until = (evt.date - today).num_days();
            let days_str = if days_until == 0 {
                "Today".to_string()
            } else if days_until > 0 {
                format!("in {}d", days_until)
            } else {
                format!("{}d ago", -days_until)
            };

            let estimate_str = match (evt.event_type, evt.eps_estimate, evt.dividend_amount) {
                (EventType::Earnings, Some(est), _) => format!("  Est EPS: {:.2}", est),
                (_, _, Some(div)) => format!("  Div: {:.2}", div),
                _ => String::new(),
            };
            event_lines.push(Line::from(vec![
                Span::styled(
                    format!("  {} ", evt.date.format("%b %d")),
                    Style::default().fg(theme.fg),
                ),
                Span::styled(
                    format!("({}) ", days_str),
                    Style::default().fg(theme.muted),
                ),
                Span::styled(
                    format!("{} ", evt.event_type.label()),
                    Style::default().fg(evt.event_type.color(theme)),
                ),
                Span::styled(estimate_str, Style::default().fg(theme.muted)),
            ]));
        }
    }

    let events_panel = Paragraph::new(event_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Upcoming Events ")
            .title_style(Style::default().fg(theme.title))
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(events_panel, chunks[2]);

    // Earnings history
    if detail.earnings_history.is_empty() {
        let empty = Paragraph::new("  No earnings history")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Earnings History ")
                    .title_style(Style::default().fg(theme.title))
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.muted));
        frame.render_widget(empty, chunks[3]);
    } else {
        let header_cells = ["Quarter", "EPS Est", "EPS Actual", "Surprise%"]
            .iter()
            .map(|h| {
                Cell::from(*h).style(
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                )
            });
        let table_header = Row::new(header_cells).height(1);

        let rows: Vec<Row> = detail
            .earnings_history
            .iter()
            .map(|rec| {
                let surprise_style = match rec.surprise_percent {
                    Some(s) if s > 0.0 => Style::default().fg(theme.positive),
                    Some(s) if s < 0.0 => Style::default().fg(theme.negative),
                    _ => Style::default().fg(theme.fg),
                };

                Row::new(vec![
                    Cell::from(rec.quarter.clone()),
                    Cell::from(
                        rec.eps_estimate
                            .map(|v| format!("{:.2}", v))
                            .unwrap_or_else(|| "N/A".to_string()),
                    ),
                    Cell::from(
                        rec.eps_actual
                            .map(|v| format!("{:.2}", v))
                            .unwrap_or_else(|| "N/A".to_string()),
                    ),
                    Cell::from(
                        rec.surprise_percent
                            .map(|v| format!("{:+.1}%", v * 100.0))
                            .unwrap_or_else(|| "N/A".to_string()),
                    )
                    .style(surprise_style),
                ])
                .style(Style::default().fg(theme.fg))
            })
            .collect();

        let widths = [
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Min(12),
        ];

        let table = Table::new(rows, widths).header(table_header).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Earnings History ")
                .title_style(Style::default().fg(theme.title))
                .border_style(Style::default().fg(theme.border)),
        );
        frame.render_widget(table, chunks[3]);
    }
}

fn draw_search_overlay(frame: &mut Frame, app: &App, area: Rect) {
    let popup_area = centered_rect(60, 60, area);
    frame.render_widget(Clear, popup_area);

    let theme = &app.theme;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3)])
        .split(popup_area);

    let cursor_char = if app.input_mode == InputMode::Search {
        "_"
    } else {
        ""
    };
    let input_text = format!("{}{}", app.search_input, cursor_char);
    let input = Paragraph::new(input_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Search Ticker (Enter to add) ")
                .title_style(Style::default().fg(theme.title))
                .border_style(Style::default().fg(theme.accent)),
        )
        .style(Style::default().fg(theme.fg).bg(theme.bg));
    frame.render_widget(input, chunks[0]);

    if app.search_loading {
        let loading = Paragraph::new("  Searching...")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.accent).bg(theme.bg));
        frame.render_widget(loading, chunks[1]);
    } else if app.search_results.is_empty() {
        let hint = if app.search_input.len() < 2 {
            "  Type 2+ characters to search"
        } else {
            "  No results"
        };
        let empty = Paragraph::new(hint)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().fg(theme.muted).bg(theme.bg));
        frame.render_widget(empty, chunks[1]);
    } else {
        let items: Vec<ListItem> = app
            .search_results
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let sym = r.symbol.as_deref().unwrap_or("?");
                let name = r
                    .short_name
                    .as_deref()
                    .or(r.long_name.as_deref())
                    .unwrap_or("");
                let exchange = r.exchange.as_deref().unwrap_or("");
                let in_watchlist = app.watchlist.contains(&sym.to_uppercase());
                let marker = if in_watchlist { " *" } else { "" };

                let style = if i == app.search_selected {
                    Style::default().fg(theme.bg).bg(theme.accent)
                } else {
                    Style::default().fg(theme.fg)
                };
                ListItem::new(format!("{:<10} {:<30} {}{}", sym, name, exchange, marker))
                    .style(style)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Results ")
                    .title_style(Style::default().fg(theme.title))
                    .border_style(Style::default().fg(theme.border)),
            )
            .style(Style::default().bg(theme.bg));
        frame.render_widget(list, chunks[1]);
    }
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let help_text = vec![
        Line::from(Span::styled(
            " stockcal - Stock Earnings & Events Calendar",
            Style::default()
                .fg(theme.title)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            " Navigation",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  j / k          Move down / up"),
        Line::from("  g / G          Jump to first / last"),
        Line::from("  Enter          Show stock detail"),
        Line::from("  e              Show earnings history"),
        Line::from("  Esc / q        Back / Quit"),
        Line::from(""),
        Line::from(Span::styled(
            " Actions",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  a / /          Search & add ticker"),
        Line::from("  x              Remove ticker from watchlist"),
        Line::from("  f              Cycle filter (All / Earnings / Dividends)"),
        Line::from("  t              Cycle theme"),
        Line::from("  r              Refresh data"),
        Line::from("  ?              Toggle help"),
    ];

    let help = Paragraph::new(help_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Help ")
                .title_style(Style::default().fg(theme.title))
                .border_style(Style::default().fg(theme.border)),
        )
        .style(Style::default().fg(theme.fg));
    frame.render_widget(help, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

