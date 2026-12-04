use crate::trace::{self, QueueFailure, Source, Stage};
use librespot::connect::{LoadRequest, LoadRequestOptions, Spirc};
use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Soloist,
    Librespot,
}
impl Backend {
    pub fn parse(value: &str) -> io::Result<Self> {
        match value.trim() {
            "soloist" => Ok(Self::Soloist),
            "librespot" => Ok(Self::Librespot),
            _ => Err(io::Error::other(
                "Spotify backend must be soloist or librespot",
            )),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Soloist => "soloist",
            Self::Librespot => "librespot",
        }
    }
    pub fn read(state: &Path) -> io::Result<Self> {
        match fs::read_to_string(state.join("spotify-backend")) {
            Ok(s) => Self::parse(&s),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::Soloist),
            Err(e) => Err(e),
        }
    }
    pub fn save(self, state: &Path) -> io::Result<()> {
        fs::create_dir_all(state)?;
        let file = state.join("spotify-backend");
        let temp = file.with_extension("new");
        fs::write(&temp, format!("{}\n", self.name()))?;
        fs::rename(temp, file)
    }
}

pub enum Handle {
    Librespot(Spirc),
    Soloist(crate::soloist::Handle),
}
fn queue_result<E: Into<Box<dyn std::error::Error + Send + Sync>>>(
    result: Result<(), E>,
    backend: &'static str,
    source: Source,
    action: &'static str,
) -> io::Result<()> {
    let stage = if result.is_ok() {
        Stage::Queued
    } else {
        Stage::QueueFailed(QueueFailure::Backend)
    };
    trace::record(backend, source, action, stage);
    result.map_err(io::Error::other)
}
macro_rules! transport {
    ($name:ident, $command:literal) => {
        pub fn $name(&self, source: Source) -> io::Result<()> {
            self.attempt(source, $command);
            match self {
                Self::Librespot(s) => queue_result(s.$name(), "librespot", source, $command),
                Self::Soloist(s) => s.command(source, $command),
            }
        }
    };
}
impl Handle {
    fn attempt(&self, source: Source, action: &'static str) {
        let backend = match self {
            Self::Soloist(_) => "soloist",
            Self::Librespot(_) => "librespot",
        };
        trace::command(backend, source, action);
    }
    transport!(play, "play");
    transport!(pause, "pause");
    transport!(next, "skip_next");
    transport!(prev, "skip_prev");
    transport!(activate, "activate");
    pub fn play_pause(&self, source: Source) -> io::Result<()> {
        self.attempt(source, "play_pause");
        match self {
            Self::Librespot(s) => queue_result(s.play_pause(), "librespot", source, "play_pause"),
            Self::Soloist(s) => s.toggle(source),
        }
    }
    pub fn disconnect(&self, source: Source, pause: bool) -> io::Result<()> {
        self.attempt(source, "disconnect");
        match self {
            Self::Librespot(s) => {
                queue_result(s.disconnect(pause), "librespot", source, "disconnect")
            }
            Self::Soloist(s) => s.release(source),
        }
    }
    pub fn shutdown(&self, source: Source) -> io::Result<()> {
        self.attempt(source, "shutdown");
        match self {
            Self::Librespot(s) => queue_result(s.shutdown(), "librespot", source, "shutdown"),
            Self::Soloist(s) => queue_result(s.shutdown(), "soloist", source, "shutdown"),
        }
    }
    pub fn set_volume(&self, source: Source, volume: u16) -> io::Result<()> {
        self.attempt(source, "set_volume");
        match self {
            Self::Librespot(s) => {
                queue_result(s.set_volume(volume), "librespot", source, "set_volume")
            }
            Self::Soloist(s) => s.volume(source, crate::percent(volume)),
        }
    }
    pub fn load_uri(&self, source: Source, uri: String) -> io::Result<()> {
        self.attempt(source, "load_uri");
        match self {
            Self::Librespot(s) => queue_result(
                s.load(LoadRequest::from_context_uri(
                    uri,
                    LoadRequestOptions {
                        start_playing: true,
                        ..Default::default()
                    },
                )),
                "librespot",
                source,
                "load_uri",
            ),
            Self::Soloist(s) => s.play_uri(source, uri),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_selection_uses_soloist_and_unknown_selection_fails_closed() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        assert_eq!(Backend::read(&dir).unwrap(), Backend::Soloist);
        Backend::Librespot.save(&dir).unwrap();
        assert_eq!(Backend::read(&dir).unwrap(), Backend::Librespot);
        fs::write(dir.join("spotify-backend"), "typo").unwrap();
        assert!(Backend::read(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
