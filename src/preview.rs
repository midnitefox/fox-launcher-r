//! Render the real UI against synthetic local records, without opening a window.
use super::*;
use slint::platform::{
    Platform, WindowAdapter,
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
};
struct Offline(Rc<MinimalSoftwareWindow>);
impl Platform for Offline {
    fn create_window_adapter(
        &self,
    ) -> std::result::Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
pub(super) fn shot(ui: &Fox, root: &Path, name: &str) -> Result<()> {
    slint::platform::update_timers_and_animations();
    let img = ui.window().take_snapshot()?;
    let mut png = png::Encoder::new(
        fs::File::create(root.join(format!("{name}.png")))?,
        img.width(),
        img.height(),
    );
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(img.as_bytes())?;
    Ok(())
}

fn populate(root: &Path, id: &str, name: &str, stamp: u64) -> Result<()> {
    let slot =
        save_import::save_layout::container_dir(&profiles::tree(root).join("sample/story"), id)
            .join("v1");
    fs::create_dir_all(&slot)?;
    fs::write(
        slot.join("manifest"),
        save_import::save_layout::manifest(id, id, &["Save Game Data", "Save Game Header"]),
    )?;
    fs::write(slot.join("0"), b"demo")?;
    let mut buf = [0; 296];
    buf[0] = 6;
    buf[4] = 4;
    buf[16..24].copy_from_slice(&stamp.to_le_bytes());
    for (unit, bytes) in name.encode_utf16().zip(buf[36..].chunks_exact_mut(2)) {
        bytes.copy_from_slice(&unit.to_le_bytes());
    }
    fs::write(slot.join("1"), buf)?;
    Ok(())
}

#[test]
fn first_run_and_profile_preview() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let mut config = Config::default();
    config.paths = Default::default();
    config.paths.data_dir = root.join("data");
    config.paths.bindings = root.join("bindings.ini");
    config.save(root)?;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Offline(window.clone())))
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let ui = Fox::new()?;
    let (tx, _rx) = mpsc::channel();
    let mut state = State::load(root.to_owned(), Channel(tx), true)?;
    ui.show()?;
    window.set_size(slint::PhysicalSize::new(1100, 670));
    let out = Path::new("target/previews");
    fs::create_dir_all(out)?;
    state.reload(&ui)?;
    state.begin_setup(&ui);
    ensure!(
        ui.get_setting_up() && !ui.get_setup_complete() && !ui.get_launchable(),
        "Expected empty setup"
    );
    shot(&ui, out, "setup")?;
    state.setup_action(&ui, "setup-later")?;
    state.nav(&ui, 2, 1);
    ensure!(!state.current.is_empty(), "Missing graphics controls");
    shot(&ui, out, "settings")?;
    populate(
        &config.paths.data_dir,
        "SARC0015",
        "(Autosave) Last Ferry",
        1797436020,
    )?;
    populate(&config.paths.data_dir, "SARC0001", "Last Ferry", 1797433200)?;
    populate(&config.paths.data_dir, "SARC0000", "Southbound", 1797356040)?;
    let id = profiles::create(root, &config, "Weekend", None)?;
    populate(
        &root.join("Profiles").join(&id).join("data"),
        "SARC0001",
        "Southbound",
        1797264300,
    )?;
    profiles::create(root, &config, "New run", None)?;
    state.nav(&ui, 6, 0);
    ensure!(
        ui.get_profile_rows().row_count() == 3 && ui.get_slot_rows().row_count() == 3,
        "Profile detection"
    );
    ensure!(
        ui.get_slot_rows().row_data(0).unwrap().kind == "Autosave",
        "Expected latest autosave"
    );
    shot(&ui, out, "saves")?;
    state.action(&ui, "save-select", &id)?;
    ensure!(
        state.home == root && !ui.get_profile_active() && ui.get_slot_rows().row_count() == 1,
        "Viewing a different profile must leave the active one selected"
    );

    let other = root.join("Fox Launcher/data");
    populate(&other, "SARC0000", "Good morning", 1797436020)?;
    let uploads = profiles::discover(
        root,
        Path::new(""),
        &profiles::inventory(root, &state.cfg),
        None,
        None,
    );
    ensure!(
        uploads
            .iter()
            .any(|item| item.path == profiles::tree(&other)),
        "Sibling Fox data was missed"
    );
    ensure!(
        uploads
            .iter()
            .all(|item| item.path != profiles::tree(&config.paths.data_dir)),
        "Own saves offered for import"
    );
    let app = Rc::new(RefCell::new(state));
    connect(&ui, app.clone());
    let press = |text: SharedString| {
        use slint::platform::WindowEvent;
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    };
    ui.invoke_action("save-new".into(), "".into());
    shot(&ui, out, "new-profile")?;
    click(&ui, 775., 430.);
    ensure!(
        !ui.get_entry_error().is_empty() && !ui.get_dialog().is_empty(),
        "Blank name must leave editor open"
    );
    for ch in "Robin".chars() {
        press(ch.to_string().into());
    }
    shot(&ui, out, "typed")?;
    click(&ui, 775., 430.);
    ensure!(
        ui.get_current_profile() == "Robin" && ui.get_dialog().is_empty(),
        "Save click lost the entered text: {} {}",
        ui.get_dialog(),
        ui.get_entry_error()
    );
    ui.invoke_action("save-import".into(), "".into());
    ensure!(
        ui.get_dialog() == "Existing saves found",
        "Missing save suggestions"
    );
    shot(&ui, out, "existing")?;
    let pick = ui
        .get_choices()
        .iter()
        .position(|s| s.contains("Good morning"))
        .context("No previous playthrough")?;
    ui.invoke_action("choose".into(), pick.to_string().into());
    shot(&ui, out, "name-import")?;
    for ch in "River".chars() {
        press(ch.to_string().into());
    }
    press(slint::platform::Key::Return.into());
    ensure!(
        ui.get_review_title() == "Import into River?",
        "Import lost the editor text: {} {}",
        ui.get_review_title(),
        ui.get_entry_error()
    );
    ui.invoke_action("dismiss-review".into(), "".into());
    ensure!(
        profiles::inventory(root, &config).len() == 4,
        "Cancellation must not import"
    );
    Ok(())
}
fn click(ui: &Fox, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    slint::platform::update_timers_and_animations();
}
