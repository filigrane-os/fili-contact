// One person = one vCard 4.0 file (RFC 6350), so that nothing is locked in: any address book reads FN, EMAIL, TEL and ORG.
// What Rolodex needs on top is kept in X-FILI-ROW lines, one per row of a provider (docs/api.md of Filigrane, "Contacts"):
// the row as JSON (its provider, id, source, account, name, addresses, numbers, the command that opens it, when it was last
// seen), so that a refresh knows which card a row already belongs to and the card can say where each value came from.
use serde_json::{Value, json};

/// A row of a provider, as the card keeps it
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// The provider (the name of its file, `fili-mail`)
    pub provider: String,
    pub id: String,
    pub source: String,
    pub account: String,
    pub name: String,
    pub emails: Vec<String>,
    pub phones: Vec<String>,
    pub org: String,
    pub address: String,
    /// `YYYY-MM-DD`, or `--MM-DD` without the year
    pub birthday: String,
    pub note: String,
    pub open: String,
    /// A picture file of the person (absolute path)
    pub photo: String,
    /// A command that fetches the picture and prints the path of its file (docs/api.md, "Contacts")
    pub photo_cmd: String,
    pub seen: i64,
}

impl Row {
    /// A row of the contract (`{"v":1,"id",...}`); None when it is not one
    pub fn from_contract(provider: &str, v: &Value) -> Option<Row> {
        if v["v"] != 1 {
            return None;
        }
        let strings = |k: &str| -> Vec<String> {
            v[k].as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(clean)
                .filter(|s| !s.is_empty())
                .collect()
        };
        let text = |k: &str| v[k].as_str().map(clean).unwrap_or_default();
        let row = Row {
            provider: provider.to_string(),
            id: v["id"].as_str()?.to_string(),
            source: text("source"),
            account: text("account"),
            name: text("name"),
            emails: strings("emails")
                .into_iter()
                .filter(|e| e.contains('@'))
                .collect(),
            phones: strings("phones"),
            org: text("org"),
            address: text("address"),
            birthday: text("birthday"),
            note: v["note"].as_str().map(clean_note).unwrap_or_default(),
            open: text("open"),
            photo: text("photo").trim_start_matches("file://").to_string(),
            photo_cmd: text("photo_cmd"),
            seen: v["seen"].as_i64().unwrap_or(0).max(0),
        };
        (!row.name.is_empty() || !row.emails.is_empty() || !row.phones.is_empty()).then_some(row)
    }

    /// What identifies the row across refreshes
    pub fn key(&self) -> String {
        format!("{}\u{1f}{}", self.provider, self.id)
    }

    fn to_json(&self) -> Value {
        let mut o = json!({"provider": self.provider, "id": self.id, "source": self.source, "name": self.name,
            "emails": self.emails, "phones": self.phones});
        for (k, v) in [
            ("account", &self.account),
            ("org", &self.org),
            ("address", &self.address),
            ("birthday", &self.birthday),
            ("note", &self.note),
            ("open", &self.open),
            ("photo", &self.photo),
            ("photo_cmd", &self.photo_cmd),
        ] {
            if !v.is_empty() {
                o[k] = json!(v);
            }
        }
        if self.seen > 0 {
            o["seen"] = json!(self.seen);
        }
        o
    }

    fn from_json(v: &Value) -> Option<Row> {
        let mut c = v.clone();
        c["v"] = json!(1);
        Row::from_contract(v["provider"].as_str()?, &c)
    }
}

/// The type of a picture file by its first bytes, None for anything else (only rasters Qt Quick reads everywhere)
pub fn picture_mime(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if data.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if data.starts_with(b"GIF8") {
        Some("image/gif")
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if data.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

pub fn extension_of(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        _ => "jpg",
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Standard base64, whitespace ignored; None when it is not base64
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for b in text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
    {
        let v = u32::try_from(B64.iter().position(|x| *x == b)?).ok()?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            // Only the 8 bits above `bits` are left in `acc` (masked below): the cast keeps all of them
            #[allow(clippy::cast_possible_truncation)]
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// A note: lines allowed, no other control character
fn clean_note(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .trim()
        .to_string()
}

/// A birthday as `YYYY-MM-DD` or `--MM-DD` (what the vCard of other books write as `19900131` is read too)
pub fn birthday(s: &str) -> Option<String> {
    let s = s.trim();
    let d = |a: &str| !a.is_empty() && a.bytes().all(|b| b.is_ascii_digit());
    let (y, m, day) = if let Some(r) = s.strip_prefix("--") {
        let r = r.replace('-', "");
        (None, r.get(0..2)?.to_string(), r.get(2..4)?.to_string())
    } else {
        let r = s.replace('-', "");
        if r.len() != 8 {
            return None;
        }
        (
            Some(r.get(0..4)?.to_string()),
            r.get(4..6)?.to_string(),
            r.get(6..8)?.to_string(),
        )
    };
    let (mi, di): (u32, u32) = (m.parse().ok()?, day.parse().ok()?);
    if !d(&m)
        || !d(&day)
        || !(1..=12).contains(&mi)
        || !(1..=31).contains(&di)
        || y.as_ref().is_some_and(|y| !d(y))
    {
        return None;
    }
    Some(match y {
        Some(y) => format!("{y}-{m}-{day}"),
        None => format!("--{m}-{day}"),
    })
}

/// One line of text, without control characters
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// A person
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub uid: String,
    pub name: String,
    pub org: String,
    pub address: String,
    pub birthday: String,
    pub note: String,
    /// A picture: a file path, or while a foreign vCard is read the `data:` URI it carried (see `edit::import`)
    pub photo: String,
    pub emails: Vec<String>,
    /// Phone keys (E.164 when known, see phone.rs)
    pub phones: Vec<String>,
    pub rows: Vec<Row>,
}

impl Card {
    /// The last exchange with this person (seconds), 0 when unknown
    pub fn seen(&self) -> i64 {
        self.rows.iter().map(|r| r.seen).max().unwrap_or(0)
    }
}

pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('\n', "\\n")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A content line folded at 75 octets (continuation lines start with a space), on character boundaries
pub fn fold(line: &str, out: &mut String) {
    let mut width = 0;
    for c in line.chars() {
        let n = c.len_utf8();
        if width + n > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += n;
    }
    out.push_str("\r\n");
}

pub fn write(card: &Card) -> String {
    write_with(card, true, false)
}

/// `rows`: with what Rolodex keeps for itself (X-FILI-ROW). `embed`: the picture inside the file, for other address books; else
/// a `file://` link to it
pub fn write_with(card: &Card, rows: bool, embed: bool) -> String {
    let mut out = String::new();
    let mut line = |l: String| fold(&l, &mut out);
    line("BEGIN:VCARD".into());
    line("VERSION:4.0".into());
    line(format!("UID:{}", escape(&card.uid)));
    line(format!("FN:{}", escape(&card.name)));
    if !card.org.is_empty() {
        line(format!("ORG:{}", escape(&card.org)));
    }
    for e in &card.emails {
        line(format!("EMAIL:{}", escape(e)));
    }
    for p in &card.phones {
        if p.starts_with('+') {
            line(format!("TEL;VALUE=uri:tel:{p}"));
        } else {
            line(format!("TEL;VALUE=text:{}", escape(p)));
        }
    }
    if !card.address.is_empty() {
        line(format!("ADR:;;{};;;;", escape(&card.address)));
    }
    if !card.birthday.is_empty() {
        line(format!(
            "BDAY:{}",
            card.birthday.strip_prefix("--").map_or_else(
                || card.birthday.replace('-', ""),
                |r| format!("--{}", r.replace('-', ""))
            )
        ));
    }
    if !card.note.is_empty() {
        line(format!("NOTE:{}", escape(&card.note)));
    }
    if card.photo.starts_with('/') {
        if !embed {
            line(format!("PHOTO;VALUE=uri:file://{}", card.photo));
        } else if let Some((mime, bytes)) = std::fs::read(&card.photo)
            .ok()
            .filter(|b| b.len() <= 2 * 1024 * 1024)
            .and_then(|b| Some((picture_mime(&b)?, b)))
        {
            line(format!(
                "PHOTO:data:{mime};base64,{}",
                base64_encode(&bytes)
            ));
        }
    }
    for r in card.rows.iter().filter(|_| rows) {
        line(format!("X-FILI-ROW:{}", escape(&r.to_json().to_string())));
    }
    line("END:VCARD".into());
    out
}

/// The card of a file; None when it is not a vCard with a UID
pub fn read(text: &str) -> Option<Card> {
    // Unfold: a line that starts with a space or a tab continues the previous one
    let mut lines: Vec<String> = Vec::new();
    for l in text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)) {
        if let Some(rest) = l.strip_prefix([' ', '\t'])
            && let Some(last) = lines.last_mut()
        {
            last.push_str(rest);
        } else if !l.is_empty() {
            lines.push(l.to_string());
        }
    }
    let mut card = Card::default();
    let mut inside = false;
    for l in lines {
        let Some((head, value)) = split_value(&l) else {
            continue;
        };
        let name = head.split(';').next().unwrap_or("").to_ascii_uppercase();
        // A property can carry a group ("item1.EMAIL")
        let name = name.rsplit('.').next().unwrap_or("").to_string();
        match name.as_str() {
            "BEGIN" if value.eq_ignore_ascii_case("VCARD") => inside = true,
            "END" if value.eq_ignore_ascii_case("VCARD") => break,
            _ if !inside => {}
            "UID" => card.uid = unescape(value),
            "FN" => card.name = unescape(value),
            "ORG" => card.org = unescape(value).trim_matches(';').replace(';', ", "),
            "EMAIL" => card.emails.push(unescape(value)),
            "ADR" => {
                card.address = value
                    .split(';')
                    .map(unescape)
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            "BDAY" => card.birthday = birthday(value).unwrap_or_default(),
            "NOTE" => card.note = clean_note(&unescape(value)),
            "PHOTO" => {
                let params = head.to_ascii_uppercase();
                card.photo = if let Some(path) = value.strip_prefix("file://") {
                    path.to_string()
                } else if value.starts_with("data:") {
                    value.to_string()
                } else if params.contains("ENCODING=B") || params.contains("BASE64") {
                    // vCard 3.0: `PHOTO;ENCODING=b;TYPE=JPEG:<base64>`
                    let kind = params
                        .split("TYPE=")
                        .nth(1)
                        .and_then(|t| t.split([';', ':']).next())
                        .unwrap_or("JPEG")
                        .to_ascii_lowercase();
                    format!("data:image/{kind};base64,{value}")
                } else {
                    String::new()
                };
            }
            "TEL" => card
                .phones
                .push(value.strip_prefix("tel:").unwrap_or(value).to_string()),
            "X-FILI-ROW" => {
                if let Some(row) = serde_json::from_str(&unescape(value))
                    .ok()
                    .as_ref()
                    .and_then(Row::from_json)
                {
                    card.rows.push(row);
                }
            }
            _ => {}
        }
    }
    (!card.uid.is_empty()).then_some(card)
}

/// "NAME;PARAM=a:b:VALUE" -> ("NAME;PARAM=a:b", "VALUE"): the first colon outside a quoted parameter value
fn split_value(line: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => return Some((&line[..i], &line[i + 1..])),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Card {
        Card {
            uid: "urn:uuid:1".into(),
            name: "Ada Lovelace, Countess; of Lovelace".into(),
            org: "Analytical Engines".into(),
            address: "1 St James's Square, London".into(),
            birthday: "1815-12-10".into(),
            note: "First line\nSecond; line".into(),
            photo: String::new(),
            emails: vec!["ada@example.org".into()],
            phones: vec!["+33612345678".into(), "38100".into()],
            rows: vec![Row {
                provider: "fili-im".into(),
                id: "whatsapp-1:33612345678@s.whatsapp.net".into(),
                source: "whatsapp".into(),
                account: "WhatsApp".into(),
                name: "Ada".into(),
                phones: vec!["+33612345678".into()],
                open: "fili-im open 42".into(),
                seen: 1_795_000_000,
                ..Row::default()
            }],
        }
    }

    #[test]
    fn a_card_reads_back_the_same() {
        let card = sample();
        let text = write(&card);
        assert!(text.contains("FN:Ada Lovelace\\, Countess\\; of Lovelace\r\n"));
        assert!(text.contains("TEL;VALUE=uri:tel:+33612345678\r\n"));
        assert!(text.lines().all(|l| l.len() <= 76), "lines are folded");
        assert_eq!(read(&text), Some(card));
    }

    #[test]
    fn base64_round_trips_and_pictures_are_told_by_their_bytes() {
        for data in [
            &b""[..],
            b"a",
            b"ab",
            b"abc",
            b"abcd",
            &[0, 255, 128, 7, 9][..],
        ] {
            assert_eq!(base64_decode(&base64_encode(data)).unwrap(), data);
        }
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_decode("TW\nFu").unwrap(), b"Man");
        assert!(base64_decode("***").is_none());
        assert_eq!(picture_mime(b"\xff\xd8\xffxx"), Some("image/jpeg"));
        assert_eq!(picture_mime(b"<svg"), None);
    }

    #[test]
    fn a_photo_is_a_link_in_the_store_and_inside_an_export() {
        let dir = std::env::temp_dir().join(format!("fili-contact-photo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p.png");
        std::fs::write(&file, b"\x89PNG\r\n\x1a\n0123").unwrap();
        let card = Card {
            uid: "u".into(),
            name: "A".into(),
            photo: file.display().to_string(),
            ..Card::default()
        };
        let own = write_with(&card, false, false);
        assert!(own.contains("PHOTO;VALUE=uri:file://") && read(&own).unwrap().photo == card.photo);
        let export = write_with(&card, false, true);
        assert!(export.contains("PHOTO:data:image/png;base64,"));
        assert!(
            read(&export)
                .unwrap()
                .photo
                .starts_with("data:image/png;base64,")
        );
        let v3 = "BEGIN:VCARD\nVERSION:3.0\nUID:x\nFN:G\nPHOTO;ENCODING=b;TYPE=JPEG:/9j/4AAQ\nEND:VCARD\n";
        assert!(
            read(v3)
                .unwrap()
                .photo
                .starts_with("data:image/jpeg;base64,/9j/")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_a_card_of_another_address_book() {
        let text = "BEGIN:VCARD\nVERSION:3.0\nUID:x\nFN:Sam\nitem1.EMAIL;TYPE=INTERNET:sam@example.org\nTEL;TYPE=\"cell,voice\":06 12\n 34 56 78\nORG:Acme;Sales\nEND:VCARD\n";
        let card = read(text).unwrap();
        assert_eq!(card.name, "Sam");
        assert_eq!(card.emails, vec!["sam@example.org"]);
        assert_eq!(card.phones, vec!["06 1234 56 78"]);
        assert_eq!(card.org, "Acme, Sales");
    }

    #[test]
    fn rows_of_the_contract() {
        let v = json!({"v":1,"id":"a","name":" Sam\n","emails":["x@y.z","nope"],"phones":[],"source":"demo"});
        let row = Row::from_contract("demo", &v).unwrap();
        assert_eq!(row.name, "Sam");
        assert_eq!(row.emails, vec!["x@y.z"]);
        assert!(Row::from_contract("demo", &json!({"v":2,"id":"a","name":"Sam"})).is_none());
        assert!(
            Row::from_contract(
                "demo",
                &json!({"v":1,"id":"a","name":"","emails":[],"phones":[]})
            )
            .is_none()
        );
    }
}
