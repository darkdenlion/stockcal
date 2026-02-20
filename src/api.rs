use crate::model::*;
use reqwest::header::{HeaderMap, HeaderValue, COOKIE};
use reqwest::Client;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

#[derive(Debug)]
pub enum FetchError {
    Network(String),
    InvalidTicker(String),
    RateLimited,
    ParseError(String),
    AuthError(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(e) => write!(f, "Network: {}", e),
            Self::InvalidTicker(s) => write!(f, "Invalid ticker: {}", s),
            Self::RateLimited => write!(f, "Rate limited"),
            Self::ParseError(e) => write!(f, "Parse: {}", e),
            Self::AuthError(e) => write!(f, "Auth: {}", e),
        }
    }
}

#[derive(Clone)]
pub struct YahooAuth {
    pub crumb: String,
    pub cookie: String,
}

pub type SharedAuth = Arc<Mutex<Option<YahooAuth>>>;

pub fn new_shared_auth() -> SharedAuth {
    Arc::new(Mutex::new(None))
}

fn build_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .unwrap_or_default()
}

fn build_cookie_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .cookie_store(true)
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .unwrap_or_default()
}

async fn obtain_auth(_client: &Client) -> Result<YahooAuth, FetchError> {
    let auth_client = build_cookie_client();

    // Step 1: Visit Yahoo Finance for cookies
    let resp = auth_client
        .get("https://fc.yahoo.com/")
        .send()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    let mut cookies = Vec::new();
    for cookie in resp.cookies() {
        cookies.push(format!("{}={}", cookie.name(), cookie.value()));
    }

    let resp2 = auth_client
        .get("https://finance.yahoo.com/quote/AAPL/")
        .send()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    for cookie in resp2.cookies() {
        let c = format!("{}={}", cookie.name(), cookie.value());
        if !cookies.contains(&c) {
            cookies.push(c);
        }
    }

    let cookie_str = cookies.join("; ");
    if cookie_str.is_empty() {
        return Err(FetchError::AuthError("No cookies received".into()));
    }

    // Step 2: Get crumb
    let crumb_resp = auth_client
        .get("https://query2.finance.yahoo.com/v1/test/getcrumb")
        .send()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    if !crumb_resp.status().is_success() {
        let mut headers = HeaderMap::new();
        if let Ok(val) = HeaderValue::from_str(&cookie_str) {
            headers.insert(COOKIE, val);
        }
        let fallback_resp = build_client()
            .get("https://query2.finance.yahoo.com/v1/test/getcrumb")
            .headers(headers)
            .send()
            .await
            .map_err(|e| FetchError::Network(e.to_string()))?;

        if !fallback_resp.status().is_success() {
            return Err(FetchError::AuthError(format!(
                "Crumb request failed: HTTP {}",
                fallback_resp.status()
            )));
        }

        let crumb = fallback_resp
            .text()
            .await
            .map_err(|e| FetchError::Network(e.to_string()))?;

        if crumb.is_empty() || crumb.contains("<!DOCTYPE") {
            return Err(FetchError::AuthError("Invalid crumb response".into()));
        }

        return Ok(YahooAuth {
            crumb,
            cookie: cookie_str,
        });
    }

    let crumb = crumb_resp
        .text()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    if crumb.is_empty() || crumb.contains("<!DOCTYPE") {
        return Err(FetchError::AuthError("Invalid crumb response".into()));
    }

    Ok(YahooAuth {
        crumb,
        cookie: cookie_str,
    })
}

async fn get_auth(client: &Client, auth: &SharedAuth) -> Result<YahooAuth, FetchError> {
    let mut guard = auth.lock().await;
    if let Some(ref a) = *guard {
        return Ok(a.clone());
    }
    let new_auth = obtain_auth(client).await?;
    *guard = Some(new_auth.clone());
    Ok(new_auth)
}

async fn invalidate_auth(auth: &SharedAuth) {
    let mut guard = auth.lock().await;
    *guard = None;
}

fn auth_headers(ya: &YahooAuth) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Ok(val) = HeaderValue::from_str(&ya.cookie) {
        headers.insert(COOKIE, val);
    }
    headers
}

/// Fetch calendar + earnings data for a single ticker.
pub async fn fetch_calendar_data(
    symbol: &str,
    auth: &SharedAuth,
) -> Result<StockDetail, FetchError> {
    let client = build_client();
    let modules = "calendarEvents,earningsHistory,earningsTrend,defaultKeyStatistics,price,summaryProfile,summaryDetail";

    let mut last_err = FetchError::Network("no attempts".to_string());
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(500 * (1 << attempt))).await;
        }

        let ya = match get_auth(&client, auth).await {
            Ok(a) => a,
            Err(e) => {
                last_err = e;
                continue;
            }
        };

        let url = format!(
            "https://query2.finance.yahoo.com/v10/finance/quoteSummary/{}?modules={}&crumb={}",
            symbol, modules, ya.crumb
        );

        match client.get(&url).headers(auth_headers(&ya)).send().await {
            Ok(resp) => {
                if resp.status() == 429 {
                    last_err = FetchError::RateLimited;
                    continue;
                }
                if resp.status() == 401 || resp.status() == 403 {
                    invalidate_auth(auth).await;
                    last_err = FetchError::AuthError("Session expired".into());
                    continue;
                }
                if resp.status() == 404 {
                    return Err(FetchError::InvalidTicker(symbol.to_string()));
                }
                if !resp.status().is_success() {
                    last_err = FetchError::Network(format!("HTTP {}", resp.status()));
                    continue;
                }
                let text = resp
                    .text()
                    .await
                    .map_err(|e| FetchError::Network(e.to_string()))?;
                let parsed: QuoteSummaryResponse =
                    serde_json::from_str(&text).map_err(|e| FetchError::ParseError(e.to_string()))?;

                let module = parsed
                    .quote_summary
                    .and_then(|qs| qs.result)
                    .and_then(|mut r| if r.is_empty() { None } else { Some(r.remove(0)) })
                    .ok_or_else(|| FetchError::InvalidTicker(symbol.to_string()))?;

                return Ok(StockDetail::from_modules(symbol, &module));
            }
            Err(e) => {
                last_err = FetchError::Network(e.to_string());
            }
        }
    }
    Err(last_err)
}

/// Fetch price history for sparkline (1 month, daily).
pub async fn fetch_chart(symbol: &str, auth: &SharedAuth) -> Result<Vec<f64>, FetchError> {
    let client = build_client();
    let ya = get_auth(&client, auth).await?;

    let url = format!(
        "https://query2.finance.yahoo.com/v8/finance/chart/{}?range=1mo&interval=1d&crumb={}",
        symbol, ya.crumb
    );

    let resp = client
        .get(&url)
        .headers(auth_headers(&ya))
        .send()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    if resp.status() == 401 || resp.status() == 403 {
        invalidate_auth(auth).await;
        return Err(FetchError::AuthError("Auth expired".into()));
    }
    if !resp.status().is_success() {
        return Err(FetchError::Network(format!("HTTP {}", resp.status())));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;
    let parsed: ChartResponse =
        serde_json::from_str(&text).map_err(|e| FetchError::ParseError(e.to_string()))?;

    let closes = parsed
        .chart
        .and_then(|c| c.result)
        .and_then(|mut r| if r.is_empty() { None } else { Some(r.remove(0)) })
        .and_then(|r| r.indicators)
        .and_then(|i| i.quote)
        .and_then(|mut q| if q.is_empty() { None } else { Some(q.remove(0)) })
        .and_then(|q| q.close)
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();

    Ok(closes)
}

/// Search tickers via Yahoo Finance.
pub async fn search_tickers(query: &str, auth: &SharedAuth) -> Result<Vec<SearchQuote>, FetchError> {
    let client = build_client();
    let ya = get_auth(&client, auth).await?;

    let url = format!(
        "https://query2.finance.yahoo.com/v1/finance/search?q={}&quotesCount=15&newsCount=0&crumb={}",
        query, ya.crumb
    );

    match client.get(&url).headers(auth_headers(&ya)).send().await {
        Ok(resp) => {
            if resp.status() == 429 {
                return Err(FetchError::RateLimited);
            }
            if resp.status() == 401 || resp.status() == 403 {
                invalidate_auth(auth).await;
                return Err(FetchError::AuthError("Auth expired".into()));
            }
            let text = resp
                .text()
                .await
                .map_err(|e| FetchError::Network(e.to_string()))?;
            let parsed: SearchResponse =
                serde_json::from_str(&text).map_err(|e| FetchError::ParseError(e.to_string()))?;
            Ok(parsed.quotes.unwrap_or_default())
        }
        Err(e) => Err(FetchError::Network(e.to_string())),
    }
}

/// Fetch all tickers for a given region (e.g. "id" for Indonesia) via Yahoo screener.
pub async fn fetch_exchange_tickers(
    region: &str,
    count: u64,
    auth: &SharedAuth,
) -> Result<Vec<String>, FetchError> {
    let client = build_client();
    let ya = get_auth(&client, auth).await?;

    let url = format!(
        "https://query2.finance.yahoo.com/v1/finance/screener?crumb={}",
        ya.crumb
    );

    let body = serde_json::json!({
        "size": count,
        "offset": 0,
        "sortField": "intradaymarketcap",
        "sortType": "DESC",
        "quoteType": "EQUITY",
        "query": {
            "operator": "AND",
            "operands": [
                {"operator": "EQ", "operands": ["region", region]}
            ]
        }
    });

    let resp = client
        .post(&url)
        .headers(auth_headers(&ya))
        .json(&body)
        .send()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    if resp.status() == 401 || resp.status() == 403 {
        invalidate_auth(auth).await;
        return Err(FetchError::AuthError("Auth expired".into()));
    }
    if !resp.status().is_success() {
        return Err(FetchError::Network(format!("HTTP {}", resp.status())));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;
    let parsed: ScreenerResponse =
        serde_json::from_str(&text).map_err(|e| FetchError::ParseError(e.to_string()))?;

    let symbols = parsed
        .finance
        .and_then(|f| f.result)
        .and_then(|mut r| if r.is_empty() { None } else { Some(r.remove(0)) })
        .and_then(|res| res.quotes)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|q| q.symbol)
        .collect();

    Ok(symbols)
}

/// Fetch calendar events for all watchlist symbols.
pub async fn fetch_all_events(
    symbols: &[String],
    auth: &SharedAuth,
) -> Vec<(Result<StockDetail, FetchError>, String)> {
    let mut results = Vec::new();

    for symbol in symbols {
        let result = fetch_calendar_data(symbol, auth).await;
        results.push((result, symbol.clone()));
        // Small delay between tickers to avoid rate limiting
        if symbols.len() > 1 {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    results
}
