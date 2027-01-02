// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A server and the program in front of it, each proof in a folder of its own.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::transit;
use penpot_sync_engine::value::Value;
use serde_json::{Value as Json, json};

use crate::penpot::Penpot;
use crate::sample;

/// It has to be nowhere but in the headers.
const SECRET: &str = "not-a-real-token-of-anybody";

const MOST: Duration = Duration::from_secs(20);

pub struct Bench {
    pub penpot: Penpot,
    pub folder: PathBuf,
    /// The way in: a token, or the session of a person.
    way: (&'static str, String),
    settings: Vec<(&'static str, String)>,
}

pub struct Ended {
    pub code: Option<i32>,
    pub answer: Json,
    pub steps: Vec<String>,
}

static NEXT: AtomicU32 = AtomicU32::new(0);

fn new_folder() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("saving-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A program that does not end is a fault, and is said with what it did.
fn ended(program: Child) -> Output {
    let pid = program.id();
    let (sender, output) = channel();
    std::thread::spawn(move || sender.send(program.wait_with_output().unwrap()));
    output.recv_timeout(MOST).unwrap_or_else(|_| {
        let kill = if cfg!(windows) {
            ("taskkill", vec!["/F", "/PID"])
        } else {
            ("kill", vec!["-9"])
        };
        let _ = Command::new(kill.0).args(kill.1).arg(pid.to_string()).output();
        let output = output.recv().unwrap();
        panic!(
            "it does not end: {}",
            String::from_utf8_lossy(&output.stdout).chars().take(2000).collect::<String>()
        )
    })
}

impl Bench {
    pub fn new(files: impl IntoIterator<Item = Value>) -> Self {
        Self {
            penpot: Penpot::start(files),
            folder: new_folder(),
            way: ("PENPOT_CLI_TOKEN", SECRET.into()),
            settings: Vec::new(),
        }
    }

    /// With a session, who has a file open is known.
    pub fn with_session(mut self) -> Self {
        self.way = ("PENPOT_CLI_SESSION", format!("auth-token={SECRET}"));
        self
    }

    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.settings.push((name, value.into()));
        self
    }

    pub fn write(&self, name: &str, value: &Value) -> PathBuf {
        let path = self.folder.join(name);
        std::fs::write(&path, transit::write(value).unwrap()).unwrap();
        path
    }

    fn output(&self, command: &str, job: &Json, hooks: &str) -> Output {
        let path = self.folder.join(format!("{command}.json"));
        std::fs::write(&path, job.to_string()).unwrap();
        let mut program = Command::new(env!("CARGO_BIN_EXE_penpot-save"));
        for (name, _) in std::env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("PENPOT_CLI_")) {
            program.env_remove(name);
        }
        program
            .args([command, &path.to_string_lossy()])
            .current_dir(&self.folder)
            .env("PENPOT_CLI_SERVER", self.penpot.url())
            .env("PENPOT_CLI_HISTORY", self.folder.join("history"))
            .env(
                "PENPOT_CLI_TEST",
                if hooks.contains("quick") {
                    hooks.to_owned()
                } else {
                    format!("hurry,{hooks}")
                },
            )
            .env("TEMP", &self.folder)
            .env("TMP", &self.folder)
            .env("TMPDIR", &self.folder)
            .env(self.way.0, &self.way.1)
            .envs(self.settings.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        ended(program.spawn().unwrap())
    }

    /// Runs it with something that breaks on purpose.
    pub fn broken(&self, command: &str, job: &Json, hooks: &str) -> Ended {
        let output = self.output(command, job, hooks);
        let [text, errors] = [output.stdout, output.stderr].map(|said| String::from_utf8(said).unwrap());
        assert!(!text.contains(SECRET) && !errors.contains(SECRET), "it says the secret");
        assert!(errors.is_empty() || hooks.contains("break-"), "it broke: {errors}");
        let lines: Vec<Json> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|_| panic!("{text}")))
            .collect();
        let (steps, answers): (Vec<_>, Vec<_>) = lines.into_iter().partition(|line| line.get("step").is_some());
        self.look_for_the_secret();
        Ended {
            code: output.status.code(),
            answer: answers.into_iter().next_back().unwrap_or_default(),
            steps: steps.iter().map(|step| step["step"].as_str().unwrap().to_owned()).collect(),
        }
    }

    pub fn run(&self, command: &str, job: &Json) -> Ended {
        self.broken(command, job, "")
    }

    fn look_for_the_secret(&self) {
        let mut folders = vec![self.folder.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else if let Ok(bytes) = std::fs::read(entry.path()) {
                    let is_there = bytes.windows(SECRET.len()).any(|window| window == SECRET.as_bytes());
                    assert!(!is_there, "{} has the secret", entry.path().display());
                }
            }
        }
    }

    /// A job that makes these changes in these files.
    pub fn job(&self, files: &[(u64, Vec<Value>)]) -> Json {
        let file = |(n, changes): &(u64, Vec<Value>)| {
            let path = self.write(&format!("changes-{n}.transit"), &Value::vector(changes.clone()));
            json!({ "id": sample::id(*n).to_string(), "changes": path })
        };
        json!({ "what": "proof", "allow": ["names", "layers", "order", "outside"], "files": files.iter().map(file).collect::<Vec<_>>() })
    }

    pub fn save(&self, files: &[(u64, Vec<Value>)]) -> Ended {
        self.run("save", &self.job(files))
    }

    pub fn file(&self, n: u64) -> Value {
        self.penpot.file(sample::id(n))
    }

    pub fn record(&self, job: &str) -> Json {
        let text = std::fs::read_to_string(self.folder.join("history").join(format!("{job}.json"))).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// The only record that there is, or the last one.
    pub fn last_record(&self) -> Json {
        let files = std::fs::read_dir(self.folder.join("history")).unwrap().flatten();
        let mut names: Vec<_> = files.map(|file| file.file_name().into_string().unwrap()).collect();
        names.sort();
        let name = names.iter().rfind(|name| name.ends_with(".json")).unwrap();
        self.record(name.strip_suffix(".json").unwrap())
    }

    pub fn open(&self, file: Uuid) {
        self.penpot.world().somebody_opens(file);
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Ended {
    pub fn state(&self) -> &str {
        self.answer["state"].as_str().unwrap_or_default()
    }

    pub fn why(&self) -> &str {
        self.answer["why"].as_str().unwrap_or_default()
    }

    #[track_caller]
    pub fn is(self, state: &str) -> Self {
        assert_eq!(self.state(), state, "{}", self.answer);
        self
    }

    #[track_caller]
    pub fn because(self, why: &str) -> Self {
        assert!(self.why().contains(why), "{}", self.answer);
        self
    }
}
