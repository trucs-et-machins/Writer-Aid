//! The fixed parts of the package: content types, relationships, styles and headers.

use super::style::ManuscriptFont;
use super::text::escape;

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

/// `[Content_Types].xml`.
pub(super) fn content_types() -> String {
    let part = |name: &str, kind: &str| {
        format!(r#"<Override PartName="/word/{name}.xml" ContentType="{WML}.{kind}+xml"/>"#)
    };
    format!(
        concat!(
            "{xml}",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
            r#"<Default Extension="rels" "#,
            r#"ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
            r#"<Default Extension="xml" ContentType="application/xml"/>"#,
            "{document}{styles}{header}{first}</Types>",
        ),
        xml = XML,
        document = part("document", "document.main"),
        styles = part("styles", "styles"),
        header = part("header1", "header"),
        first = part("header2", "header"),
    )
}

/// `_rels/.rels`: where the document is.
pub(super) fn package_rels() -> String {
    relationships(&[("rIdDocument", "officeDocument", "word/document.xml")])
}

/// `word/_rels/document.xml.rels`: the styles and both headers.
pub(super) fn document_rels() -> String {
    relationships(&[
        ("rIdStyles", "styles", "styles.xml"),
        ("rIdHeader", "header", "header1.xml"),
        ("rIdFirst", "header", "header2.xml"),
    ])
}

fn relationships(items: &[(&str, &str, &str)]) -> String {
    let mut xml = format!(
        r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#
    );
    for (id, kind, target) in items {
        xml.extend([r#"<Relationship Id=""#, id, r#"" Type=""#, REL, "/", kind]);
        xml.extend([r#"" Target=""#, target, r#""/>"#]);
    }
    xml.push_str("</Relationships>");
    xml
}

/// `word/header1.xml`: `header` then the page number, at the right.
pub(super) fn running_header(header: &str) -> String {
    let text = escape(header);
    header_part(&format!(
        concat!(
            r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#,
            r#"<w:fldSimple w:instr=" PAGE "><w:r><w:t>2</w:t></w:r></w:fldSimple>"#,
        ),
        text = text,
    ))
}

/// `word/header2.xml`: the first page shows no header.
pub(super) fn first_header() -> String {
    header_part("")
}

fn header_part(runs: &str) -> String {
    format!(
        r#"{XML}<w:hdr xmlns:w="{W}"><w:p><w:pPr><w:pStyle w:val="WaHeader"/></w:pPr>{runs}</w:p></w:hdr>"#
    )
}

/// The paragraph styles: id, the style it builds on, and its paragraph properties.
const STYLES: [(&str, &str, &str); 9] = [
    (
        "Normal",
        "",
        r#"<w:ind w:firstLine="720"/><w:jc w:val="left"/>"#,
    ),
    (
        "WaPlain",
        "Normal",
        concat!(
            r#"<w:tabs><w:tab w:val="right" w:pos="9360"/></w:tabs>"#,
            r#"<w:spacing w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/>"#,
        ),
    ),
    (
        "WaCentered",
        "Normal",
        r#"<w:ind w:firstLine="0"/><w:jc w:val="center"/>"#,
    ),
    ("WaTitle", "WaCentered", r#"<w:spacing w:before="2880"/>"#),
    (
        "WaChapter",
        "WaCentered",
        concat!(
            r#"<w:keepNext/><w:pageBreakBefore/><w:spacing w:before="3600" w:after="480"/>"#,
            r#"<w:outlineLvl w:val="0"/>"#,
        ),
    ),
    (
        "WaSubhead",
        "Normal",
        r#"<w:keepNext/><w:ind w:firstLine="0"/>"#,
    ),
    (
        "WaQuote",
        "Normal",
        r#"<w:ind w:left="720" w:right="720" w:firstLine="0"/>"#,
    ),
    (
        "WaList",
        "Normal",
        concat!(
            r#"<w:tabs><w:tab w:val="left" w:pos="1080"/></w:tabs>"#,
            r#"<w:ind w:left="1080" w:hanging="360"/>"#,
        ),
    ),
    (
        "WaHeader",
        "Normal",
        concat!(
            r#"<w:spacing w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/>"#,
            r#"<w:jc w:val="right"/>"#,
        ),
    ),
];

/// `word/styles.xml`: 12 pt, double-spaced, half-inch first-line indent, left-aligned;
/// chapters on a new page a third down, centred; headings inside a scene flush left, quotes
/// indented both sides, list lines hanging after their "•" or number.
pub(super) fn styles(font: ManuscriptFont) -> String {
    let mut xml = format!(
        concat!(
            r#"{xml}<w:styles xmlns:w="{w}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}" w:eastAsia="{f}"/>"#,
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:before="0" w:after="0" w:line="480" "#,
            r#"w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        ),
        xml = XML,
        w = W,
        f = font.family(),
    );
    for (id, based_on, paragraph) in STYLES {
        let default = if id == "Normal" {
            r#" w:default="1""#
        } else {
            ""
        };
        xml.push_str(r#"<w:style w:type="paragraph""#);
        xml.push_str(default);
        xml.extend([r#" w:styleId=""#, id, r#""><w:name w:val=""#, id, r#""/>"#]);
        if !based_on.is_empty() {
            xml.extend([r#"<w:basedOn w:val=""#, based_on, r#""/>"#]);
        }
        xml.extend(["<w:qFormat/><w:pPr>", paragraph, "</w:pPr></w:style>"]);
    }
    xml.push_str("</w:styles>");
    xml
}
