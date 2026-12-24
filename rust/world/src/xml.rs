//! An XML document as the definition loader reads one through the JDK's parser: elements, and the text inside them.
//! Attributes, comments and processing instructions are read and dropped. A document that is not well-formed is
//! refused; one that declares entities of its own, or an encoding other than UTF-8, ASCII or Latin-1, is refused too.

/// An element: its tag name and what it holds, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub tag_name: String,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl Element {
    /// `Node.getTextContent`: the text of the element and of every element under it, in document order.
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    fn collect_text(&self, out: &mut String) {
        for n in &self.nodes {
            match n {
                Node::Element(e) => e.collect_text(out),
                Node::Text(t) => out.push_str(t),
            }
        }
    }

    /// The child elements, in order.
    pub fn children(&self) -> impl Iterator<Item = &Element> {
        self.nodes.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }
}

/// The root element of a document; `Err` says what is wrong with it.
pub fn parse(bytes: &[u8]) -> Result<Element, String> {
    let text = decode(bytes)?;
    let mut p = Parser { s: text.as_bytes(), text: &text, at: 0 };
    p.prolog()?;
    let root = p.element()?;
    p.misc()?;
    if p.at < p.s.len() {
        return Err(format!("content after the root element at {}", p.at));
    }
    Ok(root)
}

/// The document's characters, its line ends as line feeds (XML 1.0 §2.11).
fn decode(bytes: &[u8]) -> Result<String, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.starts_with(&[0xFE, 0xFF]) || bytes.starts_with(&[0xFF, 0xFE]) {
        return Err("a UTF-16 document".to_string());
    }
    let latin1 = match declared_encoding(bytes) {
        None => false,
        Some(e)
            if e.eq_ignore_ascii_case("UTF-8")
                || e.eq_ignore_ascii_case("UTF8")
                || e.eq_ignore_ascii_case("US-ASCII") =>
        {
            false
        }
        Some(e) if e.eq_ignore_ascii_case("ISO-8859-1") => true,
        Some(e) => return Err(format!("encoding {e}")),
    };
    let text = if latin1 {
        bytes.iter().map(|&b| b as char).collect()
    } else {
        String::from_utf8(bytes.to_vec()).map_err(|e| format!("not UTF-8: {e}"))?
    };
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

fn declared_encoding(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"<?xml") {
        return None;
    }
    let end = bytes.windows(2).position(|w| w == b"?>")?;
    let decl = String::from_utf8_lossy(&bytes[..end]).into_owned();
    let rest = &decl[decl.find("encoding")? + "encoding".len()..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next().filter(|&c| c == '"' || c == '\'')?;
    let rest = &rest[1..];
    Some(rest[..rest.find(quote)?].to_string())
}

struct Parser<'a> {
    s: &'a [u8],
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn starts_with(&self, prefix: &str) -> bool {
        self.s[self.at..].starts_with(prefix.as_bytes())
    }

    fn skip_whitespace(&mut self) {
        while self.at < self.s.len() && matches!(self.s[self.at], b' ' | b'\t' | b'\n') {
            self.at += 1;
        }
    }

    /// Past the next `end`, from `self.at`.
    fn skip_past(&mut self, end: &str, what: &str) -> Result<&str, String> {
        match self.text[self.at..].find(end) {
            Some(i) => {
                let inner = &self.text[self.at..self.at + i];
                self.at += i + end.len();
                Ok(inner)
            }
            None => Err(format!("an unclosed {what}")),
        }
    }

    fn prolog(&mut self) -> Result<(), String> {
        if self.starts_with("<?xml") && self.s.get(5).is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'?')) {
            self.skip_past("?>", "XML declaration")?;
        }
        self.misc()?;
        if self.starts_with("<!DOCTYPE") {
            self.doctype()?;
            self.misc()?;
        }
        Ok(())
    }

    /// Comments, processing instructions and whitespace between the document's parts.
    fn misc(&mut self) -> Result<(), String> {
        loop {
            self.skip_whitespace();
            if self.starts_with("<!--") {
                self.comment()?;
            } else if self.starts_with("<?") {
                self.processing_instruction()?;
            } else {
                return Ok(());
            }
        }
    }

    fn comment(&mut self) -> Result<(), String> {
        self.at += 4;
        let inner = self.skip_past("-->", "comment")?;
        if inner.contains("--") || inner.ends_with('-') {
            return Err("-- inside a comment".to_string());
        }
        check_chars(inner)
    }

    fn processing_instruction(&mut self) -> Result<(), String> {
        self.at += 2;
        let inner = self.skip_past("?>", "processing instruction")?;
        let target = inner.split([' ', '\t', '\n']).next().unwrap_or("");
        if target.is_empty() || target.eq_ignore_ascii_case("xml") {
            return Err(format!("a processing instruction named {target:?}"));
        }
        check_chars(inner)
    }

    /// A document type declaration: skipped when it declares nothing of its own.
    fn doctype(&mut self) -> Result<(), String> {
        let from = self.at;
        while self.at < self.s.len() {
            match self.s[self.at] {
                b'[' => return Err("a document type declaration with an internal subset".to_string()),
                b'>' => {
                    self.at += 1;
                    return Ok(());
                }
                b'"' | b'\'' => {
                    let quote = self.s[self.at] as char;
                    self.at += 1;
                    self.skip_past(&quote.to_string(), "literal")?;
                }
                _ => self.at += 1,
            }
        }
        Err(format!("an unclosed document type declaration at {from}"))
    }

    fn name(&mut self) -> Result<String, String> {
        let from = self.at;
        for (i, c) in self.text[from..].char_indices() {
            let ok = if i == 0 {
                name_start(c)
            } else {
                name_start(c) || c == '-' || c == '.' || c.is_ascii_digit() || c == '\u{B7}'
            };
            if !ok {
                self.at = from + i;
                break;
            }
            self.at = from + i + c.len_utf8();
        }
        if self.at == from {
            return Err(format!("no name at {from}"));
        }
        Ok(self.text[from..self.at].to_string())
    }

    /// An element, from its `<`.
    fn element(&mut self) -> Result<Element, String> {
        if !self.starts_with("<") {
            return Err(format!("no element at {}", self.at));
        }
        self.at += 1;
        let tag_name = self.name()?;
        let mut attributes: Vec<String> = Vec::new();
        loop {
            let before = self.at;
            self.skip_whitespace();
            if self.starts_with("/>") {
                self.at += 2;
                return Ok(Element { tag_name, nodes: Vec::new() });
            }
            if self.starts_with(">") {
                self.at += 1;
                break;
            }
            if self.at == before {
                return Err(format!("the tag of {tag_name} at {before}"));
            }
            let attribute = self.name()?;
            if attributes.contains(&attribute) {
                return Err(format!("attribute {attribute} twice on {tag_name}"));
            }
            attributes.push(attribute);
            self.skip_whitespace();
            if !self.starts_with("=") {
                return Err(format!("an attribute of {tag_name} without a value"));
            }
            self.at += 1;
            self.skip_whitespace();
            let quote = match self.s.get(self.at) {
                Some(&q) if q == b'"' || q == b'\'' => q as char,
                _ => return Err(format!("an unquoted attribute of {tag_name}")),
            };
            self.at += 1;
            let value = self.skip_past(&quote.to_string(), "attribute value")?.to_string();
            if value.contains('<') {
                return Err(format!("< in an attribute of {tag_name}"));
            }
            self.unescape(&value)?;
        }
        let mut nodes = Vec::new();
        let mut text = String::new();
        loop {
            let from = self.at;
            while self.at < self.s.len() && self.s[self.at] != b'<' {
                self.at += 1;
            }
            if self.at > from {
                let raw = &self.text[from..self.at];
                if raw.contains("]]>") {
                    return Err("]]> in text".to_string());
                }
                text.push_str(&self.unescape(raw)?);
            }
            if self.at >= self.s.len() {
                return Err(format!("{tag_name} is not closed"));
            }
            if self.starts_with("<![CDATA[") {
                self.at += 9;
                let inner = self.skip_past("]]>", "CDATA section")?;
                check_chars(inner)?;
                text.push_str(inner);
            } else if self.starts_with("<!--") {
                self.comment()?;
            } else if self.starts_with("<?") {
                self.processing_instruction()?;
            } else if self.starts_with("</") {
                self.at += 2;
                let closing = self.name()?;
                if closing != tag_name {
                    return Err(format!("{tag_name} closed by {closing}"));
                }
                self.skip_whitespace();
                if !self.starts_with(">") {
                    return Err(format!("the end tag of {tag_name}"));
                }
                self.at += 1;
                if !text.is_empty() {
                    nodes.push(Node::Text(text));
                }
                return Ok(Element { tag_name, nodes });
            } else {
                if !text.is_empty() {
                    nodes.push(Node::Text(std::mem::take(&mut text)));
                }
                nodes.push(Node::Element(self.element()?));
            }
        }
    }

    /// Character data with its references replaced: the five predefined entities and character references.
    fn unescape(&self, raw: &str) -> Result<String, String> {
        check_chars(raw)?;
        if !raw.contains('&') {
            return Ok(raw.to_string());
        }
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(i) = rest.find('&') {
            out.push_str(&rest[..i]);
            rest = &rest[i + 1..];
            let end = rest.find(';').ok_or("an unclosed reference")?;
            let name = &rest[..end];
            rest = &rest[end + 1..];
            match name {
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "amp" => out.push('&'),
                "apos" => out.push('\''),
                "quot" => out.push('"'),
                _ => {
                    let code = if let Some(hex) = name.strip_prefix("#x") {
                        u32::from_str_radix(hex, 16).ok().filter(|_| hex.bytes().all(|b| b.is_ascii_hexdigit()))
                    } else if let Some(decimal) = name.strip_prefix('#') {
                        decimal.parse::<u32>().ok().filter(|_| decimal.bytes().all(|b| b.is_ascii_digit()))
                    } else {
                        return Err(format!("the entity {name}"));
                    };
                    let c = code
                        .and_then(char::from_u32)
                        .filter(|&c| xml_char(c))
                        .ok_or(format!("the character reference {name}"))?;
                    out.push(c);
                }
            }
        }
        out.push_str(rest);
        Ok(out)
    }
}

fn name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == ':' || (c as u32 >= 0xC0 && c != '\u{D7}' && c != '\u{F7}')
}

/// XML 1.0's `Char`.
fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

fn check_chars(s: &str) -> Result<(), String> {
    match s.chars().find(|&c| !xml_char(c)) {
        Some(c) => Err(format!("the character U+{:04X}", c as u32)),
        None => Ok(()),
    }
}
