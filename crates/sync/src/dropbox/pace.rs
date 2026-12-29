//! Keeps to the wait a server asks for when it limits requests (Dropbox and WebDAV).

use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;

use crate::error::SyncError;
use crate::http::{Http, HttpRequest, HttpResponse};

/// The longest wait spent inside a call; during a longer one, calls fail at once.
const SHORT: Duration = Duration::from_secs(10);
/// The longest wait kept, whatever the server names.
const LONGEST: Duration = Duration::from_secs(3600);

/// When a wait is over, by two clocks: the first stops while a phone sleeps, the second can be
/// set back. Whichever gets there first counts.
#[derive(Debug, Clone, Copy)]
struct Until(Instant, SystemTime);

impl Until {
    fn after(wait: Duration) -> Option<Self> {
        let awake = Instant::now().checked_add(wait)?;
        Some(Self(awake, SystemTime::now().checked_add(wait)?))
    }

    fn left(self) -> Duration {
        let awake = self.0.saturating_duration_since(Instant::now());
        let wall = self.1.duration_since(SystemTime::now());
        awake.min(wall.unwrap_or_default())
    }
}

/// An [`Http`] that sends nothing before the time the last refusal named.
#[derive(Debug)]
pub(crate) struct Paced<H> {
    http: H,
    until: Option<Until>,
}

impl<H: Http> Paced<H> {
    pub(crate) const fn new(http: H) -> Self {
        Self { http, until: None }
    }

    /// Waits out a short pause; during a long one the server counts as out of reach.
    fn ready(&mut self) -> Result<(), SyncError> {
        match self.until.map(Until::left) {
            Some(left) if left > SHORT => Err(SyncError::Offline("rate limited".to_owned())),
            Some(left) => {
                std::thread::sleep(left);
                self.until = None;
                Ok(())
            },
            None => Ok(()),
        }
    }

    /// Passes `reply` on, remembering the wait it asks for.
    fn noted(&mut self, reply: HttpResponse) -> HttpResponse {
        if let Some(wait) = wait_asked(&reply) {
            self.until = Until::after(wait.min(LONGEST));
        }
        reply
    }
}

impl<H: Http> Http for Paced<H> {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        self.ready()?;
        let reply = self.http.post(url, headers, body)?;
        Ok(self.noted(reply))
    }

    fn post_capped(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        cap: u64,
    ) -> Result<HttpResponse, SyncError> {
        self.ready()?;
        let reply = self.http.post_capped(url, headers, body, cap)?;
        Ok(self.noted(reply))
    }

    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        self.ready()?;
        let reply = self.http.request(request)?;
        Ok(self.noted(reply))
    }
}

/// The wait a 429 asks of the whole app: the seconds in `Retry-After`, else in its body, else
/// one (`RateLimitError` in Dropbox's `auth.stone`). A 503 can be about one file, which must
/// not hold up the others, so its `Retry-After` is left alone.
fn wait_asked(reply: &HttpResponse) -> Option<Duration> {
    #[derive(Deserialize)]
    struct Limited {
        error: Limit,
    }
    #[derive(Deserialize)]
    struct Limit {
        retry_after: u64,
    }
    if reply.status != 429 {
        return None;
    }
    let header = reply.headers.get("retry-after");
    let named = header.and_then(|value| value.trim().parse().ok());
    let seconds = named.unwrap_or_else(|| {
        let limited = serde_json::from_slice::<Limited>(&reply.body);
        limited.map_or(1, |limited| limited.error.retry_after)
    });
    Some(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::{Duration, Instant, SystemTime};

    use super::{Paced, Until, wait_asked};
    use crate::{Http, HttpResponse, SyncError};

    /// The seconds a reply asks to wait.
    fn asked(status: u16, header: Option<&str>, body: &str) -> Option<u64> {
        let headers = header.map(|value| ("retry-after".to_owned(), value.to_owned()));
        let reply = HttpResponse {
            status,
            headers: headers.into_iter().collect::<BTreeMap<_, _>>(),
            body: body.as_bytes().to_vec(),
        };
        wait_asked(&reply).as_ref().map(Duration::as_secs)
    }

    #[test]
    fn reads_the_wait_from_the_header_then_the_body() {
        let body = r#"{"error": {"reason": {".tag": "too_many_requests"}, "retry_after": 7}}"#;
        assert_eq!(asked(429, Some("30"), body), Some(30), "the header");
        assert_eq!(asked(429, None, body), Some(7), "the body");
        assert_eq!(asked(429, Some("soon"), body), Some(7), "an odd header");
        assert_eq!(asked(429, None, "plain words"), Some(1), "the default");
        assert_eq!(asked(503, Some("20"), body), None, "maybe one file only");
        assert_eq!(asked(200, Some("30"), body), None, "not a refusal");
    }

    #[test]
    fn a_wait_ends_by_either_clock() {
        let hour = Duration::from_secs(3600);
        let (now, wall) = (Instant::now(), SystemTime::now());
        let slept = Until(now + hour, wall);
        assert_eq!(slept.left(), Duration::ZERO, "the phone slept");
        let set_back = Until(now, wall + hour);
        assert_eq!(set_back.left(), Duration::ZERO, "the clock was set back");
        assert!(Until::after(hour).unwrap().left() > hour / 2, "still on");
    }

    /// Answers a capped request with its cap, and refuses any other.
    struct Capped;

    impl Http for Capped {
        fn post(
            &mut self,
            _url: &str,
            _headers: &[(&str, &str)],
            _body: &[u8],
        ) -> Result<HttpResponse, SyncError> {
            Err(SyncError::Auth)
        }

        fn post_capped(
            &mut self,
            _url: &str,
            _headers: &[(&str, &str)],
            _body: &[u8],
            cap: u64,
        ) -> Result<HttpResponse, SyncError> {
            Ok(HttpResponse {
                status: 200,
                headers: BTreeMap::new(),
                body: cap.to_string().into_bytes(),
            })
        }
    }

    #[test]
    fn the_cap_of_a_download_reaches_the_client_that_reads_it() {
        let reply = Paced::new(Capped).post_capped("", &[], &[], 42).unwrap();
        assert_eq!(reply.body, b"42");
    }
}
