//! Rust port of TcpFramework: Message, SimpleTcpClient, SimpleTcpServer, ServerListener.
//!
//! Cargo.toml:  [dependencies]  if-addrs = "0.16"

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, SocketAddrV6, TcpListener, TcpStream};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const DEFAULT_DELIMITER: u8 = 0x13;
const POLL_INTERVAL: Duration = Duration::from_millis(50);

// ───────────────────────────── Encoding ─────────────────────────────

/// Stands in for .NET's `System.Text.Encoding`.
pub trait TextEncoding: Send + Sync {
    fn encode(&self, text: &str) -> Vec<u8>;
    fn decode<'a>(&self, bytes: &'a [u8]) -> Cow<'a, str>;
}

/// UTF-8, replacing invalid sequences with U+FFFD.
pub struct Utf8;

impl TextEncoding for Utf8 {
    fn encode(&self, text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    fn decode<'a>(&self, bytes: &'a [u8]) -> Cow<'a, str> {
        String::from_utf8_lossy(bytes)
    }
}

/// Settings shared by the client and the server.
#[derive(Clone)]
pub struct Config {
    pub delimiter: u8,
    pub encoding: Arc<dyn TextEncoding>,
    pub auto_trim: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            delimiter: DEFAULT_DELIMITER,
            encoding: Arc::new(Utf8),
            auto_trim: false,
        }
    }
}

impl Config {
    /// Encodes `data`, appending the delimiter if it is not already there.
    fn encode_line(&self, data: &str) -> Vec<u8> {
        let mut bytes = self.encoding.encode(data);
        if bytes.last() != Some(&self.delimiter) {
            bytes.push(self.delimiter);
        }
        bytes
    }
}

// ───────────────────────────── Message ──────────────────────────────

pub struct Message {
    data: Vec<u8>,
    pub stream: Arc<TcpStream>,
    config: Config,
}

impl Message {
    fn new(data: Vec<u8>, stream: Arc<TcpStream>, config: Config) -> Self {
        Self {
            data,
            stream,
            config,
        }
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn message_string(&self) -> Cow<'_, str> {
        let text = self.config.encoding.decode(&self.data);
        if !self.config.auto_trim {
            return text;
        }
        match text {
            Cow::Borrowed(s) => Cow::Borrowed(s.trim()),
            Cow::Owned(s) => Cow::Owned(s.trim().to_owned()),
        }
    }

    pub fn reply_bytes(&self, data: &[u8]) -> io::Result<()> {
        send(&self.stream, data)
    }

    pub fn reply(&self, data: &str) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let bytes = self.config.encoding.encode(data);

        // Debug log, overwritten on every reply (as in the original).
        let mut log = File::create("reply.log")?;
        writeln!(
            log,
            "Original data length: {}\nBytes length: {}\nData: {}\n\nBytes: {:?}",
            data.encode_utf16().count(), // same count as C# string.Length
            bytes.len(),
            data,
            bytes
        )?;

        self.reply_bytes(&bytes)
    }

    pub fn reply_line(&self, data: &str) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let delimiter = [self.config.delimiter];
        if data.as_bytes().last() == Some(&self.config.delimiter) {
            self.reply(data)
        } else {
            let delimiter = self.config.encoding.decode(&delimiter);
            self.reply(&format!("{data}{delimiter}"))
        }
    }
}

// ───────────────────────────── Internals ────────────────────────────

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn send(mut stream: &TcpStream, data: &[u8]) -> io::Result<()> {
    stream.write_all(data)
}

type Handler<T> = Arc<dyn Fn(&T) + Send + Sync>;

/// A C# `event`: a list of subscribers.
struct Event<T>(Mutex<Vec<Handler<T>>>);

impl<T> Event<T> {
    fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    fn subscribe(&self, handler: impl Fn(&T) + Send + Sync + 'static) {
        lock(&self.0).push(Arc::new(handler));
    }

    fn emit(&self, value: &T) {
        // Copy the list so a handler can subscribe without deadlocking.
        let handlers = lock(&self.0).clone();
        for handler in handlers {
            // As in the original, a failing handler does not kill the read loop.
            let _ = panic::catch_unwind(AssertUnwindSafe(|| handler(value)));
        }
    }
}

struct Waiter {
    id: u64,
    peer: SocketAddr,
    sender: mpsc::Sender<Message>,
}

struct MessageEvents {
    data: Event<Message>,
    delimiter_data: Event<Message>,
    waiters: Mutex<Vec<Waiter>>,
    next_waiter: AtomicU64,
}

impl MessageEvents {
    fn new() -> Self {
        Self {
            data: Event::new(),
            delimiter_data: Event::new(),
            waiters: Mutex::new(Vec::new()),
            next_waiter: AtomicU64::new(0),
        }
    }

    /// Sends `line` and waits for the next data from that same peer.
    /// Do not call this from inside a handler: the handler runs on the
    /// thread that would read the reply, so it would always time out.
    fn request(
        &self,
        stream: &TcpStream,
        line: &[u8],
        timeout: Duration,
    ) -> io::Result<Option<Message>> {
        let (sender, receiver) = mpsc::channel();
        let id = self.next_waiter.fetch_add(1, Ordering::Relaxed);
        let peer = stream.peer_addr()?;
        lock(&self.waiters).push(Waiter { id, peer, sender });

        let result = send(stream, line).map(|()| receiver.recv_timeout(timeout).ok());

        lock(&self.waiters).retain(|w| w.id != id);
        result
    }
}

/// Reads from one connection until it closes or `stop` is set.
fn read_loop(
    stream: &Arc<TcpStream>,
    config: &Config,
    events: &MessageEvents,
    stop: &[&AtomicBool],
) {
    let Ok(peer) = stream.peer_addr() else { return };
    let mut queued = Vec::new(); // partial message, one per connection
    let mut buffer = [0u8; 8192];
    let mut reader: &TcpStream = stream;

    while !stop.iter().any(|flag| flag.load(Ordering::SeqCst)) {
        let count = match reader.read(&mut buffer) {
            Ok(0) => break, // peer closed the connection
            Ok(count) => count,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(_) => break,
        };
        let received = &buffer[..count];
        let message = |data: Vec<u8>| Message::new(data, Arc::clone(stream), config.clone());

        // One chunk may hold several messages, or only part of one.
        for piece in received.split_inclusive(|&b| b == config.delimiter) {
            queued.extend_from_slice(piece);
            if piece.last() == Some(&config.delimiter) {
                events
                    .delimiter_data
                    .emit(&message(std::mem::take(&mut queued)));
            }
        }

        for waiter in lock(&events.waiters).iter().filter(|w| w.peer == peer) {
            let _ = waiter.sender.send(message(received.to_vec()));
        }
        events.data.emit(&message(received.to_vec()));
    }
}

// ───────────────────────────── Client ───────────────────────────────

struct Connection {
    stream: Arc<TcpStream>,
    stop: Arc<AtomicBool>,
}

pub struct SimpleTcpClient {
    pub config: Config,
    events: Arc<MessageEvents>,
    connection: Option<Connection>,
}

impl Default for SimpleTcpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SimpleTcpClient {
    pub fn new() -> Self {
        Self {
            config: Config::default(),
            events: Arc::new(MessageEvents::new()),
            connection: None,
        }
    }

    pub fn on_data_received(&self, handler: impl Fn(&Message) + Send + Sync + 'static) {
        self.events.data.subscribe(handler);
    }

    pub fn on_delimiter_data_received(&self, handler: impl Fn(&Message) + Send + Sync + 'static) {
        self.events.delimiter_data.subscribe(handler);
    }

    /// Set `config` before calling this.
    pub fn connect(&mut self, host: &str, port: u16) -> io::Result<&mut Self> {
        self.disconnect();

        let stream = Arc::new(TcpStream::connect((host, port))?);
        stream.set_read_timeout(Some(POLL_INTERVAL))?;
        let stop = Arc::new(AtomicBool::new(false));

        let (rx_stream, rx_stop) = (Arc::clone(&stream), Arc::clone(&stop));
        let (config, events) = (self.config.clone(), Arc::clone(&self.events));
        thread::spawn(move || read_loop(&rx_stream, &config, &events, &[&rx_stop]));

        self.connection = Some(Connection { stream, stop });
        Ok(self)
    }

    pub fn disconnect(&mut self) -> &mut Self {
        if let Some(connection) = self.connection.take() {
            connection.stop.store(true, Ordering::SeqCst);
            let _ = connection.stream.shutdown(Shutdown::Both);
        }
        self
    }

    pub fn stream(&self) -> Option<&TcpStream> {
        self.connection.as_ref().map(|c| &*c.stream)
    }

    fn connected_stream(&self) -> io::Result<&TcpStream> {
        self.stream()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "call connect first"))
    }

    pub fn write_bytes(&self, data: &[u8]) -> io::Result<()> {
        send(self.connected_stream()?, data)
    }

    pub fn write(&self, data: &str) -> io::Result<()> {
        self.write_bytes(&self.config.encoding.encode(data))
    }

    pub fn write_line(&self, data: &str) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        self.write_bytes(&self.config.encode_line(data))
    }

    /// `Ok(None)` means no reply arrived in time.
    pub fn write_line_and_get_reply(
        &self,
        data: &str,
        timeout: Duration,
    ) -> io::Result<Option<Message>> {
        let line = self.config.encode_line(data);
        self.events
            .request(self.connected_stream()?, &line, timeout)
    }
}

/// `Dispose()`.
impl Drop for SimpleTcpClient {
    fn drop(&mut self) {
        self.disconnect();
    }
}

// ───────────────────────────── Server ───────────────────────────────

#[derive(Clone)]
pub struct ConnectedClient {
    pub stream: Arc<TcpStream>,
    pub peer: SocketAddr,
}

struct ServerShared {
    messages: MessageEvents,
    connected: Event<ConnectedClient>,
    disconnected: Event<ConnectedClient>,
    clients: Mutex<Vec<ConnectedClient>>,
}

/// One listening socket and its accept thread.
struct ServerListener {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ServerListener {
    fn start(address: SocketAddr, config: Config, shared: Arc<ServerShared>) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);

        let thread = thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        serve(stream, peer, &config, &shared, &thread_stop);
                    }
                    Err(_) => thread::sleep(POLL_INTERVAL),
                }
            }
        });

        Ok(Self {
            address,
            stop,
            thread: Some(thread),
        })
    }
}

/// Registers a new client and gives it its own read thread.
fn serve(
    stream: TcpStream,
    peer: SocketAddr,
    config: &Config,
    shared: &Arc<ServerShared>,
    stop: &Arc<AtomicBool>,
) {
    // Some platforms make accepted sockets inherit non-blocking mode.
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(POLL_INTERVAL)).is_err()
    {
        return;
    }
    let client = ConnectedClient {
        stream: Arc::new(stream),
        peer,
    };
    lock(&shared.clients).push(client.clone());

    let (config, shared, stop) = (config.clone(), Arc::clone(shared), Arc::clone(stop));
    thread::spawn(move || {
        shared.connected.emit(&client);
        read_loop(&client.stream, &config, &shared.messages, &[&stop]);
        lock(&shared.clients).retain(|c| !Arc::ptr_eq(&c.stream, &client.stream));
        let _ = client.stream.shutdown(Shutdown::Both);
        shared.disconnected.emit(&client);
    });
}

pub struct SimpleTcpServer {
    pub config: Config,
    shared: Arc<ServerShared>,
    listeners: Vec<ServerListener>,
}

impl Default for SimpleTcpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl SimpleTcpServer {
    pub fn new() -> Self {
        Self {
            config: Config::default(),
            shared: Arc::new(ServerShared {
                messages: MessageEvents::new(),
                connected: Event::new(),
                disconnected: Event::new(),
                clients: Mutex::new(Vec::new()),
            }),
            listeners: Vec::new(),
        }
    }

    pub fn on_client_connected(&self, handler: impl Fn(&ConnectedClient) + Send + Sync + 'static) {
        self.shared.connected.subscribe(handler);
    }

    pub fn on_client_disconnected(
        &self,
        handler: impl Fn(&ConnectedClient) + Send + Sync + 'static,
    ) {
        self.shared.disconnected.subscribe(handler);
    }

    pub fn on_data_received(&self, handler: impl Fn(&Message) + Send + Sync + 'static) {
        self.shared.messages.data.subscribe(handler);
    }

    pub fn on_delimiter_data_received(&self, handler: impl Fn(&Message) + Send + Sync + 'static) {
        self.shared.messages.delimiter_data.subscribe(handler);
    }

    /// Addresses of all interfaces that are up, best ranked first.
    fn local_addresses(port: u16) -> io::Result<Vec<SocketAddr>> {
        let mut addresses: Vec<SocketAddr> = Vec::new();
        for interface in if_addrs::get_if_addrs()? {
            if !interface.is_oper_up() {
                continue;
            }
            let address = match interface.ip() {
                // IPv6 link-local addresses need the interface index to bind.
                IpAddr::V6(ip) if (ip.segments()[0] & 0xffc0) == 0xfe80 => {
                    let scope = interface.index.unwrap_or(0);
                    SocketAddr::V6(SocketAddrV6::new(ip, port, 0, scope))
                }
                ip => SocketAddr::new(ip, port),
            };
            if !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        addresses.sort_by_key(|a| std::cmp::Reverse(rank_ip(&a.ip())));
        Ok(addresses)
    }

    pub fn get_ip_addresses() -> io::Result<Vec<IpAddr>> {
        Ok(Self::local_addresses(0)?
            .iter()
            .map(SocketAddr::ip)
            .collect())
    }

    pub fn listening_addresses(&self) -> Vec<SocketAddr> {
        self.listeners.iter().map(|l| l.address).collect()
    }

    pub fn is_started(&self) -> bool {
        !self.listeners.is_empty()
    }

    /// Listens on one address. Set `config` before starting.
    pub fn start_on(&mut self, address: SocketAddr) -> io::Result<&mut Self> {
        let listener =
            ServerListener::start(address, self.config.clone(), Arc::clone(&self.shared))?;
        self.listeners.push(listener);
        Ok(self)
    }

    /// Listens on every interface address.
    pub fn start(
        &mut self,
        port: u16,
        ignore_nics_with_occupied_ports: bool,
    ) -> io::Result<&mut Self> {
        let mut failure = None;
        for address in Self::local_addresses(port)? {
            if let Err(e) = self.start_on(address) {
                eprintln!("could not listen on {address}: {e}");
                failure = Some(e);
            }
        }

        if !self.is_started() {
            return Err(failure.unwrap_or_else(|| {
                io::Error::new(
                    io::ErrorKind::AddrNotAvailable,
                    "no network interface is up",
                )
            }));
        }
        match failure {
            Some(e) if !ignore_nics_with_occupied_ports => {
                self.stop();
                Err(e)
            }
            _ => Ok(self),
        }
    }

    /// Like `start`, limited to IPv4 or IPv6. Bind failures are ignored.
    pub fn start_family(&mut self, port: u16, ipv4: bool) -> io::Result<&mut Self> {
        for address in Self::local_addresses(port)? {
            if address.is_ipv4() == ipv4 {
                let _ = self.start_on(address);
            }
        }
        Ok(self)
    }

    pub fn stop(&mut self) {
        for listener in &self.listeners {
            listener.stop.store(true, Ordering::SeqCst);
        }
        for listener in &mut self.listeners {
            if let Some(thread) = listener.thread.take() {
                let _ = thread.join();
            }
        }
        self.listeners.clear();
        for client in self.connected_clients() {
            let _ = client.stream.shutdown(Shutdown::Both);
        }
    }

    pub fn connected_clients(&self) -> Vec<ConnectedClient> {
        lock(&self.shared.clients).clone()
    }

    pub fn connected_clients_count(&self) -> usize {
        lock(&self.shared.clients).len()
    }

    pub fn broadcast_bytes(&self, data: &[u8]) {
        for client in self.connected_clients() {
            // A client may have just disconnected; carry on with the rest.
            let _ = send(&client.stream, data);
        }
    }

    pub fn broadcast(&self, data: &str) {
        self.broadcast_bytes(&self.config.encoding.encode(data));
    }

    pub fn broadcast_line(&self, data: &str) {
        if !data.is_empty() {
            self.broadcast_bytes(&self.config.encode_line(data));
        }
    }

    pub fn send_bytes_to(&self, data: &[u8], client: &TcpStream) -> io::Result<()> {
        send(client, data)
    }

    pub fn send_to(&self, data: &str, client: &TcpStream) -> io::Result<()> {
        send(client, &self.config.encoding.encode(data))
    }

    pub fn send_line_to(&self, data: &str, client: &TcpStream) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        send(client, &self.config.encode_line(data))
    }

    /// `Ok(None)` means no reply arrived in time.
    pub fn write_line_and_get_reply(
        &self,
        data: &str,
        timeout: Duration,
        client: &TcpStream,
    ) -> io::Result<Option<Message>> {
        let line = self.config.encode_line(data);
        self.shared.messages.request(client, &line, timeout)
    }
}

impl Drop for SimpleTcpServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn rank_ip(address: &IpAddr) -> u32 {
    let text = address.to_string();
    if text.starts_with("169.") {
        return 0; // link-local
    }
    let mut score = 1000;
    if address.is_ipv4() {
        score += 100;
    }
    if ["10.", "172.30.", "192.168.1."]
        .iter()
        .any(|p| text.starts_with(p))
    {
        score += 100;
    }
    score
}
