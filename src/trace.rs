//! Diagnostic output accepts only fixed labels and typed protocol fields.
use serde_json::Value;
use std::{
    fmt,
    sync::LazyLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Voice,
    LocalControl,
    VolumeSync,
    Buttons,
    Release,
    AirPlay,
    YouTube,
    ConnectionTeardown,
    Unknown,
    AudioGuard,
}
// Enabled by default in this diagnostic branch. Read the switch once per process.
pub fn enabled() -> bool {
    static ENABLED: LazyLock<bool> = LazyLock::new(|| {
        std::env::var_os("SPOTIYA_CONNECT_TRACE").as_deref() != Some(std::ffi::OsStr::new("0"))
    });
    *ENABLED
}

#[derive(Clone, Copy)]
pub enum QueueFailure {
    Full,
    Closed,
    NotConnected,
    InvalidUri,
    Backend,
}
#[derive(Clone, Copy)]
pub enum SendFailure {
    Timeout,
    WebSocket,
    Native,
}
#[derive(Clone, Copy)]
pub enum Stage {
    Attempt,
    Queued,
    Sent,
    QueueFailed(QueueFailure),
    Expired,
    SendFailed(SendFailure),
}

impl Stage {
    fn fields(self) -> &'static str {
        match self {
            Self::Attempt => "stage=attempt",
            Self::Queued => "stage=queued",
            Self::Sent => "stage=sent",
            Self::Expired => "stage=expired",
            Self::QueueFailed(QueueFailure::Full) => "stage=queue_failed reason=full",
            Self::QueueFailed(QueueFailure::Closed) => "stage=queue_failed reason=closed",
            Self::QueueFailed(QueueFailure::NotConnected) => {
                "stage=queue_failed reason=not_connected"
            }
            Self::QueueFailed(QueueFailure::InvalidUri) => "stage=queue_failed reason=invalid_uri",
            Self::QueueFailed(QueueFailure::Backend) => "stage=queue_failed reason=backend",
            Self::SendFailed(SendFailure::Timeout) => "stage=send_failed reason=timeout",
            Self::SendFailed(SendFailure::WebSocket) => "stage=send_failed reason=websocket",
            Self::SendFailed(SendFailure::Native) => "stage=send_failed reason=native",
        }
    }
}

fn emit(fields: fmt::Arguments<'_>) {
    // Monotonic origin is the first enabled trace record in this receiver process.
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    let elapsed_ms = START.elapsed().as_millis();
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    eprintln!("connect unix_ms={unix_ms} elapsed_ms={elapsed_ms} {fields}");
}
pub fn record(backend: &'static str, source: Source, action: &'static str, stage: Stage) {
    if enabled() {
        emit(format_args!(
            "{} backend={backend} source={source:?} action={action}",
            stage.fields()
        ));
    }
}
pub fn command(backend: &'static str, source: Source, action: &'static str) {
    record(backend, source, action, Stage::Attempt);
}
pub fn wire(source: Source, value: &Value, stage: Stage) {
    if enabled() {
        record("soloist", source, wire_action(value), stage);
    }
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
    if enabled() {
        emit(format_args!(
            "stage=received backend=soloist source=Unknown {}",
            event_fields(value)
        ));
    }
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
    }
}
