use std::sync::Arc;
use std::time::Instant;

use amml_hub_protocol::{ControlGroup, ControlState, Forwarded};
use tokio::sync::{Mutex, mpsc};

use super::MemberInfo;

// A registered member inside the registry: its info, its control states, its bounded command queue and when it was
// last heard from.
#[derive(Debug)]
pub(crate) struct MemberEntry {
    // its catalog holds no control groups: they are in `groups`
    pub info: MemberInfo,
    // shared, so that a reader copies no icon
    pub groups: Arc<Vec<ControlGroup>>,
    pub states: Vec<ControlState>,
    pub sender: mpsc::Sender<Forwarded>,
    // one poll at a time takes from the queue
    pub receiver: Arc<Mutex<mpsc::Receiver<Forwarded>>>,
    pub seen: Instant,
    // counts up on every registration, so a closed connection of an earlier registration drops nothing
    pub generation: u64,
    // the polls that wait on the queue now
    pub polls: usize,
    // a drop past the bounds of the controls is logged once for a member
    pub cut_logged: bool,
}

impl MemberEntry {
    pub fn new(info: MemberInfo, queue: usize, generation: u64) -> Self {
        let (sender, receiver) = mpsc::channel(queue);
        let receiver = Arc::new(Mutex::new(receiver));
        Self {
            info,
            groups: Arc::default(),
            states: Vec::new(),
            sender,
            receiver,
            seen: Instant::now(),
            generation,
            polls: 0,
            cut_logged: false,
        }
    }
}
