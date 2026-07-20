use std::fs::{OpenOptions, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::thread;
use crate::engine::Event;

pub struct EventLog {
    file_path: String,
    tx: Sender<Event>,
}

impl EventLog {
    pub fn new(file_path: &str) -> io::Result<Self> {
        let path = Path::new(file_path);
        // Ensure file exists or create it
        OpenOptions::new()
            .create(true)
            .write(true)
            .append(true)
            .open(path)?;

        let (tx, rx) = mpsc::channel::<Event>();
        let file_path_clone = file_path.to_string();

        // Spawn background disk-writing thread to isolate I/O from the matching hot path
        thread::spawn(move || {
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .append(true)
                .open(&file_path_clone)
                .expect("Failed to open event log file in writer thread");

            while let Ok(event) = rx.recv() {
                if let Ok(serialized) = serde_json::to_string(&event) {
                    if let Err(e) = writeln!(file, "{}", serialized) {
                        tracing::error!("Failed to write event to log file: {}", e);
                    }
                    let _ = file.flush();
                }
            }
        });

        Ok(EventLog {
            file_path: file_path.to_string(),
            tx,
        })
    }

    pub fn append(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    pub fn read_all(&self) -> io::Result<Vec<Event>> {
        let file = File::open(&self.file_path)?;
        let reader = BufReader::new(file);
        let mut events = Vec::new();

        for line in reader.lines() {
            let line = line?;
            if !line.trim().is_empty() {
                if let Ok(event) = serde_json::from_str::<Event>(&line) {
                    events.push(event);
                }
            }
        }

        Ok(events)
    }
}
