//! Minimal CSS parser for ANKH browser

use crate::kernel::gpu::color::Color;

pub struct CssProperty {
    pub name: [u8; 32],
    pub value: [u8; 64],
    pub name_len: usize,
    pub value_len: usize,
}

pub struct CssRule {
    pub selector: [u8; 64],
    pub selector_len: usize,
    pub properties: [CssProperty; 8],
    pub prop_count: usize,
}

pub struct Stylesheet {
    pub rules: [CssRule; 32],
    pub rule_count: usize,
}

impl Stylesheet {
    pub fn new() -> Self {
        Stylesheet {
            rules: [CssRule {
                selector: [0u8; 64],
                selector_len: 0,
                properties: [CssProperty {
                    name: [0u8; 32],
                    value: [0u8; 64],
                    name_len: 0,
                    value_len: 0,
                }; 8],
                prop_count: 0,
            }; 32],
            rule_count: 0,
        }
    }

    pub fn parse(&mut self, css: &[u8]) {
        let mut i = 0;
        while i < css.len() && self.rule_count < 32 {
            // Skip whitespace
            while i < css.len() && (css[i] == b' ' || css[i] == b'\n' || css[i] == b'\t') {
                i += 1;
            }
            if i >= css.len() {
                break;
            }
            // Read selector
            let sel_start = i;
            while i < css.len() && css[i] != b'{' {
                i += 1;
            }
            if i >= css.len() {
                break;
            }
            let sel_len = i - sel_start;
            let rule = &mut self.rules[self.rule_count];
            let copy_len = sel_len.min(63);
            rule.selector[..copy_len].copy_from_slice(&css[sel_start..sel_start + copy_len]);
            rule.selector_len = copy_len;
            i += 1; // skip '{'
            // Read properties
            rule.prop_count = 0;
            while i < css.len() && css[i] != b'}' && rule.prop_count < 8 {
                while i < css.len()
                    && (css[i] == b' ' || css[i] == b'\n' || css[i] == b'\t')
                {
                    i += 1;
                }
                if i >= css.len() || css[i] == b'}' {
                    break;
                }
                let prop_start = i;
                while i < css.len() && css[i] != b':' {
                    i += 1;
                }
                let name_len = i - prop_start;
                i += 1; // skip ':'
                while i < css.len() && (css[i] == b' ' || css[i] == b'\t') {
                    i += 1;
                }
                let val_start = i;
                while i < css.len() && css[i] != b';' && css[i] != b'}' {
                    i += 1;
                }
                let val_len = i - val_start;
                let prop = &mut rule.properties[rule.prop_count];
                let nl = name_len.min(31);
                let vl = val_len.min(63);
                prop.name[..nl].copy_from_slice(&css[prop_start..prop_start + nl]);
                prop.name_len = nl;
                prop.value[..vl].copy_from_slice(&css[val_start..val_start + vl]);
                prop.value_len = vl;
                rule.prop_count += 1;
                while i < css.len() && css[i] != b';' && css[i] != b'}' {
                    i += 1;
                }
                if i < css.len() {
                    i += 1;
                }
            }
            if i < css.len() && css[i] == b'}' {
                i += 1;
            }
            self.rule_count += 1;
        }
    }

    pub fn lookup_color(&self, selector: &str, property: &str) -> Option<Color> {
        for i in 0..self.rule_count {
            let rule = &self.rules[i];
            if let Ok(sel) = core::str::from_utf8(&rule.selector[..rule.selector_len]) {
                if sel == selector {
                    for j in 0..rule.prop_count {
                        let prop = &rule.properties[j];
                        if let Ok(name) = core::str::from_utf8(&prop.name[..prop.name_len]) {
                            if name == property {
                                if let Ok(val) =
                                    core::str::from_utf8(&prop.value[..prop.value_len])
                                {
                                    return parse_color(val);
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

fn parse_color(s: &str) -> Option<Color> {
    if s.starts_with('#') && s.len() == 7 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[1..3], 16),
            u8::from_str_radix(&s[3..5], 16),
            u8::from_str_radix(&s[5..7], 16),
        ) {
            return Some(Color::rgb(r, g, b));
        }
    }
    None
}
