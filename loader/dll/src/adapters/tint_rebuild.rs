use amml_runtime::RebuildQueue;

// The block boxes (lowest and highest block) of one batch of chunk columns.
type Boxes = Vec<([i32; 3], [i32; 3])>;

/// The rebuild of the world after a change of the biome tint: asked for by the change, started at the next frame at
/// the camera and the player, then one batch of chunk columns for each frame. A new request while one runs starts it
/// again. A frame with no camera position is waited out; after `CAMERA_WAIT` of them the player alone is the centre.
/// A rebuild the game refuses is started again, `RETRIES` times at most for one request.
#[derive(Default)]
pub(crate) struct TintRebuild {
    queue: RebuildQueue,
    // The columns that came into the range of the lines, taken when `queue` is empty.
    near: RebuildQueue,
    requested: bool,
    // The frames that took a batch since the start.
    frames: u32,
    // The frames the request has had no camera position.
    waited: u32,
    // The times this request was asked for again after a refusal.
    refused: u32,
}

impl TintRebuild {
    // About a second.
    const CAMERA_WAIT: u32 = 60;
    const RETRIES: u32 = 5;

    pub(crate) fn request(&mut self) {
        self.requested = true;
        self.waited = 0;
        self.refused = 0;
    }

    /// A batch was refused: the queued columns go, and the request stands again for a later frame. `false` when its
    /// tries are used up, and nothing stays.
    pub(crate) fn ask_again(&mut self) -> bool {
        self.queue.clear();
        self.near.clear();
        self.requested = self.refused < Self::RETRIES;
        if self.requested {
            self.refused += 1;
        }
        self.requested
    }

    pub(crate) fn is_requested(&self) -> bool {
        self.requested
    }

    /// Whether there is work for a later frame.
    pub(crate) fn is_busy(&self) -> bool {
        self.requested || !self.queue.is_empty() || !self.near.is_empty()
    }

    /// The centres to start at this frame, from the chunks of the camera and of the player: the camera first, else,
    /// after the wait, the player alone. `None` while the request waits.
    pub(crate) fn centers(
        &mut self,
        camera: Option<[i32; 2]>,
        player: Option<[i32; 2]>,
    ) -> Option<([i32; 2], Option<[i32; 2]>)> {
        if let Some(camera) = camera {
            return Some((camera, player));
        }
        let waited = self.waited;
        self.waited = waited.saturating_add(1);
        player.filter(|_| waited >= Self::CAMERA_WAIT).map(|player| (player, None))
    }

    /// Queues the columns within `radius` chunks of the chunks `center` and `second`, in place of what was queued.
    pub(crate) fn start(&mut self, center: [i32; 2], second: Option<[i32; 2]>, radius: u32) {
        self.requested = false;
        self.frames = 0;
        self.near.clear();
        self.queue.start(center, second, radius);
    }

    /// The range of the lines, `radius` chunks around its centre, went from the chunk `from` to `to`: queues the columns
    /// that came into it.
    pub(crate) fn follow(&mut self, from: [i32; 2], to: [i32; 2], radius: u32) {
        self.near.follow(from, to, radius);
    }

    /// The block boxes of this frame's batch, and with the last batch of a rebuild the number of frames it took.
    pub(crate) fn take(&mut self) -> (Boxes, Option<u32>) {
        let boxes = self.queue.take();
        if boxes.is_empty() {
            return (self.near.take(), None);
        }
        self.frames += 1;
        (boxes, self.queue.is_empty().then_some(self.frames))
    }

    pub(crate) fn clear(&mut self) {
        self.requested = false;
        self.queue.clear();
        self.near.clear();
    }
}
