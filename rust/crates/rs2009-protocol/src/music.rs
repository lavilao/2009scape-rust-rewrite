//! The rev-530 music format: packed MIDI tracks from cache index 6.
//!
//! The 530-era "music" files are neither raw MIDI nor the OSRS synth
//! engine: they are **delta-packed standard MIDI** (the format RuneLite's
//! `TrackLoader` reverses — the same packed layout the Java client's
//! `Class37`-family unpacks before feeding `javax.sound.midi`).
//!
//! Packed layout:
//! * per track: a stream of opcode bytes (low nibble = event type, high
//!   nibble = channel XOR increment), terminated by `0x07`
//! * then one varint delta-time stream shared by all events
//! * then one byte-array per parameter, in a fixed order (see the
//!   `Cursor` positions below)
//! * last 3 bytes: `tracks (u8)`, `division (u16 BE)`
//!
//! [`decode_track`] rebuilds a standard MIDI file (SMF `MThd` + `MTrk`)
//! that any sequencer can play.
//!
//! Event opcodes (low nibble):
//! 0 note on · 1 note off · 2 control change · 3 pitch wheel ·
//! 4 channel aftertouch · 5 key aftertouch · 6 program change ·
//! 7 end of track · 23 tempo (meta 0x51)

/// A decoded standard MIDI file (SMF).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFile {
    /// Number of tracks.
    pub tracks: u16,
    /// Ticks per quarter note.
    pub division: u16,
    /// The full SMF bytes: `MThd` + `MTrk` chunks.
    pub bytes: Vec<u8>,
}

/// Reads the RS2 varint (7 bits per byte, MSB set = continue).
fn get_varint(data: &[u8], pos: &mut usize) -> u32 {
    let mut value = 0u32;
    for _ in 0..5 {
        let Some(&b) = data.get(*pos) else {
            return value;
        };
        *pos += 1;
        value = (value << 7) | (b & 0x7F) as u32;
        if b & 0x80 == 0 {
            return value;
        }
    }
    value
}

/// Writes a MIDI varint.
fn put_varint(out: &mut Vec<u8>, mut value: u32) {
    let mut tmp = [0u8; 5];
    let mut len = 0;
    tmp[len] = (value & 0x7F) as u8;
    len += 1;
    value >>= 7;
    while value > 0 {
        tmp[len] = ((value & 0x7F) | 0x80) as u8;
        len += 1;
        value >>= 7;
    }
    for i in (0..len).rev() {
        out.push(tmp[i]);
    }
}

/// How many parameter bytes each controller consumes (upstream reuses
/// the program-change counter for bank selects — quirk kept faithfully).
#[derive(Default)]
struct CtrlTally {
    mod_wheel: usize,  // ctrl 1
    volume: usize,     // ctrl 7
    pan: usize,        // ctrl 10
    expression: usize, // ctrl 33
    effect: usize,     // ctrl 39
    effect2: usize,    // ctrl 42
    nrpn: usize,       // ctrl 99
    rpn2: usize,       // ctrl 98
    rpn: usize,        // ctrl 101
    nrpn2: usize,      // ctrl 100
    misc: usize,       // 64/65/120/121/123
    other: usize,      // anything else
    bank: usize,       // 0/32 → routed to the program array
}

impl CtrlTally {
    fn tally(&mut self, ctrl: usize) {
        match ctrl {
            0 | 32 => self.bank += 1,
            1 => self.mod_wheel += 1,
            7 => self.volume += 1,
            33 => self.expression += 1,
            39 => self.effect += 1,
            10 => self.pan += 1,
            42 => self.effect2 += 1,
            99 => self.nrpn += 1,
            98 => self.rpn2 += 1,
            101 => self.rpn += 1,
            100 => self.nrpn2 += 1,
            64 | 65 | 120 | 121 | 123 => self.misc += 1,
            _ => self.other += 1,
        }
    }
}

/// Decodes one packed music file from cache index 6 into a standard MIDI
/// file. Faithful port of RuneLite's `TrackLoader` / OpenRS `Track`.
pub fn decode_track(data: &[u8]) -> Result<MidiFile, String> {
    if data.len() < 8 {
        return Err("music file too short".into());
    }
    // tail: tracks + division
    let tail = data.len() - 3;
    let tracks = data[tail] as usize;
    let division = u16::from_be_bytes([data[tail + 1], data[tail + 2]]);
    if tracks == 0 || tracks > 64 {
        return Err(format!("implausible track count {tracks}"));
    }

    // ---- pass 1: count the events -------------------------------------
    let (mut note_ons, mut note_offs) = (0usize, 0usize);
    let (mut tempos, mut ctrl_changes) = (0usize, 0usize);
    let (mut wheels, mut chnl_afters, mut key_afters) = (0usize, 0usize, 0usize);
    let mut progm_changes = 0usize;
    let mut pos = 0usize;
    for _ in 0..tracks {
        let mut last: i32 = -1;
        loop {
            let Some(&op) = data.get(pos) else {
                return Err("truncated opcode stream".into());
            };
            pos += 1;
            if op as i32 != last {
                // a status byte will be re-inserted (buffer sizing only)
            }
            last = (op & 0x0F) as i32;
            match op {
                7 => break,
                23 => tempos += 1,
                _ => match op & 0x0F {
                    0 => note_ons += 1,
                    1 => note_offs += 1,
                    2 => ctrl_changes += 1,
                    3 => wheels += 1,
                    4 => chnl_afters += 1,
                    5 => key_afters += 1,
                    6 => progm_changes += 1,
                    _ => return Err(format!("bad event opcode {op}")),
                },
            }
        }
    }

    // the delta-time varint stream follows, one per event
    let deltas_start = pos;
    let total_events = tracks
        + tempos
        + note_ons
        + note_offs
        + ctrl_changes
        + wheels
        + chnl_afters
        + key_afters
        + progm_changes;
    for _ in 0..total_events {
        get_varint(data, &mut pos);
    }
    if pos > data.len() {
        return Err("truncated delta stream".into());
    }

    // ---- pass 1b: the controller array + parameter cursor table ---------
    // cursor 15: controller deltas (also feeds bank counting); the EMIT
    // pass re-reads them, so keep the array START (the census advances its
    // own copy)
    let ctrl_start = pos;
    let mut cursor_ctrl = pos;
    let mut running_ctrl = 0usize;
    let mut tally = CtrlTally::default();
    for _ in 0..ctrl_changes {
        let Some(&b) = data.get(cursor_ctrl) else {
            return Err("truncated controller array".into());
        };
        cursor_ctrl += 1;
        running_ctrl = (running_ctrl + (b as usize & 0x7F)) & 0x7F;
        tally.tally(running_ctrl);
        if running_ctrl == 0 || running_ctrl == 32 {
            progm_changes += 1; // bank selects share the program array
        }
    }

    // the parameter arrays, in the exact packed order
    let mut c = cursor_ctrl;
    let skip = |c: &mut usize, n: usize| {
        let start = *c;
        *c += n;
        start
    };
    let a_misc = skip(&mut c, tally.misc);
    let a_key_after = skip(&mut c, key_afters);
    let a_chnl_after = skip(&mut c, chnl_afters);
    let a_wheel_lo = skip(&mut c, wheels);
    let a_mod = skip(&mut c, tally.mod_wheel);
    let a_volume = skip(&mut c, tally.volume);
    let a_pan = skip(&mut c, tally.pan);
    let a_pitch = skip(&mut c, note_ons + note_offs + key_afters);
    let a_on_vel = skip(&mut c, note_ons);
    let a_other = skip(&mut c, tally.other);
    let a_off_vel = skip(&mut c, note_offs);
    let a_expression = skip(&mut c, tally.expression);
    let a_effect = skip(&mut c, tally.effect);
    let a_effect2 = skip(&mut c, tally.effect2);
    let a_bank = skip(&mut c, progm_changes);
    let a_wheel_hi = skip(&mut c, wheels);
    let a_nrpn = skip(&mut c, tally.nrpn);
    let a_rpn2 = skip(&mut c, tally.rpn2);
    let a_rpn = skip(&mut c, tally.rpn);
    let a_nrpn2 = skip(&mut c, tally.nrpn2);
    let a_tempo = skip(&mut c, tempos * 3);
    if a_tempo > data.len() {
        return Err("parameter arrays run past the file".into());
    }

    // ---- pass 2: emit standard MIDI ------------------------------------
    let mut out = Vec::with_capacity(data.len() + 512);
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&[0, 0, 0, 6]);
    out.extend_from_slice(&[0, u8::from(tracks > 1)]);
    out.extend_from_slice(&(tracks as u16).to_be_bytes());
    out.extend_from_slice(&division.to_be_bytes());

    let mut op_pos = 0usize; // opcodes are the leading bytes
    let mut delta_pos = deltas_start;
    let mut channel = 0u8;
    let mut pitch = 0i32;
    let mut on_vel = 0i32;
    let mut off_vel = 0i32;
    let mut chnl_pressure = 0i32;
    let mut key_pressure = 0i32;
    let mut wheel = 0i32;
    let mut ctrl_values = [0i32; 128];
    let mut cu = Cursors {
        ctrl: ctrl_start,
        misc: a_misc,
        key_after: a_key_after,
        chnl_after: a_chnl_after,
        wheel_lo: a_wheel_lo,
        wheel_hi: a_wheel_hi,
        mod_: a_mod,
        volume: a_volume,
        pan: a_pan,
        pitch: a_pitch,
        on_vel: a_on_vel,
        other: a_other,
        off_vel: a_off_vel,
        expression: a_expression,
        effect: a_effect,
        effect2: a_effect2,
        bank: a_bank,
        nrpn: a_nrpn,
        rpn2: a_rpn2,
        rpn: a_rpn,
        nrpn2: a_nrpn2,
        tempo: a_tempo,
        running_ctrl: 0,
    };

    if std::env::var("MUSIC_DEBUG").is_ok() {
        eprintln!(
            "tracks={tracks} division={division} tempo={tempos} ctrl={ctrl_changes} on={note_ons} off={note_offs} wheel={wheels} chnlat={chnl_afters} keyat={key_afters} prog={progm_changes}");
        eprintln!(
            "arrays: misc@{a_misc} key@{a_key_after} chnl@{a_chnl_after} wheel_lo@{a_wheel_lo} mod@{a_mod} vol@{a_volume} pan@{a_pan} pitch@{a_pitch} onvel@{a_on_vel} other@{a_other} offvel@{a_off_vel} exp@{a_expression} eff@{a_effect} eff2@{a_effect2} bank@{a_bank} wheel_hi@{a_wheel_hi} nrpn@{a_nrpn} rpn2@{a_rpn2} rpn@{a_rpn} nrpn2@{a_nrpn2} tempo@{a_tempo} end@{end}",
            end = a_tempo + tempos * 3
        );
    }
    for _ in 0..tracks {
        out.extend_from_slice(b"MTrk");
        let len_mark = out.len();
        out.extend_from_slice(&[0, 0, 0, 0]);
        let data_start = out.len();
        let mut last: i32 = -1;
        loop {
            let delta = get_varint(data, &mut delta_pos);
            put_varint(&mut out, delta);
            let Some(&op) = data.get(op_pos) else {
                return Err("truncated opcodes".into());
            };
            op_pos += 1;
            let new_status = op as i32 != last;
            last = (op & 0x0F) as i32;
            if op == 7 {
                // end of track (always a full meta event: the client's
                // running-status conditional would produce broken MIDI)
                out.extend_from_slice(&[0xFF, 0x2F, 0x00]);
                let len = (out.len() - data_start) as u32;
                out[len_mark..len_mark + 4].copy_from_slice(&len.to_be_bytes());
                break;
            }
            if op == 23 {
                // tempo: meta 0x51, 3 bytes
                out.extend_from_slice(&[0xFF, 0x51, 0x03]);
                for _ in 0..3 {
                    let Some(&t) = data.get(cu.tempo) else {
                        return Err("tempo array out of range".into());
                    };
                    out.push(t);
                    cu.tempo += 1;
                }
                continue;
            }
            channel ^= op >> 4;
            // parameter bytes are SIGNED deltas (Java byte semantics)
            let read = |cur: &mut usize| -> Result<i32, String> {
                let Some(&v) = data.get(*cur) else {
                    return Err("parameter array out of range".into());
                };
                *cur += 1;
                Ok(v as i8 as i32)
            };
            match op & 0x0F {
                0 => {
                    // note on
                    if new_status {
                        out.push(0x90 + channel);
                    }
                    pitch += read(&mut cu.pitch)?;
                    on_vel += read(&mut cu.on_vel)?;
                    out.push((pitch & 0x7F) as u8);
                    out.push((on_vel & 0x7F) as u8);
                }
                1 => {
                    // note off
                    if new_status {
                        out.push(0x80 + channel);
                    }
                    pitch += read(&mut cu.pitch)?;
                    off_vel += read(&mut cu.off_vel)?;
                    out.push((pitch & 0x7F) as u8);
                    out.push((off_vel & 0x7F) as u8);
                }
                2 => {
                    // control change
                    if new_status {
                        out.push(0xB0 + channel);
                    }
                    // the controller number is cumulative over signed deltas
                    cu.running_ctrl =
                        (cu.running_ctrl + (read(&mut cu.ctrl)? & 0x7F) as usize) & 0x7F;
                    let ctrl = cu.running_ctrl;
                    out.push(ctrl as u8);
                    let val = match ctrl {
                        1 => read(&mut cu.mod_)?,
                        33 => read(&mut cu.expression)?,
                        7 => read(&mut cu.volume)?,
                        39 => read(&mut cu.effect)?,
                        10 => read(&mut cu.pan)?,
                        42 => read(&mut cu.effect2)?,
                        99 => read(&mut cu.nrpn)?,
                        98 => read(&mut cu.rpn2)?,
                        101 => read(&mut cu.rpn)?,
                        100 => read(&mut cu.nrpn2)?,
                        64 | 65 | 120 | 121 | 123 => read(&mut cu.misc)?,
                        0 | 32 => read(&mut cu.bank)?,
                        _ => read(&mut cu.other)?,
                    };
                    let v = val + ctrl_values[ctrl];
                    ctrl_values[ctrl] = v;
                    out.push((v & 0x7F) as u8);
                }
                3 => {
                    // pitch wheel: two parameter arrays
                    if new_status {
                        out.push(0xE0 + channel);
                    }
                    wheel += read(&mut cu.wheel_hi)?;
                    wheel += read(&mut cu.wheel_lo)? << 7;
                    out.push((wheel & 0x7F) as u8);
                    out.push(((wheel >> 7) & 0x7F) as u8);
                }
                4 => {
                    // channel aftertouch
                    if new_status {
                        out.push(0xD0 + channel);
                    }
                    chnl_pressure += read(&mut cu.chnl_after)?;
                    out.push((chnl_pressure & 0x7F) as u8);
                }
                5 => {
                    // key aftertouch
                    if new_status {
                        out.push(0xA0 + channel);
                    }
                    pitch += read(&mut cu.pitch)?;
                    key_pressure += read(&mut cu.key_after)?;
                    out.push((pitch & 0x7F) as u8);
                    out.push((key_pressure & 0x7F) as u8);
                }
                6 => {
                    // program change
                    if new_status {
                        out.push(0xC0 + channel);
                    }
                    let Some(&p) = data.get(cu.bank) else {
                        return Err("program array out of range".into());
                    };
                    out.push(p);
                    cu.bank += 1;
                }
                _ => unreachable!("opcodes validated in pass 1"),
            }
        }
    }
    Ok(MidiFile {
        tracks: tracks as u16,
        division,
        bytes: out,
    })
}

/// Parameter-array cursors (mirroring the upstream variable table).
struct Cursors {
    ctrl: usize,
    misc: usize,
    key_after: usize,
    chnl_after: usize,
    wheel_lo: usize,
    wheel_hi: usize,
    mod_: usize,
    volume: usize,
    pan: usize,
    pitch: usize,
    on_vel: usize,
    other: usize,
    off_vel: usize,
    expression: usize,
    effect: usize,
    effect2: usize,
    bank: usize,
    nrpn: usize,
    rpn2: usize,
    rpn: usize,
    nrpn2: usize,
    tempo: usize,
    running_ctrl: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_round_trip() {
        for value in [0u32, 1, 0x7F, 0x80, 0x4000, 0x1F_FFFF] {
            let mut out = Vec::new();
            put_varint(&mut out, value);
            let mut pos = 0;
            assert_eq!(get_varint(&out, &mut pos), value);
            assert_eq!(pos, out.len());
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode_track(&[1, 2, 3]).is_err());
        // implausible track count in the tail
        let mut data = vec![7u8; 16];
        let tail = data.len();
        data.extend_from_slice(&[200, 0, 16]);
        let _ = tail;
        assert!(decode_track(&data).is_err());
    }
}
