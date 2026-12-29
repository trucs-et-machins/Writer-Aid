//! Replies: headers, dates and the error pages of the two servers.

use super::{HttpResponse, Style};

/// A reply with these headers.
pub(super) fn reply(status: u16, headers: &[(&str, &str)], body: &[u8]) -> HttpResponse {
    let mut all = [("content-length", body.len().to_string())]
        .map(|(name, value)| (name.to_owned(), value))
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    for &(name, value) in headers {
        all.insert(name.to_owned(), value.to_owned());
    }
    HttpResponse {
        status,
        headers: all,
        body: body.to_vec(),
    }
}

/// An error in the server's own form: XML from Nextcloud, a page from Apache. `about` is the
/// path or header it is about.
pub(super) fn error(style: Style, status: u16, about: &str) -> HttpResponse {
    let about = escape(about);
    if style == Style::Nextcloud {
        let name = exception(status);
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <d:error xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\">\n  \
             <s:exception>{name}</s:exception>\n  <s:message>{about}</s:message>\n</d:error>\n"
        );
        let kind = "application/xml; charset=utf-8";
        return reply(status, &[("content-type", kind)], body.as_bytes());
    }
    let body = format!(
        "<!DOCTYPE HTML PUBLIC \"-//IETF//DTD HTML 2.0//EN\">\n<html><head>\n\
         <title>{status}</title>\n</head><body>\n<p>{about}</p>\n</body></html>\n"
    );
    let kind = "text/html; charset=iso-8859-1";
    reply(status, &[("content-type", kind)], body.as_bytes())
}

fn exception(status: u16) -> &'static str {
    match status {
        400 => "Sabre\\DAV\\Exception\\BadRequest",
        401 => "Sabre\\DAV\\Exception\\NotAuthenticated",
        404 => "Sabre\\DAV\\Exception\\NotFound",
        405 => "Sabre\\DAV\\Exception\\MethodNotAllowed",
        409 => "Sabre\\DAV\\Exception\\Conflict",
        412 => "Sabre\\DAV\\Exception\\PreconditionFailed",
        423 => "OCA\\DAV\\Connector\\Sabre\\Exception\\FileLocked",
        507 => "Sabre\\DAV\\Exception\\InsufficientStorage",
        _ => "Sabre\\DAV\\Exception\\Forbidden",
    }
}

/// Text made safe for XML.
pub(super) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The time `millis` after 1970 as HTTP writes it.
pub(super) fn date(millis: u64) -> String {
    let seconds = millis / 1000;
    let days = seconds / 86_400;
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let of_era = shifted % 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let year = year_of_era + era * 400 + u64::from(from_march >= 10);
    let months = "Mar Apr May Jun Jul Aug Sep Oct Nov Dec Jan Feb";
    let weekdays = "Thu Fri Sat Sun Mon Tue Wed";
    let month = pick(months, from_march);
    let weekday = pick(weekdays, days % 7);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{weekday}, {day:02} {month} {year} {hour:02}:{minute:02}:{second:02} GMT")
}

fn pick(names: &'static str, at: u64) -> &'static str {
    let at = usize::try_from(at).unwrap();
    names.split(' ').nth(at).unwrap()
}
