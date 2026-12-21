//! The standard manuscript `.docx`: the zip opens, every part is well-formed XML, and the
//! text is what a submission needs (italics, scene breaks, plain links, no comments, TK marked).

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;
    use wa_domain::{
        Extra, ManuscriptStyle, Page, PageId, PageMeta, Rank, Timestamp, link_markup,
        manuscript_docx,
    };

    const NOW: Timestamp = Timestamp::from_millis(1_764_000_000_000);

    type Pages = BTreeMap<PageId, Page>;
    type Row<'a> = (u8, &'a str, &'a str, Option<u8>, &'a str);

    const fn id(number: u8) -> PageId {
        PageId::from_bytes([number; 16])
    }

    fn add(pages: &mut Pages, (number, kind, title, parent, body): Row<'_>) {
        let parent = parent.map(id);
        let siblings = pages.values().filter(|page| page.meta.parent == parent);
        let rank = Rank::between(siblings.map(|page| &page.meta.rank).max(), None);
        let meta = json!({"kind": kind, "title": title, "parent": parent, "rank": rank,
            "created": NOW, "updated": NOW});
        let meta: PageMeta = serde_json::from_value(meta).unwrap();
        let (id, body) = (id(number), body.to_owned());
        pages.insert(
            id,
            Page {
                id,
                meta,
                body,
                extra: Extra::new(),
            },
        );
    }

    fn fixture() -> Pages {
        let bram = link_markup(id(31), Some("the captain"));
        let first = format!("Mira asked {bram} %%which gate?%% at *dusk*.\nShe & he <waited> TK.");
        let mut pages = Pages::new();
        for row in [
            (31, "character", "Bram Hollis", None, ""),
            (10, "book", "The Salt Road", None, "A blurb."),
            (11, "chapter", "Arrival", Some(10), "%% open on the gate %%"),
            (12, "scene", "Gate", Some(11), &first),
            (
                13,
                "scene",
                "Inn",
                Some(11),
                "Of [[Smoke|smoke]], **salt**.",
            ),
            (14, "chapter", "Night", Some(10), "No one slept."),
        ] {
            add(&mut pages, row);
        }
        pages
    }

    fn style() -> ManuscriptStyle {
        ManuscriptStyle {
            name: "Ana Ruiz".into(),
            contact: "1 Salt Lane\nana@example.com".into(),
            ..ManuscriptStyle::default()
        }
    }

    fn u16_at(bytes: &[u8], at: usize) -> usize {
        usize::from(u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()))
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0_u32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    /// Reads a stored zip back through its central directory, checking every CRC.
    fn unzip(bytes: &[u8]) -> BTreeMap<String, String> {
        let end = bytes.len() - 22;
        assert_eq!(u32_at(bytes, end), 0x0605_4B50, "end record");
        let count = u16_at(bytes, end + 10);
        let mut at = usize::try_from(u32_at(bytes, end + 16)).unwrap();
        let mut files = BTreeMap::new();
        for _ in 0..count {
            assert_eq!(u32_at(bytes, at), 0x0201_4B50, "central record");
            assert_eq!(u16_at(bytes, at + 10), 0, "stored");
            let (crc, size) = (
                u32_at(bytes, at + 16),
                usize::try_from(u32_at(bytes, at + 24)).unwrap(),
            );
            let name_len = u16_at(bytes, at + 28);
            let skip = name_len + u16_at(bytes, at + 30) + u16_at(bytes, at + 32);
            let name = String::from_utf8(bytes[at + 46..at + 46 + name_len].to_vec()).unwrap();
            let local = usize::try_from(u32_at(bytes, at + 42)).unwrap();
            assert_eq!(u32_at(bytes, local), 0x0403_4B50, "local header of {name}");
            let start = local + 30 + u16_at(bytes, local + 26) + u16_at(bytes, local + 28);
            let data = &bytes[start..start + size];
            assert_eq!(crc32(data), crc, "crc of {name}");
            files.insert(name, String::from_utf8(data.to_vec()).unwrap());
            at += 46 + skip;
        }
        files
    }

    /// Panics unless `xml` is well-formed: one root, balanced tags, quoted attributes and
    /// only the five predefined entities.
    fn check_xml(name: &str, xml: &str) {
        let body = xml
            .strip_prefix("<?xml")
            .and_then(|rest| rest.split_once("?>"))
            .map_or(xml, |(_, rest)| rest);
        let mut stack: Vec<&str> = Vec::new();
        let mut roots = 0;
        let mut rest = body;
        while let Some((text, after)) = rest.split_once('<') {
            check_text(name, text);
            let (tag, next) = after
                .split_once('>')
                .unwrap_or_else(|| panic!("{name}: unclosed tag"));
            rest = next;
            if let Some(closing) = tag.strip_prefix('/') {
                assert_eq!(stack.pop(), Some(closing), "{name}: </{closing}> matches");
                continue;
            }
            let empty = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let (element, attributes) = tag.split_once(' ').unwrap_or((tag, ""));
            check_attributes(name, attributes);
            if stack.is_empty() {
                roots += 1;
            }
            if !empty {
                stack.push(element);
            }
        }
        check_text(name, rest);
        assert!(stack.is_empty(), "{name}: {stack:?} left open");
        assert_eq!(roots, 1, "{name}: one root element");
    }

    fn check_text(name: &str, text: &str) {
        assert!(
            !text.contains('>') || text.trim().is_empty(),
            "{name}: stray > in {text:?}"
        );
        for (_, entity) in text.split('&').enumerate().skip(1) {
            let known = ["amp;", "lt;", "gt;", "quot;", "apos;"];
            assert!(
                known.iter().any(|known| entity.starts_with(known)),
                "{name}: entity in {text:?}"
            );
        }
    }

    fn check_attributes(name: &str, attributes: &str) {
        let mut rest = attributes.trim();
        while !rest.is_empty() {
            let (key, value) = rest
                .split_once("=\"")
                .unwrap_or_else(|| panic!("{name}: attribute {rest:?}"));
            assert!(
                !key.trim().is_empty() && !key.contains(' '),
                "{name}: key {key:?}"
            );
            let (value, after) = value
                .split_once('"')
                .unwrap_or_else(|| panic!("{name}: unquoted"));
            assert!(!value.contains('<'), "{name}: < in a value");
            check_text(name, value);
            rest = after.trim_start();
        }
    }

    #[test]
    fn the_docx_opens_and_every_part_is_well_formed() {
        let bytes = manuscript_docx(id(10), &fixture(), &style());
        assert_eq!(
            bytes,
            manuscript_docx(id(10), &fixture(), &style()),
            "no clock"
        );
        let files = unzip(&bytes);
        let names: Vec<&str> = files.keys().map(String::as_str).collect();
        assert!(
            names.contains(&"[Content_Types].xml") && names.contains(&"word/document.xml"),
            "{names:?}"
        );
        for (name, xml) in &files {
            check_xml(name, xml);
        }
        assert!(
            files["word/header1.xml"].contains("Ruiz / SALT / "),
            "running header"
        );
    }

    #[test]
    fn the_text_is_ready_to_submit() {
        let files = unzip(&manuscript_docx(id(10), &fixture(), &style()));
        let xml = &files["word/document.xml"];
        for (needle, what) in [
            ("about 100 words", "rounded count"),
            (
                "<w:i/></w:rPr><w:t xml:space=\"preserve\">dusk<",
                "real italics",
            ),
            (
                "<w:b/></w:rPr><w:t xml:space=\"preserve\">salt<",
                "bold kept",
            ),
            (">Mira asked the captain at <", "links as text, no comments"),
            (">Of smoke, <", "title links flattened"),
            ("She &amp; he &lt;waited&gt; <", "escaped"),
            ("\"yellow\"/></w:rPr><w:t xml:space=\"preserve\">TK<", "TK"),
            (">END<", "END"),
        ] {
            assert!(xml.contains(needle), "{what}: {needle}");
        }
        for gone in ["[[", "gate?", "open on", "blurb"] {
            assert!(!xml.contains(gone), "{gone} left out");
        }
        assert_eq!(xml.matches(">#<").count(), 1, "one scene break");
        assert_eq!(
            xml.matches("WaChapter").count(),
            2,
            "two chapters on new pages"
        );
    }
}
