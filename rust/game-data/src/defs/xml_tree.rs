//! `XmlTree`: the small XML reader the defs files are read with. Elements, their text (entities decoded, CDATA kept),
//! and nothing else: attributes, comments, processing instructions and doctypes are skipped.

use std::io;
use std::path::Path;

use crate::error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlTree {
    pub name: String,
    text: String,
    children: Vec<XmlTree>,
}

impl XmlTree {
    pub fn of(name: &str, text: &str, children: Vec<XmlTree>) -> XmlTree {
        XmlTree { name: name.to_string(), text: text.to_string(), children }
    }

    pub fn parse_file(file: &Path) -> io::Result<XmlTree> {
        let bytes = std::fs::read(file).map_err(|e| error(format!("failed to read XML {}: {e}", file.display())))?;
        let text = String::from_utf8_lossy(&bytes);
        XmlTree::parse(&text).map_err(|e| error(format!("failed to parse XML {}: {e}", file.display())))
    }

    pub fn parse(xml: &str) -> Result<XmlTree, String> {
        // Each open element, by its path of child indices from the root.
        let mut root: Option<XmlTree> = None;
        let mut stack: Vec<usize> = Vec::new();
        let b = xml.as_bytes();
        let n = b.len();
        let mut i = 0;
        while i < n {
            let lt = find_byte(b, b'<', i);
            let text_end = lt.unwrap_or(n);
            if text_end > i && !stack.is_empty() {
                let top = open(&mut root, &stack);
                append_decoded(&mut top.text, xml, i, text_end)?;
            }
            let Some(lt) = lt else { break };
            if xml[lt..].starts_with("<!--") {
                i = skip_past(xml, "-->", lt + 4)?;
            } else if xml[lt..].starts_with("<![CDATA[") {
                let end = find(xml, "]]>", lt + 9).ok_or_else(|| format!("unterminated CDATA at {lt}"))?;
                if !stack.is_empty() {
                    open(&mut root, &stack).text.push_str(&xml[lt + 9..end]);
                }
                i = end + 3;
            } else if xml[lt..].starts_with("<?") {
                i = skip_past(xml, "?>", lt + 2)?;
            } else if xml[lt..].starts_with("<!") {
                i = skip_past(xml, ">", lt + 2)?;
            } else if xml[lt..].starts_with("</") {
                let gt = find_byte(b, b'>', lt);
                let Some(gt) = gt.filter(|_| !stack.is_empty()) else {
                    return Err(format!("unbalanced end tag at {lt}"));
                };
                let closing = fastrsc_java::string::trim(&xml[lt + 2..gt]);
                let name = open(&mut root, &stack).name.clone();
                stack.pop();
                if name != closing {
                    return Err(format!("</{closing}> closes <{name}> at {lt}"));
                }
                i = gt + 1;
            } else {
                let gt = find_byte(b, b'>', lt).ok_or_else(|| format!("unterminated start tag at {lt}"))?;
                let self_closing = b[gt - 1] == b'/';
                let mut name_end = lt + 1;
                while name_end < gt {
                    let c = xml[name_end..].chars().next().unwrap_or('\0');
                    if fastrsc_java::character::is_whitespace(c as u32) || c == '/' {
                        break;
                    }
                    name_end += c.len_utf8();
                }
                let node = XmlTree { name: xml[lt + 1..name_end].to_string(), text: String::new(), children: vec![] };
                if stack.is_empty() {
                    if root.is_some() {
                        return Err(format!("second root element <{}>", node.name));
                    }
                    root = Some(node);
                    if !self_closing {
                        stack.push(0);
                    }
                } else {
                    let parent = open(&mut root, &stack);
                    parent.children.push(node);
                    let at = parent.children.len() - 1;
                    if !self_closing {
                        stack.push(at);
                    }
                }
                i = gt + 1;
            }
        }
        let Some(root) = root else { return Err("empty XML document".to_string()) };
        if !stack.is_empty() {
            let mut node = &root;
            for &at in &stack[1..] {
                node = &node.children[at];
            }
            return Err(format!("unclosed <{}>", node.name));
        }
        Ok(root)
    }

    pub fn children(&self) -> &[XmlTree] {
        &self.children
    }

    pub fn children_named<'a>(&'a self, child_name: &'a str) -> impl Iterator<Item = &'a XmlTree> + 'a {
        self.children.iter().filter(move |c| c.name == child_name)
    }

    pub fn child(&self, child_name: &str) -> Option<&XmlTree> {
        self.children.iter().find(|c| c.name == child_name)
    }

    pub fn text(&self) -> &str {
        fastrsc_java::string::trim(&self.text)
    }

    pub fn text_of(&self, child_name: &str) -> Option<&str> {
        self.child(child_name).map(XmlTree::text)
    }

    /// The child's text as an int, `def` for no child or empty text; text that is no int is refused.
    pub fn int_of(&self, child_name: &str, def: i32) -> io::Result<i32> {
        match self.text_of(child_name) {
            None | Some("") => Ok(def),
            Some(t) => parse_int(t),
        }
    }
}

/// `Integer.parseInt`, refused as Java's `NumberFormatException` reads.
pub fn parse_int(t: &str) -> io::Result<i32> {
    fastrsc_java::number::parse_int(t, 10).map_err(|_| error(format!("For input string: \"{t}\"")))
}

/// The element `stack` names, the root's index first.
fn open<'a>(root: &'a mut Option<XmlTree>, stack: &[usize]) -> &'a mut XmlTree {
    let mut node = root.as_mut().expect("an open element has a root");
    for &at in &stack[1..] {
        node = &mut node.children[at];
    }
    node
}

fn find_byte(b: &[u8], c: u8, from: usize) -> Option<usize> {
    b[from.min(b.len())..].iter().position(|&x| x == c).map(|p| p + from)
}

fn find(s: &str, pat: &str, from: usize) -> Option<usize> {
    s.get(from..)?.find(pat).map(|p| p + from)
}

fn skip_past(xml: &str, end: &str, from: usize) -> Result<usize, String> {
    find(xml, end, from).map(|at| at + end.len()).ok_or_else(|| format!("unterminated markup at {from}"))
}

fn append_decoded(out: &mut String, xml: &str, from: usize, to: usize) -> Result<(), String> {
    let mut i = from;
    while i < to {
        let Some(amp) = xml[i..to].find('&').map(|p| p + i) else {
            out.push_str(&xml[i..to]);
            return Ok(());
        };
        out.push_str(&xml[i..amp]);
        let semi = find(xml, ";", amp).filter(|&s| s < to).ok_or_else(|| format!("unterminated entity at {amp}"))?;
        let ent = &xml[amp + 1..semi];
        match ent {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let Some(num) = ent.strip_prefix('#') else {
                    return Err(format!("unknown entity &{ent}; at {amp}"));
                };
                let code = match num.strip_prefix(['x', 'X']) {
                    Some(hex) => fastrsc_java::number::parse_int(hex, 16),
                    None => fastrsc_java::number::parse_int(num, 10),
                }
                .map_err(|_| format!("For input string: \"{num}\""))?;
                let c = u32::try_from(code)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| format!("bad code point {code}"))?;
                out.push(c);
            }
        }
        i = semi + 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::XmlTree;

    #[test]
    fn reads_elements_text_and_entities() {
        let t = XmlTree::parse(
            "<?xml version=\"1.0\"?><!-- c --><list><a x=\"1\"> 3 </a><b/><a>&lt;&#65;&#x42;<![CDATA[<c>]]></a></list>",
        )
        .unwrap();
        assert_eq!(t.name, "list");
        assert_eq!(t.children().len(), 3);
        assert_eq!(t.int_of("a", 0).unwrap(), 3);
        assert_eq!(t.children_named("a").nth(1).unwrap().text(), "<AB<c>");
        assert_eq!(t.int_of("b", 7).unwrap(), 7);
        assert!(XmlTree::parse("<a></b>").is_err());
        assert!(XmlTree::parse("<a>").is_err());
    }
}
