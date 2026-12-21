//! The module runtime driver is chosen from the placement, not from the module
//! code. `Embedded` runs inside the core process, `Process` is a child process
//! supervised by the gateway (restart + backoff + `FAILED` status), `Container`
//! is run by `edutren-agent`, `Remote` is another node through
//! `base_url`.

use std::{
    collections::HashMap,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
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

/// One runtime unit: one process serving one or several services.
#[derive(Debug, Clone)]
pub struct UnitSpec {
    /// Nama unit systemd, mis. `edutren-module@mod-academic`.
    pub unit: String,
    pub services: Vec<String>,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub current_dir: Option<PathBuf>,
    /// Module Unix socket when production mode uses it (readiness path).
    pub socket: Option<PathBuf>,
    pub port: u16,
}

/// Kebijakan pengawasan anak proses.
#[derive(Debug, Clone, Copy)]
pub struct Supervision {
    /// Jumlah restart berturut-turut sebelum unit ditandai `FAILED`.
    pub max_attempts: u32,
    pub backoff: Duration,
    pub backoff_max: Duration,
    /// Interval pengecekan keluar proses.
    pub poll: Duration,
    /// A process alive for this long is considered stable: the restart count is reset.
    pub stable_after: Duration,
    /// `/health/live` check interval (only when `UnitSpec.port` > 0).
    pub health_interval: Duration,
    /// Pemeriksaan berturut-turut yang gagal sebelum proses dimatikan lalu dihidupkan ulang.
    pub health_failures: u32,
}

impl Default for Supervision {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            backoff: Duration::from_secs(1),
            backoff_max: Duration::from_secs(60),
            poll: Duration::from_millis(250),
            stable_after: Duration::from_secs(30),
            health_interval: Duration::from_secs(10),
            health_failures: 3,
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

/// Built-in: the module runs in the core process, there is no process to run.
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

/// Another node: the process belongs to that node, the gateway only proxies `base_url`.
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

/// Container Podman rootless: dijalankan `edutren-agent`.
pub struct ContainerRunner;

impl Runner for ContainerRunner {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Container
    }

    fn start<'a>(&'a self, _spec: &'a UnitSpec) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async {
            Err(AppError::bad_request(
                "MODULE_RUNNER_UNSUPPORTED",
                "Driver container baru tersedia setelah edutren-agent dipasang.",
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

/// Supervised child process: restart it when it exits, exponential
/// backoff, and mark it `FAILED` after the attempts run out.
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

    /// Last known status without waiting for the supervisor.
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

/// `GET /health/live` check on the unit's local port. `false` when not connected,
/// not 2xx, or past the timeout.
async fn probe_health(port: u16) -> bool {
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
    else {
        return false;
    };
    match client
        .get(format!("http://127.0.0.1:{port}/health/live"))
        .send()
        .await
    {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}

async fn supervise(state: Arc<AsyncMutex<ProcessState>>, spec: UnitSpec, cfg: Supervision) {
    // shortcut: process exit is watched every `poll`, not through a SIGCHLD signal;
    // replace it when the number of units is large or instant detection is needed.
    let mut started = Instant::now();
    let mut last_probe = Instant::now();
    let mut health_fails: u32 = 0;
    loop {
        tokio::time::sleep(cfg.poll).await;
        // The probe runs before locking the status so `status` does not wait on the network.
        let probe = if spec.port != 0 && last_probe.elapsed() >= cfg.health_interval {
            last_probe = Instant::now();
            Some(probe_health(spec.port).await)
        } else {
            None
        };
        let mut guard = state.lock().await;
        if guard.stopping {
            guard.status = RunnerStatus::Stopped;
            guard.reason = None;
            return;
        }
        let polled = match guard.child.as_mut() {
            Some(child) => child.try_wait(),
            None => return,
        };
        let exit = match polled {
            Ok(Some(exit)) => exit,
            Ok(None) => {
                if guard.attempts > 0 && started.elapsed() >= cfg.stable_after {
                    guard.attempts = 0;
                }
                match probe {
                    Some(true) => {
                        if health_fails > 0 {
                            health_fails = 0;
                            guard.reason = None;
                        }
                        continue;
                    }
                    Some(false) => {
                        health_fails += 1;
                        if health_fails < cfg.health_failures {
                            guard.reason = Some(format!(
                                "pemeriksaan kesehatan gagal ({health_fails}/{})",
                                cfg.health_failures
                            ));
                            continue;
                        }
                        tracing::warn!(unit = %spec.unit, "Modul sidecar tidak sehat; dimatikan untuk dihidupkan ulang");
                        health_fails = 0;
                        let Some(child) = guard.child.as_mut() else {
                            return;
                        };
                        let _ = child.start_kill();
                        match child.wait().await {
                            Ok(exit) => exit,
                            Err(err) => {
                                guard.status = RunnerStatus::Failed;
                                guard.reason = Some(format!("status proses tidak terbaca: {err}"));
                                return;
                            }
                        }
                    }
                    None => continue,
                }
            }
            Err(err) => {
                guard.status = RunnerStatus::Failed;
                guard.reason = Some(format!("status proses tidak terbaca: {err}"));
                return;
            }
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
                started = Instant::now();
                last_probe = Instant::now();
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
            stable_after: Duration::from_secs(60),
            health_interval: Duration::from_secs(3600),
            health_failures: 3,
        }
    }

    async fn pid_of(state: &Arc<AsyncMutex<ProcessState>>) -> Option<u32> {
        state
            .lock()
            .await
            .child
            .as_ref()
            .and_then(|child| child.id())
    }

    async fn tunggu_pid_berubah(state: &Arc<AsyncMutex<ProcessState>>, dari: u32) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if pid_of(state).await.is_some_and(|pid| pid != dari) {
                return;
            }
            assert!(Instant::now() < deadline, "proses tidak dihidupkan ulang");
            tokio::time::sleep(Duration::from_millis(10)).await;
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
    async fn proses_dibunuh_hidup_kembali_dan_hitungan_direset() {
        let runner = ProcessRunner::new(Supervision {
            stable_after: Duration::from_millis(50),
            ..fast()
        });
        let unit = long_running();
        runner.start(&unit).await.expect("proses dijalankan");
        let state = runner.state_for(&unit.unit);
        let first = pid_of(&state).await.expect("pid awal");

        // Killed from outside (SIGKILL): the supervisor must start it again.
        let status = std::process::Command::new("sh")
            .args(["-c", &format!("kill -9 {first}")])
            .status()
            .expect("kirim sinyal");
        assert!(status.success());
        tunggu_pid_berubah(&state, first).await;
        assert_eq!(
            wait_status(
                &runner,
                &unit,
                RunnerStatus::Running,
                Duration::from_secs(5)
            )
            .await,
            RunnerStatus::Running
        );

        // Setelah berjalan stabil, hitungan restart kembali nol.
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.lock().await.attempts != 0 {
            assert!(Instant::now() < deadline, "hitungan restart tidak direset");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        runner.stop(&unit).await.expect("proses dihentikan");
    }

    #[tokio::test]
    async fn health_gagal_memicu_restart() {
        // Port tanpa pendengar: pemeriksaan `/health/live` selalu gagal.
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .expect("port uji")
            .local_addr()
            .expect("alamat uji")
            .port();
        let runner = ProcessRunner::new(Supervision {
            health_interval: Duration::from_millis(20),
            health_failures: 2,
            max_attempts: 50,
            ..fast()
        });
        let mut unit = long_running();
        unit.port = port;
        runner.start(&unit).await.expect("proses dijalankan");
        let state = runner.state_for(&unit.unit);
        let first = pid_of(&state).await.expect("pid awal");

        tunggu_pid_berubah(&state, first).await;
        runner.stop(&unit).await.expect("proses dihentikan");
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
