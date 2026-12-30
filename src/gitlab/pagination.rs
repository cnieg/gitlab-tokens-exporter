//! Retrieve resources (projects, groups and users) and the associated tokens using gitlab offset based pagination

use anyhow::{Context as _, bail};
use reqwest::StatusCode;
use serde::de::DeserializeOwned;
use tracing::{debug, error, instrument, warn};

use crate::config::CONFIG;

/// Controls how [`get_paginated_items`] handles `403 Forbidden` and `404 Not Found`
/// responses from GitLab.
pub enum Fetch {
    /// Treat every non-success HTTP status (including `403` and `404`) as an error.
    All,
    /// Treat `403 Forbidden` or `404 Not Found` on `start_url` as an empty result,
    /// indicating that the GitLab feature is disabled for that project or group.
    ///
    /// The `String` parameter will be printed as warning message
    AllowDisabled(String),
}

#[instrument(skip_all)]
/// Checks that `url` uses the `https` scheme and points to the configured GitLab
/// host (`CONFIG.connection.hostname`), so that it is safe to send the
/// `PRIVATE-TOKEN` header to it.
///
/// This prevents a malicious or compromised GitLab server, a caching proxy, or a
/// man-in-the-middle (notably when `ACCEPT_INVALID_CERTS=yes` disables certificate
/// validation) from pointing a `Link` header's `rel="next"` at an attacker-controlled
/// host, which would receive the token in the request headers.
fn is_url_on_configured_host(url: &str) -> bool {
    let Ok(parsed_url) = reqwest::Url::parse(url) else {
        error!("pagination link '{url}' could not be parsed as a URL");
        return false;
    };

    // All GitLab API URLs are built as `https://{GITLAB_HOSTNAME}/...`, where
    // `GITLAB_HOSTNAME` is normally a plain hostname, but may include a port.
    let hostname = &CONFIG.connection.hostname;
    let (expected_host, expected_port) = hostname
        .split_once(':')
        .map_or((hostname.as_str(), None), |(host, port)| (host, Some(port)));

    if parsed_url.scheme() == "https"
        && parsed_url.host_str() == Some(expected_host)
        && expected_port.is_none_or(|port| {
            port.parse::<u16>()
                .is_ok_and(|port_number| parsed_url.port_or_known_default() == Some(port_number))
        })
    {
        return true;
    }

    error!(
        "pagination link {url} does not point to the configured GitLab host (scheme '{}', host {:?}, port {:?}; expected host '{expected_host}', port '{expected_port:?}')",
        parsed_url.scheme(),
        parsed_url.host_str(),
        parsed_url.port_or_known_default()
    );

    false
}

#[instrument(skip_all, err)]
/// Starting from `start_url`, get all the items, using the 'link' header to go through all the pages
/// cf <https://docs.gitlab.com/api/rest/#offset-based-pagination>
///
/// `next` links are only followed when they point back to the configured GitLab
/// host (see [`is_url_on_configured_host`]); otherwise an error is returned
pub async fn get_paginated_items<T>(start_url: &str, policy: Fetch) -> Result<Vec<T>, anyhow::Error>
where
    T: DeserializeOwned,
{
    let mut result: Vec<T> = Vec::new();
    let mut next_url: Option<String> = Some(start_url.to_owned());

    while let Some(current_url) = next_url {
        let permit = CONFIG
            .concurrent_requests_semaphore
            .acquire()
            .await
            .context("failed to acquire `concurrent_requests_semaphore`")?;

        debug!("trying to GET {current_url}");

        let resp = CONFIG
            .connection
            .http_client
            .get(&current_url)
            .header("PRIVATE-TOKEN", &CONFIG.connection.token)
            .send()
            .await
            .with_context(|| format!("failed to GET {current_url}"))?;

        if let Fetch::AllowDisabled(warning) = &policy
            && current_url == start_url
            && matches!(resp.status(), StatusCode::FORBIDDEN | StatusCode::NOT_FOUND)
        {
            warn!("{warning}");
            return Ok(Vec::new());
        }

        let ok_resp = resp
            .error_for_status()
            .with_context(|| format!("URL {current_url} returned an error"))?;

        debug!("Got a response for {current_url}");

        next_url = ok_resp
            .headers()
            .get("link")
            .and_then(|header_value| header_value.to_str().ok())
            .and_then(|header_value_str| parse_link_header::parse_with_rel(header_value_str).ok())
            .and_then(|mut links| links.remove("next").map(|link| link.raw_uri));

        debug!(?next_url);

        if let Some(url) = &next_url
            && !is_url_on_configured_host(url)
        {
            bail!(
                "not following pagination link {url}: it does not point to the configured GitLab host!"
            );
        }

        let raw_json = ok_resp
            .text()
            .await
            .with_context(|| format!("failed to get response text from {current_url}"))?;

        drop(permit);

        let mut items: Vec<T> = serde_json::from_str(&raw_json).with_context(|| {
            format!("failed to decode raw_json={raw_json}. current_url={current_url}")
        })?;

        result.append(&mut items);
    }

    debug!("done! (start_url was {start_url})");

    Ok(result)
}

#[cfg(test)]
mod tests {
    use crate::{config::CONFIG, gitlab::pagination::is_url_on_configured_host};

    #[test]
    fn url_on_configured_host_is_accepted() {
        let hostname = &CONFIG.connection.hostname;
        assert!(is_url_on_configured_host(&format!(
            "https://{hostname}/api/v4/projects?page=2"
        )));
    }

    #[test]
    fn url_on_other_host_is_rejected() {
        assert!(!is_url_on_configured_host(
            "https://evil.example.com/api/v4/projects?page=2"
        ));
    }

    #[test]
    fn url_on_lookalike_host_is_rejected() {
        let hostname = &CONFIG.connection.hostname;
        assert!(!is_url_on_configured_host(&format!(
            "https://{hostname}.evil.com/"
        )));
    }

    #[test]
    fn url_with_userinfo_spoof_is_rejected() {
        let hostname = &CONFIG.connection.hostname;
        assert!(!is_url_on_configured_host(&format!(
            "https://{hostname}@evil.com/"
        )));
    }

    #[test]
    fn url_with_http_scheme_is_rejected() {
        let hostname = &CONFIG.connection.hostname;
        assert!(!is_url_on_configured_host(&format!(
            "http://{hostname}/api/v4/projects?page=2"
        )));
    }

    #[test]
    fn unparseable_url_is_rejected() {
        assert!(!is_url_on_configured_host("not a url"));
    }
}
