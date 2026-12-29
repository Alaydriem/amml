use std::sync::Arc;
use std::time::Duration;

use amml_hub_protocol::{ClientMessage, RefuseReason, ServerMessage};
use axum::extract::ws::{Message, WebSocket};
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use super::{ControlsTiming, ControlsView, PressJob, PressRouter};
use crate::gate::{GateVerdict, HubGate};
use crate::members::Forwarder;

// One open `/controls` socket. It sends the catalog and the states, newest data only, so a slow client has no queue,
// and takes the presses. The presses run one after the other beside the messages; at most `MAX_WAITING` wait, and one
// past that fails. The socket closes when the server stops, when the gate no longer lets its bearer in, when the
// client is silent for the silence limit of its `ControlsTiming` although it is pinged, and when a send does not finish
// in its send wait.
pub(crate) struct ControlsSession {
    forwarder: Arc<Forwarder>,
    gate: Arc<HubGate>,
    authorization: Option<String>,
    timing: ControlsTiming,
    stop: CancellationToken,
}

impl ControlsSession {
    pub const MAX_WAITING: usize = 8;
    pub const GATE_CHECK_EVERY: Duration = Duration::from_millis(500);
    pub const CLOSE_WAIT: Duration = Duration::from_millis(500);

    pub fn new(
        forwarder: Arc<Forwarder>,
        gate: Arc<HubGate>,
        authorization: Option<String>,
        timing: ControlsTiming,
        stop: CancellationToken,
    ) -> Self {
        Self { forwarder, gate, authorization, timing, stop }
    }

    // the keyring read is blocking, so it runs off the async workers
    pub async fn verdict(gate: &Arc<HubGate>, authorization: Option<String>) -> GateVerdict {
        let gate = Arc::clone(gate);
        tokio::task::spawn_blocking(move || gate.verdict(authorization.as_deref())).await.unwrap_or(GateVerdict::Off)
    }

    // until the socket ends; the presses that wait are dropped with it
    pub async fn run(self, mut socket: WebSocket) {
        let (jobs, waiting) = mpsc::channel(Self::MAX_WAITING);
        let (answered, answers) = mpsc::channel(1);
        let router = PressRouter::new(Arc::clone(&self.forwarder));
        tokio::select! {
            _ = self.stop.cancelled() => {}
            _ = self.shut_out() => {}
            _ = router.run(waiting, answered) => {}
            _ = self.serve(&mut socket, jobs, answers) => {}
        }
        let _ = tokio::time::timeout(Self::CLOSE_WAIT, socket.send(Message::Close(None))).await;
    }

    // returns when the gate no longer lets the bearer of this socket in
    async fn shut_out(&self) {
        loop {
            tokio::time::sleep(Self::GATE_CHECK_EVERY).await;
            if Self::verdict(&self.gate, self.authorization.clone()).await != GateVerdict::Pass {
                return;
            }
        }
    }

    async fn serve(
        &self,
        socket: &mut WebSocket,
        jobs: mpsc::Sender<PressJob>,
        mut answers: mpsc::Receiver<ServerMessage>,
    ) {
        let registry = Arc::clone(self.forwarder.registry());
        let mut changes = registry.changes();
        // the first catalog comes at once
        changes.mark_changed();
        let mut view = ControlsView::new();
        let every = self.timing.ping_every();
        let mut ping = tokio::time::interval_at(Instant::now() + every, every);
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut heard = Instant::now();
        let mut bad_frame_logged = false;
        loop {
            tokio::select! {
                changed = changes.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    for message in view.update(registry.controls()) {
                        if !self.send(socket, &message).await {
                            return;
                        }
                    }
                }
                Some(answer) = answers.recv() => {
                    if !self.send(socket, &answer).await {
                        return;
                    }
                }
                frame = socket.recv() => {
                    let Some(Ok(frame)) = frame else {
                        return;
                    };
                    heard = Instant::now();
                    let message = match &frame {
                        Message::Text(text) => serde_json::from_str::<ClientMessage>(text).ok(),
                        Message::Binary(_) => None,
                        Message::Close(_) => return,
                        Message::Ping(_) | Message::Pong(_) => continue,
                    };
                    match message {
                        Some(message) => {
                            if let Some(refused) = Self::queue(&jobs, message)
                                && !self.send(socket, &refused).await
                            {
                                return;
                            }
                        }
                        None if !bad_frame_logged => {
                            bad_frame_logged = true;
                            curia::warn!("a controls client sent a frame that is not a message", {});
                        }
                        None => {}
                    }
                }
                _ = ping.tick() => {
                    if heard.elapsed() >= self.timing.silence_limit() {
                        return;
                    }
                    if !self.send_frame(socket, Message::Ping(Default::default())).await {
                        return;
                    }
                }
            }
        }
    }

    // puts a press in the queue; the refusal to send when the queue has no place
    fn queue(jobs: &mpsc::Sender<PressJob>, message: ClientMessage) -> Option<ServerMessage> {
        let ClientMessage::Press { press, instance, mod_id, control, step } = message;
        let deadline = Instant::now() + PressRouter::ANSWER_WITHIN;
        let job = PressJob { press, instance, mod_id, control, step, deadline };
        jobs.try_send(job).err().map(|_| ServerMessage::Refused { press, reason: RefuseReason::Failed })
    }

    // false when the socket is of no more use
    async fn send(&self, socket: &mut WebSocket, message: &ServerMessage) -> bool {
        let Ok(text) = serde_json::to_string(message) else {
            return false;
        };
        self.send_frame(socket, Message::text(text)).await
    }

    async fn send_frame(&self, socket: &mut WebSocket, frame: Message) -> bool {
        matches!(tokio::time::timeout(self.timing.send_wait(), socket.send(frame)).await, Ok(Ok(())))
    }
}
