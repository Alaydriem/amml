use amml::ServerListRedirect;

use crate::support::{FolderProbe, ServerListProbe};

const BASE: &str = "http://127.0.0.1:4001";
const BLOB: &str = "https://gatherings.franchise.minecraft-services.net/api/v2.0/discovery/blob/client?x=1";
const OTHER: &str = "https://authentication.minecraft-services.net/api/v1.0/session/start";

struct Redirect;

impl Redirect {
    fn on(probe: &ServerListProbe) -> ServerListRedirect {
        // SAFETY: the probe module stays mapped for the life of the test process.
        unsafe { ServerListRedirect::install(probe.base()) }.unwrap()
    }
}

#[test]
fn server_list_a_servers_tab_url_goes_to_the_base() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));

    assert_eq!(probe.set_url(7, BLOB), 0);

    assert_eq!(probe.take(), ["url|7|GET|http://127.0.0.1:4001/api/v2.0/discovery/blob/client?x=1"]);
}

#[test]
fn server_list_other_urls_pass_unchanged() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));

    probe.set_url(7, OTHER);

    assert_eq!(probe.take(), [format!("url|7|GET|{OTHER}")]);
}

#[test]
fn server_list_token_headers_of_a_redirected_call_are_dropped() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    probe.set_url(7, BLOB);
    probe.take();

    assert_eq!(probe.set_header(7, "Authorization", "MCToken secret"), 0);
    assert_eq!(probe.set_header(7, "session-id", "abc"), 0);
    assert_eq!(probe.set_header(7, "authorization", "again"), 0);
    assert_eq!(probe.set_header(7, "Session-Id", "abc"), 0);
    assert_eq!(probe.set_header(7, "client-version", "1.26"), 0);

    assert_eq!(probe.take(), ["header|7|client-version|1.26"]);
}

#[test]
fn server_list_a_reused_handle_passes_headers_again() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    probe.set_url(7, BLOB);
    probe.set_url(7, OTHER);
    probe.take();

    probe.set_header(7, "authorization", "MCToken ok");

    assert_eq!(probe.take(), ["header|7|authorization|MCToken ok"]);
}

#[test]
fn server_list_close_handle_clears_the_mark() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    probe.set_url(7, BLOB);
    probe.take();

    probe.close(7);
    probe.set_header(7, "authorization", "MCToken ok");

    assert_eq!(probe.take(), ["close|7", "header|7|authorization|MCToken ok"]);
}

#[test]
fn server_list_a_mark_is_per_handle() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    probe.set_url(7, BLOB);
    probe.take();

    probe.set_header(8, "authorization", "MCToken ok");

    assert_eq!(probe.take(), ["header|8|authorization|MCToken ok"]);
}

#[test]
fn server_list_no_base_passes_everything() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);

    probe.set_url(7, BLOB);
    probe.set_header(7, "authorization", "MCToken ok");
    ServerListRedirect::set_base(Some(BASE.to_string()));
    ServerListRedirect::set_base(None);
    probe.set_url(8, BLOB);
    probe.set_header(8, "Authorization", "MCToken ok");

    assert_eq!(
        probe.take(),
        [
            format!("url|7|GET|{BLOB}"),
            "header|7|authorization|MCToken ok".to_string(),
            format!("url|8|GET|{BLOB}"),
            "header|8|Authorization|MCToken ok".to_string(),
        ]
    );
}

#[test]
fn server_list_a_call_sent_to_the_base_keeps_its_tokens_out_after_the_base_is_withdrawn() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    probe.set_url(7, BLOB);
    ServerListRedirect::set_base(None);
    probe.take();

    probe.set_header(7, "authorization", "MCToken ok");

    assert_eq!(probe.take(), Vec::<String>::new());
}

#[test]
fn server_list_a_module_without_the_imports_is_refused() {
    let other = FolderProbe::load();

    // SAFETY: the probe module stays mapped for the life of the test process.
    let result = unsafe { ServerListRedirect::install(other.base()) };

    assert!(result.is_err());
}

#[test]
fn server_list_restore_puts_the_imports_back() {
    let probe = ServerListProbe::load();
    let redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));

    redirect.restore();
    probe.set_url(7, BLOB);

    assert_eq!(probe.take(), [format!("url|7|GET|{BLOB}")]);
}
