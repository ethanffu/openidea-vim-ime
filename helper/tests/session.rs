use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixListener,
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
struct Controller(Arc<AtomicUsize>);
#[zbus::interface(name = "org.fcitx.Fcitx.Controller1")]
impl Controller {
    fn current_input_method(&self) -> &str {
        match self.0.load(SeqCst) {
            1 => "hangul",
            2 => "keyboard-us",
            4 => {
                self.0.store(1, SeqCst);
                "rime"
            }
            3 => {
                std::thread::sleep(Duration::from_millis(300));
                "rime"
            }
            _ => "rime",
        }
    }
}

#[derive(Clone, Default)]
struct Rime {
    writes: Arc<AtomicUsize>,
    schema: Arc<AtomicUsize>,
}
#[zbus::interface(name = "org.fcitx.Fcitx.Rime1")]
impl Rime {
    fn get_current_schema(&self) -> &str {
        if self.schema.load(SeqCst) == 0 {
            "wanxiang"
        } else {
            ""
        }
    }
    fn is_ascii_mode(&self) -> bool {
        self.writes.load(SeqCst) % 2 == 1
    }
    fn set_ascii_mode(&self, ascii: bool) {
        assert_ne!(self.is_ascii_mode(), ascii);
        self.writes.fetch_add(1, SeqCst);
    }
}

struct Broken;
#[zbus::interface(name = "org.fcitx.Fcitx.Rime1")]
impl Broken {
    fn get_current_schema(&self) -> &str {
        "wanxiang"
    }
    fn is_ascii_mode(&self) -> &str {
        "false"
    }
}

const BIN: &str = env!("CARGO_BIN_EXE_openidea-vim-ime");

#[test]
fn arguments() {
    for args in [
        vec![],
        vec!["shell"],
        vec!["ascii", "chinese"],
        vec!["--help"],
    ] {
        assert_eq!(
            Command::new(BIN).args(args).status().unwrap().code(),
            Some(2)
        );
    }
    assert_eq!(
        Command::new(BIN).arg("ascii").output().unwrap().stdout,
        b"skip\n"
    );
}

#[test]
fn private_session() {
    if env::current_exe().unwrap().file_name().unwrap() == "openidea" {
        return inside_bus();
    }
    // Copy the harness so the child sees the expected desktop process name.
    let dir = env::temp_dir().join(format!("vim-ime-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("openidea");
    fs::copy(env::current_exe().unwrap(), &exe).unwrap();
    let status = Command::new("dbus-run-session")
        .arg("--")
        .arg(&exe)
        .args(["--exact", "private_session", "--nocapture"])
        .env("IME_TEST_DIR", &dir)
        .status()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(status.success());
}

fn inside_bus() {
    let dir = env::var_os("IME_TEST_DIR").unwrap();
    let socket = std::path::PathBuf::from(dir).join("niri");
    let listener = UnixListener::bind(&socket).unwrap();
    let focus = Arc::new(AtomicUsize::new(0));
    let changes = focus.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let mut conn = conn.unwrap();
            let mut line = String::new();
            BufReader::new(&conn).read_line(&mut line).unwrap();
            assert_eq!(line, "\"FocusedWindow\"\n");
            let id = changes.fetch_add(1, SeqCst);
            let window = serde_json::json!({
                "pid": std::process::id(),
                "app_id": if id == 10 {"other"} else {"openidea"},
                "id": if id == 21 {2} else {1}
            });
            writeln!(
                conn,
                "{}",
                serde_json::json!({"Ok":{"FocusedWindow":window}})
            )
            .unwrap();
        }
    });
    let call = |op: &str| -> Output {
        Command::new(BIN)
            .arg(op)
            .env("NIRI_SOCKET", &socket)
            .output()
            .unwrap()
    };
    assert_eq!(call("ascii").status.code(), Some(1));
    let controller = Controller::default();
    let rime = Rime::default();
    let bus = zbus::blocking::connection::Builder::session()
        .unwrap()
        .serve_at("/controller", controller.clone())
        .unwrap()
        .serve_at("/rime", rime.clone())
        .unwrap()
        .name("org.fcitx.Fcitx5")
        .unwrap()
        .build()
        .unwrap();
    for method in [1, 2, 4] {
        controller.0.store(method, SeqCst);
        assert_eq!(call("ascii").stdout, b"skip\n");
    }
    controller.0.store(0, SeqCst);
    for id in [10, 20] {
        focus.store(id, SeqCst);
        assert_eq!(call("ascii").stdout, b"skip\n");
    }
    assert_eq!(rime.writes.load(SeqCst), 0);
    assert_eq!(call("read").stdout, b"chinese\n");
    assert_eq!(call("ascii").stdout, b"chinese\n");
    assert_eq!(call("ascii").stdout, b"ascii\n");
    assert_eq!(rime.writes.load(SeqCst), 1);
    let mut times = Vec::new();
    for _ in 0..15 {
        for (arg, expected) in [("chinese", "ascii\n"), ("ascii", "chinese\n")] {
            let start = Instant::now();
            let output = call(arg);
            times.push(start.elapsed());
            assert_eq!(output.stdout, expected.as_bytes());
        }
    }
    times.sort();
    eprintln!(
        "private bus, 30 process launches + switches, median {:?}, p95 {:?}",
        times[15], times[28]
    );
    rime.schema.store(1, SeqCst);
    assert_eq!(call("chinese").status.code(), Some(1));
    bus.object_server().remove::<Rime, _>("/rime").unwrap();
    assert_eq!(call("chinese").status.code(), Some(1));
    bus.object_server().at("/rime", Broken).unwrap();
    assert_eq!(call("chinese").status.code(), Some(1));
    controller.0.store(3, SeqCst);
    assert_eq!(call("ascii").status.code(), Some(1));
}
