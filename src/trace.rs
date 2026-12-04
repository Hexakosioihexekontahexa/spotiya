//! Diagnostic output accepts only fixed labels and typed protocol fields.
use serde_json::Value;
use std::{sync::LazyLock, time::Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Voice,
    Buttons,
    Release,
    AirPlay,
    YouTube,
    ConnectionTeardown,
    Unknown,
    AudioGuard,
}
impl Source {
    pub fn intent(from_voice: bool) -> Self {
        if from_voice {
            Self::Voice
        } else {
            Self::Unknown
        }
    }
}
fn elapsed_ms() -> u128 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis()
}
pub fn command(backend: &'static str, source: Source, action: &'static str) {
    eprintln!(
        "connect t_ms={} stage=attempt backend={backend} source={source:?} action={action}",
        elapsed_ms()
    );
}
pub fn sent(source: Source, action: &'static str) {
    eprintln!(
        "connect t_ms={} stage=sent backend=soloist source={source:?} action={action}",
        elapsed_ms()
    );
}
fn label(value: &Value, allowed: &'static [&'static str]) -> &'static str {
    allowed
        .iter()
        .copied()
        .find(|s| Some(*s) == value.as_str())
        .unwrap_or("unknown")
}
pub fn wire_action(value: &Value) -> &'static str {
    label(
        &value["command"],
        &[
            "play",
            "pause",
            "skip_next",
            "skip_prev",
            "activate",
            "deactivate",
            "set_volume",
        ],
    )
}
fn event_fields(value: &Value) -> String {
    let kind = label(
        &value["type"],
        &[
            "auth_state",
            "device_changed",
            "playback_state",
            "playback_changed",
            "track_changed",
            "position_sync",
            "volume_changed",
            "error",
        ],
    );
    let status = label(
        &value["status"],
        &[
            "playing",
            "paused",
            "idle",
            "stopped",
            "loading",
            "buffering",
        ],
    );
    let active = value["is_active"].as_bool();
    let logged_in = value["logged_in"].as_bool();
    format!("event={kind} status={status} active={active:?} logged_in={logged_in:?}")
}
pub fn event(value: &Value) {
    eprintln!(
        "connect t_ms={} stage=received backend=soloist source=Unknown {}",
        elapsed_ms(),
        event_fields(value)
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn arbitrary_peer_fields_never_enter_trace() {
        let v = json!({"type":"Bearer secret","status":"private text","is_active":"private","message":"raw","authorization":"secret","item":{"title":"private"},"command":"private"});
        assert_eq!(
            event_fields(&v),
            "event=unknown status=unknown active=None logged_in=None"
        );
        assert_eq!(wire_action(&v), "unknown");
        assert_eq!(Source::intent(false), Source::Unknown);
        assert_eq!(Source::intent(true), Source::Voice);
    }
}
