//! comicinfo.rs - The ComicInfo.xml file many archives carry (series, number,
//! writer, ...), shown in the properties (MComix #1, #104).

/// The fields shown, in order: (XML element, label msgid).
const FIELDS: &[(&str, &str)] = &[
    ("Series", "Series"),
    ("Number", "Number"),
    ("Volume", "Volume"),
    ("Title", "Title"),
    ("Writer", "Writer"),
    ("Penciller", "Penciller"),
    ("Inker", "Inker"),
    ("Colorist", "Colorist"),
    ("Letterer", "Letterer"),
    ("CoverArtist", "Cover artist"),
    ("Editor", "Editor"),
    ("Publisher", "Publisher"),
    ("Imprint", "Imprint"),
    ("Genre", "Genre"),
    ("LanguageISO", "Language"),
    ("Web", "Web"),
];

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ComicInfo {
    /// (label msgid, value) of the fields present, in display order.
    pub fields: Vec<(&'static str, String)>,
    /// "2026-12" or "2026" from Year/Month/Day.
    pub date: String,
    pub summary: String,
    pub page_count: Option<usize>,
    /// Manga = "YesAndRightToLeft" asks for right-to-left reading.
    pub right_to_left: bool,
}

/// True for the name of a ComicInfo.xml file (in any folder of the archive).
pub fn is_comicinfo_name(name: &str) -> bool {
    name.rsplit(['/', '\\']).next().is_some_and(|n| n.eq_ignore_ascii_case("ComicInfo.xml"))
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text of the first <tag>...</tag> element (CDATA allowed).
fn element(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = xml.find(&open)? + open.len();
    let e = s + xml[s..].find(&close)?;
    let raw = xml[s..e].trim();
    let v = match raw.strip_prefix("<![CDATA[").and_then(|r| r.strip_suffix("]]>")) {
        Some(c) => c.to_string(),
        None => unescape(raw),
    };
    let v = v.trim().to_string();
    (!v.is_empty()).then_some(v)
}

pub fn parse(bytes: &[u8]) -> Option<ComicInfo> {
    let text = crate::dialogs::decode_text(bytes);
    if !text.contains("<ComicInfo") {
        return None;
    }
    let mut ci = ComicInfo::default();
    for (tag, label) in FIELDS {
        if let Some(v) = element(&text, tag) {
            ci.fields.push((label, v));
        }
    }
    let num = |t: &str| element(&text, t).and_then(|v| v.parse::<i64>().ok()).filter(|&n| n > 0);
    ci.date = match (num("Year"), num("Month"), num("Day")) {
        (Some(y), Some(m), Some(d)) => format!("{y}-{m:02}-{d:02}"),
        (Some(y), Some(m), None) => format!("{y}-{m:02}"),
        (Some(y), _, _) => y.to_string(),
        _ => String::new(),
    };
    ci.summary = element(&text, "Summary").unwrap_or_default();
    ci.page_count = num("PageCount").map(|n| n as usize);
    ci.right_to_left = element(&text, "Manga").is_some_and(|m| m.eq_ignore_ascii_case("YesAndRightToLeft"));
    (!ci.fields.is_empty() || !ci.date.is_empty() || !ci.summary.is_empty()).then_some(ci)
}

impl ComicInfo {
    /// "Series #Number" or the title, for a heading.
    pub fn heading(&self) -> Option<String> {
        let get = |k: &str| self.fields.iter().find(|f| f.0 == k).map(|f| f.1.clone());
        match (get("Series"), get("Number"), get("Title")) {
            (Some(s), Some(n), _) => Some(format!("{s} #{n}")),
            (Some(s), None, _) => Some(s),
            (None, _, Some(t)) => Some(t),
            _ => None,
        }
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn reads_the_usual_fields() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<ComicInfo xmlns:xsd="http://www.w3.org/2001/XMLSchema">
  <Title>El sueño &amp; la cama</Title>
  <Series>Little Nemo</Series>
  <Number>3</Number>
  <Summary><![CDATA[Nemo <vuela> sobre la ciudad.]]></Summary>
  <Year>1905</Year><Month>10</Month>
  <Writer>Winsor McCay</Writer>
  <Manga>YesAndRightToLeft</Manga>
  <PageCount>12</PageCount>
</ComicInfo>"#;
        let ci = super::parse(xml.as_bytes()).unwrap();
        assert_eq!(ci.heading().as_deref(), Some("Little Nemo #3"));
        assert!(ci.fields.contains(&("Title", "El sueño & la cama".into())));
        assert!(ci.fields.contains(&("Writer", "Winsor McCay".into())));
        assert_eq!(ci.date, "1905-10");
        assert_eq!(ci.summary, "Nemo <vuela> sobre la ciudad.");
        assert_eq!(ci.page_count, Some(12));
        assert!(ci.right_to_left);
        assert!(super::is_comicinfo_name("extras/comicinfo.XML"));
        assert!(super::parse(b"<html></html>").is_none());
    }
}
