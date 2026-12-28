use std::sync::Arc;
use std::time::Duration;

use amml_hub_protocol::{CallBody, CallReply, CallRequest, ControlKind, ControlPress, RefuseReason, ServerMessage};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::PressJob;
use crate::members::{Forwarder, MemberControls};
use crate::node::InstanceId;
use crate::server::InstancePick;

// Sends the presses of one client to their instances, one after the other in the order they came.
pub(crate) struct PressRouter {
    forwarder: Arc<Forwarder>,
}

impl PressRouter {
    // from when the press came; a client waits 5 s for the answer
    pub const ANSWER_WITHIN: Duration = Duration::from_secs(4);

    pub fn new(forwarder: Arc<Forwarder>) -> Self {
        Self { forwarder }
    }

    // ends when no more presses can come
    pub async fn run(&self, mut jobs: mpsc::Receiver<PressJob>, answers: mpsc::Sender<ServerMessage>) {
        while let Some(job) = jobs.recv().await {
            let press = job.press;
            let answer = match self.press(job).await {
                Ok(()) => ServerMessage::Accepted { press },
                Err(reason) => ServerMessage::Refused { press, reason },
            };
            if answers.send(answer).await.is_err() {
                return;
            }
        }
    }

    async fn press(&self, job: PressJob) -> Result<(), RefuseReason> {
        // a press that waited past its time is not sent: the client gave up on it
        let left = job.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(RefuseReason::Failed);
        }
        let target = self.target(&job)?;
        let body = CallBody::Control(ControlPress {
            mod_id: job.mod_id.clone(),
            control: job.control.clone(),
            step: job.step,
        });
        let deadline_ms = Forwarder::now_ms().saturating_add(left.as_millis() as u64);
        let request = CallRequest { module: job.mod_id, name: job.control, body, deadline_ms };
        match self.forwarder.send(&target, request).await {
            CallReply::Done => Ok(()),
            _ => Err(RefuseReason::Failed),
        }
    }

    // the one instance that the press is for, or why there is none
    fn target(&self, job: &PressJob) -> Result<InstanceId, RefuseReason> {
        let having: Vec<(MemberControls, ControlKind)> = self
            .forwarder
            .registry()
            .controls()
            .into_iter()
            .filter_map(|member| {
                let group = member.groups.iter().filter(|group| group.mod_id == job.mod_id);
                let kind = group.flat_map(|group| &group.controls).find(|control| control.id == job.control)?.kind;
                Some((member, kind))
            })
            .collect();
        let ids: Vec<InstanceId> = having.iter().map(|(member, _)| member.id.clone()).collect();
        let picked = InstancePick::resolve(job.instance.as_deref(), &ids, false).map_err(|_| {
            if job.instance.is_none() && ids.len() > 1 { RefuseReason::Ambiguous } else { RefuseReason::NotFound }
        })?;
        let (member, kind) =
            having.into_iter().find(|(member, _)| picked.first() == Some(&member.id)).ok_or(RefuseReason::NotFound)?;
        let fits = match kind {
            ControlKind::Stepper => job.step == -1 || job.step == 1,
            ControlKind::Button | ControlKind::Toggle | ControlKind::Choice => job.step == 0,
        };
        if !fits {
            return Err(RefuseReason::Failed);
        }
        let state = member.states.iter().find(|state| state.mod_id == job.mod_id && state.control == job.control);
        if state.is_some_and(|state| !state.available) {
            return Err(RefuseReason::Unavailable);
        }
        Ok(member.id)
    }
}
