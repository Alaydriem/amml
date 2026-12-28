use crate::hub::{LauncherNode, LauncherPort};
use amml_hub::{ControlsRoute, HubConfig, HubGate, HubNode, HubRole, HubServer, InstanceId};
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};

// The launcher's place in the amml hub: a node with the launcher module that serves the hub while the launcher holds the port,
// and links to the hub that holds it otherwise. It runs on its own one-worker runtime.
pub struct HubHost {
    node: HubNode,
    runtime: Runtime,
}

impl HubHost {
    // the loopback port every hub node tries to hold
    pub const PORT: u16 = 28250;
    // the id of the launcher among the hub's instances
    pub const ID: &'static str = "launcher";
    const RUNTIME_STOP_WAIT: Duration = Duration::from_secs(2);

    pub fn start<P: LauncherPort>(
        port: u16,
        node: Arc<LauncherNode<P>>,
        gate: Arc<HubGate>,
        controls_gate: Arc<HubGate>,
    ) -> std::io::Result<HubHost> {
        let runtime = Builder::new_multi_thread().worker_threads(1).thread_name("launcher-hub").enable_all().build()?;
        let config = HubConfig::new(port);
        let node = HubNode::start_with(
            runtime.handle(),
            config,
            node,
            InstanceId::new(Self::ID),
            HubServer::serve_fn_with_controls(config, gate, controls_gate),
        );
        Ok(HubHost { node, runtime })
    }

    pub fn role(&self) -> HubRole {
        self.node.role()
    }

    pub fn port(&self) -> u16 {
        self.node.port()
    }

    // the address of the hub's MCP endpoint
    pub fn url(&self) -> String {
        Self::url_for(self.node.port())
    }

    // the address of the MCP endpoint of a hub on the given port
    pub fn url_for(port: u16) -> String {
        format!("http://127.0.0.1:{port}/mcp")
    }

    // the address of the controls socket of a hub on the given port
    pub fn controls_url_for(port: u16) -> String {
        format!("ws://127.0.0.1:{port}{}", ControlsRoute::PATH)
    }

    // frees the port when this node was the hub
    pub fn stop(self) {
        self.node.stop();
        self.runtime.shutdown_timeout(Self::RUNTIME_STOP_WAIT);
    }
}
