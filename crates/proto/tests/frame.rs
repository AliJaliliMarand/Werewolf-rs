use proto::frame::{SimpleTcpClient, SimpleTcpServer};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(2);

fn recv<T>(receiver: &mpsc::Receiver<T>) -> T {
    receiver
        .recv_timeout(TIMEOUT)
        .expect("timed out waiting for event")
}

fn loopback() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 0))
}

#[test]
fn server_buffers_partial_messages_and_splits_multiple_messages() {
    let mut server = SimpleTcpServer::new();
    let (delimiter_tx, delimiter_rx) = mpsc::channel();
    let (connected_tx, connected_rx) = mpsc::channel();

    server.on_delimiter_data_received(move |message| {
        delimiter_tx
            .send(message.message_string().into_owned())
            .unwrap();
    });
    server.on_client_connected(move |client| {
        connected_tx.send(client.peer).unwrap();
    });

    server.start_on(loopback()).unwrap();
    let address = server.listening_addresses()[0];
    assert!(server.is_started());

    let mut raw = TcpStream::connect(address).unwrap();
    raw.set_read_timeout(Some(TIMEOUT)).unwrap();
    assert_eq!(recv(&connected_rx), raw.local_addr().unwrap());

    // Several messages in one write.
    raw.write_all(b"one\x13two\x13partial").unwrap();
    assert_eq!(recv(&delimiter_rx), "one\x13");
    assert_eq!(recv(&delimiter_rx), "two\x13");

    // The remainder is held until the delimiter arrives in a later write.
    raw.write_all(b"-end\x13").unwrap();
    assert_eq!(recv(&delimiter_rx), "partial-end\x13");

    // A delimiter split across separate writes still terminates one message.
    raw.write_all(b"split").unwrap();
    raw.write_all(b"\x13").unwrap();
    assert_eq!(recv(&delimiter_rx), "split\x13");

    // Consecutive delimiters produce an empty framed message, matching the
    // original ServerListener behavior; protocol handlers ignore it.
    raw.write_all(b"\x13").unwrap();
    assert_eq!(recv(&delimiter_rx), "\x13");
}

#[test]
fn client_writes_raw_and_delimited_data_and_receives_server_messages() {
    let mut server = SimpleTcpServer::new();
    let (server_delimiter_tx, server_delimiter_rx) = mpsc::channel();
    let (server_data_tx, server_data_rx) = mpsc::channel();
    let (connected_tx, connected_rx) = mpsc::channel();

    server.on_client_connected(move |client| {
        connected_tx.send(client.peer).unwrap();
    });
    server.on_delimiter_data_received(move |message| {
        server_delimiter_tx
            .send(message.message_string().into_owned())
            .unwrap();
    });
    server.on_data_received(move |message| {
        server_data_tx
            .send(message.message_string().into_owned())
            .unwrap();
    });
    server.start_on(loopback()).unwrap();
    let address = server.listening_addresses()[0];

    let mut client = SimpleTcpClient::new();
    let (client_delimiter_tx, client_delimiter_rx) = mpsc::channel();
    let (client_data_tx, client_data_rx) = mpsc::channel();
    client.on_delimiter_data_received(move |message| {
        client_delimiter_tx
            .send(message.message_string().into_owned())
            .unwrap();
    });
    client.on_data_received(move |message| {
        client_data_tx
            .send(message.message_string().into_owned())
            .unwrap();
    });
    client.connect("127.0.0.1", address.port()).unwrap();
    assert_eq!(
        recv(&connected_rx),
        client.stream().unwrap().local_addr().unwrap()
    );

    // write_line appends exactly one delimiter.
    client.write_line("hello").unwrap();
    assert_eq!(recv(&server_delimiter_rx), "hello\x13");
    client.write_line("already\x13").unwrap();
    assert_eq!(recv(&server_delimiter_rx), "already\x13");

    // write does not append a delimiter, so the server buffers until one is sent.
    client.write("raw").unwrap();
    let raw_data = loop {
        let chunk = recv(&server_data_rx);
        if chunk == "raw" {
            break chunk;
        }
    };
    assert_eq!(raw_data, "raw");
    assert!(
        server_delimiter_rx
            .recv_timeout(Duration::from_millis(100))
            .is_err()
    );
    client.write("\x13").unwrap();
    assert_eq!(recv(&server_delimiter_rx), "raw\x13");

    // Server BroadcastLine is framed; Broadcast is raw.
    server.broadcast_line("world");
    assert_eq!(recv(&client_delimiter_rx), "world\x13");
    server.broadcast("raw-reply");
    let raw_reply = loop {
        let chunk = recv(&client_data_rx);
        if chunk == "raw-reply" {
            break chunk;
        }
    };
    assert_eq!(raw_reply, "raw-reply");

    client.disconnect();
}

#[test]
fn client_request_reply_handles_unframed_and_framed_replies_and_timeouts() {
    let mut server = SimpleTcpServer::new();
    server.on_delimiter_data_received(|message| {
        let text = message.message_string();
        if text.starts_with("ping") {
            message.reply("pong").unwrap();
        } else if text.starts_with("line") {
            message.reply_line("pongline").unwrap();
        }
    });
    server.start_on(loopback()).unwrap();
    let address = server.listening_addresses()[0];

    let mut client = SimpleTcpClient::new();
    let (delimiter_tx, delimiter_rx) = mpsc::channel();
    client.on_delimiter_data_received(move |message| {
        delimiter_tx
            .send(message.message_string().into_owned())
            .unwrap();
    });
    client.connect("127.0.0.1", address.port()).unwrap();

    // Message.Reply does not append a delimiter; the DataReceived path
    // delivers it as a reply.
    let reply = client
        .write_line_and_get_reply("ping", TIMEOUT)
        .unwrap()
        .expect("expected a reply");
    assert_eq!(reply.message_string(), "pong");

    // Message.ReplyLine appends a delimiter and still resolves the waiter.
    // The preceding unframed `pong` remains in the partial-frame buffer, as it
    // does in the original SimpleTcpClient, so the delimiter event combines
    // the two chunks.
    let reply = client
        .write_line_and_get_reply("line", TIMEOUT)
        .unwrap()
        .expect("expected a reply");
    assert_eq!(reply.message_string(), "pongline\x13");
    assert_eq!(recv(&delimiter_rx), "pongpongline\x13");

    // Once that delimiter clears the buffer, the next framed reply is normal.
    let reply = client
        .write_line_and_get_reply("line", TIMEOUT)
        .unwrap()
        .expect("expected a reply");
    assert_eq!(reply.message_string(), "pongline\x13");
    assert_eq!(recv(&delimiter_rx), "pongline\x13");

    // No response before the timeout yields Ok(None).
    let reply = client
        .write_line_and_get_reply("noop", Duration::from_millis(100))
        .unwrap();
    assert!(reply.is_none());
}

#[test]
fn server_request_reply_and_send_line_to_client() {
    let mut server = SimpleTcpServer::new();
    let (connected_tx, connected_rx) = mpsc::channel();
    server.on_client_connected(move |client| {
        connected_tx.send(client.peer).unwrap();
    });
    server.start_on(loopback()).unwrap();
    let address = server.listening_addresses()[0];

    let mut raw = TcpStream::connect(address).unwrap();
    raw.set_read_timeout(Some(TIMEOUT)).unwrap();
    assert_eq!(recv(&connected_rx), raw.local_addr().unwrap());
    let server_stream = server.connected_clients()[0].stream.clone();

    let client_thread = thread::spawn(move || {
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while !request.ends_with(b"\x13") {
            raw.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        assert_eq!(request, b"serverq\x13");
        raw.write_all(b"clientreply").unwrap();

        let mut notice = Vec::new();
        while !notice.ends_with(b"\x13") {
            raw.read_exact(&mut byte).unwrap();
            notice.push(byte[0]);
        }
        notice
    });

    let reply = server
        .write_line_and_get_reply("serverq", TIMEOUT, &server_stream)
        .unwrap()
        .expect("expected a reply");
    assert_eq!(reply.message_string(), "clientreply");

    server.send_line_to("notice", &server_stream).unwrap();
    assert_eq!(client_thread.join().unwrap(), b"notice\x13");
}
