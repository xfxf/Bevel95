//! WarpCenter trays and the optional XCenter-style window list. Pins describe
//! links only. Removing one never operates on a file or on Quick Launch.
use super::{TRAYS, Tool};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Buttons {
    #[default]
    Off,
    Icons,
    Text,
    Both,
}
pub const MODES: [(Buttons, &str); 4] = [
    (Buttons::Off, "Menu only"),
    (Buttons::Icons, "Icons only"),
    (Buttons::Text, "Text only"),
    (Buttons::Both, "Icons and text"),
];

pub const BUILTINS: &[(Tool, &str)] = &[
    (Tool::Drives, "Drives"),
    (Tool::Network, "Connections"),
    (Tool::Documents, "Documents"),
    (Tool::Settings, "System Setup"),
    (Tool::Programs, "Programs"),
    (Tool::Information, "Assistance Center"),
    (Tool::Editor, "System Editor"),
    (Tool::Calculator, "Calculator"),
    (Tool::Paint, "Paint"),
    (Tool::Web, "WebExplorer"),
    (Tool::Mail, "Mail"),
    (Tool::Desktop, "Show Desktop"),
    (Tool::Windows, "Window List"),
    (Tool::Shredder, "Shredder"),
];

/// Permanent widgets can be hidden and restored from any bar context menu.
pub const WIDGETS: &[(Tool, &str)] = &[
    (Tool::Windows, "Window List button"),
    (Tool::Lock, "Lockup"),
    (Tool::Find, "Find"),
    (Tool::Shutdown, "Shut down"),
    (Tool::Monitor, "Disk space"),
    (Tool::Tray, "Tray selector"),
    (Tool::Help, "Help"),
    (Tool::Clock, "Clock"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pin {
    Builtin(Tool),
    File(String),
}
impl Pin {
    pub fn label(&self) -> &str {
        match self {
            Self::Builtin(t) => BUILTINS.iter().find(|p| p.0 == *t).map_or("", |p| p.1),
            Self::File(path) => {
                let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
                name.strip_suffix(".lnk").or_else(|| name.strip_suffix(".exe")).unwrap_or(name)
            }
        }
    }
    pub fn file(path: String) -> Option<Self> {
        (!path.is_empty()
            && path.len() <= 32768
            && !path.contains(['\r', '\n', '\0'])
            && std::path::Path::new(&path).is_absolute())
        .then_some(Self::File(path))
    }
}

#[derive(Clone, Debug)]
pub enum Edit {
    Select(usize),
    Add(Vec<Pin>, usize),
    Remove(usize),
    Move(usize, usize),
    ResetTray,
    Toggle(Tool),
    ResetWidgets,
    Buttons(Buttons),
    Width(i32),
    SmallIcons,
}

const MAX_PINS: usize = 128;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub selected: usize,
    pub pins: Vec<Vec<Pin>>,
    pub hidden: Vec<Tool>,
    pub buttons: Buttons,
    pub width: i32,
    pub small_icons: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            selected: 0,
            pins: TRAYS.iter().map(|(_, tools)| tools.iter().copied().map(Pin::Builtin).collect()).collect(),
            hidden: vec![],
            buttons: Buttons::Off,
            width: 130,
            small_icons: false,
        }
    }
}

impl Preferences {
    pub fn apply(&mut self, edit: Edit) -> bool {
        let pins = &mut self.pins[self.selected];
        match edit {
            Edit::Select(i) if i < TRAYS.len() => self.selected = i,
            Edit::Add(items, pos) => {
                let mut at = pos.min(pins.len());
                let was = at;
                for item in items {
                    if pins.len() >= MAX_PINS {
                        break;
                    }
                    if !pins.contains(&item) {
                        pins.insert(at, item);
                        at += 1;
                    }
                }
                if at == was {
                    return false;
                }
            }
            Edit::Remove(i) if i < pins.len() => {
                pins.remove(i);
            }
            Edit::Move(i, j) if i < pins.len() && j < pins.len() && i != j => {
                let pin = pins.remove(i);
                pins.insert(j, pin);
            }
            Edit::ResetTray => *pins = TRAYS[self.selected].1.iter().copied().map(Pin::Builtin).collect(),
            Edit::Toggle(t) if WIDGETS.iter().any(|w| w.0 == t) => {
                if self.hidden.contains(&t) {
                    self.hidden.retain(|&v| v != t);
                } else {
                    self.hidden.push(t);
                }
            }
            Edit::ResetWidgets => self.hidden.clear(),
            Edit::Buttons(b) => self.buttons = b,
            Edit::Width(w @ (80 | 130 | 200)) => self.width = w,
            Edit::SmallIcons => self.small_icons = !self.small_icons,
            _ => return false,
        }
        true
    }

    /// Keep stable pin names and the rest of each path, including spaces.
    pub fn encode(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "WarpCenter 1\ntray {}\nbuttons {}\nwidth {}\n",
            self.selected,
            MODES.iter().find(|m| m.0 == self.buttons).unwrap().1,
            self.width
        );
        if self.small_icons {
            out.push_str("small\n");
        }
        for t in &self.hidden {
            if let Some((_, name)) = WIDGETS.iter().find(|w| w.0 == *t) {
                writeln!(out, "hide {name}").unwrap();
            }
        }
        for (i, tray) in self.pins.iter().enumerate() {
            writeln!(out, "[{i}]").unwrap();
            for pin in tray {
                match pin {
                    Pin::Builtin(_) => writeln!(out, "tool {}", pin.label()).unwrap(),
                    Pin::File(path) => writeln!(out, "file {path}").unwrap(),
                }
            }
        }
        out
    }

    pub fn decode(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != "WarpCenter 1" {
            return None;
        }
        let mut p = Self { pins: vec![], ..Default::default() };
        for line in lines {
            if line == format!("[{}]", p.pins.len()) && p.pins.len() < TRAYS.len() {
                p.pins.push(vec![]);
                continue;
            }
            if line == "small" {
                p.small_icons = true;
                continue;
            }
            let (key, v) = line.split_once(' ')?;
            match key {
                "tray" => {
                    p.selected = v.parse().ok()?;
                    if p.selected >= TRAYS.len() {
                        return None;
                    }
                }
                "buttons" => p.buttons = MODES.iter().find(|m| m.1 == v)?.0,
                "width" => {
                    p.width = v.parse().ok()?;
                    if !matches!(p.width, 80 | 130 | 200) {
                        return None;
                    }
                }
                "hide" => p.hidden.push(WIDGETS.iter().find(|w| w.1 == v)?.0),
                "tool" | "file" => {
                    let pin = if key == "tool" {
                        Pin::Builtin(BUILTINS.iter().find(|t| t.1 == v)?.0)
                    } else {
                        Pin::file(v.into())?
                    };
                    let row = p.pins.last_mut()?;
                    if row.len() >= MAX_PINS || row.contains(&pin) {
                        return None;
                    }
                    row.push(pin);
                }
                _ => return None,
            }
        }
        (p.pins.len() == TRAYS.len()).then_some(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_tray_keeps_its_own_order_and_can_be_empty() {
        let mut p = Preferences::default();
        let untouched = p.pins[1].clone();
        let file = std::env::current_dir().unwrap().join("Café and tea.lnk").display().to_string();
        assert!(p.apply(Edit::Add(vec![Pin::file(file.clone()).unwrap()], 0)));
        assert!(p.apply(Edit::Move(0, 3)));
        assert_eq!(p.pins[0][3], Pin::File(file));
        assert_eq!(p.pins[1], untouched);
        assert!(p.apply(Edit::Select(2)));
        while p.apply(Edit::Remove(0)) {}
        p.apply(Edit::Toggle(Tool::Find));
        p.apply(Edit::Buttons(Buttons::Both));
        p.apply(Edit::SmallIcons);
        assert_eq!(Preferences::decode(&p.encode()), Some(p.clone()));
        assert!(!p.apply(Edit::Select(100)));
        assert!(p.apply(Edit::ResetTray));
        assert_eq!(p.pins[2], Preferences::default().pins[2]);
        assert!(Pin::file("file\n[2]".into()).is_none());
        assert!(Preferences::decode("WarpCenter 1\ntray 100\n").is_none());
    }
}
