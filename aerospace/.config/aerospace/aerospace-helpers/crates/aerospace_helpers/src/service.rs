//! The binds. This layer may import `domain`.
//!
//! [`Helpers`] runs each bind against two ports: an AeroSpace [`Transport`]
//! and a [`Desktop`] for the macOS side effects. Tests pass fakes for both.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use aerospace_client::{AeroSpace, Transport, Window, WindowId, WindowSummary, Workspace};
use macos_desktop::ScreenSize;

use crate::domain::{
    Axis, Horizontal, Settings, Step, Vertical, nav_list, next_preset, note_path, preset_points,
    stdin_lines,
};

/// The macOS side effects that the binds need.
pub trait Desktop {
    /// The usable size of the focused screen, when macOS reports it.
    fn screen_size(&mut self) -> Option<ScreenSize>;
    /// Shows `items` and returns the one the person picks, `None` on cancel.
    ///
    /// # Errors
    ///
    /// Returns an error when no picker can run.
    fn pick(&mut self, items: &[String]) -> io::Result<Option<String>>;
    /// Opens the app with this name.
    ///
    /// # Errors
    ///
    /// Returns an error when the app does not open.
    fn open_app(&mut self, name: &str) -> io::Result<()>;
    /// Opens the app with this bundle id.
    ///
    /// # Errors
    ///
    /// Returns an error when the app does not open.
    fn open_bundle(&mut self, bundle_id: &str) -> io::Result<()>;
    /// Opens a URL.
    ///
    /// # Errors
    ///
    /// Returns an error when the URL does not open.
    fn open_url(&mut self, url: &str) -> io::Result<()>;
    /// Opens the app launcher.
    ///
    /// # Errors
    ///
    /// Returns an error when the launcher does not open.
    fn open_launcher(&mut self) -> io::Result<()>;
    /// Switches between light and dark mode.
    ///
    /// # Errors
    ///
    /// Returns an error when the switch fails.
    fn toggle_dark_mode(&mut self) -> io::Result<()>;
    /// Force-kills a process.
    ///
    /// # Errors
    ///
    /// Returns an error when the kill fails.
    fn force_kill(&mut self, pid: i32) -> io::Result<()>;
    /// Names of the installed apps.
    fn installed_apps(&mut self) -> Vec<String>;
    /// Opens `path` in the editor and returns without waiting.
    ///
    /// # Errors
    ///
    /// Returns an error when the editor does not start.
    fn edit(&mut self, path: &Path) -> io::Result<()>;
    /// The current time in the local time zone.
    fn now(&mut self) -> jiff::ZonedDateTime;
}

/// Errors from the binds.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An AeroSpace command failed.
    #[error(transparent)]
    AeroSpace(#[from] aerospace_client::Error),
    /// A desktop action or a state file failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// `scratch` got a name that no scratchpad has.
    #[error("unknown scratchpad {name:?}, expected one of: {known}")]
    UnknownScratchpad {
        /// The name given.
        name: String,
        /// The names configured, comma separated.
        known: String,
    },
    /// The AeroSpace socket path is unknown.
    #[error("can't find the AeroSpace socket: set USER or pass --socket")]
    NoSocketPath,
}

/// Store state between binds in small files.
///
/// AeroSpace cannot report window size, so state tracks preset positions per window.
/// It also tracks the scratchpad return workspace.
#[derive(Clone, Debug)]
pub struct State {
    dir: PathBuf,
}

impl State {
    /// State kept in `dir`, created on the first write.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn read(&self, name: &str) -> Option<String> {
        let text = fs::read_to_string(self.dir.join(name)).ok()?;
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    fn write(&self, name: &str, value: &str) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join(name), format!("{value}\n"))
    }

    fn preset_file(axis: Axis, window: u32) -> String {
        format!("{}-{window}", axis.as_arg())
    }

    /// The preset index last applied to `window` on `axis`.
    pub fn preset_index(&self, axis: Axis, window: u32) -> Option<usize> {
        self.read(&Self::preset_file(axis, window))?.parse().ok()
    }

    /// Remembers the preset index applied to `window` on `axis`.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be written.
    pub fn set_preset_index(&self, axis: Axis, window: u32, index: usize) -> io::Result<()> {
        self.write(&Self::preset_file(axis, window), &index.to_string())
    }

    /// Takes the workspace to return to from a scratchpad, and forgets it.
    pub fn take_scratch_return(&self) -> Option<String> {
        let workspace = self.read("scratch-return");
        let _ = fs::remove_file(self.dir.join("scratch-return"));
        workspace
    }

    /// Remembers the workspace to return to from a scratchpad.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be written.
    pub fn set_scratch_return(&self, workspace: &str) -> io::Result<()> {
        self.write("scratch-return", workspace)
    }
}

/// The niri binds, over one AeroSpace connection.
#[derive(Debug)]
pub struct Helpers<T, D> {
    aero: AeroSpace<T>,
    desktop: D,
    settings: Settings,
    state: State,
}

impl<T: Transport, D: Desktop> Helpers<T, D> {
    /// Binds that talk to `aero` and `desktop`.
    pub fn new(aero: AeroSpace<T>, desktop: D, settings: Settings, state: State) -> Self {
        Self {
            aero,
            desktop,
            settings,
            state,
        }
    }

    /// niri `focus-window-or-workspace-down/up`.
    ///
    /// # Errors
    ///
    /// Returns an error when AeroSpace cannot be reached.
    pub fn focus(&mut self, direction: Vertical) -> Result<(), Error> {
        if !self
            .aero
            .attempt(&["focus", "--boundaries-action", "fail", direction.as_arg()])?
        {
            self.nav(direction.step())?;
        }
        Ok(())
    }

    /// niri `move-window-down-or-to-workspace-down` and the up variant.
    ///
    /// # Errors
    ///
    /// Returns an error when AeroSpace cannot be reached.
    pub fn move_window(&mut self, direction: Vertical) -> Result<(), Error> {
        if !self
            .aero
            .attempt(&["move", "--boundaries-action", "fail", direction.as_arg()])?
        {
            self.send(direction.step())?;
        }
        Ok(())
    }

    fn nav_stdin(&mut self) -> Result<String, Error> {
        let focused = self.aero.focused_workspace()?;
        let busy: Vec<Workspace> = self.aero.list(&["--monitor", "all", "--empty", "no"])?;
        Ok(stdin_lines(&nav_list(&focused, &busy, &self.settings)))
    }

    /// Steps to the next or previous workspace that `nav_list` allows.
    /// Past either end it stays put, as niri does.
    ///
    /// # Errors
    ///
    /// Returns an error when the workspace queries fail.
    pub fn nav(&mut self, step: Step) -> Result<(), Error> {
        let stdin = self.nav_stdin()?;
        // Fails at either end of the list; that is not an error for the bind.
        self.aero
            .send(&["workspace", "--stdin", step.as_arg()], &stdin)?;
        Ok(())
    }

    /// niri `move-column-to-workspace-down/up`.
    ///
    /// # Errors
    ///
    /// Returns an error when the workspace queries fail.
    pub fn send(&mut self, step: Step) -> Result<(), Error> {
        let stdin = self.nav_stdin()?;
        self.aero.send(
            &[
                "move-node-to-workspace",
                "--focus-follows-window",
                "--stdin",
                step.as_arg(),
            ],
            &stdin,
        )?;
        Ok(())
    }

    /// niri `consume-or-expel-window-left/right`.
    ///
    /// Expel a window from a vertically stacked parent. Otherwise, join it
    /// with its neighbor.
    ///
    /// # Errors
    ///
    /// Returns an error when an AeroSpace command fails.
    pub fn consume_or_expel(&mut self, direction: Horizontal) -> Result<(), Error> {
        let Some(window) = self.aero.focused_window()? else {
            return Ok(());
        };
        let command = if window.parent_layout.is_vertical() {
            "move"
        } else {
            "join-with"
        };
        self.aero.run(&[command, direction.as_arg()])?;
        Ok(())
    }

    /// niri `expel-window-from-column`.
    ///
    /// # Errors
    ///
    /// Returns an error when an AeroSpace command fails.
    pub fn expel(&mut self) -> Result<(), Error> {
        if let Some(Window { parent_layout, .. }) = self.aero.focused_window()?
            && parent_layout.is_vertical()
        {
            self.aero.run(&["move", "right"])?;
        }
        Ok(())
    }

    /// niri `switch-preset-column-width` / `switch-preset-window-height`.
    ///
    /// # Errors
    ///
    /// Returns an error when the resize fails or the state cannot be saved.
    pub fn preset(&mut self, axis: Axis) -> Result<(), Error> {
        let Some(window) = self.aero.focused_window()? else {
            return Ok(());
        };
        let presets = self.settings.presets(axis);
        if presets.is_empty() {
            return Ok(());
        }
        let screen = self.desktop.screen_size().map_or(
            self.settings.fallback_screen,
            |ScreenSize { width, height }| (width, height),
        );
        let extent = match axis {
            Axis::Width => screen.0,
            Axis::Height => screen.1,
        };
        let index = next_preset(self.state.preset_index(axis, window.id), presets.len());
        let points = preset_points(extent, self.settings.outer_gap, presets[index]);
        self.aero
            .run(&["resize", axis.as_arg(), &points.to_string()])?;
        self.state.set_preset_index(axis, window.id, index)?;
        Ok(())
    }

    /// Toggle a niri scratchpad workspace.
    ///
    /// Press again to return to the previous workspace.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown name, a failed AeroSpace command, or a desktop or state failure.
    pub fn scratch(&mut self, name: &str) -> Result<(), Error> {
        let pad =
            self.settings
                .scratchpad(name)
                .cloned()
                .ok_or_else(|| Error::UnknownScratchpad {
                    name: name.into(),
                    known: self
                        .settings
                        .scratchpads
                        .iter()
                        .map(|pad| pad.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                })?;
        let workspace = self.settings.scratch_workspace(&pad);
        let current = self.aero.focused_workspace()?.name;

        if current == workspace {
            match self.state.take_scratch_return() {
                Some(back) => self.aero.run(&["workspace", &back])?,
                None => self.aero.run(&["workspace-back-and-forth"])?,
            };
            return Ok(());
        }

        // Keep the original return point when hopping between scratchpads.
        if !self.settings.is_scratch(&current) {
            self.state.set_scratch_return(&current)?;
        }
        self.aero.run(&["workspace", &workspace])?;
        let windows: Vec<WindowId> =
            self.aero
                .list(&["--monitor", "all", "--app-bundle-id", &pad.bundle_id])?;
        if let Some(WindowId { id }) = windows.first() {
            let id = id.to_string();
            self.aero
                .run(&["move-node-to-workspace", "--window-id", &id, &workspace])?;
            self.aero.run(&["focus", "--window-id", &id])?;
        } else if let Some(url) = &pad.url {
            self.desktop.open_url(url)?;
        } else {
            self.desktop.open_bundle(&pad.bundle_id)?;
        }
        Ok(())
    }

    /// Swaps the workspaces of two monitors. Does nothing unless exactly two
    /// workspaces are visible.
    ///
    /// # Errors
    ///
    /// Returns an error when an AeroSpace command fails.
    pub fn swap_workspaces(&mut self) -> Result<(), Error> {
        let visible: Vec<Workspace> = self.aero.list(&["--monitor", "all", "--visible"])?;
        let mine = self.aero.focused_workspace()?.name;
        let [first, second] = visible.as_slice() else {
            return Ok(());
        };
        let other = if first.name == mine {
            &second.name
        } else {
            &first.name
        };
        for workspace in [&mine, other] {
            self.aero.run(&[
                "move-workspace-to-monitor",
                "--workspace",
                workspace,
                "--wrap-around",
                "next",
            ])?;
        }
        // Make both visible on their new monitors; focus stays with yours.
        self.aero.run(&["workspace", other])?;
        self.aero.run(&["workspace", &mine])?;
        Ok(())
    }

    /// Picks a window from a list of all windows and focuses it.
    ///
    /// # Errors
    ///
    /// Returns an error when the query, the picker or the focus fails.
    pub fn jump(&mut self) -> Result<(), Error> {
        let windows: Vec<WindowSummary> = self.aero.list(&["--all"])?;
        let lines: Vec<String> = windows
            .iter()
            .map(|w| format!("{} | {} | {} | {}", w.id, w.workspace, w.app_name, w.title))
            .collect();
        let Some(picked) = self.desktop.pick(&lines)? else {
            return Ok(());
        };
        let Some(index) = lines.iter().position(|line| *line == picked) else {
            return Ok(());
        };
        self.aero
            .run(&["focus", "--window-id", &windows[index].id.to_string()])?;
        Ok(())
    }

    /// Picks an installed app and opens it.
    ///
    /// # Errors
    ///
    /// Returns an error when the picker or `open` fails.
    pub fn apps(&mut self) -> Result<(), Error> {
        let apps = self.desktop.installed_apps();
        if let Some(app) = self.desktop.pick(&apps)? {
            self.desktop.open_app(&app)?;
        }
        Ok(())
    }

    /// Opens the app launcher.
    ///
    /// # Errors
    ///
    /// Returns an error when the launcher does not open.
    pub fn launcher(&mut self) -> Result<(), Error> {
        Ok(self.desktop.open_launcher()?)
    }

    /// Force-kills the app that owns the focused window.
    ///
    /// # Errors
    ///
    /// Returns an error when the query or the kill fails.
    pub fn kill(&mut self) -> Result<(), Error> {
        if let Some(window) = self.aero.focused_window()? {
            self.desktop.force_kill(window.app_pid)?;
        }
        Ok(())
    }

    /// Switches between light and dark mode.
    ///
    /// # Errors
    ///
    /// Returns an error when the switch fails.
    pub fn theme_toggle(&mut self) -> Result<(), Error> {
        Ok(self.desktop.toggle_dark_mode()?)
    }

    /// Open a timestamped note path in the editor.
    ///
    /// # Errors
    ///
    /// Returns an error when the folder cannot be created or the editor fails to start.
    pub fn note(&mut self) -> Result<(), Error> {
        let path = note_path(&self.settings.notes_dir, &self.desktop.now());
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        Ok(self.desktop.edit(&path)?)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use aerospace_client::{Answer, FnTransport, Request, SocketError};

    use super::*;

    /// Canned answers by command line, and a log of every request.
    #[derive(Default)]
    struct Server {
        answers: HashMap<String, (i32, String)>,
        log: Vec<Request>,
    }

    type Shared<V> = Rc<RefCell<V>>;

    /// What the fake desktop was asked to do.
    #[derive(Default)]
    struct FakeDesktop {
        calls: Shared<Vec<String>>,
        pick: Option<String>,
    }

    impl Desktop for FakeDesktop {
        fn screen_size(&mut self) -> Option<ScreenSize> {
            Some(ScreenSize {
                width: 1000,
                height: 800,
            })
        }
        fn pick(&mut self, items: &[String]) -> io::Result<Option<String>> {
            self.calls
                .borrow_mut()
                .push(format!("pick {}", items.len()));
            Ok(self.pick.clone())
        }
        fn open_app(&mut self, name: &str) -> io::Result<()> {
            self.calls.borrow_mut().push(format!("open-app {name}"));
            Ok(())
        }
        fn open_bundle(&mut self, bundle_id: &str) -> io::Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("open-bundle {bundle_id}"));
            Ok(())
        }
        fn open_url(&mut self, url: &str) -> io::Result<()> {
            self.calls.borrow_mut().push(format!("open-url {url}"));
            Ok(())
        }
        fn open_launcher(&mut self) -> io::Result<()> {
            self.calls.borrow_mut().push("launcher".into());
            Ok(())
        }
        fn toggle_dark_mode(&mut self) -> io::Result<()> {
            self.calls.borrow_mut().push("dark-mode".into());
            Ok(())
        }
        fn force_kill(&mut self, pid: i32) -> io::Result<()> {
            self.calls.borrow_mut().push(format!("kill {pid}"));
            Ok(())
        }
        fn installed_apps(&mut self) -> Vec<String> {
            vec!["Safari".into(), "Notes".into()]
        }
        fn edit(&mut self, path: &Path) -> io::Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("edit {}", path.display()));
            Ok(())
        }
        fn now(&mut self) -> jiff::ZonedDateTime {
            "2026-12-04T09:30:00+11:00[Australia/Sydney]"
                .parse()
                .unwrap()
        }
    }

    const WS: &str = "--format %{workspace} %{monitor-id} --json";
    const WIN: &str = "--format %{window-id} %{app-pid} %{window-parent-container-layout} --json";

    /// A fake AeroSpace server: answers each request from a table.
    type FakeServer = Box<dyn FnMut(&Request) -> Result<Answer, SocketError>>;
    type FakeTransport = FnTransport<FakeServer>;

    /// The command line of the scratchpad window query for Terminal.
    const TERM_WINDOWS: &str = "list-windows --monitor all --app-bundle-id com.apple.Terminal --format %{window-id} --json";

    struct Fixture {
        server: Shared<Server>,
        desktop_calls: Shared<Vec<String>>,
        helpers: Helpers<FakeTransport, FakeDesktop>,
        _state_dir: tempfile::TempDir,
    }

    fn fixture(answers: &[(&str, i32, &str)], pick: Option<&str>) -> Fixture {
        let server = Rc::new(RefCell::new(Server {
            answers: answers
                .iter()
                .map(|(args, code, out)| ((*args).to_owned(), (*code, (*out).to_owned())))
                .collect(),
            log: vec![],
        }));
        let shared = Rc::clone(&server);
        let transport: FakeServer = Box::new(move |request: &Request| {
            let mut server = shared.borrow_mut();
            server.log.push(request.clone());
            // Unlisted queries print an empty list, other commands nothing.
            let empty = if request.args[0].starts_with("list-") {
                "[]"
            } else {
                ""
            };
            let (exit_code, stdout) = server
                .answers
                .get(&request.args.join(" "))
                .cloned()
                .unwrap_or((0, empty.to_owned()));
            Ok(Answer {
                exit_code,
                stdout,
                ..Answer::default()
            })
        });
        let state_dir = tempfile::tempdir().unwrap();
        let desktop = FakeDesktop {
            pick: pick.map(Into::into),
            ..FakeDesktop::default()
        };
        let desktop_calls = Rc::clone(&desktop.calls);
        let helpers = Helpers::new(
            AeroSpace::new(FnTransport(transport)),
            desktop,
            Settings::niri(Path::new("/home/me")),
            State::new(state_dir.path()),
        );
        Fixture {
            server,
            desktop_calls,
            helpers,
            _state_dir: state_dir,
        }
    }

    impl Fixture {
        /// Every command line sent so far.
        fn sent(&self) -> Vec<String> {
            self.server
                .borrow()
                .log
                .iter()
                .map(|request| request.args.join(" "))
                .collect()
        }

        fn stdin_of(&self, args: &str) -> String {
            self.server
                .borrow()
                .log
                .iter()
                .find(|request| request.args.join(" ") == args)
                .map(|request| request.stdin.clone())
                .unwrap()
        }
    }

    fn workspaces() -> Vec<(String, i32, String)> {
        vec![
            (
                format!("list-workspaces --focused {WS}"),
                0,
                r#"[{"workspace":"2","monitor-id":1}]"#.into(),
            ),
            (
                format!("list-workspaces --monitor all --empty no {WS}"),
                0,
                r#"[{"workspace":"1","monitor-id":1},{"workspace":"2","monitor-id":1},{"workspace":"3","monitor-id":2}]"#
                    .into(),
            ),
        ]
    }

    fn borrowed(answers: &[(String, i32, String)]) -> Vec<(&str, i32, &str)> {
        answers
            .iter()
            .map(|(a, c, o)| (a.as_str(), *c, o.as_str()))
            .collect()
    }

    #[test]
    fn focus_inside_a_column_stays_on_the_workspace() {
        let mut f = fixture(&[], None);
        f.helpers.focus(Vertical::Down).unwrap();
        assert_eq!(f.sent(), ["focus --boundaries-action fail down"]);
    }

    #[test]
    fn focus_past_the_edge_steps_to_the_next_workspace() {
        let mut answers = workspaces();
        answers.push((
            "focus --boundaries-action fail down".into(),
            1,
            String::new(),
        ));
        let mut f = fixture(&borrowed(&answers), None);
        f.helpers.focus(Vertical::Down).unwrap();
        assert_eq!(f.sent()[3], "workspace --stdin next", "{:?}", f.sent());
        assert_eq!(f.stdin_of("workspace --stdin next"), "1\n2\n4\n");
    }

    #[test]
    fn move_past_the_edge_sends_the_window_along() {
        let mut answers = workspaces();
        answers.push(("move --boundaries-action fail up".into(), 1, String::new()));
        let mut f = fixture(&borrowed(&answers), None);
        f.helpers.move_window(Vertical::Up).unwrap();
        assert_eq!(
            f.sent().last().unwrap(),
            "move-node-to-workspace --focus-follows-window --stdin prev"
        );
    }

    #[test]
    fn consume_or_expel_follows_the_parent_layout() {
        let column = format!("list-windows --focused {WIN}");
        let in_column =
            r#"[{"window-id":5,"app-pid":9,"window-parent-container-layout":"v_tiles"}]"#;
        let mut f = fixture(&[(&column, 0, in_column)], None);
        f.helpers.consume_or_expel(Horizontal::Left).unwrap();
        assert_eq!(f.sent().last().unwrap(), "move left");

        let alone = r#"[{"window-id":5,"app-pid":9,"window-parent-container-layout":"h_tiles"}]"#;
        let mut f = fixture(&[(&column, 0, alone)], None);
        f.helpers.consume_or_expel(Horizontal::Right).unwrap();
        assert_eq!(f.sent().last().unwrap(), "join-with right");
        f.helpers.expel().unwrap();
        assert_eq!(
            f.sent().last().unwrap(),
            &column,
            "expel only moves a window inside a column"
        );
    }

    #[test]
    fn preset_cycles_and_remembers_per_window() {
        let focused = format!("list-windows --focused {WIN}");
        let window = r#"[{"window-id":5,"app-pid":9,"window-parent-container-layout":"h_tiles"}]"#;
        let mut f = fixture(&[(&focused, 0, window)], None);
        f.helpers.preset(Axis::Width).unwrap();
        f.helpers.preset(Axis::Width).unwrap();
        f.helpers.preset(Axis::Height).unwrap();
        let resizes: Vec<String> = f
            .sent()
            .into_iter()
            .filter(|line| line.starts_with("resize"))
            .collect();
        // Screen 1000x800 minus two 16pt gaps: 968 wide, 768 high.
        assert_eq!(
            resizes,
            ["resize width 242", "resize width 322", "resize height 256"]
        );
    }

    #[test]
    fn scratch_toggles_there_and_back() {
        let mut answers = workspaces();
        answers.push((TERM_WINDOWS.into(), 0, r#"[{"window-id":42}]"#.into()));
        let mut f = fixture(&borrowed(&answers), None);
        f.helpers.scratch("term").unwrap();
        assert_eq!(
            f.sent()[1..],
            [
                "workspace scratch-term",
                TERM_WINDOWS,
                "move-node-to-workspace --window-id 42 scratch-term",
                "focus --window-id 42",
            ]
        );

        // Now on the scratchpad: the same bind returns to workspace 2.
        f.server.borrow_mut().answers.insert(
            format!("list-workspaces --focused {WS}"),
            (0, r#"[{"workspace":"scratch-term","monitor-id":1}]"#.into()),
        );
        f.helpers.scratch("term").unwrap();
        assert_eq!(f.sent().last().unwrap(), "workspace 2");
    }

    #[test]
    fn scratch_without_a_window_opens_the_app_or_url() {
        let mut f = fixture(&borrowed(&workspaces()), None);
        f.helpers.scratch("music").unwrap();
        f.helpers.scratch("volume").unwrap();
        assert_eq!(
            *f.desktop_calls.borrow(),
            [
                "open-bundle com.spotify.client",
                "open-url x-apple.systempreferences:com.apple.Sound-Settings.extension"
            ]
        );
    }

    #[test]
    fn scratch_rejects_an_unknown_name() {
        let mut f = fixture(&[], None);
        let error = f.helpers.scratch("nope").unwrap_err();
        assert_eq!(
            error.to_string(),
            r#"unknown scratchpad "nope", expected one of: term, music, volume"#
        );
        assert!(f.sent().is_empty());
    }

    #[test]
    fn swap_moves_both_visible_workspaces() {
        let mut answers = workspaces();
        answers.push((
            format!("list-workspaces --monitor all --visible {WS}"),
            0,
            r#"[{"workspace":"2","monitor-id":1},{"workspace":"3","monitor-id":2}]"#.into(),
        ));
        let mut f = fixture(&borrowed(&answers), None);
        f.helpers.swap_workspaces().unwrap();
        assert_eq!(
            f.sent()[2..],
            [
                "move-workspace-to-monitor --workspace 2 --wrap-around next",
                "move-workspace-to-monitor --workspace 3 --wrap-around next",
                "workspace 3",
                "workspace 2",
            ]
        );
    }

    #[test]
    fn jump_focuses_the_picked_window() {
        let all = "list-windows --all --format %{window-id} %{workspace} %{app-name} %{window-title} --json";
        let windows = r#"[{"window-id":3,"workspace":"1","app-name":"Safari","window-title":"Docs"},
                          {"window-id":8,"workspace":"2","app-name":"Notes","window-title":"Ideas"}]"#;
        let mut f = fixture(&[(all, 0, windows)], Some("8 | 2 | Notes | Ideas"));
        f.helpers.jump().unwrap();
        assert_eq!(f.sent().last().unwrap(), "focus --window-id 8");
    }

    #[test]
    fn kill_targets_the_focused_app() {
        let focused = format!("list-windows --focused {WIN}");
        let window =
            r#"[{"window-id":5,"app-pid":901,"window-parent-container-layout":"floating"}]"#;
        let mut f = fixture(&[(&focused, 0, window)], None);
        f.helpers.kill().unwrap();
        assert_eq!(*f.desktop_calls.borrow(), ["kill 901"]);
    }

    #[test]
    fn desktop_binds_never_touch_aerospace() {
        let mut f = fixture(&[], Some("Notes"));
        f.helpers.apps().unwrap();
        f.helpers.launcher().unwrap();
        f.helpers.theme_toggle().unwrap();
        assert!(f.sent().is_empty());
        assert_eq!(
            *f.desktop_calls.borrow(),
            ["pick 2", "open-app Notes", "launcher", "dark-mode"]
        );
    }
}
