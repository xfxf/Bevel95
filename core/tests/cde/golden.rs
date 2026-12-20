use super::*;
use bevel_core::cde::{Control, THEME, menu};
use bevel_core::panel::Panel;
pub(super) fn append(out: &mut Vec<Scene>) {
    let (theme, era) = (&THEME, THEME.era);
    let fonts = &Fonts { regular: &load_font(theme, false), bold: &load_font(theme, true) };
    let mut add = |name: &str, caption, image| {
        out.push(Scene { section: "Motif + CDE", name: format!("cde-{name}"), caption, image })
    };
    let mut s = cde::sample();
    add("desktop", "Solaris 9 desktop", cde::desktop(fonts));
    add("front-panel", "Front Panel", cde::strip(fonts, 953, s));
    add("compact", "Compact Front Panel", cde::strip(fonts, 640, s));
    let popup = |p: &Panel, h| cde::popup(fonts, p, h);
    add("style-manager", "Style Manager", popup(&menu::manager(), None));
    add("style-mouse", "Mouse settings selected", popup(&menu::manager(), Some(4)));
    add("color", "Style Manager palette chooser", popup(&menu::palette(), None));
    add("workspace-menu", "Workspace Menu", popup(&menu::workspace(Panel::default(), 0), Some(0)));
    for (i, name) in ["clock", "calendar", "files", "editor", "mail", "print", "style", "performance", "help", "trash"]
        .into_iter()
        .enumerate()
    {
        add(&format!("drawer-{name}"), bevel_core::cde::NAMES[i], popup(&menu::drawer(&s, i), Some(1)));
    }
    for (target, name, caption) in [
        (None, "panel-menu", "Switch area"),
        (Some(Control::Launcher(4)), "mailer-menu", "Mailer context menu"),
        (Some(Control::Space(1)), "space-menu", "Workspace button menu"),
    ] {
        add(name, caption, popup(&menu::context(&s, target, Panel::default()), Some(0)));
    }
    for (i, name) in ["one", "two", "three", "four"].into_iter().enumerate() {
        s.space = i;
        s.hour = i as u16 * 4;
        s.month = 12;
        s.minute = 13 * i as u16;
        s.day = 20 + i as u16;
        add(&format!("workspace-{name}"), bevel_core::cde::SPACES[i], cde::strip(fonts, 1024, s));
    }
    s.order.swap(1, 7);
    add("moved", "Calendar and Performance Meter exchanged", cde::strip(fonts, 1024, s));
    s.pressed = Some(Control::Lock);
    add("lock", "Lock button held", cde::strip(fonts, 1024, s));
    s.collapsed = true;
    add("minimized", "Minimized Front Panel", cde::strip(fonts, 1024, s));
    for (name, caption, kind) in [
        ("run", "Run with a command entered", DialogKind::Run),
        ("shutdown", "Shutdown choices", DialogKind::ShutDown),
        ("logoff", "Log off confirmation", DialogKind::LogOff),
    ] {
        add(name, caption, dialog_scene(theme, fonts, kind, era));
    }
    for (name, caption, page) in [
        ("settings", "General settings", 0),
        ("theme", "Theme selection", 1),
        ("settings-taskbar", "Taskbar settings", 2),
        ("settings-desktop", "Desktop settings", 3),
        ("settings-folders", "Folder settings", 5),
    ] {
        add(name, caption, properties_scene(theme, era, fonts, properties::Sheet::Bevel95, page));
    }
    add("settings-programs", "Program tree", programs_scene(theme, era, fonts, Shown::Ticked));
    add("search", "Find files and folders", find_scene(theme, era, fonts));
    add("folder", "File manager", explorer_scene(theme, era, fonts, "folder-explorer"));
    add("folder-details", "Details view", views_scene(theme, era, fonts, ViewMode::Details));
    add("folder-icons", "Icon view", kinds_scene(theme, era, fonts, ViewMode::Large));
    add("folder-tree", "Directory tree", tree_scene(theme, era, fonts));
    add("calculator", "Calculator", calculator_scene(theme, era, fonts, "play"));
    add("calculator-menu", "Calculator menu", calculator_scene(theme, era, fonts, "menu"));
    add("calculator-about", "About Calculator", calculator_scene(theme, era, fonts, "about"));
    add("paint", "Paint with a brush selected", paint_scene(theme, era, fonts, "brush"));
}
