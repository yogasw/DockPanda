//! Is an app's server reachable? Any HTTP answer counts, even an error status:
//! the server is there. A refused connection, a timeout or a failed lookup
//! (VPN down, server restarting) does not.

use dockpanda_core::{offline::classify, Connectivity};
use std::time::Duration;

const PROBE_TIMEOUT: Duration = Duration::from_secs(4);

/// True when `url` answered with any HTTP response within the timeout.
pub fn server_answers(url: &str, timeout: Duration) -> bool {
    if dockpanda_core::validate_web_url(url).is_err() {
        return false;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .user_agent("DockPanda/probe")
        .build()
        .into();
    agent.get(url).call().is_ok()
}

/// True when the device seems to have a route to the internet. It opens a UDP
/// socket towards a public address without sending anything.
pub fn device_online() -> bool {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| socket.connect("1.1.1.1:53"))
        .is_ok()
}

/// The state to show for an app's URL.
pub fn probe(url: &str) -> Connectivity {
    let answered = server_answers(url, PROBE_TIMEOUT);
    classify(answered || device_online(), answered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};

    #[test]
    fn any_http_answer_counts_as_reachable() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        assert!(server_answers(
            &format!("http://127.0.0.1:{port}/"),
            Duration::from_secs(3)
        ));
        server.join().unwrap();
    }

    #[test]
    fn a_closed_port_a_bad_url_and_a_timeout_are_not_reachable() {
        let port = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        assert!(!server_answers(
            &format!("http://127.0.0.1:{port}/"),
            Duration::from_secs(1)
        ));
        assert!(!server_answers("not a url", Duration::from_secs(1)));
        assert!(!server_answers(
            "file:///etc/passwd",
            Duration::from_secs(1)
        ));
        // Accepts the connection but never answers.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        assert!(!server_answers(
            &format!("http://127.0.0.1:{port}/"),
            Duration::from_millis(300)
        ));
        drop(silent);
    }
}
