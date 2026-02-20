#![allow(dead_code)]
use chrono::NaiveDate;
use ratatui::style::Color;
use serde::{Deserialize, Serialize};

// ── Theme system ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeName {
    Dark,
    Light,
    Solarized,
    Gruvbox,
}

impl ThemeName {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "light" => Self::Light,
            "solarized" => Self::Solarized,
            "gruvbox" => Self::Gruvbox,
            _ => Self::Dark,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Solarized,
            Self::Solarized => Self::Gruvbox,
            Self::Gruvbox => Self::Dark,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Solarized => "Solarized",
            Self::Gruvbox => "Gruvbox",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub border: Color,
    pub border_selected: Color,
    pub title: Color,
    pub header: Color,
    pub accent: Color,
    pub muted: Color,
    pub positive: Color,
    pub negative: Color,
}

impl Theme {
    pub fn from_name(name: ThemeName) -> Self {
        match name {
            ThemeName::Dark => Self {
                bg: Color::Rgb(22, 22, 30),
                fg: Color::Rgb(200, 200, 210),
                border: Color::Rgb(60, 60, 80),
                border_selected: Color::Rgb(100, 140, 255),
                title: Color::Rgb(100, 200, 255),
                header: Color::Rgb(180, 180, 200),
                accent: Color::Rgb(255, 200, 60),
                muted: Color::Rgb(100, 100, 120),
                positive: Color::Rgb(80, 220, 100),
                negative: Color::Rgb(255, 80, 80),
            },
            ThemeName::Light => Self {
                bg: Color::Rgb(250, 250, 248),
                fg: Color::Rgb(40, 40, 50),
                border: Color::Rgb(180, 180, 190),
                border_selected: Color::Rgb(30, 100, 200),
                title: Color::Rgb(30, 100, 200),
                header: Color::Rgb(80, 80, 100),
                accent: Color::Rgb(200, 130, 0),
                muted: Color::Rgb(150, 150, 160),
                positive: Color::Rgb(0, 150, 50),
                negative: Color::Rgb(200, 30, 30),
            },
            ThemeName::Solarized => Self {
                bg: Color::Rgb(0, 43, 54),
                fg: Color::Rgb(131, 148, 150),
                border: Color::Rgb(7, 54, 66),
                border_selected: Color::Rgb(38, 139, 210),
                title: Color::Rgb(38, 139, 210),
                header: Color::Rgb(147, 161, 161),
                accent: Color::Rgb(181, 137, 0),
                muted: Color::Rgb(88, 110, 117),
                positive: Color::Rgb(133, 153, 0),
                negative: Color::Rgb(220, 50, 47),
            },
            ThemeName::Gruvbox => Self {
                bg: Color::Rgb(40, 40, 40),
                fg: Color::Rgb(235, 219, 178),
                border: Color::Rgb(80, 73, 69),
                border_selected: Color::Rgb(215, 153, 33),
                title: Color::Rgb(131, 165, 152),
                header: Color::Rgb(189, 174, 147),
                accent: Color::Rgb(250, 189, 47),
                muted: Color::Rgb(146, 131, 116),
                positive: Color::Rgb(184, 187, 38),
                negative: Color::Rgb(251, 73, 52),
            },
        }
    }
}

// ── Event types ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Earnings,
    ExDividend,
    DividendPayment,
}

impl EventType {
    pub fn label(&self) -> &str {
        match self {
            Self::Earnings => "Earnings",
            Self::ExDividend => "Ex-Div",
            Self::DividendPayment => "Div Pay",
        }
    }

    pub fn color(&self, theme: &Theme) -> Color {
        match self {
            Self::Earnings => theme.accent,
            Self::ExDividend => theme.positive,
            Self::DividendPayment => theme.title,
        }
    }

    pub fn symbol(&self) -> &str {
        match self {
            Self::Earnings => "E",
            Self::ExDividend => "D",
            Self::DividendPayment => "$",
        }
    }
}

// ── Calendar event ──

#[derive(Debug, Clone)]
pub struct CalendarEvent {
    pub symbol: String,
    pub company_name: String,
    pub event_type: EventType,
    pub date: NaiveDate,
    pub eps_estimate: Option<f64>,
    pub dividend_amount: Option<f64>,
}

// ── Earnings history ──

#[derive(Debug, Clone)]
pub struct EarningsRecord {
    pub quarter: String,
    pub eps_estimate: Option<f64>,
    pub eps_actual: Option<f64>,
    pub surprise_percent: Option<f64>,
    pub revenue_estimate: Option<f64>,
    pub revenue_actual: Option<f64>,
}

// ── Stock detail ──

#[derive(Debug, Clone)]
pub struct StockDetail {
    pub symbol: String,
    pub name: String,
    pub price: Option<f64>,
    pub change_percent: Option<f64>,
    pub market_cap: Option<f64>,
    pub sector: String,
    pub industry: String,
    pub currency: String,
    pub trailing_pe: Option<f64>,
    pub forward_pe: Option<f64>,
    pub eps: Option<f64>,
    pub dividend_yield: Option<f64>,
    pub price_history: Vec<f64>,
    pub earnings_history: Vec<EarningsRecord>,
    pub upcoming_events: Vec<CalendarEvent>,
}

// ── View / filter enums ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventFilter {
    All,
    Earnings,
    Dividends,
}

impl EventFilter {
    pub fn label(&self) -> &str {
        match self {
            Self::All => "All",
            Self::Earnings => "Earnings",
            Self::Dividends => "Dividends",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::All => Self::Earnings,
            Self::Earnings => Self::Dividends,
            Self::Dividends => Self::All,
        }
    }
}

// ── Yahoo Finance API response structs ──

#[derive(Debug, Deserialize)]
pub struct QuoteSummaryResponse {
    #[serde(rename = "quoteSummary")]
    pub quote_summary: Option<QuoteSummaryResult>,
}

#[derive(Debug, Deserialize)]
pub struct QuoteSummaryResult {
    pub result: Option<Vec<QuoteSummaryModule>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct QuoteSummaryModule {
    #[serde(rename = "calendarEvents")]
    pub calendar_events: Option<CalendarEventsModule>,
    #[serde(rename = "earningsHistory")]
    pub earnings_history: Option<EarningsHistoryModule>,
    #[serde(rename = "earningsTrend")]
    pub earnings_trend: Option<EarningsTrendModule>,
    #[serde(rename = "defaultKeyStatistics")]
    pub key_statistics: Option<KeyStatistics>,
    pub price: Option<PriceData>,
    #[serde(rename = "summaryProfile")]
    pub summary_profile: Option<SummaryProfile>,
    #[serde(rename = "summaryDetail")]
    pub summary_detail: Option<SummaryDetail>,
}

#[derive(Debug, Deserialize, Default)]
pub struct CalendarEventsModule {
    pub earnings: Option<EarningsCalendar>,
    #[serde(rename = "exDividendDate")]
    pub ex_dividend_date: Option<YahooValue>,
    #[serde(rename = "dividendDate")]
    pub dividend_date: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct EarningsCalendar {
    #[serde(rename = "earningsDate")]
    pub earnings_date: Option<Vec<YahooValue>>,
    #[serde(rename = "earningsAverage")]
    pub earnings_average: Option<YahooValue>,
    #[serde(rename = "earningsLow")]
    pub earnings_low: Option<YahooValue>,
    #[serde(rename = "earningsHigh")]
    pub earnings_high: Option<YahooValue>,
    #[serde(rename = "revenueAverage")]
    pub revenue_average: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct EarningsHistoryModule {
    pub history: Option<Vec<EarningsHistoryEntry>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct EarningsHistoryEntry {
    pub quarter: Option<YahooValue>,
    #[serde(rename = "epsEstimate")]
    pub eps_estimate: Option<YahooValue>,
    #[serde(rename = "epsActual")]
    pub eps_actual: Option<YahooValue>,
    #[serde(rename = "epsDifference")]
    pub eps_difference: Option<YahooValue>,
    #[serde(rename = "surprisePercent")]
    pub surprise_percent: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct EarningsTrendModule {
    pub trend: Option<Vec<EarningsTrendItem>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct EarningsTrendItem {
    pub period: Option<String>,
    #[serde(rename = "earningsEstimate")]
    pub earnings_estimate: Option<EarningsEstimateItem>,
    #[serde(rename = "revenueEstimate")]
    pub revenue_estimate: Option<RevenueEstimateItem>,
}

#[derive(Debug, Deserialize, Default)]
pub struct EarningsEstimateItem {
    pub avg: Option<YahooValue>,
    pub low: Option<YahooValue>,
    pub high: Option<YahooValue>,
    pub growth: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct RevenueEstimateItem {
    pub avg: Option<YahooValue>,
    pub low: Option<YahooValue>,
    pub high: Option<YahooValue>,
    pub growth: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct KeyStatistics {
    #[serde(rename = "trailingEps")]
    pub trailing_eps: Option<YahooValue>,
    #[serde(rename = "forwardEps")]
    pub forward_eps: Option<YahooValue>,
    #[serde(rename = "forwardPE")]
    pub forward_pe: Option<YahooValue>,
    #[serde(rename = "trailingPE")]
    pub trailing_pe: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct PriceData {
    #[serde(rename = "regularMarketPrice")]
    pub regular_market_price: Option<YahooValue>,
    #[serde(rename = "regularMarketChangePercent")]
    pub regular_market_change_percent: Option<YahooValue>,
    #[serde(rename = "shortName")]
    pub short_name: Option<String>,
    #[serde(rename = "longName")]
    pub long_name: Option<String>,
    pub currency: Option<String>,
    #[serde(rename = "marketCap")]
    pub market_cap: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default)]
pub struct SummaryProfile {
    pub sector: Option<String>,
    pub industry: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct SummaryDetail {
    #[serde(rename = "trailingPE")]
    pub trailing_pe: Option<YahooValue>,
    #[serde(rename = "forwardPE")]
    pub forward_pe: Option<YahooValue>,
    #[serde(rename = "dividendYield")]
    pub dividend_yield: Option<YahooValue>,
    #[serde(rename = "dividendRate")]
    pub dividend_rate: Option<YahooValue>,
    #[serde(rename = "marketCap")]
    pub market_cap: Option<YahooValue>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct YahooValue {
    pub raw: Option<f64>,
    pub fmt: Option<String>,
}

impl YahooValue {
    pub fn val(&self) -> Option<f64> {
        self.raw
    }
    pub fn display(&self) -> String {
        self.fmt.clone().unwrap_or_else(|| {
            self.raw
                .map(|v| format!("{:.2}", v))
                .unwrap_or_else(|| "N/A".to_string())
        })
    }
}

// ── Chart response (for sparkline) ──

#[derive(Debug, Deserialize)]
pub struct ChartResponse {
    pub chart: Option<ChartResultWrapper>,
}

#[derive(Debug, Deserialize)]
pub struct ChartResultWrapper {
    pub result: Option<Vec<ChartResult>>,
}

#[derive(Debug, Deserialize)]
pub struct ChartResult {
    pub indicators: Option<ChartIndicators>,
}

#[derive(Debug, Deserialize)]
pub struct ChartIndicators {
    pub quote: Option<Vec<ChartQuote>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ChartQuote {
    pub close: Option<Vec<Option<f64>>>,
}

// ── Search response ──

#[derive(Debug, Deserialize)]
pub struct SearchResponse {
    pub quotes: Option<Vec<SearchQuote>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SearchQuote {
    pub symbol: Option<String>,
    #[serde(rename = "shortname")]
    pub short_name: Option<String>,
    #[serde(rename = "longname")]
    pub long_name: Option<String>,
    #[serde(rename = "exchDisp")]
    pub exchange: Option<String>,
    #[serde(rename = "typeDisp")]
    pub quote_type: Option<String>,
}

// ── Screener response (for exchange listing) ──

#[derive(Debug, Deserialize)]
pub struct ScreenerResponse {
    pub finance: Option<ScreenerFinance>,
}

#[derive(Debug, Deserialize)]
pub struct ScreenerFinance {
    pub result: Option<Vec<ScreenerResult>>,
}

#[derive(Debug, Deserialize)]
pub struct ScreenerResult {
    pub total: Option<u64>,
    pub quotes: Option<Vec<ScreenerQuote>>,
}

#[derive(Debug, Deserialize)]
pub struct ScreenerQuote {
    pub symbol: Option<String>,
}

// ── Watchlist persistence ──

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct WatchlistFile {
    pub symbols: Vec<String>,
}

// ── Helpers ──

pub fn epoch_to_date(epoch: f64) -> Option<NaiveDate> {
    chrono::DateTime::from_timestamp(epoch as i64, 0).map(|dt| dt.date_naive())
}

pub fn format_number(n: f64) -> String {
    let abs = n.abs();
    if abs >= 1_000_000_000_000.0 {
        format!("{:.1}T", n / 1_000_000_000_000.0)
    } else if abs >= 1_000_000_000.0 {
        format!("{:.1}B", n / 1_000_000_000.0)
    } else if abs >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{:.1}K", n / 1_000.0)
    } else {
        format!("{:.2}", n)
    }
}

/// Build a StockDetail from the Yahoo Finance quoteSummary modules.
impl StockDetail {
    pub fn from_modules(symbol: &str, m: &QuoteSummaryModule) -> Self {
        let price_data = m.price.as_ref();
        let profile = m.summary_profile.as_ref();
        let detail = m.summary_detail.as_ref();
        let stats = m.key_statistics.as_ref();
        let cal = m.calendar_events.as_ref();
        let hist = m.earnings_history.as_ref();

        let name = price_data
            .and_then(|p| p.long_name.clone().or(p.short_name.clone()))
            .unwrap_or_else(|| symbol.to_string());
        let currency = price_data
            .and_then(|p| p.currency.clone())
            .unwrap_or_default();

        // Extract upcoming events
        let mut upcoming_events = Vec::new();

        // Earnings date(s)
        if let Some(cal_data) = cal {
            if let Some(earnings) = &cal_data.earnings {
                if let Some(dates) = &earnings.earnings_date {
                    for d in dates {
                        if let Some(date) = d.val().and_then(epoch_to_date) {
                            upcoming_events.push(CalendarEvent {
                                symbol: symbol.to_string(),
                                company_name: name.clone(),
                                event_type: EventType::Earnings,
                                date,
                                eps_estimate: earnings
                                    .earnings_average
                                    .as_ref()
                                    .and_then(|v| v.val()),
                                dividend_amount: None,
                            });
                        }
                    }
                }
            }

            // Ex-dividend date
            if let Some(date) = cal_data
                .ex_dividend_date
                .as_ref()
                .and_then(|v| v.val())
                .and_then(epoch_to_date)
            {
                upcoming_events.push(CalendarEvent {
                    symbol: symbol.to_string(),
                    company_name: name.clone(),
                    event_type: EventType::ExDividend,
                    date,
                    eps_estimate: None,
                    dividend_amount: detail
                        .and_then(|d| d.dividend_rate.as_ref())
                        .and_then(|v| v.val()),
                });
            }

            // Dividend pay date
            if let Some(date) = cal_data
                .dividend_date
                .as_ref()
                .and_then(|v| v.val())
                .and_then(epoch_to_date)
            {
                upcoming_events.push(CalendarEvent {
                    symbol: symbol.to_string(),
                    company_name: name.clone(),
                    event_type: EventType::DividendPayment,
                    date,
                    eps_estimate: None,
                    dividend_amount: detail
                        .and_then(|d| d.dividend_rate.as_ref())
                        .and_then(|v| v.val()),
                });
            }
        }

        // Earnings history
        let earnings_history = hist
            .and_then(|h| h.history.as_ref())
            .map(|entries| {
                entries
                    .iter()
                    .map(|e| EarningsRecord {
                        quarter: e
                            .quarter
                            .as_ref()
                            .and_then(|v| v.fmt.clone())
                            .unwrap_or_default(),
                        eps_estimate: e.eps_estimate.as_ref().and_then(|v| v.val()),
                        eps_actual: e.eps_actual.as_ref().and_then(|v| v.val()),
                        surprise_percent: e.surprise_percent.as_ref().and_then(|v| v.val()),
                        revenue_estimate: None,
                        revenue_actual: None,
                    })
                    .collect()
            })
            .unwrap_or_default();

        Self {
            symbol: symbol.to_string(),
            name,
            price: price_data.and_then(|p| p.regular_market_price.as_ref()?.val()),
            change_percent: price_data.and_then(|p| p.regular_market_change_percent.as_ref()?.val()),
            market_cap: detail
                .and_then(|d| d.market_cap.as_ref()?.val())
                .or_else(|| price_data.and_then(|p| p.market_cap.as_ref()?.val())),
            sector: profile
                .and_then(|p| p.sector.clone())
                .unwrap_or_default(),
            industry: profile
                .and_then(|p| p.industry.clone())
                .unwrap_or_default(),
            currency,
            trailing_pe: detail
                .and_then(|d| d.trailing_pe.as_ref()?.val())
                .or_else(|| stats.and_then(|s| s.trailing_pe.as_ref()?.val())),
            forward_pe: detail
                .and_then(|d| d.forward_pe.as_ref()?.val())
                .or_else(|| stats.and_then(|s| s.forward_pe.as_ref()?.val())),
            eps: stats.and_then(|s| s.trailing_eps.as_ref()?.val()),
            dividend_yield: detail.and_then(|d| d.dividend_yield.as_ref()?.val()),
            price_history: Vec::new(),
            earnings_history,
            upcoming_events,
        }
    }
}
