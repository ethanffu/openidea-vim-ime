use openidea_plugin::{Context, Error, Event, Invocation, Plugin, host, register_plugin};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant},
};

const KEY: &str = "vim-ime-v1";
const PROGRAM: &str = "openidea-vim-ime";

#[derive(Deserialize)]
struct Mode {
    path: String,
    mode: String,
    sub: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    initial: Option<bool>,
    files: BTreeMap<String, bool>,
    active: Option<(String, bool)>,
}

#[derive(Default)]
pub struct VimIme {
    memory: Memory,
    retry: Option<(Instant, Duration)>,
    saved: Option<String>,
}

fn helper(target: Option<bool>) -> Result<Option<bool>, ()> {
    let op = match target {
        Some(true) => "ascii",
        Some(false) => "chinese",
        None => "read",
    };
    let output = host::run_process(PROGRAM, &[op.into()], None).map_err(|_| ())?;
    match (output.status, output.stdout.trim()) {
        (Some(0), "ascii") => Ok(Some(true)),
        (Some(0), "chinese") => Ok(Some(false)),
        (Some(0), "skip") => Ok(None),
        _ => Err(()),
    }
}

impl VimIme {
    fn sync(&mut self, path: String, editing: bool) {
        let m = &mut self.memory;
        if let Some((previous, was_editing)) = &m.active
            && previous == &path
            && *was_editing == editing
        {
            return;
        }
        if self.retry.is_some_and(|(until, _)| Instant::now() < until) {
            return;
        }
        let target = if !editing {
            Some(true)
        } else if m.initial.is_none() {
            None
        } else {
            Some(m.files.get(&path).copied().unwrap_or(true))
        };
        // One process returns the pre-switch state and applies the final target.
        let result = helper(target);
        let previous = m.active.take();
        let before = match result {
            Ok(before) => {
                self.retry = None;
                let Some(value) = before else { return };
                value
            }
            Err(()) => {
                let delay = self.retry.map_or(Duration::from_millis(500), |(_, d)| {
                    (d * 2).min(Duration::from_secs(5))
                });
                self.retry = Some((Instant::now() + delay, delay));
                return;
            }
        };
        if m.initial.is_none() {
            m.initial = Some(before);
            m.files.insert(path.clone(), before);
        }
        if let Some((old, true)) = previous {
            m.files.insert(old, before);
        }
        m.active = Some((path, editing));
    }

    fn batch(&mut self, events: &[Event], editor: Option<String>) {
        // A batch is historical. Replaying intermediate writes would capture
        // our own ASCII switch as the user's last Insert preference.
        let mut last = None;
        for event in events {
            match event {
                Event::Other { kind, data } if kind == "input-mode-changed" => {
                    last = serde_json::from_str::<Mode>(data).ok();
                }
                Event::EditorFocused(path) => {
                    if last
                        .as_ref()
                        .is_some_and(|m| Some(&m.path) != path.as_ref())
                    {
                        last = None;
                    }
                    if path.is_none() {
                        self.memory.active = None;
                    }
                }
                Event::Other { kind, data } if kind == "file-closed" => {
                    if let Ok(path) = serde_json::from_str::<String>(data) {
                        self.memory.files.remove(&path);
                        if self.memory.active.as_ref().is_some_and(|(p, _)| p == &path) {
                            self.memory.active = None;
                        }
                        if last.as_ref().is_some_and(|m| m.path == path) {
                            last = None;
                        }
                    }
                }
                Event::ProjectClosed(root) => {
                    let closed = |p: &str| Path::new(p).starts_with(root);
                    self.memory.files.retain(|p, _| !closed(p));
                    if self.memory.active.as_ref().is_some_and(|(p, _)| closed(p)) {
                        self.memory.active = None;
                    }
                    if self.memory.active.is_none() && self.memory.files.is_empty() {
                        self.memory.initial = None;
                    }
                    if last.as_ref().is_some_and(|m| closed(&m.path)) {
                        last = None;
                    }
                }
                _ => {}
            }
        }
        if let Some(m) = last
            && !m.path.is_empty()
            && Some(&m.path) == editor.as_ref()
        {
            match (m.mode.as_str(), m.sub.as_deref()) {
                ("insert" | "replace", _) => self.sync(m.path, true),
                ("normal", _) | ("visual", None | Some("linewise" | "blockwise")) => {
                    self.sync(m.path, false)
                }
                _ => {}
            }
        }
    }
}

impl Plugin for VimIme {
    fn activate(&mut self, _: &Context) -> Result<(), Error> {
        self.saved = host::storage::get(KEY)?;
        self.memory = self
            .saved
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        // Recheck Normal on the first event after idle. Retain an interrupted
        // Insert so its eventual exit still captures the user's choice.
        self.memory.active = self.memory.active.take().filter(|(_, editing)| *editing);
        Ok(())
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        self.batch(events, ctx.editor().map(|editor| editor.path()));
        if let Ok(data) = serde_json::to_string(&self.memory)
            && self.saved.as_ref() != Some(&data)
            && host::storage::set(KEY, &data).is_ok()
        {
            self.saved = Some(data);
        }
    }

    fn run_command(
        &mut self,
        id: &str,
        _: &Invocation,
        _: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(format!("unknown command {id}").into())
    }
}
register_plugin!(VimIme);
