//! Wire-compatible subset of Android Emulator's emulator_controller.proto.
use crate::{input::Change, record::Trace};
use std::time::Instant;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::mpsc;
use tokio_stream::{wrappers::ReceiverStream, StreamExt};
use tonic::{client::Grpc, codec::ProstCodec, transport::Endpoint, Request};

#[derive(prost::Message, Clone)]
struct Touch {
    #[prost(int32, tag = "1")]
    x: i32,
    #[prost(int32, tag = "2")]
    y: i32,
    #[prost(int32, tag = "3")]
    id: i32,
    #[prost(int32, tag = "4")]
    pressure: i32,
    #[prost(int32, tag = "7")]
    expiration: i32,
}
#[derive(prost::Message, Clone)]
struct TouchEvent {
    // The stream carries one change per message. One length-delimited item
    // has the same protobuf encoding as a repeated field with one entry.
    #[prost(message, optional, tag = "1")]
    touch: Option<Touch>,
}
#[derive(prost::Message, Clone)]
struct Input {
    #[prost(message, optional, tag = "2")]
    touch: Option<TouchEvent>,
}
fn encode(c: Change) -> Input {
    Input {
        touch: Some(TouchEvent {
            touch: Some(Touch {
                x: c.x,
                y: c.y,
                id: c.slot as i32,
                pressure: if c.phase == "up" { 0 } else { 512 },
                expiration: 1,
            }),
        }),
    }
}
#[test]
fn single_touch_is_wire_compatible() {
    use prost::Message;
    #[derive(Message, Clone)]
    struct Repeated {
        #[prost(message, repeated, tag = "1")]
        touches: Vec<Touch>,
    }
    for phase in ["down", "move", "up"] {
        let event = encode(Change {
            phase,
            slot: 2,
            x: 1676,
            y: 689,
            ..Change::default()
        })
        .touch
        .unwrap();
        let received = Repeated::decode(event.encode_to_vec().as_slice()).unwrap();
        assert_eq!(received.touches.len(), 1);
        let finger = &received.touches[0];
        assert_eq!(
            (finger.id, finger.x, finger.y, finger.pressure),
            (2, 1676, 689, if phase == "up" { 0 } else { 512 })
        );
    }
}
pub fn discovery() -> Result<(u32, u16, String), String> {
    discover_device("Stride")
}
pub fn max_device() -> Result<(u32, u16, String), String> {
    discover_device("Stride37")
}
pub fn editor_pid() -> Result<u32, String> {
    discovery().or_else(|_| max_device()).map(|d| d.0)
}
fn discover_device(avd: &str) -> Result<(u32, u16, String), String> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("No local app data")?)
        .join(r"Temp\avd\running");
    for file in fs::read_dir(dir)
        .map_err(|_| "Emulator discovery not ready")?
        .flatten()
    {
        let name = file.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|s| s.strip_prefix("pid_"))
            .and_then(|s| {
                s.strip_suffix("_info.ini")
                    .or_else(|| s.strip_suffix(".ini"))
            })
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(data) = fs::read_to_string(file.path()) else {
            continue;
        };
        let get = |key: &str| {
            data.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .map(|(_, v)| v.trim())
        };
        if get("avd.name") != Some(avd) || get("port.serial") != Some("5580") {
            continue;
        }
        if let (Some(port), Some(token)) = (
            get("grpc.port").and_then(|s| s.parse().ok()),
            get("grpc.token").filter(|s| !s.is_empty()),
        ) {
            if port == 8559 {
                return Ok((pid, port, token.into()));
            }
        }
    }
    Err("Stride not found or token auth missing".into())
}

pub struct Link {
    pub send: mpsc::Sender<(Change, u64, Instant)>,
    pub ready: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<bool>>,
}
impl Link {
    pub fn open(port: u16, token: String, trace: Option<Trace>) -> Self {
        let (send, rx) = mpsc::channel(2048);
        let ready = Arc::new(AtomicBool::new(false));
        let status = ready.clone();
        let worker = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let result = rt.block_on(stream(port, token, rx, &status, trace));
            status.store(false, Ordering::Release);
            if result.is_err() {
                eprintln!("Emulator stream unavailable or disconnected")
            }
            result.is_ok()
        });
        Self {
            send,
            ready,
            worker: Some(worker),
        }
    }
    pub fn connected(&self) -> bool {
        self.ready.load(Ordering::Acquire) && !self.send.is_closed()
    }
    pub fn close(mut self) -> bool {
        drop(self.send);
        if let Some(w) = self.worker.take() {
            for _ in 0..40 {
                if w.is_finished() {
                    return w.join().unwrap_or(false);
                }
                std::thread::sleep(Duration::from_millis(10))
            }
        }
        false
    }
}
async fn stream(
    port: u16,
    token: String,
    rx: mpsc::Receiver<(Change, u64, Instant)>,
    ready: &AtomicBool,
    trace: Option<Trace>,
) -> Result<(), Box<dyn std::error::Error>> {
    let channel = Endpoint::from_shared(format!("http://127.0.0.1:{port}"))?
        .connect_timeout(Duration::from_secs(3))
        .connect()
        .await?;
    let mut grpc = Grpc::new(channel);
    grpc.ready().await?;
    let auth: tonic::metadata::MetadataValue<_> = format!("Bearer {token}").parse()?;
    // Verify authentication before arming the mouse capture.
    let mut probe = Request::new(());
    probe.metadata_mut().insert("authorization", auth.clone());
    probe.set_timeout(Duration::from_secs(3));
    let _: tonic::Response<()> = grpc
        .unary(
            probe,
            "/android.emulation.control.EmulatorController/getStatus".parse()?,
            ProstCodec::default(),
        )
        .await?;
    grpc.ready().await?;
    let mut request = Request::new(ReceiverStream::new(rx).map(move |(c, seq, queued)| {
        if let Some(t) = &trace {
            t.dequeued(seq, c, queued)
        }
        encode(c)
    }));
    request.metadata_mut().insert("authorization", auth);
    ready.store(true, Ordering::Release);
    let _: tonic::Response<()> = grpc
        .client_streaming(
            request,
            "/android.emulation.control.EmulatorController/streamInputEvent".parse()?,
            ProstCodec::default(),
        )
        .await?;
    Ok(())
}
