use crate::hub::FakeLauncherPort;
use crate::support::CryptoProvider;
use amml_hub::{EmptyNode, GateEntry, HubConfig, HubGate, HubNode, HubRole, HubServer, InstanceId};
use amml_launcher_app_lib::app::HubHost;
use amml_launcher_app_lib::hub::LauncherNode;
use amml_launcher_core::LaunchState;
use keyring_core::CredentialStore;
use keyring_core::mock::Store;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn node() -> Arc<LauncherNode<FakeLauncherPort>> {
    LauncherNode::new_shared(Arc::new(FakeLauncherPort::new(Vec::new(), Ok(LaunchState::NoWindow { pid: 1 }))))
}

fn gate() -> Arc<HubGate> {
    let store: Arc<CredentialStore> = Store::new().unwrap();
    HubGate::new_shared(store, Duration::ZERO)
}

fn controls_gate() -> Arc<HubGate> {
    let store: Arc<CredentialStore> = Store::new().unwrap();
    Arc::new(HubGate::controls(store, Duration::ZERO))
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn is_open(port: u16) -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn launcher_host_takes_free_port_as_hub() {
    CryptoProvider::install();
    let port = free_port();
    let host = HubHost::start(port, node(), gate(), controls_gate()).unwrap();

    assert_eq!(host.role(), HubRole::Hub);
    assert_eq!(host.url(), format!("http://127.0.0.1:{port}/mcp"));
    wait_for("the hub to listen", || is_open(port));

    host.stop();
}

#[test]
fn launcher_host_stop_frees_port() {
    CryptoProvider::install();
    let port = free_port();
    let host = HubHost::start(port, node(), gate(), controls_gate()).unwrap();
    wait_for("the hub to listen", || is_open(port));

    host.stop();

    assert!(!is_open(port));
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn launcher_host_becomes_member_when_port_is_held() {
    let port = free_port();
    CryptoProvider::install();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let config = HubConfig::new(port);
    let hub_gate = gate();
    let hub = HubNode::start_with(
        runtime.handle(),
        config,
        Arc::new(EmptyNode::new()),
        InstanceId::new("other"),
        HubServer::serve_fn(config, hub_gate),
    );
    wait_for("the first node to serve", || hub.forwarder().is_some() && is_open(port));

    let host = HubHost::start(port, node(), gate(), controls_gate()).unwrap();

    wait_for("the launcher to join", || host.role() == HubRole::Member);
    wait_for("the hub to list the launcher", || hub.members().contains(&"launcher".to_string()));
    host.stop();
    assert!(is_open(port));
    hub.stop();
}

#[test]
fn the_controls_socket_is_guarded_by_the_gate_the_host_is_given() {
    CryptoProvider::install();
    let port = free_port();
    let store: Arc<CredentialStore> = Store::new().unwrap();
    store
        .build(GateEntry::SERVICE, GateEntry::CONTROLS_USER, None)
        .unwrap()
        .set_password(r#"{"enabled":true,"secret":"the secret"}"#)
        .unwrap();
    let controls = Arc::new(HubGate::controls(store, Duration::ZERO));
    let host = HubHost::start(port, node(), gate(), controls).unwrap();
    wait_for("the hub to listen", || is_open(port));

    let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let request = format!(
        "GET /controls HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer wrong\r\nConnection: close\r\n\r\n"
    );
    socket.write_all(request.as_bytes()).unwrap();
    let mut reply = String::new();
    socket.read_to_string(&mut reply).unwrap();

    // access is on in the given store: a wrong bearer is refused as not paired, not as switched off
    assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
    host.stop();
}
