//! Single-binary update actions: manual check, verified install, and
//! restart-with-session. Polling is silent when unconfigured.

use rune::Tx;

use super::App;

impl App {
    /// Start one feed check when an origin is configured.
    pub fn check_binary_update(&mut self) {
        if self.binary_update_rx.is_some() || self.update_client.origin.is_empty() {
            return;
        }
        let Some(wake) = self.wake.clone() else {
            return;
        };
        self.binary_update_rx = Some(crate::update_client::spawn_feed_fetch(
            self.update_client.origin.clone(),
            self.update_client.channel.clone(),
            move || wake(),
        ));
    }

    /// Poll hook: fire a due scheduled check.
    pub(super) fn poll_binary_update(&mut self) {
        let seed = (self.now % 1.0).abs();
        if self.update_client.due(std::time::Instant::now(), seed) {
            self.check_binary_update();
        }
    }

    /// Land one finished update job.
    pub(super) fn land_binary_update(&mut self, tx: &mut Tx) {
        let Some(rx) = &self.binary_update_rx else {
            return;
        };
        let Ok(outcome) = rx.try_recv() else { return };
        self.binary_update_rx = None;
        match outcome {
            crate::update_client::UpdateOutcome::Feed(feed) => {
                self.update_client
                    .fold_feed(feed, env!("CARGO_PKG_VERSION"));
            }
            crate::update_client::UpdateOutcome::Downloaded { bytes } => {
                self.install_downloaded(bytes, tx);
                return;
            }
            crate::update_client::UpdateOutcome::Failed(message) => {
                self.update_client.fold_failure(message);
            }
        }
        tx.instant();
    }

    /// Verify staged bytes, replace the executable, and restart.
    ///
    /// Quitting the current process happens only after a verified
    /// replace; the child runtime is shut down first so its threads
    /// reap before exit. A mismatch refuses and the partial staged
    /// file is removed.
    fn install_downloaded(&mut self, bytes: Vec<u8>, tx: &mut Tx) {
        let Some(feed) = self.update_client.feed.clone() else {
            self.update_client.fold_failure("no feed loaded".into());
            tx.instant();
            return;
        };
        if let Err(error) = crate::update_client::verify_bytes(&bytes, &feed) {
            self.update_client.fold_failure(error);
            tx.instant();
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            self.update_client
                .fold_failure("cannot locate the Rune binary".into());
            tx.instant();
            return;
        };
        let staged = crate::update_client::staging_path(&exe);
        if let Err(error) = std::fs::write(&staged, &bytes) {
            self.update_client.fold_failure(format!("stage: {error}"));
            tx.instant();
            return;
        }
        if let Err(error) = crate::update_client::replace_executable(&staged, &exe) {
            let _ = std::fs::remove_file(&staged);
            self.update_client.fold_failure(error);
            tx.instant();
            return;
        }
        self.update_client.state = crate::update_client::UpdateState::Ready {
            version: feed.version.clone(),
        };
        self.restart_with_update(tx, &exe);
    }

    /// Spawn the replacement with original argv plus the session id,
    /// reap the child runtime, then exit this process.
    fn restart_with_update(&mut self, _tx: &mut Tx, exe: &std::path::Path) {
        let original: Vec<String> = std::env::args().collect();
        let session = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        let argv = crate::update_client::replacement_argv(&original, session.as_deref());
        if let Some(bridge) = self.bridge.take() {
            bridge.shutdown();
        }
        let _ = std::process::Command::new(exe)
            .args(&argv[1.min(argv.len())..])
            .spawn();
        std::process::exit(0);
    }

    /// Start the verified download for the available feed.
    pub fn install_available_update(&mut self, tx: &mut Tx) {
        let Some(feed) = self.update_client.feed.clone() else {
            self.update_client.fold_failure("no feed loaded".into());
            tx.instant();
            return;
        };
        let Some(wake) = self.wake.clone() else {
            return;
        };
        self.update_client.state = crate::update_client::UpdateState::Downloading {
            fetched: 0,
            total: feed.size,
        };
        self.binary_update_rx = Some(crate::update_client::spawn_download(
            feed.url.clone(),
            move || wake(),
        ));
        tx.instant();
    }
}
