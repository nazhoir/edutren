//! T-292/T-291: driver runtime modul dipilih dari penempatan, bukan dari kode
//! modul. `Embedded` berjalan di dalam proses inti, `Process` adalah anak proses
//! yang diawasi gateway (restart + backoff + status `FAILED`), `Container`
//! dijalankan `edutren-agent` (T-295), `Remote` adalah node lain lewat
//! `base_url`.

use std::{
    collections::HashMap,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use edutren_shared::AppError;
use tokio::{process::Child, sync::Mutex as AsyncMutex, task::JoinHandle};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerKind {
    Embedded,
    Process,
    Container,
    Remote,
}

impl RunnerKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_uppercase().as_str() {
            "EMBEDDED" => Some(Self::Embedded),
            "PROCESS" => Some(Self::Process),
            "CONTAINER" => Some(Self::Container),
            "REMOTE" => Some(Self::Remote),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Embedded => "EMBEDDED",
            Self::Process => "PROCESS",
            Self::Container => "CONTAINER",
            Self::Remote => "REMOTE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerStatus {
    Stopped,
    Starting,
    Running,
    Failed,
    Unknown,
}

impl RunnerStatus {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_uppercase().as_str() {
            "STOPPED" => Self::Stopped,
            "STARTING" => Self::Starting,
            "RUNNING" => Self::Running,
            "FAILED" => Self::Failed,
            _ => Self::Unknown,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "STOPPED",
            Self::Starting => "STARTING",
            Self::Running => "RUNNING",
            Self::Failed => "FAILED",
            Self::Unknown => "UNKNOWN",
        }
    }
}

/// Satu unit runtime: satu proses yang melayani satu atau beberapa layanan.
#[derive(Debug, Clone)]
pub struct UnitSpec {
    /// Nama unit systemd, mis. `edutren-module@mod-academic`.
    pub unit: String,
    pub services: Vec<String>,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub current_dir: Option<PathBuf>,
    /// Soket Unix modul bila mode produksi memakainya (jalur kesiapan).
    pub socket: Option<PathBuf>,
    pub port: u16,
}

/// Kebijakan pengawasan anak proses (T-291).
#[derive(Debug, Clone, Copy)]
pub struct Supervision {
    pub max_attempts: u32,
    pub backoff: Duration,
    pub backoff_max: Duration,
    pub poll: Duration,
}

impl Default for Supervision {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            backoff: Duration::from_secs(1),
            backoff_max: Duration::from_secs(60),
            poll: Duration::from_millis(250),
        }
    }
}

impl Supervision {
    fn delay(&self, attempt: u32) -> Duration {
        let factor = 1u32 << (attempt.saturating_sub(1)).min(6);
        (self.backoff * factor).min(self.backoff_max)
    }
}

pub trait Runner: Send + Sync {
    fn kind(&self) -> RunnerKind;
    fn start<'a>(&'a self, spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>>;
    fn stop<'a>(&'a self, spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>>;
    fn status<'a>(&'a self, spec: &'a UnitSpec) -> BoxFuture<'a, RunnerStatus>;
}

/// Bawaan: modul ikut proses inti, tidak ada proses untuk dijalankan.
pub struct EmbeddedRunner;

impl Runner for EmbeddedRunner {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Embedded
    }

    fn start<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async { Ok(()) })
    }

    fn stop<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async { Ok(()) })
    }

    fn status<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, RunnerStatus> {
        Box::pin(async { RunnerStatus::Running })
    }
}

/// Node lain: proses milik node itu, gateway hanya mem-proxy `base_url`.
pub struct RemoteRunner {
    base: String,
    client: reqwest::Client,
}

impl RemoteRunner {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into().trim_end_matches('/').to_string(),
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(2))
                .timeout(Duration::from_secs(2))
                .build()
                .unwrap_or_default(),
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }
}

impl Runner for RemoteRunner {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Remote
    }

    fn start<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async { Ok(()) })
    }

    fn stop<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async { Ok(()) })
    }

    fn status<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, RunnerStatus> {
        Box::pin(async move {
            let url = format!("{}/health/live", self.base);
            match self.client.get(url).send().await {
                Ok(response) if response.status().is_success() => RunnerStatus::Running,
                _ => RunnerStatus::Failed,
            }
        })
    }
}

/// Container Podman rootless: dijalankan `edutren-agent` (T-295).
pub struct ContainerRunner;

impl Runner for ContainerRunner {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Container
    }

    fn start<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async {
            Err(AppError::bad_request(
                "MODULE_RUNNER_UNSUPPORTED",
                "Driver container baru tersedia setelah edutren-agent (T-295) dipasang.",
            ))
        })
    }

    fn stop<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async { Ok(()) })
    }

    fn status<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, RunnerStatus> {
        Box::pin(async { RunnerStatus::Unknown })
    }
}

struct ProcessState {
    child: Option<Child>,
    status: RunnerStatus,
    reason: Option<String>,
    attempts: u32,
    stopping: bool,
}

/// Anak proses dengan pengawasan: hidupkan ulang saat keluar, backoff
/// eksponensial, dan tandai `FAILED` setelah percobaan habis (T-291).
pub struct ProcessRunner {
    supervision: Supervision,
    states: Mutex<HashMap<String, Arc<AsyncMutex<ProcessState>>>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

impl Default for ProcessRunner {
    fn default() -> Self {
        Self::new(Supervision::default())
    }
}

impl ProcessRunner {
    pub fn new(supervision: Supervision) -> Self {
        Self {
            supervision,
            states: Mutex::new(HashMap::new()),
            tasks: Mutex::new(Vec::new()),
        }
    }

    fn state_for(&self, unit: &str) -> Arc<AsyncMutex<ProcessState>> {
        self.states
            .lock()
            .expect("peta status proses")
            .entry(unit.to_string())
            .or_insert_with(|| {
                Arc::new(AsyncMutex::new(ProcessState {
                    child: None,
                    status: RunnerStatus::Stopped,
                    reason: None,
                    attempts: 0,
                    stopping: false,
                }))
            })
            .clone()
    }

    /// Status terakhir yang diketahui tanpa menunggu supervisor.
    pub fn known_status(&self, unit: &str) -> Option<RunnerStatus> {
        let state = self.states.lock().ok()?.get(unit).cloned()?;
        state.try_lock().ok().map(|guard| guard.status)
    }

    pub fn reason(&self, unit: &str) -> Option<String> {
        let state = self.states.lock().ok()?.get(unit).cloned()?;
        state.try_lock().ok().and_then(|guard| guard.reason.clone())
    }
}

impl Runner for ProcessRunner {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Process
    }

    fn start<'a>(&'a self, spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let state = self.state_for(&spec.unit);
            {
                let mut guard = state.lock().await;
                if matches!(guard.status, RunnerStatus::Running | RunnerStatus::Starting) {
                    return Ok(());
                }
                guard.child = Some(spawn_process(spec)?);
                guard.status = RunnerStatus::Running;
                guard.reason = None;
                guard.attempts = 0;
                guard.stopping = false;
            }
            let task = tokio::spawn(supervise(state, spec.clone(), self.supervision));
            self.tasks
                .lock()
                .expect("daftar tugas supervisor")
                .push(task);
            Ok(())
        })
    }

    fn stop<'a>(&'a self, spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let Some(state) = self
                .states
                .lock()
                .expect("peta status proses")
                .get(&spec.unit)
                .cloned()
            else {
                return Ok(());
            };
            let mut guard = state.lock().await;
            guard.stopping = true;
            if let Some(child) = guard.child.as_mut() {
                let _ = child.start_kill();
                let _ = child.wait().await;
            }
            guard.child = None;
            guard.status = RunnerStatus::Stopped;
            guard.reason = None;
            Ok(())
        })
    }

    fn status<'a>(&'a self, spec: &'a UnitSpec) -> BoxFuture<'a, RunnerStatus> {
        Box::pin(async move {
            let Some(state) = self
                .states
                .lock()
                .expect("peta status proses")
                .get(&spec.unit)
                .cloned()
            else {
                return RunnerStatus::Unknown;
            };
            state.lock().await.status
        })
    }
}

impl Drop for ProcessRunner {
    fn drop(&mut self) {
        for task in self
            .tasks
            .get_mut()
            .expect("daftar tugas supervisor")
            .drain(..)
        {
            task.abort();
        }
        for state in self.states.get_mut().expect("peta status proses").values() {
            let Ok(mut guard) = state.try_lock() else {
                continue;
            };
            guard.stopping = true;
            if let Some(child) = guard.child.as_mut() {
                let _ = child.start_kill();
            }
        }
    }
}

fn spawn_process(spec: &UnitSpec) -> Result<Child, AppError> {
    let mut command = tokio::process::Command::new(&spec.program);
    command
        .args(&spec.args)
        .env_clear()
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .kill_on_drop(true);
    if let Some(dir) = spec.current_dir.as_deref() {
        command.current_dir(dir);
    }
    command.spawn().map_err(|err| {
        AppError::Internal(format!(
            "gagal menjalankan {}: {err}",
            spec.program.display()
        ))
    })
}

async fn supervise(state: Arc<AsyncMutex<ProcessState>>, spec: UnitSpec, cfg: Supervision) {
    // shortcut: keluar proses dipantau tiap `poll`, bukan sinyal SIGCHLD;
    // ganti bila jumlah unit besar atau butuh deteksi seketika.
    loop {
        tokio::time::sleep(cfg.poll).await;
        let mut guard = state.lock().await;
        if guard.stopping {
            guard.status = RunnerStatus::Stopped;
            guard.reason = None;
            return;
        }
        let exit = match guard.child.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(Some(exit)) => exit,
                Ok(None) => continue,
                Err(err) => {
                    guard.status = RunnerStatus::Failed;
                    guard.reason = Some(format!("status proses tidak terbaca: {err}"));
                    return;
                }
            },
            None => return,
        };
        guard.child = None;
        guard.attempts += 1;
        if guard.attempts > cfg.max_attempts {
            guard.status = RunnerStatus::Failed;
            guard.reason = Some(format!(
                "{} berhenti ({}); menyerah setelah {} percobaan",
                spec.unit, exit, cfg.max_attempts
            ));
            tracing::error!(unit = %spec.unit, "Modul sidecar FAILED");
            return;
        }
        let delay = cfg.delay(guard.attempts);
        guard.status = RunnerStatus::Starting;
        guard.reason = Some(format!(
            "{} berhenti ({}); restart dalam {} ms (percobaan {}/{})",
            spec.unit,
            exit,
            delay.as_millis(),
            guard.attempts,
            cfg.max_attempts
        ));
        tracing::warn!(unit = %spec.unit, attempts = guard.attempts, "Modul sidecar dihidupkan ulang");
        drop(guard);
        tokio::time::sleep(delay).await;
        let mut guard = state.lock().await;
        if guard.stopping {
            guard.status = RunnerStatus::Stopped;
            guard.reason = None;
            return;
        }
        match spawn_process(&spec) {
            Ok(child) => {
                guard.child = Some(child);
                guard.status = RunnerStatus::Running;
                guard.reason = None;
            }
            Err(err) => {
                guard.status = RunnerStatus::Failed;
                guard.reason = Some(format!("gagal menjalankan ulang: {err}"));
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn spec(unit: &str, program: &str, args: &[&str]) -> UnitSpec {
        UnitSpec {
            unit: unit.to_string(),
            services: vec!["mod-academic".to_string()],
            program: PathBuf::from(program),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            env: Vec::new(),
            current_dir: None,
            socket: None,
            port: 0,
        }
    }

    fn failing() -> UnitSpec {
        if cfg!(windows) {
            spec("uji-gagal", "cmd", &["/c", "exit 3"])
        } else {
            spec("uji-gagal", "sh", &["-c", "exit 3"])
        }
    }

    fn long_running() -> UnitSpec {
        if cfg!(windows) {
            spec(
                "uji-hidup",
                "powershell",
                &["-NoProfile", "-Command", "Start-Sleep -Seconds 30"],
            )
        } else {
            spec("uji-hidup", "sh", &["-c", "sleep 30"])
        }
    }

    fn fast() -> Supervision {
        Supervision {
            max_attempts: 2,
            backoff: Duration::from_millis(10),
            backoff_max: Duration::from_millis(20),
            poll: Duration::from_millis(10),
        }
    }

    async fn wait_status(
        runner: &ProcessRunner,
        spec: &UnitSpec,
        wanted: RunnerStatus,
        timeout: Duration,
    ) -> RunnerStatus {
        let deadline = Instant::now() + timeout;
        loop {
            let status = runner.status(spec).await;
            if status == wanted || Instant::now() >= deadline {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    #[test]
    fn runner_kind_dan_status_bolak_balik() {
        assert_eq!(RunnerKind::parse("process"), Some(RunnerKind::Process));
        assert_eq!(RunnerKind::parse("REMOTE"), Some(RunnerKind::Remote));
        assert_eq!(RunnerKind::parse("lain"), None);
        assert_eq!(RunnerKind::Container.as_str(), "CONTAINER");
        assert_eq!(RunnerStatus::parse("failed"), RunnerStatus::Failed);
        assert_eq!(RunnerStatus::Unknown.as_str(), "UNKNOWN");
    }

    #[tokio::test]
    async fn embedded_selalu_siap_dan_container_belum_didukung() {
        let unit = spec("uji-embedded", "tidak-dipakai", &[]);
        let embedded = EmbeddedRunner;
        assert!(embedded.start(&unit).await.is_ok());
        assert_eq!(embedded.status(&unit).await, RunnerStatus::Running);
        assert!(embedded.stop(&unit).await.is_ok());

        let container = ContainerRunner;
        assert!(container.start(&unit).await.is_err());
        assert_eq!(container.status(&unit).await, RunnerStatus::Unknown);
    }

    #[tokio::test]
    async fn proses_gagal_berulang_ditandai_failed_dengan_alasan() {
        let runner = ProcessRunner::new(fast());
        let unit = failing();
        runner.start(&unit).await.expect("proses dijalankan");
        let status = wait_status(
            &runner,
            &unit,
            RunnerStatus::Failed,
            Duration::from_secs(10),
        )
        .await;
        assert_eq!(status, RunnerStatus::Failed);
        let reason = runner.reason(&unit.unit).expect("alasan kegagalan");
        assert!(
            reason.contains("percobaan"),
            "alasan harus menyebut percobaan: {reason}"
        );
    }

    #[tokio::test]
    async fn proses_hidup_dilaporkan_running_lalu_stopped() {
        let runner = ProcessRunner::new(fast());
        let unit = long_running();
        runner.start(&unit).await.expect("proses dijalankan");
        let status = wait_status(
            &runner,
            &unit,
            RunnerStatus::Running,
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(status, RunnerStatus::Running);
        runner.stop(&unit).await.expect("proses dihentikan");
        assert_eq!(runner.status(&unit).await, RunnerStatus::Stopped);
    }

    #[tokio::test]
    async fn remote_memakai_health_live() {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("port uji");
        let addr = listener.local_addr().expect("alamat uji");
        let app = axum::Router::new().route("/health/live", axum::routing::get(|| async { "ok" }));
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let unit = spec("uji-remote", "tidak-dipakai", &[]);
        let hidup = RemoteRunner::new(format!("http://{addr}"));
        assert_eq!(hidup.kind(), RunnerKind::Remote);
        assert_eq!(hidup.status(&unit).await, RunnerStatus::Running);

        let mati = RemoteRunner::new("http://127.0.0.1:1");
        assert_eq!(mati.status(&unit).await, RunnerStatus::Failed);
    }
}
