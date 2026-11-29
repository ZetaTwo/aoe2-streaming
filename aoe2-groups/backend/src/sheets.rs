use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use hyper_util::client::legacy::connect::HttpConnector;
use yup_oauth2::{
    authenticator::{ApplicationDefaultCredentialsTypes, Authenticator},
    hyper_rustls::HttpsConnector,
    ApplicationDefaultCredentialsAuthenticator, ApplicationDefaultCredentialsFlowOpts,
};

use crate::parse::BatchGetResponse;

const SCOPES: &[&str] = &["https://www.googleapis.com/auth/spreadsheets.readonly"];

/// Limits the Sheets API request from connect to end of body, so a stalled
/// upstream fails as a 502 instead of holding the request open.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// A1 notation for `range` on the tab named `sheet`. The name is always
/// quoted, which requires doubling any `'` in it.
pub fn a1_range(sheet: &str, range: &str) -> String {
    format!("'{}'!{range}", sheet.replace('\'', "''"))
}

pub struct SheetsClient {
    auth: Authenticator<HttpsConnector<HttpConnector>>,
    http: reqwest::Client,
}

impl SheetsClient {
    pub async fn new() -> Result<Self> {
        let opts = ApplicationDefaultCredentialsFlowOpts::default();
        let auth = match ApplicationDefaultCredentialsAuthenticator::builder(opts).await {
            ApplicationDefaultCredentialsTypes::InstanceMetadata(builder) => builder
                .build()
                .await
                .context("building GCE-metadata authenticator")?,
            ApplicationDefaultCredentialsTypes::ServiceAccount(builder) => builder
                .build()
                .await
                .context("building service-account authenticator")?,
        };
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .context("building reqwest client")?;
        Ok(Self { auth, http })
    }

    pub async fn batch_get(&self, sheet_id: &str, ranges: &[String]) -> Result<BatchGetResponse> {
        tracing::debug!(range_count = ranges.len(), "fetching sheet values");
        let token = self
            .auth
            .token(SCOPES)
            .await
            .context("fetching Sheets access token")?;
        let bearer = token
            .token()
            .ok_or_else(|| anyhow!("ADC returned an empty access token"))?;

        let url =
            format!("https://sheets.googleapis.com/v4/spreadsheets/{sheet_id}/values:batchGet");
        let query: Vec<(&str, &str)> = ranges.iter().map(|r| ("ranges", r.as_str())).collect();

        let resp = self
            .http
            .get(&url)
            .query(&query)
            .bearer_auth(bearer)
            .send()
            .await
            // The URL contains the sheet_id.
            .map_err(reqwest::Error::without_url)
            .context("calling Sheets API")?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!(
                "Sheets API returned {}: {}",
                status,
                body.chars().take(500).collect::<String>()
            ));
        }
        let body = resp
            .json::<BatchGetResponse>()
            .await
            .map_err(reqwest::Error::without_url)
            .context("decoding Sheets API response")?;
        tracing::debug!(
            value_ranges = body.value_ranges.len(),
            "fetched sheet values"
        );
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a1_range_quotes_sheet_name() {
        assert_eq!(a1_range("Pikemen", "G4:P9"), "'Pikemen'!G4:P9");
        assert_eq!(a1_range("King's Cup", "G4:P9"), "'King''s Cup'!G4:P9");
    }
}
