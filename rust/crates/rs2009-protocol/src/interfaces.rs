//! Interface (IF1) definitions from cache index 3 — the real 530 widget
//! layouts. Each index-3 archive is one interface group (e.g. 149 =
//! inventory) and each file inside it is one component; the component id
//! is `(group << 16) | file`.
//!
//! Format ported from RuneLite's `InterfaceLoader.decodeIf1` (the
//! pre-rev-237 branch — our engine revision is 530/2009). Components
//! reference parents by id, forming the widget tree the client lays out.

/// A decoded interface component (IF1).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InterfaceDef {
    /// (group << 16) | component index.
    pub id: i32,
    /// False for the 530-era IF1 format.
    pub is_if3: bool,
    /// 0 layer · 1 graphic · 2 inventory/grid · 3 rectangle · 4 text ·
    /// 5 sprite · 6 model · 7 item grid with text · 8 tooltip text
    pub kind: u8,
    /// How the component reacts to the mouse (0 passive, 1 button, ...).
    pub menu_type: u8,
    pub content_type: u16,
    pub original_x: i16,
    pub original_y: i16,
    pub original_width: u16,
    pub original_height: u16,
    pub opacity: u8,
    /// Parent component id (id-relative on decode), -1 for roots.
    pub parent_id: i32,
    pub hovered_sibling_id: i32,
    pub scroll_height: u16,
    pub hidden: bool,
    // type 1 graphic
    // type 2/7 grids
    pub x_pitch: u16,
    pub y_pitch: u16,
    // text-ish components
    pub x_text_alignment: u8,
    pub y_text_alignment: u8,
    pub line_height: u8,
    pub font_id: i32,
    pub text_shadowed: bool,
    pub text: Option<String>,
    pub alternate_text: Option<String>,
    pub text_color: u32,
    pub alternate_text_color: u32,
    pub hovered_text_color: u32,
    pub alternate_hovered_text_color: u32,
    // type 3 rectangle
    pub filled: bool,
    // type 5 sprite
    pub sprite_id: i32,
    pub alternate_sprite_id: i32,
    // type 6 model
    pub model_id: i32,
    pub alternate_model_id: i32,
    pub animation: i32,
    pub alternate_animation: i32,
    pub model_zoom: u16,
    pub rotation_x: u16,
    pub rotation_z: u16,
    // interactions
    pub tooltip: Option<String>,
    pub target_verb: Option<String>,
    pub spell_name: Option<String>,
    pub config_actions: Vec<String>,
    /// The client scripts attached to the component (opaque).
    pub client_scripts: usize,
    /// The alternate-operation count (opaque).
    pub alternate_ops: usize,
    // ---- IF3 (the 2008-HD format most 530 interfaces use) ----
    pub width_mode: i8,
    pub height_mode: i8,
    pub x_mode: i8,
    pub y_mode: i8,
    pub scroll_width: u16,
    pub no_click_through: bool,
    /// Component name (IF3 `opBase`).
    pub name: Option<String>,
    /// Right-click menu options (IF3 `ops`).
    pub ops: Vec<String>,
    pub pause_text: Option<String>,
    pub drag_dead_zone: u8,
    pub drag_dead_time: u8,
    pub drag_render: bool,
    /// How many event listeners were attached (opaque blobs).
    pub listeners: usize,
    /// Whether the script tail consumed exactly (rev-count sensitive).
    pub tail_parsed: bool,
}

impl InterfaceDef {
    /// The interface group id (`id >> 16`).
    pub fn group(&self) -> i32 {
        self.id >> 16
    }

    /// The component index within its group (`id & 0xFFFF`).
    pub fn child(&self) -> i32 {
        self.id & 0xFFFF
    }
}

/// Reads a null-terminated RS string.
fn read_string(data: &[u8], pos: &mut usize) -> String {
    let mut out = Vec::new();
    while *pos < data.len() {
        let b = data[*pos];
        *pos += 1;
        if b == 0 {
            break;
        }
        out.push(b);
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn u8(data: &[u8], pos: &mut usize) -> Result<u8, String> {
    let b = *data
        .get(*pos)
        .ok_or_else(|| format!("interface truncated (u8 at {})", *pos))?;
    *pos += 1;
    Ok(b)
}

fn i8(data: &[u8], pos: &mut usize) -> Result<i8, String> {
    Ok(u8(data, pos)? as i8)
}

fn u16(data: &[u8], pos: &mut usize) -> Result<u16, String> {
    let lo = *pos;
    if lo + 2 > data.len() {
        return Err(format!("interface truncated (u16 at {})", lo));
    }
    *pos += 2;
    Ok(u16::from_be_bytes([data[lo], data[lo + 1]]))
}

fn i16(data: &[u8], pos: &mut usize) -> Result<i16, String> {
    Ok(u16(data, pos)? as i16)
}

fn u32(data: &[u8], pos: &mut usize) -> Result<u32, String> {
    let lo = *pos;
    if lo + 4 > data.len() {
        return Err(format!("interface truncated (u32 at {})", lo));
    }
    *pos += 4;
    Ok(u32::from_be_bytes([
        data[lo],
        data[lo + 1],
        data[lo + 2],
        data[lo + 3],
    ]))
}

/// Decodes one IF1 component blob (the 530-era format; IF3 starts with
/// 0xFF and is not present in engine revision 530).
pub fn decode_if1(id: i32, data: &[u8]) -> Result<InterfaceDef, String> {
    let mut d = InterfaceDef {
        id,
        ..Default::default()
    };
    let mut p = 0usize;
    d.kind = u8(data, &mut p)?;
    d.menu_type = u8(data, &mut p)?;
    d.content_type = u16(data, &mut p)?;
    d.original_x = i16(data, &mut p)?;
    d.original_y = i16(data, &mut p)?;
    d.original_width = u16(data, &mut p)?;
    d.original_height = u16(data, &mut p)?;
    d.opacity = u8(data, &mut p)?;
    d.parent_id = u16(data, &mut p)? as i32;
    if d.parent_id == 0xFFFF {
        d.parent_id = -1;
    } else {
        d.parent_id += id & !0xFFFF;
    }
    d.hovered_sibling_id = u16(data, &mut p)? as i32;
    if d.hovered_sibling_id == 0xFFFF {
        d.hovered_sibling_id = -1;
    }

    // alternate operators
    let count = u8(data, &mut p)?;
    d.alternate_ops = count as usize;
    for _ in 0..count {
        u8(data, &mut p)?;
        u16(data, &mut p)?;
    }

    // client scripts
    let count = u8(data, &mut p)?;
    d.client_scripts = count as usize;
    for _ in 0..count {
        let len = u16(data, &mut p)? as usize;
        for _ in 0..len {
            u16(data, &mut p)?;
        }
    }

    match d.kind {
        0 => {
            d.scroll_height = u16(data, &mut p)?;
            d.hidden = u8(data, &mut p)? == 1;
        }
        1 => {
            u16(data, &mut p)?;
            u8(data, &mut p)?;
        }
        2 => {
            u8(data, &mut p)?; // click mask flags
            u8(data, &mut p)?;
            u8(data, &mut p)?;
            u8(data, &mut p)?;
            d.x_pitch = u8(data, &mut p)? as u16;
            d.y_pitch = u8(data, &mut p)? as u16;
            for _ in 0..20 {
                if u8(data, &mut p)? == 1 {
                    i16(data, &mut p)?;
                    i16(data, &mut p)?;
                    u32(data, &mut p)?;
                }
            }
            for _ in 0..5 {
                let action = read_string(data, &mut p);
                if !action.is_empty() {
                    d.config_actions.push(action);
                }
            }
        }
        3 => {
            d.filled = u8(data, &mut p)? == 1;
        }
        _ => {}
    }

    // text metrics: types 4 and 1
    if d.kind == 4 || d.kind == 1 {
        d.x_text_alignment = u8(data, &mut p)?;
        d.y_text_alignment = u8(data, &mut p)?;
        d.line_height = u8(data, &mut p)?;
        d.font_id = u16(data, &mut p)? as i32;
        if d.font_id == 0xFFFF {
            d.font_id = -1;
        }
        d.text_shadowed = u8(data, &mut p)? == 1;
    }

    if d.kind == 4 {
        d.text = Some(read_string(data, &mut p));
        d.alternate_text = Some(read_string(data, &mut p));
    }

    if matches!(d.kind, 1 | 3 | 4) {
        d.text_color = u32(data, &mut p)?;
    }
    if matches!(d.kind, 3 | 4) {
        d.alternate_text_color = u32(data, &mut p)?;
        d.hovered_text_color = u32(data, &mut p)?;
        d.alternate_hovered_text_color = u32(data, &mut p)?;
    }

    if d.kind == 5 {
        d.sprite_id = u32(data, &mut p)? as i32;
        d.alternate_sprite_id = u32(data, &mut p)? as i32;
    }

    if d.kind == 6 {
        // pre-237: u16 ids with the 0xFFFF sentinel
        d.model_id = u16(data, &mut p)? as i32;
        if d.model_id == 0xFFFF {
            d.model_id = -1;
        }
        d.alternate_model_id = u16(data, &mut p)? as i32;
        if d.alternate_model_id == 0xFFFF {
            d.alternate_model_id = -1;
        }
        d.animation = u16(data, &mut p)? as i32;
        if d.animation == 0xFFFF {
            d.animation = -1;
        }
        d.alternate_animation = u16(data, &mut p)? as i32;
        if d.alternate_animation == 0xFFFF {
            d.alternate_animation = -1;
        }
        d.model_zoom = u16(data, &mut p)?;
        d.rotation_x = u16(data, &mut p)?;
        d.rotation_z = u16(data, &mut p)?;
    }

    if d.kind == 7 {
        d.x_text_alignment = u8(data, &mut p)?;
        d.font_id = u16(data, &mut p)? as i32;
        if d.font_id == 0xFFFF {
            d.font_id = -1;
        }
        d.text_shadowed = u8(data, &mut p)? == 1;
        d.text_color = u32(data, &mut p)?;
        d.x_pitch = i16(data, &mut p)? as u16;
        d.y_pitch = i16(data, &mut p)? as u16;
        u8(data, &mut p)?;
        for _ in 0..5 {
            let action = read_string(data, &mut p);
            if !action.is_empty() {
                d.config_actions.push(action);
            }
        }
    }

    if d.kind == 8 {
        d.text = Some(read_string(data, &mut p));
    }

    if d.menu_type == 2 || d.kind == 2 {
        d.target_verb = Some(read_string(data, &mut p));
        d.spell_name = Some(read_string(data, &mut p));
        let _mask = u16(data, &mut p)? & 63;
    }

    if matches!(d.menu_type, 1 | 4 | 5 | 6) {
        let tooltip = read_string(data, &mut p);
        d.tooltip = Some(if tooltip.is_empty() {
            match d.menu_type {
                1 => "Ok".to_string(),
                4 | 5 => "Select".to_string(),
                6 => "Continue".to_string(),
                _ => tooltip,
            }
        } else {
            tooltip
        });
    }

    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_short_input() {
        assert!(decode_if1(0, &[]).is_err());
        assert!(decode_if1(0, &[1, 2, 3]).is_err());
    }

    /// A hand-built IF1 blob: a text component inside a layer.
    #[test]
    fn decodes_a_text_component() {
        let mut b: Vec<u8> = Vec::new();
        // kind=4 text, menu 0, content 0, x/y 0, w/h 100x20, opacity 0,
        // parent none (0xFFFF), hovered sibling none
        b.extend_from_slice(&[4, 0, 0, 0, 0, 0, 0, 0, 100, 0, 20, 0]);
        b.extend_from_slice(&[0, 0xFF, 0xFF, 0xFF, 0xFF]);
        b.extend_from_slice(&[0]); // no alternate ops
        b.extend_from_slice(&[0]); // no scripts
                                   // type 4: alignments, line height, font (494), shadowed
        b.extend_from_slice(&[1, 1, 14, 0x99, 0xF3, 1]);
        // text + alternate text (null-terminated)
        b.extend_from_slice(b"Hello\0World?\0");
        // colors (4 x u32)
        b.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4]);
        let d = decode_if1((149 << 16) | 3, &b).expect("decodes");
        assert_eq!(d.kind, 4);
        assert_eq!(d.text.as_deref(), Some("Hello"));
        assert_eq!(d.alternate_text.as_deref(), Some("World?"));
        assert_eq!(d.font_id, 0x99F3);
        assert_eq!(d.group(), 149);
        assert_eq!(d.child(), 3);
        assert_eq!(d.parent_id, -1);
    }
}

/// Reads the 24-bit click mask.
fn u24(data: &[u8], pos: &mut usize) -> Result<u32, String> {
    let b0 = u8(data, pos)? as u32;
    let b1 = u8(data, pos)? as u32;
    let b2 = u8(data, pos)? as u32;
    Ok((b0 << 16) | (b1 << 8) | b2)
}

/// Decodes an IF3 component (the 2008-HD format): most 530 interfaces.
/// Ported verbatim from the deobfuscated 530 client (`Component.decodeIf3`).
pub fn decode_if3(id: i32, data: &[u8]) -> Result<InterfaceDef, String> {
    let (mut def, end) = decode_if3_with_counts(id, data, 15, 5)?;
    // The listener/trigger tail counts vary across engine revisions (the
    // later deobs read 20 listeners; 530 fits 15+5 for the all-zero tails
    // that dominate). The renderer never needs the script hooks, so a
    // mismatched tail is not an error: keep the parsed layout and continue.
    def.tail_parsed = end == data.len();
    Ok(def)
}

/// Decodes an IF3 component with explicit tail counts (rev research) and
/// reports the consumed byte count.
#[allow(clippy::type_complexity)]
pub fn decode_if3_with_counts(
    id: i32,
    data: &[u8],
    listener_count: usize,
    trigger_count: usize,
) -> Result<(InterfaceDef, usize), String> {
    let mut d = InterfaceDef {
        id,
        is_if3: true,
        ..Default::default()
    };
    let mut p = 0usize;
    let _marker = u8(data, &mut p)?; // 0xFF sentinel
    d.kind = u8(data, &mut p)?;
    if d.kind & 0x80 != 0 {
        d.kind &= 0x7F;
        read_string(data, &mut p);
    }
    d.content_type = u16(data, &mut p)?;
    d.original_x = i16(data, &mut p)?;
    d.original_y = i16(data, &mut p)?;
    d.original_width = u16(data, &mut p)?;
    d.original_height = u16(data, &mut p)?;
    d.width_mode = i8(data, &mut p)?;
    d.height_mode = i8(data, &mut p)?;
    d.x_mode = i8(data, &mut p)?;
    d.y_mode = i8(data, &mut p)?;
    d.parent_id = u16(data, &mut p)? as i32;
    if d.parent_id == 65535 {
        d.parent_id = -1;
    } else {
        d.parent_id += id & -0x1_0000;
    }
    d.hidden = u8(data, &mut p)? == 1;
    match d.kind {
        0 => {
            d.scroll_width = u16(data, &mut p)?;
            d.scroll_height = u16(data, &mut p)?;
            d.no_click_through = u8(data, &mut p)? == 1;
        }
        5 => {
            d.sprite_id = u32(data, &mut p)? as i32;
            let _angle = u16(data, &mut p)?;
            let _flags = u8(data, &mut p)?;
            d.opacity = u8(data, &mut p)?;
            let _outline = u8(data, &mut p)?;
            let _graphic_shadow = u32(data, &mut p)?;
            let _hflip = u8(data, &mut p)? == 1;
            let _vflip = u8(data, &mut p)? == 1;
            d.text_color = u32(data, &mut p)?;
        }
        6 => {
            d.model_id = u16(data, &mut p)? as i32;
            if d.model_id == 65535 {
                d.model_id = -1;
            }
            i16(data, &mut p)?;
            i16(data, &mut p)?;
            u16(data, &mut p)?;
            u16(data, &mut p)?;
            u16(data, &mut p)?;
            d.model_zoom = u16(data, &mut p)?;
            d.animation = u16(data, &mut p)? as i32;
            if d.animation == 65535 {
                d.animation = -1;
            }
            u8(data, &mut p)?;
            u16(data, &mut p)?;
            u16(data, &mut p)?;
            u8(data, &mut p)?;
            if d.width_mode != 0 {
                u16(data, &mut p)?;
            }
            if d.height_mode != 0 {
                u16(data, &mut p)?;
            }
        }
        4 => {
            d.font_id = u16(data, &mut p)? as i32;
            if d.font_id == 65535 {
                d.font_id = -1;
            }
            d.text = Some(read_string(data, &mut p));
            d.line_height = u8(data, &mut p)?;
            d.x_text_alignment = u8(data, &mut p)?;
            d.y_text_alignment = u8(data, &mut p)?;
            d.text_shadowed = u8(data, &mut p)? == 1;
            d.text_color = u32(data, &mut p)?;
        }
        3 => {
            d.text_color = u32(data, &mut p)?;
            d.filled = u8(data, &mut p)? == 1;
            d.opacity = u8(data, &mut p)?;
        }
        9 => {
            let _line_width = u8(data, &mut p)?;
            d.text_color = u32(data, &mut p)?;
            let _direction = u8(data, &mut p)? == 1;
        }
        _ => {}
    }
    if decode_tail(data, &mut p, &mut d, listener_count, trigger_count).is_err() {
        // revision-sensitive script tail: layout already parsed; hooks skipped
        d.listeners = 0;
    }
    Ok((d, p))
}

/// Reads the shared IF3 tail: click mask, actions, drag settings, target
/// verb, event listeners and trigger lists. The counts are revision data
/// (rev 530: 15 listeners, 5 trigger lists).
#[allow(clippy::too_many_arguments)]
fn decode_tail(
    data: &[u8],
    p: &mut usize,
    d: &mut InterfaceDef,
    listener_count: usize,
    trigger_count: usize,
) -> Result<(), String> {
    // click mask (u24) + drag-target/hook nibble loop
    let events = u24(data, p)?;
    let mut nibbles = u8(data, p)?;
    if nibbles != 0 {
        while nibbles != 0 {
            if nibbles < 16 {
                return Err(format!("if3 misaligned (nibble byte {nibbles})"));
            }
            let _slot = (nibbles >> 4) - 1;
            let mut value = (u8(data, p)? as i32) | ((nibbles as i32) << 8);
            value &= 4095;
            let _ = value;
            u8(data, p)?;
            u8(data, p)?;
            nibbles = u8(data, p)?;
        }
    }

    d.name = Some(read_string(data, p));
    let action_byte = u8(data, p)?;
    let has_cursors = action_byte >> 4;
    let op_count = action_byte & 0xF;
    for _ in 0..op_count {
        d.ops.push(read_string(data, p));
    }
    if has_cursors > 0 {
        u8(data, p)?;
        u16(data, p)?;
    }
    if has_cursors > 1 {
        u8(data, p)?;
        u16(data, p)?;
    }

    let pause = read_string(data, p);
    d.pause_text = if pause.is_empty() { None } else { Some(pause) };
    d.drag_dead_zone = u8(data, p)?;
    d.drag_dead_time = u8(data, p)?;
    d.drag_render = u8(data, p)? == 1;
    d.target_verb = Some(read_string(data, p));

    // target-verb extras when the mask says the component is a use-target
    if events >> 11 & 0x7F != 0 {
        let _ = u16(data, p)?; // target verb id
        u16(data, p)?; // target param
        u16(data, p)?; // second target
    }

    // event listeners (opaque blobs)
    for _ in 0..listener_count {
        let len = u8(data, p)?;
        if len == 0 {
            continue;
        }
        d.listeners += 1;
        for _ in 0..len {
            let arg_type = u8(data, p)?;
            if arg_type == 0 {
                u32(data, p)?;
            } else if arg_type == 1 {
                read_string(data, p);
            }
        }
    }

    // trigger lists
    for _ in 0..trigger_count {
        let len = u8(data, p)?;
        for _ in 0..len {
            u32(data, p)?;
        }
    }
    Ok(())
}

/// Decodes one interface component, choosing IF1 or IF3 by the leading
/// byte (the 530 client's `InterfaceList` dispatch).
pub fn decode_interface(id: i32, data: &[u8]) -> Result<InterfaceDef, String> {
    match data.first() {
        Some(&0xFF) => decode_if3(id, data),
        Some(_) => decode_if1(id, data),
        None => Err("empty component".into()),
    }
}
