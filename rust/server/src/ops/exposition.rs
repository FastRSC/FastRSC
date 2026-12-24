//! `fastrsc.server.ops.Exposition`: Prometheus's text exposition format, version 0.0.4: each metric family once, its
//! `# HELP` and `# TYPE`, then every sample of it, whichever source wrote them. Label values are escaped as the format
//! asks (a backslash, a double quote, a newline).

use std::collections::HashMap;

struct Family {
    name: String,
    r#type: &'static str,
    help: String,
    samples: Vec<String>,
}

#[derive(Default)]
pub struct Exposition {
    families: Vec<Family>,
    by_name: HashMap<String, usize>,
}

impl Exposition {
    pub fn new() -> Exposition {
        Exposition::default()
    }

    pub fn counter(&mut self, name: &str, help: &str, labels: &[&str], value: f64) {
        self.sample(name, "counter", help, name, labels, value);
    }

    pub fn gauge(&mut self, name: &str, help: &str, labels: &[&str], value: f64) {
        self.sample(name, "gauge", help, name, labels, value);
    }

    /// A histogram from per-bucket counts (not cumulative): `counts[i]` observations at most `bounds[i]` and above
    /// the bound before, the last count past every bound.
    pub fn histogram(&mut self, name: &str, help: &str, labels: &[&str], bounds: &[f64], counts: &[i64], sum: f64) {
        let mut cumulative: i64 = 0;
        let bucket = format!("{name}_bucket");
        for (i, bound) in bounds.iter().enumerate() {
            cumulative += counts[i];
            let le = number(*bound);
            self.sample(name, "histogram", help, &bucket, &with(labels, "le", &le), cumulative as f64);
        }
        cumulative += counts[bounds.len()];
        self.sample(name, "histogram", help, &bucket, &with(labels, "le", "+Inf"), cumulative as f64);
        self.sample(name, "histogram", help, &format!("{name}_sum"), labels, sum);
        self.sample(name, "histogram", help, &format!("{name}_count"), labels, cumulative as f64);
    }

    fn sample(&mut self, family: &str, r#type: &'static str, help: &str, name: &str, labels: &[&str], value: f64) {
        let at = match self.by_name.get(family) {
            Some(at) => *at,
            None => {
                self.families.push(Family {
                    name: family.to_string(),
                    r#type,
                    help: help.to_string(),
                    samples: Vec::new(),
                });
                self.by_name.insert(family.to_string(), self.families.len() - 1);
                self.families.len() - 1
            }
        };
        let mut b = String::from(name);
        if !labels.is_empty() {
            b.push('{');
            for i in (0..labels.len()).step_by(2) {
                if i > 0 {
                    b.push(',');
                }
                b.push_str(labels[i]);
                b.push_str("=\"");
                escape(&mut b, labels[i + 1]);
                b.push('"');
            }
            b.push('}');
        }
        b.push(' ');
        b.push_str(&number(value));
        self.families[at].samples.push(b);
    }

    /// The families in the order they were first written.
    pub fn text(&self) -> String {
        let mut b = String::new();
        for f in &self.families {
            b.push_str("# HELP ");
            b.push_str(&f.name);
            b.push(' ');
            b.push_str(&f.help);
            b.push('\n');
            b.push_str("# TYPE ");
            b.push_str(&f.name);
            b.push(' ');
            b.push_str(f.r#type);
            b.push('\n');
            for s in &f.samples {
                b.push_str(s);
                b.push('\n');
            }
        }
        b
    }
}

fn with<'a>(labels: &[&'a str], key: &'a str, value: &'a str) -> Vec<&'a str> {
    let mut out = labels.to_vec();
    out.push(key);
    out.push(value);
    out
}

fn escape(b: &mut String, v: &str) {
    for c in v.chars() {
        match c {
            '\\' => b.push_str("\\\\"),
            '"' => b.push_str("\\\""),
            '\n' => b.push_str("\\n"),
            c => b.push(c),
        }
    }
}

/// A sample's value as Exposition.java:91-96 writes it: a whole number under 10^15 as a long, else `Double.toString`.
pub fn number(v: f64) -> String {
    if v == fastrsc_java::number::rint(v) && v.abs() < 1e15 {
        return (v as i64).to_string();
    }
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 { "+Inf" } else { "-Inf" }.to_string()
    } else {
        fastrsc_java::decimal::double_to_string(v)
    }
}
