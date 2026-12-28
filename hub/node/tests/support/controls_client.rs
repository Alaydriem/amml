use std::time::Duration;

use amml_hub::ControlsRoute;
use amml_hub_protocol::{ClientMessage, ServerMessage};
use futures::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

// A client of `/controls`.
#[derive(Debug)]
pub struct ControlsClient {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl ControlsClient {
    pub const WAIT: Duration = Duration::from_secs(10);

    // the status of the refusal when the hub does not open the socket
    pub async fn connect(port: u16, secret: &str) -> Result<Self, u16> {
        Self::connect_from(port, secret, None).await
    }

    pub async fn connect_from(port: u16, secret: &str, origin: Option<&str>) -> Result<Self, u16> {
        let url = format!("ws://127.0.0.1:{port}{}", ControlsRoute::PATH);
        let mut request = url.into_client_request().unwrap();
        let headers = request.headers_mut();
        headers.insert("authorization", HeaderValue::from_str(&format!("Bearer {secret}")).unwrap());
        if let Some(origin) = origin {
            headers.insert("origin", HeaderValue::from_str(origin).unwrap());
        }
        match tokio_tungstenite::connect_async(request).await {
            Ok((socket, _)) => Ok(Self { socket }),
            Err(Error::Http(response)) => Err(response.status().as_u16()),
            Err(error) => panic!("the connection failed: {error}"),
        }
    }

    // the next message; None when the hub closed the socket
    pub async fn next(&mut self) -> Option<ServerMessage> {
        loop {
            let frame = tokio::time::timeout(Self::WAIT, self.socket.next()).await.expect("no message and no close");
            match frame {
                Some(Ok(Message::Text(text))) => return Some(serde_json::from_str(&text).unwrap()),
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
                Some(Ok(_)) => {}
            }
        }
    }

    // reads until the answer to a press
    pub async fn answer(&mut self) -> ServerMessage {
        loop {
            match self.next().await.expect("the hub closed the socket") {
                ServerMessage::Catalog { .. } | ServerMessage::State { .. } => {}
                answer => return answer,
            }
        }
    }

    // true when the hub closes the socket within `limit`
    pub async fn closes_within(&mut self, limit: Duration) -> bool {
        let closed = async {
            while let Some(Ok(frame)) = self.socket.next().await {
                if matches!(frame, Message::Close(_)) {
                    break;
                }
            }
        };
        tokio::time::timeout(limit, closed).await.is_ok()
    }

    pub async fn send(&mut self, message: &ClientMessage) {
        self.send_text(&serde_json::to_string(message).unwrap()).await;
    }

    pub async fn send_text(&mut self, text: &str) {
        self.socket.send(Message::text(text)).await.unwrap();
    }

    pub async fn press(&mut self, press: u64, instance: Option<&str>, control: &str, step: i8) {
        self.press_mod(press, instance, "fake", control, step).await;
    }

    pub async fn press_mod(&mut self, press: u64, instance: Option<&str>, mod_id: &str, control: &str, step: i8) {
        let instance = instance.map(str::to_owned);
        let (mod_id, control) = (mod_id.to_owned(), control.to_owned());
        self.send(&ClientMessage::Press { press, instance, mod_id, control, step }).await;
    }
}
