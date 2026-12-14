use openidea_plugin::{Event, Plugin, ProcessOutput, mock::MockHost};
use openidea_vim_ime_plugin::VimIme;
use std::{cell::Cell, rc::Rc};

const PROGRAM: &str = "openidea-vim-ime";
fn mode(path: &str, name: &str, sub: Option<&str>) -> Event {
    Event::Other {
        kind: "input-mode-changed".into(),
        data: serde_json::json!({"path":path,"mode":name,"sub":sub}).to_string(),
    }
}
fn reply(value: &str) -> ProcessOutput {
    ProcessOutput {
        status: Some(0),
        stdout: format!("{value}\n"),
        stderr: String::new(),
    }
}
struct Session {
    host: MockHost,
    plugin: VimIme,
    ascii: Rc<Cell<bool>>,
}
impl Session {
    fn new(initial: bool) -> Self {
        let host = MockHost::install().with_capabilities(&[
            "events.input",
            "events",
            "storage",
            "process:openidea-vim-ime",
        ]);
        let ascii = Rc::new(Cell::new(initial));
        let state = ascii.clone();
        host.on_process(PROGRAM, move |args, stdin| {
            assert!(stdin.is_none());
            assert_eq!(args.len(), 1);
            let old = state.get();
            match args[0].as_str() {
                "read" => {}
                "ascii" => state.set(true),
                "chinese" => state.set(false),
                _ => panic!("unexpected argument"),
            }
            Ok(reply(if old { "ascii" } else { "chinese" }))
        });
        let mut s = Self {
            host,
            plugin: VimIme::default(),
            ascii,
        };
        s.activate();
        s
    }
    fn activate(&mut self) {
        self.plugin = VimIme::default();
        self.plugin
            .activate(&self.host.context("upand0wn.vim-ime"))
            .unwrap();
    }
    fn batch(&mut self, path: &str, events: &[Event]) {
        self.host.open_editor(path, "text", "", &[]);
        self.plugin.handle_events(events, &self.host.invocation());
    }
    fn send(&mut self, path: &str, name: &str) {
        self.batch(path, &[mode(path, name, None)]);
    }
}

#[test]
fn startup_and_round_trips() {
    for initial in [true, false] {
        for editing in ["insert", "replace"] {
            let mut s = Session::new(initial);
            s.send("a", "normal");
            assert!(s.ascii.get());
            s.send("a", editing);
            assert_eq!(s.ascii.get(), initial);
            s.ascii.set(!initial);
            s.send("a", "normal");
            assert!(s.ascii.get());
            s.activate();
            s.send("a", editing);
            assert_eq!(s.ascii.get(), !initial);
        }
    }
}
#[test]
fn visual_and_duplicate_events() {
    for sub in [None, Some("linewise"), Some("blockwise")] {
        let mut s = Session::new(false);
        s.send("a", "insert");
        s.send("a", "replace");
        s.send("a", "insert");
        assert_eq!(s.host.process_runs().len(), 1);
        s.batch("a", &[mode("a", "visual", sub)]);
        assert!(s.ascii.get());
        s.send("a", "normal");
        s.send("a", "normal");
        assert_eq!(s.host.process_runs().len(), 2);
        s.send("a", "replace");
        assert!(!s.ascii.get());
    }
}
#[test]
fn files_and_close() {
    let mut s = Session::new(false);
    s.send("/p/a", "insert");
    s.send("/q/b", "insert");
    assert!(s.ascii.get());
    s.send("/p/a", "replace");
    assert!(!s.ascii.get());
    s.batch(
        "/p/a",
        &[Event::Other {
            kind: "file-closed".into(),
            data: r#""/p/a""#.into(),
        }],
    );
    s.send("/p/a", "insert");
    assert!(s.ascii.get());
    s.ascii.set(false);
    s.send("/p/a", "normal");
    s.batch("/p/a", &[Event::ProjectClosed("/p".into())]);
    s.activate();
    s.send("/p/a", "insert");
    assert!(s.ascii.get());
}
#[test]
fn stale_and_batched_modes() {
    let mut s = Session::new(false);
    s.send("a", "insert");
    s.batch("b", &[mode("a", "normal", None)]);
    s.batch(
        "a",
        &[mode("a", "normal", None), Event::EditorFocused(None)],
    );
    s.send("a", "unsupported");
    assert!(!s.ascii.get());
    assert_eq!(s.host.process_runs().len(), 1);
    s.batch(
        "a",
        &["normal", "insert", "normal", "insert"].map(|m| mode("a", m, None)),
    );
    assert!(!s.ascii.get());
    s.batch(
        "a",
        &["normal", "insert", "normal"].map(|m| mode("a", m, None)),
    );
    assert!(s.ascii.get());
    s.send("a", "insert");
    assert!(!s.ascii.get());
}
#[test]
fn failed_process_backs_off() {
    for value in ["unexpected", "skip"] {
        let mut s = Session::new(false);
        s.host.on_process(PROGRAM, move |_, _| Ok(reply(value)));
        s.send("a", "normal");
        s.send("a", "insert");
        assert_eq!(
            s.host.process_runs().len(),
            if value == "skip" { 2 } else { 1 }
        );
        assert!(!s.ascii.get());
    }
}

#[test]
fn idle_rechecks_normal_and_preserves_an_unfinished_insert() {
    let mut s = Session::new(false);
    s.send("a", "normal");
    s.activate();
    s.ascii.set(false);
    s.send("a", "normal");
    assert!(s.ascii.get());
    s.send("a", "insert");
    s.activate();
    s.ascii.set(true);
    s.send("a", "normal");
    s.send("a", "insert");
    assert!(s.ascii.get());
}
