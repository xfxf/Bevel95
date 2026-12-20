//! Shell panel entries keep each displayed command together with its action.
use crate::{
    bar_menu::BarCommand as B,
    desktop::DesktopCommand as D,
    paint::{Mark, Menu, MenuEntry},
    warp::trays,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Menu,
    Slot(usize),
    More,
    Windows,
    Lock,
    Find,
    Shutdown,
    Tray,
    Drives,
    Network,
    Documents,
    Settings,
    Programs,
    Help,
    Editor,
    Calculator,
    Web,
    Paint,
    Mail,
    Clock,
    Desktop,
    Monitor,
    OpenFolder,
    Navigator,
    Information,
    Shredder,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presentation {
    #[default]
    List,
    StyleManager,
    Palette,
    Drawer(usize),
}

#[derive(Clone, Debug)]
pub enum Command {
    Bar(B),
    Desktop(D, u32),
    Tool(Tool),
    Theme(usize),
    Front(crate::cde::menu::Action),
    Edit(trays::Edit),
    Browse,
    Tray(usize),
    Window(u64),
    Shortcut(String),
    Child(Panel),
    Programs,
    None,
}

#[derive(Default, Clone, Debug)]
pub struct Panel(pub Vec<(MenuEntry, Command)>, pub Presentation);

impl Panel {
    pub fn menu(&self) -> Menu {
        Menu { presentation: self.1, workplace: true, ..Menu::new(self.0.iter().map(|(e, _)| e.clone()).collect()) }
    }
    pub fn command(&self, i: usize) -> Option<&Command> {
        self.0.get(i).map(|row| &row.1)
    }

    pub fn add(&mut self, label: &str, command: Command) {
        let mut entry = if matches!(command, Command::Child(_) | Command::Programs) {
            MenuEntry::submenu(label, None)
        } else {
            MenuEntry::item(label, None)
        };
        entry.disabled = matches!(command, Command::None);
        self.0.push((entry, command));
    }
    pub fn check(&mut self, yes: bool) {
        if yes && let Some((entry, _)) = self.0.last_mut() {
            entry.mark = Some(Mark::Check);
        }
    }
    pub fn sep(&mut self) {
        self.0.push((MenuEntry::separator(), Command::None));
    }
    pub fn bar(&mut self, name: &str, c: B) {
        self.add(name, Command::Bar(c));
    }
    pub fn desk(&mut self, name: &str, c: D) {
        self.add(name, Command::Desktop(c, 0));
    }
}
