use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::fs;
use std::io::Write;
use std::path::Path;

pub type NodeId = usize;

#[derive(Debug, Clone)]
pub struct XmlNode {
    pub raw_name: String,
    pub local_name: String,
    pub prefix: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<NodeId>,
}

/// Arena-based lossless, namespace-preserving XML DOM tree.
#[derive(Debug, Clone)]
pub struct XmlTree {
    pub nodes: Vec<XmlNode>,
    pub root: NodeId,
}

impl XmlTree {
    pub fn parse(raw: &[u8]) -> Result<Self, String> {
        let content = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
        let mut reader = Reader::from_reader(content);
        reader.config_mut().trim_text(false);

        let mut nodes: Vec<XmlNode> = Vec::with_capacity(4096);
        let mut stack: Vec<NodeId> = Vec::new();
        let mut root: Option<NodeId> = None;
        let mut buf = Vec::with_capacity(1024);

        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(e)) => {
                    let node = build_node(&e)?;
                    let id = nodes.len();
                    nodes.push(node);
                    if let Some(&parent) = stack.last() {
                        nodes[parent].children.push(id);
                    } else if root.is_none() {
                        root = Some(id);
                    }
                    stack.push(id);
                }
                Ok(Event::Empty(e)) => {
                    let node = build_node(&e)?;
                    let id = nodes.len();
                    nodes.push(node);
                    if let Some(&parent) = stack.last() {
                        nodes[parent].children.push(id);
                    } else if root.is_none() {
                        root = Some(id);
                    }
                }
                Ok(Event::Text(t)) => {
                    if let Some(&cur) = stack.last() {
                        if nodes[cur].children.is_empty() {
                            let s = t
                                .unescape()
                                .map_err(|e| format!("eroare decodare text XML: {e}"))?;
                            nodes[cur].text.push_str(&s);
                        }
                    }
                }
                Ok(Event::CData(c)) => {
                    if let Some(&cur) = stack.last() {
                        if nodes[cur].children.is_empty() {
                            let s = String::from_utf8_lossy(c.as_ref());
                            nodes[cur].text.push_str(&s);
                        }
                    }
                }
                Ok(Event::End(_)) => {
                    if let Some(cur) = stack.pop() {
                        if !nodes[cur].children.is_empty() {
                            nodes[cur].text.clear();
                        } else {
                            let trimmed = nodes[cur].text.trim().to_string();
                            nodes[cur].text = trimmed;
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => {
                    return Err(format!(
                        "Fișierul XML nu este valid la poziția {}: {e}",
                        reader.error_position()
                    ));
                }
                _ => {}
            }
        }

        let root =
            root.ok_or_else(|| "Fișierul XML este gol sau nu are element rădăcină.".to_string())?;
        Ok(Self { nodes, root })
    }

    pub fn node(&self, id: NodeId) -> &XmlNode {
        &self.nodes[id]
    }

    pub fn child(&self, parent: NodeId, local_name: &str) -> Option<NodeId> {
        self.nodes[parent]
            .children
            .iter()
            .copied()
            .find(|&cid| self.nodes[cid].local_name == local_name)
    }

    pub fn children_named(&self, parent: NodeId, local_name: &str) -> Vec<NodeId> {
        self.nodes[parent]
            .children
            .iter()
            .copied()
            .filter(|&cid| local_name.is_empty() || self.nodes[cid].local_name == local_name)
            .collect()
    }

    pub fn child_text(&self, parent: NodeId, local_name: &str) -> String {
        self.child(parent, local_name)
            .map(|cid| self.nodes[cid].text.trim().to_string())
            .unwrap_or_default()
    }

    pub fn child_opt_text(&self, parent: Option<NodeId>, local_name: &str) -> String {
        parent
            .map(|p| self.child_text(p, local_name))
            .unwrap_or_default()
    }

    pub fn child_f64(&self, parent: NodeId, local_name: &str) -> f64 {
        parse_f64_safe(&self.child_text(parent, local_name))
    }

    pub fn child_opt_f64(&self, parent: Option<NodeId>, local_name: &str) -> f64 {
        parent.map(|p| self.child_f64(p, local_name)).unwrap_or(0.0)
    }

    pub fn child_i64(&self, parent: NodeId, local_name: &str) -> i64 {
        self.child_text(parent, local_name)
            .parse::<i64>()
            .unwrap_or(0)
    }

    pub fn ensure_child(&mut self, parent: NodeId, local_name: &str, order: &[&str]) -> NodeId {
        if let Some(existing) = self.child(parent, local_name) {
            return existing;
        }
        let prefix = self.nodes[parent].prefix.clone();
        let raw_name = if prefix.is_empty() {
            local_name.to_string()
        } else {
            format!("{prefix}:{local_name}")
        };
        let new_id = self.nodes.len();
        self.nodes.push(XmlNode {
            raw_name,
            local_name: local_name.to_string(),
            prefix,
            attrs: Vec::new(),
            text: String::new(),
            children: Vec::new(),
        });

        let target_idx = order.iter().position(|&x| x == local_name);
        let mut insert_at = self.nodes[parent].children.len();
        if let Some(t_idx) = target_idx {
            for (pos, &existing_id) in self.nodes[parent].children.iter().enumerate() {
                if let Some(e_idx) = order
                    .iter()
                    .position(|&x| x == self.nodes[existing_id].local_name)
                {
                    if e_idx > t_idx {
                        insert_at = pos;
                        break;
                    }
                }
            }
        }
        self.nodes[parent].children.insert(insert_at, new_id);
        new_id
    }

    pub fn remove_child(&mut self, parent: NodeId, local_name: &str) {
        let pos = self.nodes[parent]
            .children
            .iter()
            .position(|&cid| self.nodes[cid].local_name == local_name);
        if let Some(i) = pos {
            self.nodes[parent].children.remove(i);
        }
    }

    pub fn set_child_text(
        &mut self,
        parent: NodeId,
        local_name: &str,
        value: &str,
        order: &[&str],
        remove_if_empty: bool,
    ) {
        let val = value.trim();
        if val.is_empty() && remove_if_empty {
            self.remove_child(parent, local_name);
            return;
        }
        let cid = self.ensure_child(parent, local_name, order);
        self.nodes[cid].text = val.to_string();
    }

    pub fn set_amount_wrapper(
        &mut self,
        parent: NodeId,
        wrapper_name: &str,
        amount: f64,
        currency: &str,
        order: &[&str],
        remove_if_zero: bool,
    ) {
        if remove_if_zero && amount.abs() < 0.0001 {
            self.remove_child(parent, wrapper_name);
            return;
        }
        let wrap = self.ensure_child(parent, wrapper_name, order);
        let amt_order = ["Amount", "CurrencyCode", "CurrencyAmount", "ExchangeRate"];
        let formatted = format!("{amount:.2}");
        self.set_child_text(wrap, "Amount", &formatted, &amt_order, false);
        if self.child(wrap, "CurrencyCode").is_none() {
            let cur = if currency.is_empty() { "RON" } else { currency };
            self.set_child_text(wrap, "CurrencyCode", cur, &amt_order, false);
        }
        self.set_child_text(wrap, "CurrencyAmount", &formatted, &amt_order, false);
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut out = String::with_capacity(64 * 1024);
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        self.write_node(self.root, 0, &mut out);
        out.into_bytes()
    }

    fn write_node(&self, id: NodeId, depth: usize, out: &mut String) {
        let n = &self.nodes[id];
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push('<');
        out.push_str(&n.raw_name);
        for (k, v) in &n.attrs {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            escape_xml_attr(v, out);
            out.push('"');
        }
        if n.children.is_empty() && n.text.is_empty() {
            out.push_str("/>\n");
            return;
        }
        out.push('>');
        if n.children.is_empty() {
            escape_xml_text(&n.text, out);
            out.push_str("</");
            out.push_str(&n.raw_name);
            out.push_str(">\n");
            return;
        }
        out.push('\n');
        for &cid in &n.children {
            self.write_node(cid, depth + 1, out);
        }
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push_str("</");
        out.push_str(&n.raw_name);
        out.push_str(">\n");
    }
}

fn build_node(e: &BytesStart<'_>) -> Result<XmlNode, String> {
    let raw_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
    let (prefix, local_name) = match raw_name.split_once(':') {
        Some((p, l)) => (p.to_string(), l.to_string()),
        None => (String::new(), raw_name.clone()),
    };
    let mut attrs = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|err| format!("eroare atribut XML: {err}"))?;
        let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
        let v = a
            .unescape_value()
            .map_err(|err| format!("eroare valoare atribut XML: {err}"))?
            .to_string();
        attrs.push((k, v));
    }
    Ok(XmlNode {
        raw_name,
        local_name,
        prefix,
        attrs,
        text: String::new(),
        children: Vec::new(),
    })
}

fn escape_xml_text(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn escape_xml_attr(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn parse_f64_safe(s: &str) -> f64 {
    let cleaned = s.trim().replace(',', ".");
    match cleaned.parse::<f64>() {
        Ok(v) if v.is_finite() => v,
        _ => 0.0,
    }
}

pub fn atomic_write_file(path: &Path, data: &[u8]) -> Result<(), String> {
    let existing_perm = fs::metadata(path).ok().map(|m| m.permissions());
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_name = format!(
        ".d406-save-{}.tmp",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let tmp_path = dir.join(tmp_name);
    {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("eroare creare fișier temporar: {e}"))?;
        if let Some(perm) = existing_perm {
            let _ = f.set_permissions(perm);
        }
        f.write_all(data)
            .map_err(|e| format!("eroare scriere XML: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("eroare sincronizare disc: {e}"))?;
    }
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("eroare înlocuire fișier: {e}")
    })
}
