use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    process::ExitCode,
    time::Duration,
};
use zbus::blocking::{Connection, connection::Builder, fdo::DBusProxy};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const TIMEOUT: Duration = Duration::from_millis(50);

fn parent() -> Option<u32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let pid = status
        .lines()
        .find_map(|line| line.strip_prefix("PPid:"))?
        .trim()
        .parse()
        .ok()?;
    let exe = fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    (exe.file_name()? == "openidea").then_some(pid)
}

fn focused(pid: u32) -> Result<u64> {
    let mut socket = UnixStream::connect(env::var_os("NIRI_SOCKET").ok_or("no compositor")?)?;
    socket.set_read_timeout(Some(TIMEOUT))?;
    socket.set_write_timeout(Some(TIMEOUT))?;
    socket.write_all(b"\"FocusedWindow\"\n")?;
    let mut line = String::new();
    BufReader::new(socket.take(65536)).read_line(&mut line)?;
    let reply: serde_json::Value = serde_json::from_str(&line)?;
    let window = &reply["Ok"]["FocusedWindow"];
    if window["pid"] != pid || window["app_id"] != "openidea" {
        return Err("background".into());
    }
    window["id"].as_u64().ok_or("missing window".into())
}

struct Rime {
    bus: Connection,
    owner: String,
}

impl Rime {
    fn connect() -> Result<Self> {
        let bus = Builder::session()?.method_timeout(TIMEOUT).build()?;
        // A unique destination cannot auto-start Fcitx or silently follow a restart.
        let owner = DBusProxy::new(&bus)?
            .get_name_owner("org.fcitx.Fcitx5".try_into()?)?
            .to_string();
        Ok(Self { bus, owner })
    }

    fn active(&self) -> Result<bool> {
        let method: String = self
            .bus
            .call_method(
                Some(self.owner.as_str()),
                "/controller",
                Some("org.fcitx.Fcitx.Controller1"),
                "CurrentInputMethod",
                &(),
            )?
            .body()
            .deserialize()?;
        Ok(method == "rime")
    }

    fn sync(
        &self,
        target: Option<bool>,
        still_focused: impl FnOnce() -> bool,
    ) -> Result<Option<bool>> {
        if !self.active()? {
            return Ok(None);
        }
        let dest = Some(self.owner.as_str());
        let iface = Some("org.fcitx.Fcitx.Rime1");
        let schema: String = self
            .bus
            .call_method(dest, "/rime", iface, "GetCurrentSchema", &())?
            .body()
            .deserialize()?;
        if schema.is_empty() {
            return Err("no schema".into());
        }
        let before: bool = self
            .bus
            .call_method(dest, "/rime", iface, "IsAsciiMode", &())?
            .body()
            .deserialize()?;
        let change = target.filter(|&ascii| ascii != before);
        if (change.is_some() && !self.active()?) || !still_focused() {
            return Ok(None);
        }
        if let Some(ascii) = change {
            self.bus
                .call_method(dest, "/rime", iface, "SetAsciiMode", &(ascii,))?
                .body()
                .deserialize::<()>()?;
        }
        Ok(Some(before))
    }
}

fn run(target: Option<bool>) -> Result<Option<bool>> {
    let Some(pid) = parent() else { return Ok(None) };
    let Ok(id) = focused(pid) else {
        return Ok(None);
    };
    Rime::connect()?.sync(target, || focused(pid).ok() == Some(id))
}

fn main() -> ExitCode {
    let target = match env::args_os().skip(1).collect::<Vec<_>>().as_slice() {
        [arg] if arg == "ascii" => Some(true),
        [arg] if arg == "chinese" => Some(false),
        [arg] if arg == "read" => None,
        _ => return ExitCode::from(2),
    };
    // Bound even a stalled bus handshake or compositor connection.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run(target).ok());
    });
    let Ok(Some(state)) = rx.recv_timeout(Duration::from_millis(180)) else {
        return ExitCode::FAILURE;
    };
    println!(
        "{}",
        match state {
            Some(true) => "ascii",
            Some(false) => "chinese",
            None => "skip",
        }
    );
    ExitCode::SUCCESS
}
