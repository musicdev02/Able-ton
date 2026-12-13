//! Tempo and beat synchronisation between local Able-ton instances over UDP.
//!
//! The packet format is ours (`ABLE` magic, version byte, tempo and beat as
//! little-endian f64, one playing flag). It is deliberately not wire-compatible
//! with Ableton Link sessions: the Link codebase is GPL and must not be read
//! (see `ableton-spec.md` §4.2), so this module implements the same *job* —
//! two instances agree on tempo and beat position — from its own design.
//! A receiving session adopts the sender's tempo and can extrapolate the
//! sender's beat to any later instant with [`beat_at`].

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"ABLE";
const VERSION: u8 = 1;
/// Packet size in bytes (header, tempo, beat, flags, padding).
pub const PACKET_LEN: usize = 32;

/// One synchronisation packet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packet {
    pub tempo: f64,
    pub beat: f64,
    pub playing: bool,
}

impl Packet {
    pub fn new(tempo: f64, beat: f64, playing: bool) -> Option<Self> {
        if !(20.0..=999.0).contains(&tempo) || !beat.is_finite() {
            return None;
        }
        Some(Self {
            tempo,
            beat,
            playing,
        })
    }

    pub fn encode(&self) -> [u8; PACKET_LEN] {
        let mut out = [0u8; PACKET_LEN];
        out[0..4].copy_from_slice(&MAGIC);
        out[4] = VERSION;
        out[5] = u8::from(self.playing);
        out[8..16].copy_from_slice(&self.tempo.to_le_bytes());
        out[16..24].copy_from_slice(&self.beat.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < PACKET_LEN || bytes[0..4] != MAGIC || bytes[4] != VERSION {
            return None;
        }
        let tempo = f64::from_le_bytes(bytes[8..16].try_into().ok()?);
        let beat = f64::from_le_bytes(bytes[16..24].try_into().ok()?);
        Packet::new(tempo, beat, bytes[5] != 0)
    }
}

/// The beat position a packet describes at instant `now`, given it was sent
/// (approximately received) at `sent_at`. Later instants extrapolate forward
/// at the packet's tempo; earlier ones return the packet beat unchanged.
pub fn beat_at(packet: &Packet, sent_at: Instant, now: Instant) -> f64 {
    let elapsed = now.checked_duration_since(sent_at).unwrap_or_default();
    packet.beat + elapsed.as_secs_f64() * packet.tempo / 60.0
}

/// One synchronisation session bound to a UDP socket.
pub struct Session {
    socket: Option<UdpSocket>,
    pub tempo: f64,
    pub enabled: bool,
}

impl Session {
    pub fn unbound(tempo: f64) -> Self {
        Self {
            socket: None,
            tempo: tempo.clamp(20.0, 999.0),
            enabled: true,
        }
    }

    pub fn bind(addr: &str) -> io::Result<Self> {
        let socket = UdpSocket::bind(addr)?;
        Ok(Self {
            socket: Some(socket),
            tempo: 120.0,
            enabled: true,
        })
    }

    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.socket.as_ref().and_then(|s| s.local_addr().ok())
    }

    pub fn set_tempo(&mut self, tempo: f64) {
        self.tempo = tempo.clamp(20.0, 999.0);
    }

    /// Send our current tempo and beat to a peer. No-op when disabled or unbound.
    pub fn send_beat(&self, peer: SocketAddr, beat: f64, playing: bool) -> io::Result<()> {
        if !self.enabled {
            return Ok(());
        }
        let Some(socket) = &self.socket else {
            return Ok(());
        };
        let Some(packet) = Packet::new(self.tempo, beat, playing) else {
            return Ok(());
        };
        socket.send_to(&packet.encode(), peer)?;
        Ok(())
    }

    /// Receive one packet, adopting the sender's tempo. Returns the packet and
    /// the instant it arrived, or `None` on timeout or a malformed datagram.
    pub fn recv_beat(&mut self, timeout: Duration) -> Option<(Packet, Instant)> {
        let socket = self.socket.as_ref()?;
        socket.set_read_timeout(Some(timeout)).ok()?;
        let mut buf = [0u8; PACKET_LEN];
        let (len, _) = socket.recv_from(&mut buf).ok()?;
        let packet = Packet::decode(&buf[..len])?;
        self.tempo = packet.tempo;
        Some((packet, Instant::now()))
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::unbound(120.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_round_trips_and_rejects_junk() {
        let packet = Packet::new(140.0, 12.5, true).unwrap();
        assert_eq!(Packet::decode(&packet.encode()), Some(packet));
        assert_eq!(Packet::decode(&[0u8; 32]), None);
        assert_eq!(Packet::new(5.0, 0.0, false), None);
        assert_eq!(Packet::new(f64::NAN, 0.0, false), None);
    }

    #[test]
    fn beat_at_extrapolates_with_tempo() {
        let packet = Packet::new(120.0, 10.0, true).unwrap();
        let t0 = Instant::now();
        assert_eq!(beat_at(&packet, t0, t0), 10.0);
        // Half a second at 120 BPM is exactly one beat.
        let half = beat_at(&packet, t0, t0 + Duration::from_millis(500));
        assert!((half - 11.0).abs() < 1e-9, "{half}");
        let fast = Packet {
            tempo: 240.0,
            ..packet
        };
        let later = beat_at(&fast, t0, t0 + Duration::from_millis(250));
        assert!((later - 11.0).abs() < 1e-9, "{later}");
    }

    #[test]
    fn two_sessions_on_loopback_sync_tempo_and_beat() {
        let mut a = Session::bind("127.0.0.1:0").unwrap();
        let mut b = Session::bind("127.0.0.1:0").unwrap();
        a.set_tempo(140.0);
        b.set_tempo(90.0);
        let b_addr = b.local_addr().unwrap();
        let sent_at = Instant::now();
        a.send_beat(b_addr, 32.0, true).unwrap();
        let (packet, received_at) = b
            .recv_beat(Duration::from_millis(500))
            .expect("loopback packet");
        assert_eq!(packet.tempo, 140.0);
        assert_eq!(packet.beat, 32.0);
        assert!(packet.playing);
        assert_eq!(b.tempo, 140.0, "receiver adopts the sender tempo");
        let transit = received_at.duration_since(sent_at).as_secs_f64() * 1000.0;
        assert!(transit < 500.0, "loopback transit {transit} ms");
        // Extrapolation 0.5 s past receipt at 140 BPM is 140/120 beats on.
        let extrapolated = beat_at(
            &packet,
            received_at,
            received_at + Duration::from_millis(500),
        );
        assert!((extrapolated - (32.0 + 140.0 / 120.0)).abs() < 1e-9);
    }

    /// M13 gate: the receiver's extrapolated beat matches the sender's own
    /// beat clock within 1 ms (median over 50 packets on loopback).
    #[test]
    fn two_local_instances_agree_within_one_millisecond() {
        let mut a = Session::bind("127.0.0.1:0").unwrap();
        let mut b = Session::bind("127.0.0.1:0").unwrap();
        a.set_tempo(128.0);
        let b_addr = b.local_addr().unwrap();
        let origin = Instant::now();
        let sender_beat = |at: Instant| at.duration_since(origin).as_secs_f64() * 128.0 / 60.0;
        let mut errors_ms = Vec::new();
        for _ in 0..50 {
            a.send_beat(b_addr, sender_beat(Instant::now()), true)
                .unwrap();
            let (packet, received_at) = b.recv_beat(Duration::from_millis(500)).unwrap();
            let check = Instant::now();
            let diff = sender_beat(check) - beat_at(&packet, received_at, check);
            errors_ms.push(diff.abs() * 60.0 / 128.0 * 1000.0);
        }
        errors_ms.sort_by(f64::total_cmp);
        let median = errors_ms[errors_ms.len() / 2];
        assert!(median < 1.0, "median beat error {median:.3} ms");
    }

    #[test]
    fn a_disabled_session_sends_nothing() {
        let a = Session::bind("127.0.0.1:0").unwrap();
        let mut b = Session::bind("127.0.0.1:0").unwrap();
        let mut muted = Session::bind("127.0.0.1:0").unwrap();
        muted.enabled = false;
        muted.set_tempo(200.0);
        muted.send_beat(b.local_addr().unwrap(), 1.0, true).unwrap();
        assert!(b.recv_beat(Duration::from_millis(50)).is_none());
        let _ = a;
    }
}
