use std::time::Duration;

use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

// A running hub server. `stop` ends it and frees its port.
pub struct ServeHandle {
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl ServeHandle {
    // the longest `stop` waits for the server task to end on its own before it aborts the task
    pub const STOP_WAIT: Duration = Duration::from_secs(2);

    // `task` serves until `stop` is cancelled and then returns
    pub fn new(stop: CancellationToken, task: JoinHandle<()>) -> Self {
        Self { stop, task }
    }

    pub async fn stop(mut self) {
        self.stop.cancel();
        if tokio::time::timeout(Self::STOP_WAIT, &mut self.task).await.is_err() {
            self.task.abort();
            let _ = self.task.await;
        }
    }
}
