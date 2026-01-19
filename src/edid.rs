use anyhow::{anyhow, Result};

#[derive(Debug, Clone)]
pub struct EdidSummary {
    pub manufacturer: String,
    pub product_code: u16,
    pub serial: u32,
    pub edid_version_major: u8,
    pub edid_version_minor: u8,
    pub preferred_resolution: Option<(u16, u16)>,
}

pub fn parse_summary(edid: &[u8]) -> Result<EdidSummary> {
    if edid.len() < 128 {
        return Err(anyhow!("EDID too short: {} bytes", edid.len()));
    }

    let header = &edid[0..8];
    if header != [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00] {
        return Err(anyhow!("Invalid EDID header"));
    }

    let mfg_raw = u16::from_be_bytes([edid[8], edid[9]]);
    let manufacturer = decode_mfg_id(mfg_raw);

    let product_code = u16::from_le_bytes([edid[10], edid[11]]);
    let serial = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);

    let edid_version_major = edid[18];
    let edid_version_minor = edid[19];

    let preferred_resolution = parse_preferred_timing(edid);

    Ok(EdidSummary {
        manufacturer,
        product_code,
        serial,
        edid_version_major,
        edid_version_minor,
        preferred_resolution,
    })
}

fn decode_mfg_id(raw: u16) -> String {
    let a = ((raw >> 10) & 0x1f) as u8;
    let b = ((raw >> 5) & 0x1f) as u8;
    let c = (raw & 0x1f) as u8;

    fn to_char(v: u8) -> char {
        if (1..=26).contains(&v) {
            (b'A' + (v - 1)) as char
        } else {
            '?'
        }
    }

    format!("{}{}{}", to_char(a), to_char(b), to_char(c))
}

fn parse_preferred_timing(edid: &[u8]) -> Option<(u16, u16)> {
    let dtd = edid.get(54..72)?;
    let pixel_clock = u16::from_le_bytes([dtd[0], dtd[1]]);
    if pixel_clock == 0 {
        return None;
    }

    let h_active_lo = dtd[2] as u16;
    let h_hi = dtd[4];
    let h_active_hi = ((h_hi >> 4) & 0x0f) as u16;
    let h_active = (h_active_hi << 8) | h_active_lo;

    let v_active_lo = dtd[5] as u16;
    let v_hi = dtd[7];
    let v_active_hi = ((v_hi >> 4) & 0x0f) as u16;
    let v_active = (v_active_hi << 8) | v_active_lo;

    if h_active == 0 || v_active == 0 {
        None
    } else {
        Some((h_active, v_active))
    }
}
