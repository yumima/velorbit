//! A rider's own devices on one local network (R423, ADR 0110): each finds the other by a small
//! broadcast, they connect over pinned QUIC, and the rider compares six digits on both screens
//! before either sends anything.
//!
//! What a broadcast says is untrusted: anyone on the network may answer. The digits depend on
//! both certificates and on a number from each side, the listener's committed to before it sees
//! the caller's. A device in between has to fix its own numbers before it knows what the digits
//! come to, so each try gives both screens the same ones once in a million. How many it gets is
//! bounded: a device answers only [`MAX_UNCONFIRMED`] callers until the rider confirms one.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use quinn::{Connection, Endpoint, EndpointConfig, Incoming, RecvStream, SendStream, VarInt};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior, interval, timeout};

use crate::code::{Fingerprint, MAX_NAME_BYTES, valid_name};
use crate::crypto::{random, sha256};
use crate::link::LinkError;
use crate::runtime::OwnedRuntime;
use crate::tls::{self, Identity};

/// The UDP port devices listen on for others looking for them, while the rider copies.
pub const PORT: u16 = 47_423;
/// The largest message either device may send.
pub const MAX_MESSAGE: usize = 256 * 1024;
/// Devices listed at once: more are strangers' or made up.
const MAX_DEVICES: usize = 16;
const MAGIC: &[u8; 4] = b"VOCP";
const VERSION: u8 = 1;
const ALPN: &[u8] = b"velorbit-copy/1";
const ASK: u8 = 1;
const ANSWER: u8 = 2;
/// Magic, version, kind, port, pin and the name's length.
const HEADER: usize = 4 + 1 + 1 + 2 + 32 + 1;
const ASK_EVERY: Duration = Duration::from_secs(2);
/// A device that has not been heard for this long has closed its page or left.
const FORGET_AFTER: Duration = Duration::from_secs(7);
/// How long a call may take; the devices are in one room.
const CALL: Duration = Duration::from_secs(6);
/// How long a caller may take: shorter than [`FORGET_AFTER`], so one that stalls does not keep
/// this device from hearing the others.
const ANSWERING: Duration = Duration::from_secs(3);
/// Callers answered without the rider confirming one. After that this device only calls, until
/// its page is opened again.
const MAX_UNCONFIRMED: u32 = 10;
/// How long the digits wait for the rider to compare them.
const COMPARE: Duration = Duration::from_mins(2);
/// How long a message may take, so a device that stops reading does not hold the page.
const SENDING: Duration = Duration::from_secs(20);
const CONFIRM: u8 = 1;
const MESSAGE: u8 = 2;

/// Another device with the page open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Names the device for [`Command::Connect`].
    pub pin: Fingerprint,
    /// What it calls itself.
    pub name: String,
}

/// What the rider asks of the connection.
#[derive(Debug)]
pub enum Command {
    /// Connects to a device found.
    Connect(Fingerprint),
    /// These digits are the same on both devices. They name the meeting the rider compared: a
    /// press that comes after it ended does not confirm the next one.
    Confirm(u32),
    /// They are not, or the rider changed their mind: back to searching.
    Disconnect,
    /// Sends a message to the paired device.
    Send(Vec<u8>),
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The devices with the page open now.
    Devices(Vec<Device>),
    /// Connected to a device: the rider compares the digits.
    Compare {
        /// What the device calls itself.
        name: String,
        /// Six digits, the same on both unless someone is in between.
        code: u32,
    },
    /// Both devices confirmed the digits.
    Paired,
    /// The paired device sent a message.
    Message(Vec<u8>),
    /// The connection ended, or could not be made: searching again.
    Ended(Ending),
}

/// Why a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The rider ended it here.
    Here,
    /// The rider ended it on the other device, or it was closed there.
    There,
    /// The other device could not be reached.
    Unreachable,
    /// Nobody compared the digits in time, or the connection was lost.
    Lost,
}

/// Where to listen and whom to ask; [`Options::default`] is the local network.
#[derive(Debug, Clone)]
pub struct Options {
    /// Where others ask.
    pub listen: SocketAddrV4,
    /// Whom to ask; the local network's broadcast addresses while empty.
    pub ask: Vec<SocketAddrV4>,
    /// Whether devices on this computer count, for tests.
    pub loopback: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            listen: SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT),
            ask: Vec::new(),
            loopback: false,
        }
    }
}

/// This device as others find it, while it is kept.
#[derive(Debug)]
pub struct Nearby {
    commands: mpsc::Sender<Command>,
    events: mpsc::Receiver<Event>,
    task: JoinHandle<()>,
}

impl Drop for Nearby {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Nearby {
    /// Looks for the rider's other devices and lets them find this one, called `name`. Must be
    /// called within a Tokio runtime.
    ///
    /// # Errors
    /// [`LinkError`] if no socket or certificate can be made.
    pub fn open(name: &str, options: Options) -> Result<Self, LinkError> {
        let me = Me::new(name, &options)?;
        let (commands, command_queue) = mpsc::channel(16);
        let (event_queue, events) = mpsc::channel(64);
        let task = tokio::spawn(async move {
            run(me, options, command_queue, event_queue).await;
        });
        Ok(Self {
            commands,
            events,
            task,
        })
    }

    /// Asks for `command`; dropped if the connection is too busy to take it.
    pub fn command(&self, command: Command) {
        let _ = self.commands.try_send(command);
    }

    /// The next event, if one is waiting.
    pub fn try_event(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Waits for the next event; `None` once the network is gone.
    pub async fn event(&mut self) -> Option<Event> {
        self.events.recv().await
    }
}

/// `name` as others may be shown it: without control characters and short enough.
fn presentable(name: &str) -> String {
    let mut kept = String::new();
    for c in name.chars().filter(|c| valid_name(&format!("a{c}a"))) {
        if kept.len() + c.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        kept.push(c);
    }
    let kept = kept.trim();
    if kept.is_empty() {
        "velo^orbit".to_owned()
    } else {
        kept.to_owned()
    }
}

struct Me {
    name: String,
    identity: Identity,
    endpoint: Endpoint,
    runtime: Arc<OwnedRuntime>,
    port: u16,
    /// Callers answered since the rider last confirmed one.
    unconfirmed: AtomicU32,
}

impl Drop for Me {
    fn drop(&mut self) {
        self.endpoint.close(VarInt::from_u32(0), b"closed");
        self.runtime.shutdown();
    }
}

impl Me {
    fn new(name: &str, options: &Options) -> Result<Self, LinkError> {
        let identity = Identity::generate()?;
        let ip = if options.loopback {
            Ipv4Addr::LOCALHOST
        } else {
            Ipv4Addr::UNSPECIFIED
        };
        let socket = std::net::UdpSocket::bind((ip, 0)).map_err(|_| LinkError::Socket)?;
        let runtime = Arc::new(OwnedRuntime::default());
        let endpoint = Endpoint::new(
            EndpointConfig::default(),
            Some(tls::server_as(&identity, ALPN)?),
            socket,
            runtime.clone(),
        )
        .map_err(|_| LinkError::Socket)?;
        let port = endpoint.local_addr().map_err(|_| LinkError::Socket)?.port();
        Ok(Self {
            name: presentable(name),
            identity,
            endpoint,
            runtime,
            port,
            unconfirmed: AtomicU32::new(0),
        })
    }

    fn beacon(&self, kind: u8) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.name.len());
        out.extend(MAGIC);
        out.extend([VERSION, kind]);
        out.extend(self.port.to_be_bytes());
        out.extend(self.identity.pin().0);
        put_name(&mut out, &self.name);
        out
    }
}

fn put_name(out: &mut Vec<u8>, name: &str) {
    // `presentable` keeps it within `MAX_NAME_BYTES`.
    out.push(u8::try_from(name.len()).unwrap_or(0));
    out.extend(name.as_bytes());
}

/// What a broadcast or its answer says.
#[derive(Debug, PartialEq, Eq)]
struct Beacon {
    kind: u8,
    port: u16,
    pin: Fingerprint,
    name: String,
}

fn read_beacon(bytes: &[u8]) -> Option<Beacon> {
    let (header, name) = bytes.split_at_checked(HEADER)?;
    if header[..4] != *MAGIC || header[4] != VERSION || !matches!(header[5], ASK | ANSWER) {
        return None;
    }
    if name.len() != usize::from(header[HEADER - 1]) {
        return None;
    }
    let name = std::str::from_utf8(name).ok().filter(|n| valid_name(n))?;
    Some(Beacon {
        kind: header[5],
        port: u16::from_be_bytes([header[6], header[7]]),
        pin: Fingerprint(header[8..40].try_into().ok()?),
        name: name.to_owned(),
    })
}

/// Only devices of the local network are answered and connected to.
fn is_local(address: SocketAddr, loopback: bool) -> bool {
    match address.ip() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || (loopback && ip.is_loopback()),
        IpAddr::V6(_) => false,
    }
}

/// The addresses that reach every device of the networks this one is on.
fn broadcasts() -> Vec<SocketAddrV4> {
    let mut ips = vec![Ipv4Addr::BROADCAST];
    for interface in netdev::get_interfaces() {
        if !interface.is_up() || interface.is_loopback() {
            continue;
        }
        for net in &interface.ipv4 {
            let local = net.addr().is_private() || net.addr().is_link_local();
            if local && net.prefix_len() < 31 && !ips.contains(&net.broadcast()) {
                ips.push(net.broadcast());
            }
        }
    }
    ips.into_iter()
        .take(MAX_DEVICES)
        .map(|ip| SocketAddrV4::new(ip, PORT))
        .collect()
}

struct Heard {
    name: String,
    address: SocketAddr,
    at: Instant,
}

/// The devices heard lately.
#[derive(Default)]
struct Devices {
    heard: HashMap<[u8; 32], Heard>,
    told: Vec<Device>,
}

impl Devices {
    fn hear(&mut self, beacon: Beacon, from: SocketAddr) {
        let known = self.heard.contains_key(&beacon.pin.0);
        if known || self.heard.len() < MAX_DEVICES {
            self.heard.insert(
                beacon.pin.0,
                Heard {
                    name: beacon.name,
                    address: SocketAddr::new(from.ip(), beacon.port),
                    at: Instant::now(),
                },
            );
        }
    }

    /// The list, if it changed since it was last told.
    fn news(&mut self) -> Option<Event> {
        self.heard.retain(|_, d| d.at.elapsed() < FORGET_AFTER);
        let mut now: Vec<Device> = self
            .heard
            .iter()
            .map(|(pin, d)| Device {
                pin: Fingerprint(*pin),
                name: d.name.clone(),
            })
            .collect();
        now.sort_by(|a, b| a.name.cmp(&b.name).then(a.pin.0.cmp(&b.pin.0)));
        if now == self.told {
            return None;
        }
        self.told.clone_from(&now);
        Some(Event::Devices(now))
    }
}

/// The sockets of the search: one others ask on, where the port is free, and one to ask from.
struct Search {
    listen: Option<UdpSocket>,
    ask: UdpSocket,
    targets: Vec<SocketAddrV4>,
}

impl Search {
    async fn open(options: &Options) -> std::io::Result<Self> {
        // Another velo^orbit on this computer may have the port: this one still finds others.
        let listen = UdpSocket::bind(options.listen).await.ok();
        let ask = UdpSocket::bind((*options.listen.ip(), 0)).await?;
        ask.set_broadcast(true)?;
        Ok(Self {
            listen,
            ask,
            targets: options.ask.clone(),
        })
    }

    async fn ask(&self, beacon: &[u8]) {
        let targets = if self.targets.is_empty() {
            tokio::task::spawn_blocking(broadcasts)
                .await
                .unwrap_or_default()
        } else {
            self.targets.clone()
        };
        for target in targets {
            // An interface without a network refuses; the others still ask.
            let _ = self.ask.send_to(beacon, target).await;
        }
    }

    /// The next beacon, and the socket it came to.
    async fn hear(&self, loopback: bool) -> (Beacon, SocketAddr, &UdpSocket) {
        let mut asked = [0; HEADER + MAX_NAME_BYTES];
        let mut answered = [0; HEADER + MAX_NAME_BYTES];
        loop {
            let (bytes, received, socket) = tokio::select! {
                received = receive(self.listen.as_ref(), &mut asked) => {
                    (&asked, received, self.listen.as_ref().unwrap_or(&self.ask))
                }
                received = receive(Some(&self.ask), &mut answered) => {
                    (&answered, received, &self.ask)
                }
            };
            let Ok((length, from)) = received else {
                // Windows reports an unreachable target of an earlier send here.
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            if let Some(beacon) = read_beacon(&bytes[..length])
                && is_local(from, loopback)
                && beacon.port >= 1024
            {
                return (beacon, from, socket);
            }
        }
    }
}

async fn receive(
    socket: Option<&UdpSocket>,
    buffer: &mut [u8],
) -> std::io::Result<(usize, SocketAddr)> {
    match socket {
        Some(socket) => socket.recv_from(buffer).await,
        None => std::future::pending().await,
    }
}

/// A connection whose digits the rider compares.
struct Meeting {
    connection: Connection,
    send: SendStream,
    receive: RecvStream,
    name: String,
    code: u32,
}

async fn run(
    me: Me,
    options: Options,
    mut commands: mpsc::Receiver<Command>,
    events: mpsc::Sender<Event>,
) {
    let search = match Search::open(&options).await {
        Ok(search) => search,
        Err(error) => {
            tracing::warn!(%error, "cannot look for devices on this network");
            return;
        }
    };
    let mut devices = Devices::default();
    loop {
        let Some(found) = look(&me, &options, &search, &mut devices, &mut commands, &events).await
        else {
            return;
        };
        let ending = match found {
            Ok(meeting) => {
                let connection = meeting.connection.clone();
                let ending = meet(&me, meeting, &mut commands, &events).await;
                connection.close(VarInt::from_u32(0), b"closed");
                ending
            }
            Err(ending) => ending,
        };
        // The devices were not listened to meanwhile: hear them again before they are dropped.
        for heard in devices.heard.values_mut() {
            heard.at = Instant::now();
        }
        if events.send(Event::Ended(ending)).await.is_err() {
            return;
        }
    }
}

/// Looks for devices until one is met: called from here, or calling. `None` once the app has
/// closed the page.
async fn look(
    me: &Me,
    options: &Options,
    search: &Search,
    devices: &mut Devices,
    commands: &mut mpsc::Receiver<Command>,
    events: &mpsc::Sender<Event>,
) -> Option<Result<Meeting, Ending>> {
    let mut ask = interval(ASK_EVERY);
    ask.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        if let Some(news) = devices.news() {
            events.send(news).await.ok()?;
        }
        tokio::select! {
            _ = ask.tick() => search.ask(&me.beacon(ASK)).await,
            (beacon, from, socket) = search.hear(options.loopback) => {
                if beacon.pin == me.identity.pin() {
                    continue;
                }
                if beacon.kind == ASK {
                    let _ = socket.send_to(&me.beacon(ANSWER), from).await;
                }
                devices.hear(beacon, from);
            }
            incoming = me.endpoint.accept() => {
                // A caller that fails is no news: the rider did nothing here yet.
                if let Some(meeting) = answer(me, incoming?, None, options.loopback).await {
                    return Some(Ok(meeting));
                }
            }
            command = commands.recv() => {
                if let Command::Connect(pin) = command? {
                    // One that left as it was pressed cannot be reached either.
                    return Some(match devices.heard.get(&pin.0).map(|d| d.address) {
                        Some(address) => call(me, options, pin, address, commands).await,
                        None => Err(Ending::Unreachable),
                    });
                }
            }
        }
    }
}

/// Connects to the device `pin` at `address`. Two riders' presses may cross: the device with the
/// lower certificate then calls, and the other answers.
async fn call(
    me: &Me,
    options: &Options,
    pin: Fingerprint,
    address: SocketAddr,
    commands: &mut mpsc::Receiver<Command>,
) -> Result<Meeting, Ending> {
    let calling = timeout(CALL, introduce(me, pin, address));
    tokio::pin!(calling);
    loop {
        tokio::select! {
            met = &mut calling => {
                return met.ok().flatten().ok_or(Ending::Unreachable);
            }
            Some(incoming) = me.endpoint.accept() => {
                // Anyone but the device chosen waits until this call is over.
                if me.identity.pin().0 < pin.0 || incoming.remote_address().ip() != address.ip() {
                    incoming.refuse();
                } else if let Some(meeting) = answer(me, incoming, Some(pin), options.loopback).await {
                    return Ok(meeting);
                }
            }
            command = commands.recv() => {
                if matches!(command, None | Some(Command::Disconnect)) {
                    return Err(Ending::Here);
                }
            }
        }
    }
}

/// The caller's side of a meeting.
async fn introduce(me: &Me, pin: Fingerprint, address: SocketAddr) -> Option<Meeting> {
    let (config, _) = tls::client_as(pin, &me.identity, ALPN).ok()?;
    let connection = me
        .endpoint
        .connect_with(config, address, tls::SERVER_NAME)
        .ok()?
        .await
        .ok()?;
    let (mut send, mut receive) = connection.open_bi().await.ok()?;
    let mut hello = Vec::new();
    put_name(&mut hello, &me.name);
    send.write_all(&hello).await.ok()?;
    let mut commitment = [0; 32];
    receive.read_exact(&mut commitment).await.ok()?;
    let name = read_name(&mut receive).await?;
    let mine: [u8; 32] = random().ok()?;
    send.write_all(&mine).await.ok()?;
    let mut theirs = [0; 32];
    receive.read_exact(&mut theirs).await.ok()?;
    if commit(pin, me.identity.pin(), &theirs) != commitment {
        return None;
    }
    Some(Meeting {
        code: digits(pin, me.identity.pin(), &mine, &theirs),
        connection,
        send,
        receive,
        name,
    })
}

/// The side that is called, by the device `only` if there is one.
async fn answer(
    me: &Me,
    incoming: Incoming,
    only: Option<Fingerprint>,
    loopback: bool,
) -> Option<Meeting> {
    let tried = me.unconfirmed.load(Ordering::Relaxed) >= MAX_UNCONFIRMED;
    if tried || !is_local(incoming.remote_address(), loopback) {
        incoming.refuse();
        return None;
    }
    timeout(ANSWERING, async {
        let connection = incoming.await.ok()?;
        let caller = tls::client_pin(&connection)?;
        if only.is_some_and(|only| only != caller) {
            return None;
        }
        me.unconfirmed.fetch_add(1, Ordering::Relaxed);
        let (mut send, mut receive) = connection.accept_bi().await.ok()?;
        let name = read_name(&mut receive).await?;
        let mine: [u8; 32] = random().ok()?;
        let mut hello = commit(me.identity.pin(), caller, &mine).to_vec();
        put_name(&mut hello, &me.name);
        send.write_all(&hello).await.ok()?;
        let mut theirs = [0; 32];
        receive.read_exact(&mut theirs).await.ok()?;
        send.write_all(&mine).await.ok()?;
        Some(Meeting {
            code: digits(me.identity.pin(), caller, &theirs, &mine),
            connection,
            send,
            receive,
            name,
        })
    })
    .await
    .ok()
    .flatten()
}

async fn read_name(receive: &mut RecvStream) -> Option<String> {
    let mut length = [0];
    receive.read_exact(&mut length).await.ok()?;
    let mut name = vec![0; usize::from(length[0])];
    receive.read_exact(&mut name).await.ok()?;
    String::from_utf8(name).ok().filter(|n| valid_name(n))
}

/// What the listener says of its number before it hears the caller's.
fn commit(listener: Fingerprint, caller: Fingerprint, number: &[u8; 32]) -> [u8; 32] {
    let mut bytes = b"velorbit-copy commit".to_vec();
    bytes.extend(listener.0);
    bytes.extend(caller.0);
    bytes.extend(number);
    sha256(&bytes)
}

/// The six digits both devices show.
fn digits(
    listener: Fingerprint,
    caller: Fingerprint,
    callers: &[u8; 32],
    listeners: &[u8; 32],
) -> u32 {
    let mut bytes = b"velorbit-copy digits".to_vec();
    bytes.extend(listener.0);
    bytes.extend(caller.0);
    bytes.extend(callers);
    bytes.extend(listeners);
    let hash = sha256(&bytes);
    let number = hash[..8]
        .iter()
        .fold(0_u64, |n, b| (n << 8) | u64::from(*b));
    u32::try_from(number % 1_000_000).unwrap_or_default()
}

/// What the other device sent once met.
enum Frame {
    Confirmed,
    Message(Vec<u8>),
}

/// Reads frames until the connection ends. Reading is not to be cancelled halfway, so it has a
/// task of its own.
async fn read_frames(mut receive: RecvStream, frames: mpsc::Sender<Frame>) {
    loop {
        let mut header = [0; 5];
        if receive.read_exact(&mut header).await.is_err() {
            return;
        }
        let length = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
        let frame = match header[0] {
            CONFIRM if length == 0 => Frame::Confirmed,
            MESSAGE if length <= MAX_MESSAGE => {
                let mut message = vec![0; length];
                if receive.read_exact(&mut message).await.is_err() {
                    return;
                }
                Frame::Message(message)
            }
            _ => return,
        };
        if frames.send(frame).await.is_err() {
            return;
        }
    }
}

async fn write_frame(send: &mut SendStream, kind: u8, message: &[u8]) -> Result<(), Ending> {
    let length = u32::try_from(message.len()).map_err(|_| Ending::Lost)?;
    let mut frame = vec![kind];
    frame.extend(length.to_be_bytes());
    frame.extend(message);
    match timeout(SENDING, send.write_all(&frame)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(Ending::Lost),
    }
}

/// From the digits to the end of the connection. Messages pass only once both sides confirmed.
async fn meet(
    me: &Me,
    meeting: Meeting,
    commands: &mut mpsc::Receiver<Command>,
    events: &mpsc::Sender<Event>,
) -> Ending {
    let Meeting {
        connection,
        mut send,
        receive,
        name,
        code,
    } = meeting;
    let compare = Event::Compare { name, code };
    if events.send(compare).await.is_err() {
        return Ending::Here;
    }
    let (frame_queue, mut frames) = mpsc::channel(4);
    let reader = Reader(tokio::spawn(read_frames(receive, frame_queue)));
    let deadline = Instant::now() + COMPARE;
    let (mut here, mut there) = (false, false);
    let ending = loop {
        let paired = here && there;
        tokio::select! {
            command = commands.recv() => match command {
                None | Some(Command::Disconnect) => break Ending::Here,
                Some(Command::Confirm(compared)) if !here && compared == code => {
                    me.unconfirmed.store(0, Ordering::Relaxed);
                    if let Err(ending) = write_frame(&mut send, CONFIRM, &[]).await {
                        break ending;
                    }
                    here = true;
                    if there && events.send(Event::Paired).await.is_err() {
                        break Ending::Here;
                    }
                }
                Some(Command::Send(message)) if paired && message.len() <= MAX_MESSAGE => {
                    if let Err(ending) = write_frame(&mut send, MESSAGE, &message).await {
                        break ending;
                    }
                }
                Some(_) => {}
            },
            frame = frames.recv() => {
                let event = match frame {
                    None => break closed(&connection),
                    Some(Frame::Confirmed) if !there => {
                        there = true;
                        if !here {
                            continue;
                        }
                        Event::Paired
                    }
                    // The other device pairs a moment before this one hears of it, never before
                    // this rider confirmed.
                    Some(Frame::Message(message)) if paired => Event::Message(message),
                    Some(_) => break Ending::Lost,
                };
                if events.send(event).await.is_err() {
                    break Ending::Here;
                }
            }
            () = tokio::time::sleep_until(deadline), if !paired => break Ending::Lost,
        }
    };
    drop(reader);
    ending
}

fn closed(connection: &Connection) -> Ending {
    match connection.close_reason() {
        Some(quinn::ConnectionError::ApplicationClosed(_)) => Ending::There,
        _ => Ending::Lost,
    }
}

struct Reader(JoinHandle<()>);

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two devices on this computer: `b` asks where `a` listens.
    fn two() -> (Nearby, Nearby) {
        let port = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|s| s.local_addr())
            .unwrap()
            .port();
        let at = |port| SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let options = |listen, ask| Options {
            listen: at(listen),
            ask: vec![at(ask)],
            loopback: true,
        };
        (
            Nearby::open("Laptop", options(port, port)).unwrap(),
            Nearby::open("Tablet", options(0, port)).unwrap(),
        )
    }

    async fn next(device: &mut Nearby) -> Event {
        timeout(Duration::from_secs(15), device.event())
            .await
            .expect("an event in time")
            .expect("still open")
    }

    /// The next event but for lists of devices.
    async fn next_step(device: &mut Nearby) -> Event {
        loop {
            match next(device).await {
                Event::Devices(_) => {}
                event => return event,
            }
        }
    }

    async fn found(device: &mut Nearby, name: &str) -> Fingerprint {
        loop {
            if let Event::Devices(devices) = next(device).await
                && let Some(device) = devices.iter().find(|d| d.name == name)
            {
                return device.pin;
            }
        }
    }

    async fn digits_of(device: &mut Nearby) -> (String, u32) {
        match next_step(device).await {
            Event::Compare { name, code } => (name, code),
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn devices_find_each_other_and_send_only_once_both_confirmed_the_same_digits() {
        let (mut a, mut b) = two();
        found(&mut a, "Tablet").await;
        let laptop = found(&mut b, "Laptop").await;
        b.command(Command::Connect(laptop));
        let (seen_by_a, code_a) = digits_of(&mut a).await;
        let (seen_by_b, code_b) = digits_of(&mut b).await;
        assert_eq!(
            (seen_by_a.as_str(), seen_by_b.as_str()),
            ("Tablet", "Laptop")
        );
        assert_eq!(code_a, code_b);
        assert!(code_a < 1_000_000);

        // Sent too early: dropped, as only one side has confirmed.
        b.command(Command::Confirm(code_b));
        b.command(Command::Send(b"early".to_vec()));
        // Digits of another meeting confirm nothing.
        a.command(Command::Confirm(code_a ^ 1));
        assert!(
            timeout(Duration::from_millis(200), next_step(&mut a))
                .await
                .is_err()
        );
        a.command(Command::Confirm(code_a));
        assert_eq!(next_step(&mut a).await, Event::Paired);
        assert_eq!(next_step(&mut b).await, Event::Paired);
        a.command(Command::Send(b"from a".to_vec()));
        b.command(Command::Send(vec![7; MAX_MESSAGE]));
        assert_eq!(next_step(&mut b).await, Event::Message(b"from a".to_vec()));
        assert_eq!(
            next_step(&mut a).await,
            Event::Message(vec![7; MAX_MESSAGE])
        );

        a.command(Command::Disconnect);
        assert_eq!(next_step(&mut a).await, Event::Ended(Ending::Here));
        assert_eq!(next_step(&mut b).await, Event::Ended(Ending::There));
    }

    #[tokio::test]
    async fn digits_refused_on_one_device_end_it_on_both_and_they_can_meet_again() {
        let (mut a, mut b) = two();
        let laptop = found(&mut b, "Laptop").await;
        b.command(Command::Connect(laptop));
        let (_, first) = digits_of(&mut a).await;
        digits_of(&mut b).await;
        b.command(Command::Confirm(first));
        a.command(Command::Disconnect);
        assert_eq!(next_step(&mut b).await, Event::Ended(Ending::There));
        assert_eq!(next_step(&mut a).await, Event::Ended(Ending::Here));

        b.command(Command::Connect(laptop));
        let (_, second) = digits_of(&mut a).await;
        assert_eq!(digits_of(&mut b).await.1, second);
        assert_ne!(first, second, "each meeting has digits of its own");
    }

    #[tokio::test]
    async fn a_device_that_left_is_told_unreachable() {
        let (_a, mut b) = two();
        b.command(Command::Connect(Fingerprint([1; 32])));
        assert_eq!(next_step(&mut b).await, Event::Ended(Ending::Unreachable));
    }

    #[tokio::test]
    async fn callers_nobody_confirms_are_answered_only_so_often() {
        let (mut a, mut b) = two();
        let tablet = found(&mut a, "Tablet").await;
        let laptop = found(&mut b, "Laptop").await;
        for _ in 0..MAX_UNCONFIRMED {
            b.command(Command::Connect(laptop));
            digits_of(&mut b).await;
            digits_of(&mut a).await;
            b.command(Command::Disconnect);
            assert_eq!(next_step(&mut b).await, Event::Ended(Ending::Here));
            assert_eq!(next_step(&mut a).await, Event::Ended(Ending::There));
        }
        b.command(Command::Connect(laptop));
        assert_eq!(next_step(&mut b).await, Event::Ended(Ending::Unreachable));
        // The rider can still call from this one.
        a.command(Command::Connect(tablet));
        assert_eq!(digits_of(&mut a).await.1, digits_of(&mut b).await.1);
    }

    #[tokio::test]
    async fn presses_on_both_devices_at_once_still_meet_once() {
        let (mut a, mut b) = two();
        let tablet = found(&mut a, "Tablet").await;
        let laptop = found(&mut b, "Laptop").await;
        a.command(Command::Connect(tablet));
        b.command(Command::Connect(laptop));
        // The refused call may be told before the other one arrives.
        let mut codes = Vec::new();
        for device in [&mut a, &mut b] {
            loop {
                match next_step(device).await {
                    Event::Compare { code, .. } => {
                        codes.push(code);
                        break;
                    }
                    Event::Ended(Ending::Unreachable) => {}
                    other => panic!("{other:?}"),
                }
            }
        }
        assert_eq!(codes[0], codes[1]);
    }

    #[test]
    fn a_device_in_between_shows_other_digits() {
        let pin = |n| Fingerprint([n; 32]);
        let (laptop, tablet, between) = (pin(1), pin(2), pin(3));
        let (x, y) = ([4; 32], [5; 32]);
        assert_ne!(
            digits(between, tablet, &x, &y),
            digits(laptop, between, &x, &y)
        );
        // Nor can it say another number than the one it committed to.
        assert_ne!(commit(laptop, tablet, &x), commit(laptop, tablet, &y));
    }

    #[test]
    fn broadcasts_that_are_not_ours_are_ignored() {
        let mut good = MAGIC.to_vec();
        good.extend([VERSION, ASK, 0xc0, 0x00]);
        good.extend([9; 32]);
        put_name(&mut good, "Tablet");
        let beacon = read_beacon(&good).unwrap();
        assert_eq!((beacon.port, beacon.name.as_str()), (0xc000, "Tablet"));
        for length in 0..good.len() {
            assert_eq!(read_beacon(&good[..length]), None);
        }
        for (at, value) in [(0, b'X'), (4, 2), (5, 3), (HEADER, b'\n')] {
            let mut bad = good.clone();
            bad[at] = value;
            assert_eq!(read_beacon(&bad), None, "byte {at}");
        }
        assert!(is_local("192.168.1.5:5000".parse().unwrap(), false));
        assert!(!is_local("8.8.8.8:5000".parse().unwrap(), false));
        assert!(!is_local("127.0.0.1:5000".parse().unwrap(), false));
    }

    #[test]
    fn names_are_made_presentable() {
        assert_eq!(presentable(" Yu\u{202e}ming\n's PC "), "Yuming's PC");
        assert_eq!(presentable("\t"), "velo^orbit");
        assert!(valid_name(&presentable(&"é".repeat(100))));
    }
}
