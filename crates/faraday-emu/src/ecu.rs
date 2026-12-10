//! Simulated multi-module ECU with OBD-II and UDS response generation.

use crate::config::SimConfig;
use faraday_core::{protocol::seed_key, CanFrame, CanId};
use rand::{rngs::SmallRng, Rng, SeedableRng};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;
use tracing::debug;

const DEFAULT_SESSION: u8 = 0x01;
const EXTENDED_SESSION: u8 = 0x03;
const ASBUILT_ACCESS_LEVEL: u8 = 0x01;
const NEGATIVE_RESPONSE: u8 = 0x7F;
const NRC_CONDITIONS_NOT_CORRECT: u8 = 0x22;
const NRC_REQUEST_SEQUENCE_ERROR: u8 = 0x24;
const NRC_SECURITY_ACCESS_DENIED: u8 = 0x33;
const NRC_INVALID_KEY: u8 = 0x35;
const NRC_RESPONSE_PENDING: u8 = 0x78;
const NRC_SERVICE_NOT_SUPPORTED_IN_SESSION: u8 = 0x7F;

/// ISO 14229 S3 server timeout: an open non-default session closes after this idle period.
const SESSION_TIMEOUT: Duration = Duration::from_secs(5);

/// Transport fault injected into every request, for exercising error paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum FaultMode {
    /// Answer normally.
    None,
    /// Drop the response so the tester times out.
    Timeout,
    /// Answer with a negative response (conditionsNotCorrect).
    Negative,
    /// Answer with responsePending instead of a result.
    Pending,
    /// Return `BUS ERROR` from the adapter layer.
    BusError,
}

struct SimState {
    rng: SmallRng,
}

impl SimState {
    fn new() -> Self {
        Self {
            rng: SmallRng::from_entropy(),
        }
    }

    fn jitter(&mut self, base: f64, deviation: f64) -> f64 {
        base + self.rng.gen_range(-deviation..=deviation)
    }
}

struct PendingRequest {
    can_id: u32,
    total_len: usize,
    buffer: Vec<u8>,
    next_seq: u8,
}

struct PendingResponse {
    response_can_id: u32,
    buffer: Vec<u8>,
    next_seq: u8,
    frames_sent_in_block: u8,
    block_size: u8,
}

/// Simulates the response behaviour of the Ford Fusion 2017 SEL ECU modules.
pub struct SimulatedEcu {
    response_queue: VecDeque<CanFrame>,
    pending_request: Option<PendingRequest>,
    pending_response: Option<PendingResponse>,
    sessions: HashMap<u32, u8>,
    session_idle: HashMap<u32, Duration>,
    unlocked: HashSet<(u32, u8)>,
    pending_seeds: HashMap<u32, Vec<u8>>,
    written_blocks: HashMap<(u32, u16), Vec<u8>>,
    mangle_armed: bool,
    mangle_consumed: bool,
    writes_served: usize,
    write_refusal_served: bool,
    fault: FaultMode,
    config: SimConfig,
    state: SimState,
}

impl Default for SimulatedEcu {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedEcu {
    /// Creates a new `SimulatedEcu` with an empty response queue and a seeded RNG.
    pub fn new() -> Self {
        Self::with_config(FaultMode::None, SimConfig::default())
    }

    /// Creates a `SimulatedEcu` that injects `fault` into every request.
    pub fn with_fault(fault: FaultMode) -> Self {
        Self::with_config(fault, SimConfig::default())
    }

    /// Creates a `SimulatedEcu` with explicit fault injection and scenario values.
    pub fn with_config(fault: FaultMode, config: SimConfig) -> Self {
        Self {
            response_queue: VecDeque::new(),
            pending_request: None,
            pending_response: None,
            sessions: HashMap::new(),
            session_idle: HashMap::new(),
            unlocked: HashSet::new(),
            pending_seeds: HashMap::new(),
            written_blocks: HashMap::new(),
            mangle_armed: false,
            mangle_consumed: false,
            writes_served: 0,
            write_refusal_served: false,
            fault,
            config,
            state: SimState::new(),
        }
    }

    /// Advances the simulated clock by `elapsed` for session-timeout purposes.
    ///
    /// The PTY server calls this periodically with wall-clock time; tests call it
    /// with synthetic durations. Any non-default session idle for longer than the
    /// ISO 14229 S3 timeout (5 s) is dropped back to the default session.
    pub fn tick(&mut self, elapsed: Duration) {
        for idle in self.session_idle.values_mut() {
            *idle += elapsed;
        }

        let expired: Vec<u32> = self
            .session_idle
            .iter()
            .filter(|(id, idle)| {
                **idle >= SESSION_TIMEOUT
                    && self.sessions.get(*id).copied().unwrap_or(DEFAULT_SESSION) != DEFAULT_SESSION
            })
            .map(|(id, _)| *id)
            .collect();

        for id in expired {
            debug!("Session for {:03X} expired after S3 timeout", id);
            self.set_session(id, DEFAULT_SESSION);
            self.session_idle.remove(&id);
        }
    }

    /// Processes an incoming ISO-TP CAN frame and enqueues any applicable response frames.
    pub fn process_frame(&mut self, frame: &CanFrame) {
        if frame.data.is_empty() {
            return;
        }
        match (frame.data[0] & 0xF0) >> 4 {
            0 => self.handle_single_frame(frame),
            1 => self.handle_first_frame(frame),
            2 => self.handle_consecutive_frame(frame),
            3 => self.handle_flow_control(frame),
            _ => {}
        }
    }

    fn handle_single_frame(&mut self, frame: &CanFrame) {
        let len = (frame.data[0] & 0x0F) as usize;
        if len == 0 || frame.data.len() <= len {
            return;
        }
        self.pending_request = None;
        let payload = frame.data[1..=len].to_vec();
        self.dispatch(frame.id.id(), &payload);
    }

    fn handle_first_frame(&mut self, frame: &CanFrame) {
        if frame.data.len() < 8 {
            return;
        }
        let total_len = ((frame.data[0] as usize & 0x0F) << 8) | frame.data[1] as usize;
        if !(8..=4095).contains(&total_len) {
            self.pending_request = None;
            return;
        }
        let mut buffer = frame.data[2..8].to_vec();
        buffer.truncate(total_len);
        let pending = PendingRequest {
            can_id: frame.id.id(),
            total_len,
            buffer,
            next_seq: 1,
        };
        if pending.buffer.len() >= pending.total_len {
            self.dispatch(pending.can_id, &pending.buffer);
        } else {
            self.send_flow_control(frame.id.id());
            self.pending_request = Some(pending);
        }
    }

    fn send_flow_control(&mut self, request_can_id: u32) {
        let response_id = Self::response_id_for(CanId::new(request_can_id));
        self.response_queue.push_back(CanFrame::new(
            response_id,
            vec![0x30, 0x00, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));
    }

    fn handle_flow_control(&mut self, frame: &CanFrame) {
        let Some(mut pending) = self.pending_response.take() else {
            return;
        };
        if frame.data.len() < 3 {
            self.pending_response = Some(pending);
            return;
        }
        if Self::response_id_for(CanId::new(frame.id.id())).id() != pending.response_can_id {
            self.pending_response = Some(pending);
            return;
        }

        match frame.data[0] & 0x0F {
            0 => {
                pending.block_size = frame.data[1];
                pending.frames_sent_in_block = 0;
                self.release_pending_frames(&mut pending);
                if pending.buffer.is_empty() {
                    self.pending_response = None;
                } else {
                    self.pending_response = Some(pending);
                }
            }
            1 => {
                debug!("Tester sent FC WAIT; holding consecutive frames");
                self.pending_response = Some(pending);
            }
            2 => {
                debug!("Tester sent FC OVERFLOW; abandoning response");
                self.pending_response = None;
            }
            _ => {
                self.pending_response = Some(pending);
            }
        }
    }

    fn release_pending_frames(&mut self, pending: &mut PendingResponse) {
        let response_id = CanId::new(pending.response_can_id);
        while !pending.buffer.is_empty() {
            if pending.block_size != 0 && pending.frames_sent_in_block == pending.block_size {
                break;
            }
            let take = pending.buffer.len().min(7);
            let mut frame_data = vec![0x20 | (pending.next_seq & 0x0F)];
            frame_data.extend_from_slice(&pending.buffer[..take]);
            while frame_data.len() < 8 {
                frame_data.push(0x55);
            }
            self.response_queue
                .push_back(CanFrame::new(response_id, frame_data));

            pending.buffer.drain(..take);
            pending.next_seq = (pending.next_seq + 1) & 0x0F;
            pending.frames_sent_in_block = pending.frames_sent_in_block.saturating_add(1);
        }
    }

    fn handle_consecutive_frame(&mut self, frame: &CanFrame) {
        let Some(mut pending) = self.pending_request.take() else {
            return;
        };
        if frame.id.id() != pending.can_id || frame.data.len() < 2 {
            self.pending_request = Some(pending);
            return;
        }
        if frame.data[0] & 0x0F != pending.next_seq {
            return;
        }
        let remaining = pending.total_len - pending.buffer.len();
        let take = remaining.min(frame.data.len() - 1).min(7);
        pending.buffer.extend_from_slice(&frame.data[1..1 + take]);
        if pending.buffer.len() >= pending.total_len {
            self.dispatch(pending.can_id, &pending.buffer);
        } else {
            pending.next_seq = (pending.next_seq + 1) & 0x0F;
            self.pending_request = Some(pending);
        }
    }

    fn dispatch(&mut self, request_id: u32, payload: &[u8]) {
        if payload.is_empty() {
            return;
        }
        self.session_idle.insert(request_id, Duration::ZERO);
        self.pending_response = None;
        let response = match self.fault {
            FaultMode::None => self.generate_response(request_id, payload),
            FaultMode::Timeout | FaultMode::BusError => None,
            FaultMode::Negative => Some(Self::negative_response(
                payload[0],
                NRC_CONDITIONS_NOT_CORRECT,
            )),
            FaultMode::Pending => Some(Self::negative_response(payload[0], NRC_RESPONSE_PENDING)),
        };
        if let Some(response) = response {
            let resp_id = Self::response_id_for(CanId::new(request_id));
            self.enqueue_iso_tp(resp_id, &response);
        }
    }

    /// Returns the fault mode currently injected into the emulator.
    pub fn fault(&self) -> FaultMode {
        self.fault
    }

    fn session_of(&self, request_id: u32) -> u8 {
        self.sessions
            .get(&request_id)
            .copied()
            .unwrap_or(DEFAULT_SESSION)
    }

    fn set_session(&mut self, request_id: u32, session: u8) {
        self.sessions.insert(request_id, session);
        self.unlocked.retain(|(id, _)| *id != request_id);
        self.pending_seeds.remove(&request_id);
    }

    fn handle_security_access(&mut self, request_id: u32, payload: &[u8]) -> Option<Vec<u8>> {
        if self.session_of(request_id) != EXTENDED_SESSION {
            return Some(Self::negative_response(
                0x27,
                NRC_SERVICE_NOT_SUPPORTED_IN_SESSION,
            ));
        }
        let sub_function = payload[1];
        if sub_function & 1 == 1 {
            let seed = self.state.rng.gen::<u32>().to_be_bytes().to_vec();
            self.pending_seeds.insert(request_id, seed.clone());
            let mut response = vec![0x67, sub_function];
            response.extend_from_slice(&seed);
            Some(response)
        } else {
            let level = sub_function.saturating_sub(1);
            let Some(seed) = self.pending_seeds.remove(&request_id) else {
                return Some(Self::negative_response(0x27, NRC_REQUEST_SEQUENCE_ERROR));
            };
            let Ok(expected) = seed_key::compute_key(&seed, level) else {
                return Some(Self::negative_response(0x27, NRC_REQUEST_SEQUENCE_ERROR));
            };
            let key_matches = payload.len() >= 2 + expected.len()
                && payload[2..2 + expected.len()] == expected[..];
            if key_matches {
                self.unlocked.insert((request_id, level));
                Some(vec![0x67, sub_function])
            } else {
                Some(Self::negative_response(0x27, NRC_INVALID_KEY))
            }
        }
    }

    fn handle_write(&mut self, request_id: u32, payload: &[u8]) -> Option<Vec<u8>> {
        if self.session_of(request_id) != EXTENDED_SESSION {
            return Some(Self::negative_response(
                0x2E,
                NRC_SERVICE_NOT_SUPPORTED_IN_SESSION,
            ));
        }
        if !self.unlocked.contains(&(request_id, ASBUILT_ACCESS_LEVEL)) {
            return Some(Self::negative_response(0x2E, NRC_SECURITY_ACCESS_DENIED));
        }
        if let Some(limit) = self.config.fail_write_after {
            if self.writes_served >= limit && !self.write_refusal_served {
                self.write_refusal_served = true;
                return Some(Self::negative_response(0x2E, NRC_CONDITIONS_NOT_CORRECT));
            }
        }
        self.writes_served += 1;
        let did = ((payload[1] as u16) << 8) | payload[2] as u16;
        self.written_blocks
            .insert((request_id, did), payload[3..].to_vec());
        if self.config.mangle_write_readback && !self.mangle_consumed {
            self.mangle_armed = true;
        }
        Some(vec![0x6E, payload[1], payload[2]])
    }

    fn negative_response(service: u8, nrc: u8) -> Vec<u8> {
        vec![NEGATIVE_RESPONSE, service, nrc]
    }

    /// Removes and returns the next pending response frame, or `None` if the queue is empty.
    pub fn pop_response(&mut self) -> Option<CanFrame> {
        self.response_queue.pop_front()
    }

    fn response_id_for(request_id: CanId) -> CanId {
        match request_id.id() {
            0x7DF | 0x7E0 => CanId::new(0x7E8),
            0x7E1 => CanId::new(0x7E9),
            0x7E2 => CanId::new(0x7EA),
            0x7E3 => CanId::new(0x7EB),
            0x7E4 => CanId::new(0x7EC),
            0x726 => CanId::new(0x72E),
            0x720 => CanId::new(0x728),
            0x7D0 => CanId::new(0x7D8),
            0x733 => CanId::new(0x73B),
            0x727 => CanId::new(0x72F),
            0x703 => CanId::new(0x70B),
            _ => CanId::new(0x7E8),
        }
    }

    fn pid_bytes(&mut self, pid: u8) -> Vec<u8> {
        match pid {
            0x04 => {
                let load = self.state.jitter(12.0, 3.0).clamp(0.0, 100.0);
                vec![(load * 255.0 / 100.0) as u8]
            }
            0x05 => {
                let temp = self.state.jitter(92.0, 2.0).clamp(-40.0, 215.0);
                vec![(temp + 40.0) as u8]
            }
            0x06 => {
                let stft = self.state.jitter(1.5, 3.0).clamp(-100.0, 99.2);
                vec![((stft * 128.0 / 100.0) + 128.0).clamp(0.0, 255.0) as u8]
            }
            0x07 => {
                let ltft = self.state.jitter(0.8, 1.5).clamp(-100.0, 99.2);
                vec![((ltft * 128.0 / 100.0) + 128.0).clamp(0.0, 255.0) as u8]
            }
            0x08 => {
                let stft = self.state.jitter(2.0, 3.0).clamp(-100.0, 99.2);
                vec![((stft * 128.0 / 100.0) + 128.0).clamp(0.0, 255.0) as u8]
            }
            0x09 => {
                let ltft = self.state.jitter(1.2, 1.5).clamp(-100.0, 99.2);
                vec![((ltft * 128.0 / 100.0) + 128.0).clamp(0.0, 255.0) as u8]
            }
            0x0C => {
                let rpm = self
                    .state
                    .jitter(self.config.rpm, 60.0)
                    .clamp(0.0, 16383.75);
                let raw = (rpm * 4.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0x0D => vec![0x00],
            0x0E => {
                let timing = self.state.jitter(12.0, 3.0).clamp(-64.0, 63.5);
                vec![((timing + 64.0) * 2.0) as u8]
            }
            0x0F => {
                let temp = self.state.jitter(32.0, 4.0).clamp(-40.0, 215.0);
                vec![(temp + 40.0) as u8]
            }
            0x10 => {
                let maf = self.state.jitter(4.0, 1.0).clamp(0.0, 655.35);
                let raw = (maf * 100.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0x11 => {
                let throttle = self.state.jitter(3.0, 2.0).clamp(0.0, 100.0);
                vec![(throttle * 255.0 / 100.0) as u8]
            }
            0x14 => {
                let v = self.state.jitter(0.65, 0.1).clamp(0.0, 1.275);
                vec![(v / 0.005) as u8]
            }
            0x15 => {
                let v = self.state.jitter(0.70, 0.1).clamp(0.0, 1.275);
                vec![(v / 0.005) as u8]
            }
            0x2C => {
                let egr = self.state.jitter(5.0, 3.0).clamp(0.0, 100.0);
                vec![(egr * 255.0 / 100.0) as u8]
            }
            0x2D => {
                let err = self.state.jitter(0.0, 2.0).clamp(-100.0, 99.2);
                vec![((err * 128.0 / 100.0) + 128.0).clamp(0.0, 255.0) as u8]
            }
            0x2F => vec![0xB3],
            0x42 => {
                let v = self
                    .state
                    .jitter(self.config.voltage, 0.15)
                    .clamp(0.0, 65.535);
                let raw = (v * 1000.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0x46 => vec![0x37],
            0x5A => {
                let throttle = self.state.jitter(3.0, 2.0).clamp(0.0, 100.0);
                vec![(throttle * 255.0 / 100.0) as u8]
            }
            0x5C => {
                let temp = self.state.jitter(90.0, 4.0).clamp(-40.0, 215.0);
                vec![(temp + 40.0) as u8]
            }
            0x5E => {
                let rate = self.state.jitter(1.0, 0.3).clamp(0.0, 3276.75);
                let raw = (rate / 0.05) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0x61 => {
                let torque = self.state.jitter(5.0, 5.0).clamp(-125.0, 130.0);
                vec![(torque + 125.0) as u8]
            }
            0x62 => {
                let torque = self.state.jitter(8.0, 5.0).clamp(-125.0, 130.0);
                vec![(torque + 125.0) as u8]
            }
            _ => vec![0x00],
        }
    }

    fn generate_response(&mut self, request_id: u32, payload: &[u8]) -> Option<Vec<u8>> {
        if payload.is_empty() {
            return None;
        }
        match payload[0] {
            0x01 => {
                let mut resp = vec![0x41];
                let pids: Vec<u8> = payload[1..].to_vec();
                for pid in pids {
                    resp.push(pid);
                    let bytes = self.pid_bytes(pid);
                    resp.extend(bytes);
                }
                Some(resp)
            }
            0x02 if payload.len() >= 2 => {
                let mut resp = vec![0x42];
                let pid = payload[1];
                resp.push(pid);
                resp.extend(self.pid_bytes(pid));
                Some(resp)
            }
            0x05 if payload.len() >= 2 => {
                let sensor = payload[1];
                if !(1..=8).contains(&sensor) {
                    return None;
                }
                let mv = self.state.jitter(450.0, 60.0).clamp(0.0, 1200.0) as u16;
                Some(vec![0x45, sensor, (mv >> 8) as u8, (mv & 0xFF) as u8, 0x80])
            }
            0x06 if payload.len() >= 2 => {
                let mid = payload[1];
                let mut resp = vec![0x46, mid];
                for tid in 1..=3u8 {
                    let value = self.state.rng.gen_range(100..=1500);
                    let max = self.state.rng.gen_range(1500..=2500);
                    resp.extend_from_slice(&[
                        tid,
                        0x02,
                        (value >> 8) as u8,
                        (value & 0xFF) as u8,
                        0xFF,
                        0xFF,
                        (max >> 8) as u8,
                        (max & 0xFF) as u8,
                    ]);
                }
                Some(resp)
            }
            0x08 if payload.len() >= 2 => Some(vec![0x48, payload[1]]),
            0x03 => {
                let mut resp = vec![0x43, self.config.stored_dtcs.len() as u8];
                for code in &self.config.stored_dtcs {
                    if let Some(bytes) = crate::config::encode_dtc(code) {
                        resp.extend_from_slice(&bytes);
                    }
                }
                Some(resp)
            }
            0x04 => Some(vec![0x44]),
            0x07 => Some(vec![0x47, 0x00]),
            0x09 if payload.len() >= 2 && payload[1] == 0x02 => {
                let mut resp = vec![0x49, 0x02, 0x01];
                resp.extend_from_slice(self.config.vin.as_bytes());
                Some(resp)
            }
            0x09 if payload.len() >= 2 && payload[1] == 0x04 => {
                let mut calid = b"FORD-KR3T-14C204".to_vec();
                calid.resize(16, 0);
                let mut resp = vec![0x49, 0x04, 0x01];
                resp.extend_from_slice(&calid);
                Some(resp)
            }
            0x09 if payload.len() >= 2 && payload[1] == 0x06 => {
                let mut resp = vec![0x49, 0x06, 0x01];
                resp.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
                Some(resp)
            }
            0x0A => Some(vec![0x4A, 0x00]),
            0x10 if payload.len() >= 2 => {
                self.set_session(request_id, payload[1]);
                Some(vec![0x50, payload[1], 0x00, 0x19, 0x01, 0xF4])
            }
            0x22 if payload.len() >= 3 => {
                let did = ((payload[1] as u16) << 8) | payload[2] as u16;
                let stored = self.written_blocks.get(&(request_id, did)).cloned();
                let data = match stored {
                    Some(data) => {
                        let mut data = data;
                        if self.mangle_armed {
                            self.mangle_armed = false;
                            self.mangle_consumed = true;
                            if let Some(first) = data.first_mut() {
                                *first ^= 0xFF;
                            }
                        }
                        data
                    }
                    None => match request_id {
                        0x7DF | 0x7E0 => self.did_pcm(did),
                        0x7E1 => self.did_tcm(did),
                        0x7E2 => self.did_abs(did),
                        0x7E3 => self.did_rcm(did),
                        0x726 => self.did_bcm(did),
                        0x720 => self.did_ipc(did),
                        0x7D0 => self.did_apim(did),
                        0x733 => self.did_pam(did),
                        0x703 => self.did_hvac(did),
                        _ => vec![0x00; 4],
                    },
                };
                let mut resp = vec![0x62, payload[1], payload[2]];
                resp.extend_from_slice(&data);
                Some(resp)
            }
            0x27 if payload.len() >= 2 => self.handle_security_access(request_id, payload),
            0x2E if payload.len() >= 3 => self.handle_write(request_id, payload),
            0x3E => Some(vec![0x7E, 0x00]),
            _ => None,
        }
    }

    fn did_pcm(&mut self, did: u16) -> Vec<u8> {
        match did {
            0xF190 => self.config.vin.as_bytes().to_vec(),
            0xF191 => b"HU5T-14G370-AA".to_vec(),
            0xF194 => b"HU5T-14G370-AAB".to_vec(),
            0xF18A => b"FORD".to_vec(),
            0xF18B => b"170101".to_vec(),
            0xF18C => b"SIM000001".to_vec(),
            0xE001 => vec![0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00],
            0x1900 => vec![75u8],
            0x1901 => {
                let cyl1: u16 = if self.state.rng.gen_bool(0.05) {
                    self.state.rng.gen_range(1..=3)
                } else {
                    0
                };
                let mut data = Vec::with_capacity(8);
                for count in [cyl1, 0u16, 0u16, 0u16] {
                    data.push((count >> 8) as u8);
                    data.push((count & 0xFF) as u8);
                }
                data
            }
            0xF101 => vec![0x01],
            _ => vec![0x00; 4],
        }
    }

    fn did_tcm(&mut self, did: u16) -> Vec<u8> {
        match did {
            0xDD01 => {
                let temp = self.state.jitter(90.0, 3.0).clamp(-40.0, 215.0);
                vec![(temp + 40.0) as u8]
            }
            0xDD02 => vec![0x00, 0x00],
            0xDD03 => {
                let slip = self.state.jitter(1.0, 0.8).clamp(0.0, 6553.5);
                let raw = (slip * 10.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0xDD04 => {
                let pressure = self.state.jitter(520.0, 40.0).clamp(0.0, 2000.0);
                let raw = pressure as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0xDD05 => vec![0b00_1011],
            0x4001 => self.supply_voltage(),
            0xF101 => vec![0x01],
            0xF194 => b"KR3T-14C204-AB".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    /// Per-module supply voltage on the shared 0x4001 DID.
    fn supply_voltage(&mut self) -> Vec<u8> {
        let v = self
            .state
            .jitter(self.config.voltage, 0.2)
            .clamp(0.0, 65.535);
        let raw = (v * 1000.0) as u16;
        vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
    }

    fn did_abs(&mut self, did: u16) -> Vec<u8> {
        match did {
            0xC001 => {
                let mut data = Vec::with_capacity(8);
                for _ in 0..4 {
                    let raw = (self.state.rng.gen_range(0.0f64..=0.3) * 10.0) as u16;
                    data.push((raw >> 8) as u8);
                    data.push((raw & 0xFF) as u8);
                }
                data
            }
            0xC002 => {
                let yaw = self.state.jitter(0.0, 0.3);
                let lat = self.state.jitter(0.0, 0.02);
                let yaw_raw = (yaw * 10.0) as i16;
                let lat_raw = (lat * 100.0) as i16;
                vec![
                    (yaw_raw >> 8) as u8,
                    (yaw_raw & 0xFF) as u8,
                    (lat_raw >> 8) as u8,
                    (lat_raw & 0xFF) as u8,
                ]
            }
            0x4001 => self.supply_voltage(),
            0xF101 => vec![0x01],
            0xF194 => b"GU5T-2C405-AD".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn did_rcm(&self, did: u16) -> Vec<u8> {
        match did {
            0xD001 => vec![0xFF],
            0xD002 => vec![0x01],
            0x4001 => {
                let v = 14.05;
                let raw = (v * 1000.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0xF101 => vec![0x01],
            0xF194 => b"HS7T-14B321-BA".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn did_bcm(&mut self, did: u16) -> Vec<u8> {
        match did {
            0x0201 => vec![0x23, 0x23],
            0x0701 => vec![0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00],
            0x0702 => vec![0x00, 0x08, 0x01, 0x00, 0x00, 0x02, 0x00, 0x00],
            0x4001 => {
                let v = self.state.jitter(14.1, 0.15).clamp(0.0, 65.535);
                let raw = (v * 1000.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0x4002 => {
                let duty = self.state.jitter(70.0, 5.0).clamp(0.0, 100.0);
                vec![(duty * 255.0 / 100.0) as u8]
            }
            0x4003 => {
                let circuits = self.state.rng.gen_bool(0.02);
                if circuits {
                    vec![0b1011_1111]
                } else {
                    vec![0b1111_1111]
                }
            }
            0x4010 => vec![0x00],
            0xF101 => vec![0x01],
            0xF194 => b"JX7T-14C204-AC".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn did_ipc(&self, did: u16) -> Vec<u8> {
        match did {
            0x0101 => vec![0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00],
            0x0102 => vec![0x80, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00],
            0x0401 => vec![0x08],
            0x4001 => {
                let v = 13.9;
                let raw = (v * 1000.0) as u16;
                vec![(raw >> 8) as u8, (raw & 0xFF) as u8]
            }
            0xF101 => vec![0x01],
            0xF194 => b"GS7T-14C026-AG".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn did_apim(&mut self, did: u16) -> Vec<u8> {
        match did {
            0xA001 => {
                let sats: u8 = self.state.rng.gen_range(8..=12);
                vec![0x01, sats]
            }
            0xA002 => {
                let rssi = self.state.jitter(-68.0, 4.0).clamp(-120.0, 0.0);
                vec![rssi as i8 as u8]
            }
            0xA003 => {
                let devices: u8 = self.state.rng.gen_range(0..=3);
                vec![devices]
            }
            0xA010 => b"3.4.19200\0".to_vec(),
            0x4001 => self.supply_voltage(),
            0xF101 => vec![0x01],
            0xF194 => b"LU5T-14G371-CL".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn did_pam(&mut self, did: u16) -> Vec<u8> {
        match did {
            0xE001 => {
                let mut data = Vec::with_capacity(16);
                for _ in 0..8 {
                    let dist: u16 = self.state.rng.gen_range(200..=500);
                    data.push((dist >> 8) as u8);
                    data.push((dist & 0xFF) as u8);
                }
                data
            }
            0xE002 => vec![0x01],
            0xE003 => {
                let confidence = self.state.jitter(85.0, 8.0).clamp(0.0, 100.0);
                vec![(confidence * 255.0 / 100.0) as u8]
            }
            0x4001 => self.supply_voltage(),
            0xF101 => vec![0x01],
            0xF194 => b"KU5T-14C026-BC".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn did_hvac(&mut self, did: u16) -> Vec<u8> {
        match did {
            0xB001 => {
                let blend_d = self.state.jitter(50.0, 5.0).clamp(0.0, 100.0);
                let blend_p = self.state.jitter(50.0, 5.0).clamp(0.0, 100.0);
                let cabin_d = self.state.jitter(22.0, 1.0).clamp(-40.0, 215.0);
                let cabin_p = self.state.jitter(22.0, 1.0).clamp(-40.0, 215.0);
                vec![
                    (blend_d * 255.0 / 100.0) as u8,
                    (blend_p * 255.0 / 100.0) as u8,
                    (cabin_d + 40.0) as u8,
                    (cabin_p + 40.0) as u8,
                ]
            }
            0xB002 => {
                let evap = self.state.jitter(6.0, 2.0).clamp(-40.0, 215.0);
                let pressure = self.state.jitter(1050.0, 100.0).clamp(0.0, 6553.5);
                let compressor = self.state.jitter(40.0, 8.0).clamp(0.0, 100.0);
                let p_raw = (pressure * 10.0) as u16;
                vec![
                    (evap + 40.0) as u8,
                    (p_raw >> 8) as u8,
                    (p_raw & 0xFF) as u8,
                    (compressor * 255.0 / 100.0) as u8,
                ]
            }
            0xB003 => {
                let blower = self.state.jitter(45.0, 10.0).clamp(0.0, 100.0);
                vec![(blower * 255.0 / 100.0) as u8]
            }
            0x4001 => self.supply_voltage(),
            0xF101 => vec![0x01],
            0xF194 => b"CU5T-14C658-AA".to_vec(),
            _ => vec![0x00; 4],
        }
    }

    fn enqueue_iso_tp(&mut self, response_id: CanId, data: &[u8]) {
        if data.len() <= 7 {
            let mut frame = vec![data.len() as u8];
            frame.extend_from_slice(data);
            while frame.len() < 8 {
                frame.push(0x55);
            }
            self.response_queue
                .push_back(CanFrame::new(response_id, frame));
            return;
        }

        let total = data.len();
        let mut first = vec![0x10 | ((total >> 8) & 0x0F) as u8, (total & 0xFF) as u8];
        first.extend_from_slice(&data[..6]);
        while first.len() < 8 {
            first.push(0x55);
        }
        self.response_queue
            .push_back(CanFrame::new(response_id, first));

        self.pending_response = Some(PendingResponse {
            response_can_id: response_id.id(),
            buffer: data[6..].to_vec(),
            next_seq: 1,
            frames_sent_in_block: 0,
            block_size: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_core::CanId;

    #[test]
    fn responds_to_mode01_rpm_request() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x7DF),
            vec![0x02, 0x01, 0x0C, 0x55, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.id, CanId::new(0x7E8));
        assert_eq!(resp.data[0], 0x04);
        assert_eq!(resp.data[1], 0x41);
        assert_eq!(resp.data[2], 0x0C);
        let raw_rpm = ((resp.data[3] as u16) << 8) | resp.data[4] as u16;
        assert!(
            (2960..=3440).contains(&raw_rpm),
            "RPM raw {raw_rpm} outside expected idle range"
        );
    }

    #[test]
    fn responds_to_mode03_with_no_dtcs() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x7DF),
            vec![0x01, 0x03, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.data[1], 0x43);
        assert_eq!(resp.data[2], 0x00);
    }

    #[test]
    fn responds_to_vin_request_as_multiframe() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x7DF),
            vec![0x02, 0x09, 0x02, 0x55, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let ff = ecu.pop_response().unwrap();
        assert_eq!((ff.data[0] & 0xF0) >> 4, 1);
        let total_len = (((ff.data[0] & 0x0F) as u16) << 8) | ff.data[1] as u16;
        assert_eq!(total_len, 20);
    }

    #[test]
    fn responds_to_bcm_asbuilt_block_01() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x726),
            vec![0x03, 0x22, 0x07, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.id, CanId::new(0x72E));
        assert_eq!(
            (resp.data[0] & 0xF0) >> 4,
            1,
            "should be first frame (multi-frame)"
        );
        let total_len = (((resp.data[0] & 0x0F) as u16) << 8) | resp.data[1] as u16;
        assert_eq!(total_len, 11);
    }

    #[test]
    fn responds_to_ipc_asbuilt_block_01() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x720),
            vec![0x03, 0x22, 0x01, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.id, CanId::new(0x728));
        assert_eq!(
            (resp.data[0] & 0xF0) >> 4,
            1,
            "should be first frame (multi-frame)"
        );
        let total_len = (((resp.data[0] & 0x0F) as u16) << 8) | resp.data[1] as u16;
        assert_eq!(total_len, 11);
    }

    #[test]
    fn flow_control_does_not_enqueue_response() {
        let mut ecu = SimulatedEcu::new();
        let fc = CanFrame::new(
            CanId::new(0x7DF),
            vec![0x30, 0x00, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&fc);
        assert!(ecu.pop_response().is_none());
    }

    #[test]
    fn responds_to_tcm_fluid_temp() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x7E1),
            vec![0x03, 0x22, 0xDD, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.id, CanId::new(0x7E9));
        assert_eq!(resp.data[1], 0x62);
        assert_eq!(resp.data[2], 0xDD);
        assert_eq!(resp.data[3], 0x01);
        let raw_temp = resp.data[4] as f64 - 40.0;
        assert!((80.0..=100.0).contains(&raw_temp));
    }

    #[test]
    fn responds_to_abs_wheel_speeds() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x7E2),
            vec![0x03, 0x22, 0xC0, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let ff = ecu.pop_response().unwrap();
        assert_eq!(resp_id_from_first_frame(&ff), 0x7EA);
        assert_eq!((ff.data[0] & 0xF0) >> 4, 1, "should be multi-frame");
        let total_len = (((ff.data[0] & 0x0F) as u16) << 8) | ff.data[1] as u16;
        assert_eq!(total_len, 11); // 3 header + 8 data bytes
    }

    #[test]
    fn responds_to_pam_sensors() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x733),
            vec![0x03, 0x22, 0xE0, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let ff = ecu.pop_response().unwrap();
        assert_eq!(resp_id_from_first_frame(&ff), 0x73B);
        let total_len = (((ff.data[0] & 0x0F) as u16) << 8) | ff.data[1] as u16;
        assert_eq!(total_len, 19); // 3 header + 16 sensor bytes
    }

    #[test]
    fn responds_to_hvac_heartbeat() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x703),
            vec![0x03, 0x22, 0xF1, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.id, CanId::new(0x70B));
        assert_eq!(resp.data[1], 0x62);
        assert_eq!(resp.data[4], 0x01);
    }

    #[test]
    fn responds_to_bcm_tpms_pressures() {
        let mut ecu = SimulatedEcu::new();
        let req = CanFrame::new(
            CanId::new(0x726),
            vec![0x03, 0x22, 0x02, 0x01, 0x55, 0x55, 0x55, 0x55],
        );
        ecu.process_frame(&req);
        let resp = ecu.pop_response().unwrap();
        assert_eq!(resp.id, CanId::new(0x72E));
        assert_eq!(resp.data[1], 0x62);
        assert_eq!(resp.data[2], 0x02);
        assert_eq!(resp.data[3], 0x01);
        assert_eq!(resp.data[4], 0x23);
        assert_eq!(resp.data[5], 0x23);
    }

    #[test]
    fn reassembles_multiframe_obd_request() {
        let mut ecu = SimulatedEcu::new();
        let pids = [0x0C, 0x0D, 0x05, 0x0F, 0x10, 0x11, 0x2F, 0x42, 0x46];
        let mut payload = vec![0x01];
        payload.extend_from_slice(&pids);

        let mut first = vec![0x10, payload.len() as u8];
        first.extend_from_slice(&payload[..6]);
        ecu.process_frame(&CanFrame::new(CanId::new(0x7DF), first));

        let mut second = vec![0x21];
        second.extend_from_slice(&payload[6..]);
        while second.len() < 8 {
            second.push(0x55);
        }
        ecu.process_frame(&CanFrame::new(CanId::new(0x7DF), second));

        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response[0], 0x41);
        let mut offset = 1;
        for pid in pids {
            assert_eq!(response[offset], pid);
            offset += 1 + expected_pid_len(pid);
        }
        assert_eq!(offset, response.len());
    }

    #[test]
    fn ignores_consecutive_frame_without_first_frame() {
        let mut ecu = SimulatedEcu::new();
        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7DF),
            vec![0x21, 0x01, 0x0C, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));
        assert!(ecu.pop_response().is_none());
    }

    #[test]
    fn rejects_first_frame_with_length_below_eight() {
        let mut ecu = SimulatedEcu::new();
        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7DF),
            vec![0x10, 0x07, 0x01, 0x0C, 0x55, 0x55, 0x55, 0x55],
        ));
        assert!(ecu.pop_response().is_none());

        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7DF),
            vec![0x21, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));
        assert!(ecu.pop_response().is_none());
    }

    #[test]
    fn ignores_first_frame_with_short_data() {
        let mut ecu = SimulatedEcu::new();
        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7DF),
            vec![0x10, 0x0A, 0x01, 0x0C, 0x55, 0x55, 0x55],
        ));
        assert!(ecu.pop_response().is_none());
    }

    #[test]
    fn drops_request_on_sequence_mismatch() {
        let mut ecu = SimulatedEcu::new();
        let mut first = vec![0x10, 0x0A];
        first.extend_from_slice(&[0x01, 0x0C, 0x0D, 0x05, 0x0F, 0x10]);
        ecu.process_frame(&CanFrame::new(CanId::new(0x7DF), first));

        let mut wrong = vec![0x22];
        wrong.extend_from_slice(&[0x11, 0x2F, 0x42, 0x46]);
        while wrong.len() < 8 {
            wrong.push(0x55);
        }
        ecu.process_frame(&CanFrame::new(CanId::new(0x7DF), wrong));

        let fc = ecu
            .pop_response()
            .expect("flow control for accepted first frame");
        assert_eq!((fc.data[0] & 0xF0) >> 4, 3);
        assert!(ecu.pop_response().is_none(), "request was dropped");

        let mut correct = vec![0x21];
        correct.extend_from_slice(&[0x11, 0x2F, 0x42, 0x46]);
        while correct.len() < 8 {
            correct.push(0x55);
        }
        ecu.process_frame(&CanFrame::new(CanId::new(0x7DF), correct));
        assert!(ecu.pop_response().is_none());
    }

    #[test]
    fn sends_flow_control_for_multiframe_request() {
        let mut ecu = SimulatedEcu::new();
        let mut first = vec![0x10, 0x0A];
        first.extend_from_slice(&[0x01, 0x0C, 0x0D, 0x05, 0x0F, 0x10]);
        ecu.process_frame(&CanFrame::new(CanId::new(0x726), first));

        let fc = ecu.pop_response().unwrap();
        assert_eq!(fc.id, CanId::new(0x72E), "FC goes out on the response ID");
        assert_eq!((fc.data[0] & 0xF0) >> 4, 3, "FC PCI type");
        assert_eq!(fc.data[0] & 0x0F, 0, "ContinueToSend status");
        assert_eq!(fc.data[1], 0, "block size 0 (send all)");
        assert_eq!(fc.data[2], 0, "STmin 0");
    }

    #[test]
    fn holds_consecutive_response_frames_until_flow_control() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7E0, &[0x22, 0xF1, 0x90]);

        let ff = ecu.pop_response().unwrap();
        assert_eq!((ff.data[0] & 0xF0) >> 4, 1, "response first frame");
        assert!(
            ecu.pop_response().is_none(),
            "consecutive frames must wait for the tester's FC"
        );

        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7E0),
            vec![0x30, 0x00, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));

        let mut payload = ff.data[2..8].to_vec();
        while let Some(cf) = ecu.pop_response() {
            payload.extend_from_slice(&cf.data[1..]);
        }
        payload.truncate(20);
        assert_eq!(payload[..3], [0x62, 0xF1, 0x90]);
        assert_eq!(&payload[3..], b"1FA6P8TH5H5123456");
    }

    #[test]
    fn consecutive_frames_respect_block_size() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7E0, &[0x22, 0xF1, 0x90]);
        let ff = ecu.pop_response().unwrap();
        let mut payload = ff.data[2..8].to_vec();

        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7E0),
            vec![0x30, 0x01, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));
        let first_cf = ecu.pop_response().unwrap();
        assert_eq!((first_cf.data[0] & 0xF0) >> 4, 2);
        payload.extend_from_slice(&first_cf.data[1..]);
        assert!(
            ecu.pop_response().is_none(),
            "block size 1 stops the stream"
        );

        ecu.process_frame(&CanFrame::new(
            CanId::new(0x7E0),
            vec![0x30, 0x00, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));
        while let Some(cf) = ecu.pop_response() {
            payload.extend_from_slice(&cf.data[1..]);
        }
        payload.truncate(20);
        assert_eq!(payload[..3], [0x62, 0xF1, 0x90]);
        assert_eq!(&payload[3..], b"1FA6P8TH5H5123456");
    }

    #[test]
    fn session_survives_tester_present_refresh() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);

        for _ in 0..4 {
            ecu.tick(Duration::from_secs(2));
            send_request(&mut ecu, 0x726, &[0x3E, 0x00]);
            assert_eq!(drain_iso_tp(&mut ecu, 0x726), vec![0x7E, 0x00]);
        }

        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        let response = drain_iso_tp(&mut ecu, 0x726);
        assert_eq!(response[..2], [0x67, ASBUILT_ACCESS_LEVEL]);
    }

    #[test]
    fn session_expires_after_s3_timeout() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);

        ecu.tick(Duration::from_secs(2));
        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726)[..2],
            [0x67, ASBUILT_ACCESS_LEVEL]
        );

        ecu.tick(Duration::from_secs(5));

        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![
                NEGATIVE_RESPONSE,
                0x27,
                NRC_SERVICE_NOT_SUPPORTED_IN_SESSION
            ]
        );
    }

    #[test]
    fn security_access_unlocks_multiframe_write_and_readback() {
        let mut ecu = SimulatedEcu::new();

        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        assert_eq!(drain_iso_tp(&mut ecu, 0x726)[..2], [0x50, EXTENDED_SESSION]);

        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        let seed_response = drain_iso_tp(&mut ecu, 0x726);
        assert_eq!(seed_response[..2], [0x67, ASBUILT_ACCESS_LEVEL]);
        let key = seed_key::compute_key(&seed_response[2..], ASBUILT_ACCESS_LEVEL).unwrap();

        let mut key_request = vec![0x27, ASBUILT_ACCESS_LEVEL + 1];
        key_request.extend_from_slice(&key);
        send_request(&mut ecu, 0x726, &key_request);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![0x67, ASBUILT_ACCESS_LEVEL + 1]
        );

        let data = [0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00];
        let mut write_request = vec![0x2E, 0x07, 0x01];
        write_request.extend_from_slice(&data);
        send_request(&mut ecu, 0x726, &write_request);
        assert_eq!(drain_iso_tp(&mut ecu, 0x726), vec![0x6E, 0x07, 0x01]);

        send_request(&mut ecu, 0x726, &[0x22, 0x07, 0x01]);
        let readback = drain_iso_tp(&mut ecu, 0x726);
        assert_eq!(readback[..3], [0x62, 0x07, 0x01]);
        assert_eq!(readback[3..], data);
    }

    #[test]
    fn security_access_requires_extended_session() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![
                NEGATIVE_RESPONSE,
                0x27,
                NRC_SERVICE_NOT_SUPPORTED_IN_SESSION
            ]
        );
    }

    #[test]
    fn write_requires_extended_session() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x2E, 0x07, 0x01, 0x00]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![
                NEGATIVE_RESPONSE,
                0x2E,
                NRC_SERVICE_NOT_SUPPORTED_IN_SESSION
            ]
        );
    }

    #[test]
    fn write_requires_security_access() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);
        send_request(&mut ecu, 0x726, &[0x2E, 0x07, 0x01, 0x00]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![NEGATIVE_RESPONSE, 0x2E, NRC_SECURITY_ACCESS_DENIED]
        );
    }

    #[test]
    fn rejects_wrong_key() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);
        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        let seed_response = drain_iso_tp(&mut ecu, 0x726);
        let mut key = seed_key::compute_key(&seed_response[2..], ASBUILT_ACCESS_LEVEL).unwrap();
        key[0] ^= 0xFF;

        let mut key_request = vec![0x27, ASBUILT_ACCESS_LEVEL + 1];
        key_request.extend_from_slice(&key);
        send_request(&mut ecu, 0x726, &key_request);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![NEGATIVE_RESPONSE, 0x27, NRC_INVALID_KEY]
        );
    }

    #[test]
    fn session_change_resets_security_access() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);
        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        let seed_response = drain_iso_tp(&mut ecu, 0x726);
        let key = seed_key::compute_key(&seed_response[2..], ASBUILT_ACCESS_LEVEL).unwrap();
        let mut key_request = vec![0x27, ASBUILT_ACCESS_LEVEL + 1];
        key_request.extend_from_slice(&key);
        send_request(&mut ecu, 0x726, &key_request);
        drain_iso_tp(&mut ecu, 0x726);

        send_request(&mut ecu, 0x726, &[0x10, DEFAULT_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);

        send_request(&mut ecu, 0x726, &[0x2E, 0x07, 0x01, 0x00]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![NEGATIVE_RESPONSE, 0x2E, NRC_SECURITY_ACCESS_DENIED]
        );
    }

    #[test]
    fn mode03_reports_configured_dtcs() {
        let config = SimConfig {
            stored_dtcs: vec!["U0100".to_string()],
            ..SimConfig::default()
        };
        let mut ecu = SimulatedEcu::with_config(FaultMode::None, config);
        send_request(&mut ecu, 0x7DF, &[0x03]);
        assert_eq!(drain_iso_tp(&mut ecu, 0x7DF), vec![0x43, 0x01, 0xC1, 0x00]);
    }

    #[test]
    fn mode03_without_dtcs_is_unchanged() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7DF, &[0x03]);
        assert_eq!(drain_iso_tp(&mut ecu, 0x7DF), vec![0x43, 0x00]);
    }

    #[test]
    fn rejects_invalid_dtc_codes() {
        let config = SimConfig {
            stored_dtcs: vec!["X0100".to_string()],
            ..SimConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn mangles_only_the_first_read_back_after_a_write() {
        let config = SimConfig {
            mangle_write_readback: true,
            ..SimConfig::default()
        };
        let mut ecu = SimulatedEcu::with_config(FaultMode::None, config);

        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        drain_iso_tp(&mut ecu, 0x726);
        send_request(&mut ecu, 0x726, &[0x27, ASBUILT_ACCESS_LEVEL]);
        let seed_response = drain_iso_tp(&mut ecu, 0x726);
        let key = seed_key::compute_key(&seed_response[2..], ASBUILT_ACCESS_LEVEL).unwrap();
        let mut key_request = vec![0x27, ASBUILT_ACCESS_LEVEL + 1];
        key_request.extend_from_slice(&key);
        send_request(&mut ecu, 0x726, &key_request);
        drain_iso_tp(&mut ecu, 0x726);

        let new_data = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let mut write_request = vec![0x2E, 0x07, 0x01];
        write_request.extend_from_slice(&new_data);
        send_request(&mut ecu, 0x726, &write_request);
        assert_eq!(drain_iso_tp(&mut ecu, 0x726), vec![0x6E, 0x07, 0x01]);

        send_request(&mut ecu, 0x726, &[0x22, 0x07, 0x01]);
        let first_read = drain_iso_tp(&mut ecu, 0x726);
        assert_eq!(&first_read[3..], &[new_data[0] ^ 0xFF, 2, 3, 4, 5, 6, 7, 8]);

        send_request(&mut ecu, 0x726, &[0x22, 0x07, 0x01]);
        let second_read = drain_iso_tp(&mut ecu, 0x726);
        assert_eq!(&second_read[3..], &new_data);
    }

    #[test]
    fn responds_to_freeze_frame_request() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7DF, &[0x02, 0x0C]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response[..2], [0x42, 0x0C]);
        assert_eq!(response.len(), 4, "PID + 2 RPM data bytes");
    }

    #[test]
    fn responds_to_o2_sensor_request() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7DF, &[0x05, 0x01]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response[..2], [0x45, 0x01]);
        assert_eq!(response.len(), 5);
    }

    #[test]
    fn responds_to_monitoring_request_with_three_results() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7DF, &[0x06, 0x21]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response[..2], [0x46, 0x21]);
        assert_eq!(response.len(), 2 + 3 * 8);
    }

    #[test]
    fn responds_to_control_operation_with_tid_echo() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7DF, &[0x08, 0x01, 0x02]);
        assert_eq!(drain_iso_tp(&mut ecu, 0x7DF), vec![0x48, 0x01]);
    }

    #[test]
    fn responds_to_calid_and_cvn_requests() {
        let mut ecu = SimulatedEcu::new();
        send_request(&mut ecu, 0x7DF, &[0x09, 0x04]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response[..3], [0x49, 0x04, 0x01]);
        assert_eq!(&response[3..], b"FORD-KR3T-14C204");

        send_request(&mut ecu, 0x7DF, &[0x09, 0x06]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response, vec![0x49, 0x06, 0x01, 0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[test]
    fn fault_timeout_drops_response() {
        let mut ecu = SimulatedEcu::with_fault(FaultMode::Timeout);
        send_request(&mut ecu, 0x7DF, &[0x01, 0x0C]);
        assert!(ecu.pop_response().is_none());
    }

    #[test]
    fn fault_negative_returns_conditions_not_correct() {
        let mut ecu = SimulatedEcu::with_fault(FaultMode::Negative);
        send_request(&mut ecu, 0x726, &[0x10, EXTENDED_SESSION]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![NEGATIVE_RESPONSE, 0x10, NRC_CONDITIONS_NOT_CORRECT]
        );
    }

    #[test]
    fn fault_pending_returns_response_pending() {
        let mut ecu = SimulatedEcu::with_fault(FaultMode::Pending);
        send_request(&mut ecu, 0x726, &[0x22, 0xF1, 0x90]);
        assert_eq!(
            drain_iso_tp(&mut ecu, 0x726),
            vec![NEGATIVE_RESPONSE, 0x22, NRC_RESPONSE_PENDING]
        );
    }

    #[test]
    fn config_overrides_rpm_and_voltage() {
        let config = SimConfig {
            rpm: 3000.0,
            voltage: 13.0,
            ..SimConfig::default()
        };
        let mut ecu = SimulatedEcu::with_config(FaultMode::None, config);
        send_request(&mut ecu, 0x7DF, &[0x01, 0x0C, 0x42]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);

        assert_eq!(response[0], 0x41);
        assert_eq!(response[1], 0x0C);
        let rpm = u16::from_be_bytes([response[2], response[3]]) as f64 / 4.0;
        assert!((rpm - 3000.0).abs() <= 60.0, "unexpected rpm: {rpm}");

        assert_eq!(response[4], 0x42);
        let voltage = u16::from_be_bytes([response[5], response[6]]) as f64 / 1000.0;
        assert!(
            (voltage - 13.0).abs() <= 0.15,
            "unexpected voltage: {voltage}"
        );
    }

    #[test]
    fn config_overrides_vin() {
        let config = SimConfig {
            vin: "3FA6P0H7XHR123456".to_string(),
            ..SimConfig::default()
        };
        let mut ecu = SimulatedEcu::with_config(FaultMode::None, config);
        send_request(&mut ecu, 0x7DF, &[0x09, 0x02]);
        let response = drain_iso_tp(&mut ecu, 0x7DF);
        assert_eq!(response[..3], [0x49, 0x02, 0x01]);
        assert_eq!(&response[3..], b"3FA6P0H7XHR123456");
    }

    #[test]
    fn replay_fixtures() {
        let fixtures = [
            include_str!("../../../tests/fixtures/obd_reads.trace"),
            include_str!("../../../tests/fixtures/bcm_asbuilt.trace"),
            include_str!("../../../tests/fixtures/uds_reads.trace"),
        ];

        for fixture in fixtures {
            let mut ecu = SimulatedEcu::new();
            let mut last_request_id = 0u32;
            for line in fixture.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let mut parts = line.split_whitespace();
                match parts.next() {
                    Some("REQ") => {
                        let id = u32::from_str_radix(parts.next().unwrap(), 16).unwrap();
                        let payload = hex::decode(parts.next().unwrap()).unwrap();
                        send_request(&mut ecu, id, &payload);
                        last_request_id = id;
                    }
                    Some("RESP") => {
                        let expected = hex::decode(parts.next().unwrap()).unwrap();
                        let actual = drain_iso_tp(&mut ecu, last_request_id);
                        assert_eq!(actual, expected, "fixture line: {line}");
                    }
                    other => panic!("unexpected fixture line ({other:?}): {line}"),
                }
            }
        }
    }

    fn send_request(ecu: &mut SimulatedEcu, can_id: u32, payload: &[u8]) {
        if payload.len() <= 7 {
            let mut frame = vec![payload.len() as u8];
            frame.extend_from_slice(payload);
            while frame.len() < 8 {
                frame.push(0x55);
            }
            ecu.process_frame(&CanFrame::new(CanId::new(can_id), frame));
            return;
        }

        let mut first = vec![
            0x10 | ((payload.len() >> 8) & 0x0F) as u8,
            (payload.len() & 0xFF) as u8,
        ];
        first.extend_from_slice(&payload[..6]);
        ecu.process_frame(&CanFrame::new(CanId::new(can_id), first));

        let mut offset = 6;
        let mut seq = 1u8;
        while offset < payload.len() {
            let end = (offset + 7).min(payload.len());
            let mut frame = vec![0x20 | (seq & 0x0F)];
            frame.extend_from_slice(&payload[offset..end]);
            while frame.len() < 8 {
                frame.push(0x55);
            }
            ecu.process_frame(&CanFrame::new(CanId::new(can_id), frame));
            offset = end;
            seq = (seq + 1) & 0x0F;
        }
    }

    fn expected_pid_len(pid: u8) -> usize {
        match pid {
            0x0C | 0x10 | 0x42 => 2,
            _ => 1,
        }
    }

    fn drain_iso_tp(ecu: &mut SimulatedEcu, request_can_id: u32) -> Vec<u8> {
        let first = loop {
            let frame = ecu.pop_response().expect("response frame");
            if (frame.data[0] & 0xF0) >> 4 == 3 {
                continue;
            }
            break frame;
        };
        let pci = (first.data[0] & 0xF0) >> 4;
        if pci == 0 {
            let len = (first.data[0] & 0x0F) as usize;
            return first.data[1..=len].to_vec();
        }
        assert_eq!(pci, 1, "expected first frame");
        let total = (((first.data[0] & 0x0F) as usize) << 8) | first.data[1] as usize;
        let mut payload = first.data[2..8].to_vec();

        ecu.process_frame(&CanFrame::new(
            CanId::new(request_can_id),
            vec![0x30, 0x00, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55],
        ));
        while payload.len() < total {
            let cf = ecu.pop_response().expect("consecutive frame");
            payload.extend_from_slice(&cf.data[1..]);
        }
        payload.truncate(total);
        payload
    }

    fn resp_id_from_first_frame(frame: &CanFrame) -> u32 {
        frame.id.id()
    }
}
