use amml::{CatalogCalls, ServerListRedirect};
use amml_runtime::CatalogItems;
use serde_json::{Value, json};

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

const ANSWER: &str = r#"{"status":"OK","code":200,"data":{"Count":1,"Items":[{"Id":"ms-a"}]}}"#;
const ITEMS: &str = r#"[{"Id":"slot-0"},{"Id":"slot-1"}]"#;

fn ids(body: &[u8]) -> (u64, Vec<String>) {
    let root: Value = serde_json::from_slice(body).unwrap();
    let ids = root["data"]["Items"].as_array().unwrap().iter().map(|i| i["Id"].as_str().unwrap().to_string()).collect();
    (root["data"]["Count"].as_u64().unwrap(), ids)
}

#[test]
fn catalog_items_reach_the_game_whole_before_its_completion_routine() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    assert!(ServerListRedirect::catalog_ready());
    ServerListRedirect::set_base(Some(BASE.to_string()));
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    probe.set_body(ANSWER.as_bytes());

    let (body, at_completion) = probe.fetch(7, BLOB, true);

    assert_eq!(ids(&body), (3, vec!["ms-a".into(), "slot-0".into(), "slot-1".into()]));
    assert_eq!(at_completion, Some(body.len()));
    // The catalog call went to Microsoft, not to the base, so it keeps its tokens.
    let calls = probe.take();
    assert_eq!(calls[0], format!("url|7|POST|{BLOB}"));
    probe.set_header(7, "authorization", "MCToken ok");
    assert_eq!(probe.take(), ["header|7|authorization|MCToken ok"]);
}

#[test]
fn catalog_items_reach_a_game_that_reads_the_status_without_a_routine() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    probe.set_body(ANSWER.as_bytes());

    let (body, at_completion) = probe.fetch(7, BLOB, false);

    assert_eq!(at_completion, None);
    assert_eq!(ids(&body).1, ["ms-a", "slot-0", "slot-1"]);
}

#[test]
fn other_calls_and_a_catalog_without_items_pass_unchanged() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    probe.set_body(ANSWER.as_bytes());

    assert_eq!(probe.fetch(7, BLOB, true).0, ANSWER.as_bytes());
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    let (body, at_completion) = probe.fetch(8, OTHER, true);
    assert_eq!(body, ANSWER.as_bytes());
    assert_eq!(at_completion, Some(ANSWER.len()));
    let not_catalog = json!({"status": "OK"}).to_string();
    probe.set_body(not_catalog.as_bytes());
    assert_eq!(probe.fetch(9, BLOB, true).0, not_catalog.as_bytes());
}

#[test]
fn without_items_the_catalog_call_goes_to_the_base_as_before() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    CatalogCalls::set_items(None);

    probe.set_url(7, BLOB);

    assert_eq!(probe.take(), ["url|7|GET|http://127.0.0.1:4001/api/v2.0/discovery/blob/client?x=1"]);
}

const TAB: &str = "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/ServerTab";
const LAYOUT: &str = r#"{"result":{"layoutStructure":{"refreshPolicy":{"timeToLiveInSeconds":86400,"minRefreshDelayInSeconds":5},"body":{"fabs":[{"refreshPolicy":{"timeToLiveInSeconds":86400}}]}}}}"#;

fn ttls(body: &[u8]) -> (u64, u64) {
    let root: Value = serde_json::from_slice(body).unwrap();
    let layout = &root["result"]["layoutStructure"];
    (
        layout["refreshPolicy"]["timeToLiveInSeconds"].as_u64().unwrap(),
        layout["body"]["fabs"][0]["refreshPolicy"]["timeToLiveInSeconds"].as_u64().unwrap(),
    )
}

#[test]
fn a_microsoft_layout_answer_is_capped_while_items_are_held() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    probe.set_body(LAYOUT.as_bytes());

    let (body, at_completion) = probe.fetch(7, TAB, true);

    assert_eq!(ttls(&body), (5, 5));
    assert_eq!(at_completion, Some(body.len()));
    assert_eq!(probe.take()[0], format!("url|7|POST|{TAB}"));
}

#[test]
fn a_rewritten_layout_call_is_not_held() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    probe.set_body(LAYOUT.as_bytes());

    let (body, _) = probe.fetch(7, TAB, true);

    assert_eq!(body, LAYOUT.as_bytes());
    assert_eq!(probe.take()[0], "url|7|POST|http://127.0.0.1:4001/api/v1.0/layout/ServerTab");
}

#[test]
fn without_items_a_layout_answer_passes_unchanged() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    CatalogCalls::set_items(None);
    probe.set_body(LAYOUT.as_bytes());

    assert_eq!(probe.fetch(7, TAB, true).0, LAYOUT.as_bytes());
}

#[test]
fn a_layout_answer_that_is_not_json_passes_unchanged() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    probe.set_body(b"<html>");

    let (body, at_completion) = probe.fetch(7, TAB, true);

    assert_eq!(body, b"<html>");
    assert_eq!(at_completion, Some(body.len()));
}

#[test]
fn a_layout_answer_with_a_short_ttl_reaches_the_game_byte_for_byte() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    CatalogCalls::set_items(Some(CatalogItems::parse(ITEMS).unwrap()));
    let short = r#"{"z":1,"refreshPolicy":{"timeToLiveInSeconds":5,"events":[]},"a":2}"#;
    probe.set_body(short.as_bytes());

    assert_eq!(probe.fetch(7, TAB, true).0, short.as_bytes());
}

const MAIN_MENU: &str = "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/MainMenu?x=1";
const SERVER_TAB: &str = "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/ServerTab";

#[test]
fn main_menu_is_not_routed_while_the_wish_is_off() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    ServerListRedirect::set_main_menu(false);

    probe.set_url(7, MAIN_MENU);
    probe.set_header(7, "authorization", "MCToken ok");

    assert_eq!(probe.take(), [format!("url|7|GET|{MAIN_MENU}"), "header|7|authorization|MCToken ok".to_string()]);
}

#[test]
fn main_menu_is_routed_while_the_wish_is_on() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    ServerListRedirect::set_main_menu(true);

    probe.set_url(7, MAIN_MENU);
    probe.set_header(7, "authorization", "MCToken secret");

    assert_eq!(probe.take(), ["url|7|GET|http://127.0.0.1:4001/api/v1.0/layout/MainMenu?x=1"]);
    ServerListRedirect::set_main_menu(false);
}

#[test]
fn other_servers_tab_calls_are_routed_whatever_the_wish() {
    let probe = ServerListProbe::load();
    let _redirect = Redirect::on(&probe);
    ServerListRedirect::set_base(Some(BASE.to_string()));
    for wish in [false, true] {
        ServerListRedirect::set_main_menu(wish);
        probe.set_url(7, SERVER_TAB);
        assert_eq!(probe.take(), ["url|7|GET|http://127.0.0.1:4001/api/v1.0/layout/ServerTab"], "wish {wish}");
    }
    ServerListRedirect::set_main_menu(false);
}
