use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

// A plain HTTP host on the loopback that records the path of each request and has no files.
pub struct RecordingHost {
    port: u16,
    paths: Arc<Mutex<Vec<String>>>,
}

impl RecordingHost {
    pub fn start() -> RecordingHost {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&paths);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = Self::answer(stream, &seen);
            }
        });
        RecordingHost { port, paths }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    // the paths asked for since the last call, oldest first
    pub fn take_paths(&self) -> Vec<String> {
        std::mem::take(&mut *self.paths.lock().unwrap())
    }

    fn answer(mut stream: TcpStream, paths: &Mutex<Vec<String>>) -> std::io::Result<()> {
        let mut raw = Vec::new();
        let mut chunk = [0u8; 1024];
        while !raw.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = stream.read(&mut chunk)?;
            if read == 0 {
                return Ok(());
            }
            raw.extend_from_slice(&chunk[..read]);
        }
        if let Some(path) = String::from_utf8_lossy(&raw).split(' ').nth(1) {
            paths.lock().unwrap().push(path.to_string());
        }
        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    }
}
