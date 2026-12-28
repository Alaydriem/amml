//! Prints each message of the `/controls` socket of the hub as one line.
//!
//! `controls_probe` prints until the socket closes. `controls_probe press <instance|any> <mod> <control> <step>` sends
//! one press and ends at its answer. The secret is `AMML_CONTROLS_SECRET`, else the controls entry of the keyring; the
//! port is `AMML_HUB_PORT`, else 28250.

use amml_hub::{ControlsRoute, GateEntry};
use amml_hub_protocol::{ClientMessage, ServerMessage};
use anyhow::{Context, bail};
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, header};

struct ControlsProbe;

impl ControlsProbe {
    const PRESS: u64 = 1;

    fn press(arguments: &[String]) -> anyhow::Result<Option<ClientMessage>> {
        match arguments {
            [] => Ok(None),
            [verb, instance, mod_id, control, step] if verb == "press" => Ok(Some(ClientMessage::Press {
                press: Self::PRESS,
                instance: (instance != "any").then(|| instance.clone()),
                mod_id: mod_id.clone(),
                control: control.clone(),
                step: step.parse().context("the step is -1, 0 or 1")?,
            })),
            _ => bail!("usage: controls_probe [press <instance|any> <mod> <control> <step>]"),
        }
    }

    #[cfg(windows)]
    fn keyring_secret() -> Option<String> {
        let store: std::sync::Arc<keyring_core::CredentialStore> = windows_native_keyring_store::Store::new().ok()?;
        Some(GateEntry::read_user(&store, GateEntry::CONTROLS_USER)?.secret)
    }

    #[cfg(not(windows))]
    fn keyring_secret() -> Option<String> {
        None
    }

    async fn run() -> anyhow::Result<()> {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let press = Self::press(&arguments)?;
        let secret =
            std::env::var("AMML_CONTROLS_SECRET").ok().or_else(Self::keyring_secret).context("no controls secret")?;
        let port = std::env::var("AMML_HUB_PORT").unwrap_or_else(|_| "28250".to_owned());
        let url = format!("ws://127.0.0.1:{port}{}", ControlsRoute::PATH);
        let mut request = url.into_client_request()?;
        request.headers_mut().insert(header::AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {secret}"))?);
        let (mut socket, _) = tokio_tungstenite::connect_async(request).await?;
        if let Some(press) = &press {
            socket.send(Message::text(serde_json::to_string(press)?)).await?;
        }
        while let Some(frame) = socket.next().await {
            let Message::Text(text) = frame? else {
                continue;
            };
            println!("{text}");
            let answer = matches!(
                serde_json::from_str::<ServerMessage>(&text),
                Ok(ServerMessage::Accepted { press: Self::PRESS } | ServerMessage::Refused { press: Self::PRESS, .. })
            );
            if press.is_some() && answer {
                break;
            }
        }
        Ok(())
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    ControlsProbe::run().await
}
