use super::*;
use bevel_core::warp::{
    THEME, Tool,
    menu::{self, Command, Panel},
};

pub(super) fn append(out: &mut Vec<Scene>) {
    let (theme, era) = (&THEME, THEME.era);
    let fonts = &Fonts { regular: &load_font(theme, false), bold: &load_font(theme, true) };
    let mut add = |name: &str, caption, image| {
        out.push(Scene { section: "OS/2 Warp 4", name: format!("warp4-{name}"), caption, image })
    };
    add("frame", "Active dialog frame", warp4::frame(fonts, true, false));
    add("frame-pressed", "Dialog close button held", warp4::frame(fonts, true, true));
    add("frame-inactive", "Inactive dialog frame", warp4::frame(fonts, false, false));
    let desk = warp4::desktop(fonts, 640, 480, Some(6));
    add("desktop", "Workplace Shell with Shredder selected", desk.clone());
    add("desktop-wide", "Wide desktop with the Assistance Center selected", warp4::desktop(fonts, 1024, 600, Some(0)));
    add("desktop-clear", "Unselected desktop objects", warp4::desktop(fonts, 640, 480, None));
    add("launcher", "WarpCenter object menu with Shredder highlighted", warp4::apps(fonts));
    for (name, tray, down, width, caption) in [
        ("system", 0, None, 640, "System tray and disk space meter"),
        ("applications", 1, None, 640, "Applications tray"),
        ("desktop-tray", 2, None, 640, "Desktop tray"),
        ("narrow", 0, None, 360, "Compact WarpCenter"),
        ("lock", 0, Some(Tool::Lock), 640, "Lockup button held"),
        ("find", 1, Some(Tool::Find), 800, "Find button held"),
        ("shutdown-button", 0, Some(Tool::Shutdown), 640, "Shutdown button held"),
        ("tray-button", 2, Some(Tool::Tray), 640, "Tray selector held"),
        ("clock", 1, Some(Tool::Clock), 640, "Clock held at midnight"),
    ] {
        add(name, caption, warp4::strip(fonts, width, tray, down, "12:00:00 AM"));
    }
    let mut prefs = Panel::default();
    prefs.add("Settings...", Command::Tool(Tool::Settings));
    let context = menu::desktop_menu(false, false, false, prefs);
    let launcher = menu::launcher();
    let popup = |p: &Panel, h| warp4::popup(fonts, p.menu(), h);
    for (name, caption, p, x, y) in [
        ("desktop-menu", "Desktop context menu with an empty clipboard", &context, 198, 60),
        (
            "desktop-paste",
            "Desktop menu with Paste and Undo available",
            &menu::desktop_menu(true, true, true, Panel::default()),
            150,
            50,
        ),
        ("object-menu", "Object context menu", &menu::object(1, false), 90, 83),
        ("shredder-menu", "Shredder context menu with contents", &menu::object(1, true), 400, 330),
        ("trays", "Tray selector with the current tray checked", &menu::trays(0, Panel::default()), 311, 22),
    ] {
        let mut scene = desk.clone();
        scene.blit(&popup(p, None), x, y);
        add(name, caption, scene);
    }
    for (name, caption, p, label) in [
        ("system-menu", "OS/2 System folder", &launcher, "OS/2 System"),
        ("assistance", "Assistance Center actions", &launcher, "Assistance Center"),
        ("connections", "Connections actions", &launcher, "Connections"),
        ("web", "WebExplorer actions", &launcher, "WebExplorer"),
        ("open-as", "Desktop view choices", &context, "&Open as"),
        ("create", "Create another object", &context, "Create &another"),
        ("sort", "Sort by name, type, size or date", &context, "S&ort"),
        ("arrange", "Arrange desktop objects", &context, "&Arrange"),
        ("view", "Refresh or switch desktops", &context, "&View"),
    ] {
        let i = p.0.iter().position(|(e, _)| e.label == label).unwrap();
        let Command::Child(sub) = p.command(i).unwrap() else { panic!("{name}") };
        let mut scene = desk.clone();
        let parent = popup(p, Some(i));
        let x = if std::ptr::eq(p, &launcher) { 0 } else { 125 };
        scene.blit(&parent, x, 22);
        scene.blit(&popup(sub, Some(0)), x + parent.width - 2, 22 + 20 * i as i32);
        add(name, caption, scene);
    }
    use bevel_core::{
        paint::{Task, TaskState},
        warp::{
            State,
            trays::{Edit, MODES},
        },
    };
    let mut center = State::default();
    let prefs = std::sync::Arc::make_mut(&mut center.prefs);
    prefs.apply(Edit::Move(0, 2));
    prefs.apply(Edit::Remove(3));
    for ((mode, label), name) in MODES.into_iter().zip(["custom", "icons", "text", "both"]) {
        std::sync::Arc::make_mut(&mut center.prefs).apply(Edit::Buttons(mode));
        let tasks = ["System Editor", "Paint", "Calculator"]
            .into_iter()
            .zip([TaskState::Normal, TaskState::Active, TaskState::Flashing])
            .enumerate()
            .map(|(i, (title, state))| Task {
                title: title.to_owned(),
                icon: Some(center.picture(&center.pins()[i])),
                state,
            })
            .collect();
        let bar =
            bevel_core::paint::Bar { center: center.clone(), tasks, clock: "12:06:48 PM".into(), ..Default::default() };
        let mut f = Framebuffer::new(1024, 22, 0);
        bevel_core::paint::paint_bar(&mut f, theme, fonts, &bar);
        add(name, label, f);
    }
    add("edit-tray", "Tray icon commands", popup(&menu::configure(&center, Some(Tool::Slot(1))), Some(3)));
    add("window-options", "Window list button settings", popup(&menu::button_options(&center.prefs), None));
    add("schemes", "Scheme Palette", popup(&menu::schemes((era, theme.bar_style)), None));
    let mut windows = Panel::default();
    for (i, label) in ["System Editor", "Calculator", "Programs", "Desktop"].iter().enumerate() {
        windows.0.push((
            MenuEntry::item(label, Some(bevel_core::warp::object(bevel_core::warp::OBJECTS[i].0, false).square(16))),
            Command::Window(i as u64),
        ));
    }
    add("window-list", "Window list with Desktop selected", popup(&windows, Some(3)));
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
