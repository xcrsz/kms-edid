use anyhow::{anyhow, Context, Result};
use libc::{c_char, c_int, c_void};
use std::ffi::CStr;
use std::fs::OpenOptions;
use std::os::fd::{AsRawFd, RawFd};

#[link(name = "drm")]
extern "C" {
    fn kms_edid_drm_mode_object_connector() -> u32;
    fn kms_edid_drm_mode_prop_blob() -> u32;
    fn kms_edid_drm_mode_connected() -> u32;
    fn kms_edid_connector_type_name(connector_type: u32, buf: *mut c_char, buflen: u32) -> c_int;

    fn drmModeGetResources(fd: c_int) -> drmModeResPtr;
    fn drmModeFreeResources(ptr: drmModeResPtr);

    fn drmModeGetConnector(fd: c_int, connector_id: u32) -> drmModeConnectorPtr;
    fn drmModeFreeConnector(ptr: drmModeConnectorPtr);

    fn drmModeObjectGetProperties(fd: c_int, object_id: u32, object_type: u32)
        -> drmModeObjectPropertiesPtr;
    fn drmModeFreeObjectProperties(ptr: drmModeObjectPropertiesPtr);

    fn drmModeGetProperty(fd: c_int, property_id: u32) -> drmModePropertyPtr;
    fn drmModeFreeProperty(ptr: drmModePropertyPtr);

    fn drmModeGetPropertyBlob(fd: c_int, blob_id: u32) -> drmModePropertyBlobPtr;
    fn drmModeFreePropertyBlob(ptr: drmModePropertyBlobPtr);
}

#[repr(C)]
struct drmModeRes {
    count_fbs: c_int,
    fbs: *mut u32,
    count_crtcs: c_int,
    crtcs: *mut u32,
    count_connectors: c_int,
    connectors: *mut u32,
    count_encoders: c_int,
    encoders: *mut u32,
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
}
type drmModeResPtr = *mut drmModeRes;

#[repr(C)]
struct drmModeModeInfo {
    clock: u32,
    hdisplay: u16,
    hsync_start: u16,
    hsync_end: u16,
    htotal: u16,
    hskew: u16,
    vdisplay: u16,
    vsync_start: u16,
    vsync_end: u16,
    vtotal: u16,
    vscan: u16,
    vrefresh: u32,
    flags: u32,
    type_: u32,
    name: [c_char; 32],
}

#[repr(C)]
struct drmModeConnector {
    connector_id: u32,
    encoder_id: u32,
    connector_type: u32,
    connector_type_id: u32,
    connection: u32,
    mmWidth: u32,
    mmHeight: u32,
    subpixel: u32,

    count_modes: c_int,
    modes: *mut drmModeModeInfo,

    count_props: c_int,
    props: *mut u32,
    prop_values: *mut u64,

    count_encoders: c_int,
    encoders: *mut u32,
}
type drmModeConnectorPtr = *mut drmModeConnector;

#[repr(C)]
struct drmModeObjectProperties {
    count_props: u32,
    props: *mut u32,
    prop_values: *mut u64,
}
type drmModeObjectPropertiesPtr = *mut drmModeObjectProperties;

#[repr(C)]
struct drmModePropertyRes {
    prop_id: u32,
    flags: u32,
    name: [c_char; 32],
    count_values: c_int,
    values: *mut u64,
    count_enum_blobs: c_int,
    enum_blob_ptr: *mut c_void,
    count_flags: c_int,
    flags_ptr: *mut c_void,
}
type drmModePropertyPtr = *mut drmModePropertyRes;

#[repr(C)]
struct drmModePropertyBlobRes {
    id: u32,
    length: u32,
    data: *mut c_void,
}
type drmModePropertyBlobPtr = *mut drmModePropertyBlobRes;

#[derive(Clone, Debug)]
pub struct ConnectorInfo {
    pub name: String,
    pub connected: bool,
    pub edid_available: bool,
    pub mode_count: usize,
    pub connector_id: u32,
}

pub struct Card {
    fd: RawFd,
    _file: std::fs::File,
}

impl Card {
    pub fn open(path: &str) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .open(path)
            .with_context(|| format!("Failed to open DRM device: {path}"))?;
        let fd = file.as_raw_fd();
        Ok(Self { fd, _file: file })
    }

    pub fn connectors(&self) -> Result<Vec<ConnectorInfo>> {
        let res = unsafe { drmModeGetResources(self.fd) };
        if res.is_null() {
            return Err(anyhow!("drmModeGetResources failed"));
        }

        let mut out = Vec::new();
        unsafe {
            let count = (*res).count_connectors.max(0) as usize;
            let ids = std::slice::from_raw_parts((*res).connectors, count);
            for &id in ids {
                if let Ok(ci) = self.connector_info(id) {
                    out.push(ci);
                }
            }
            drmModeFreeResources(res);
        }
        Ok(out)
    }

    pub fn read_edid(&self, connector_name: &str) -> Result<Option<Vec<u8>>> {
        let conns = self.connectors()?;
        let chosen = conns
            .iter()
            .find(|c| c.name == connector_name)
            .cloned()
            .ok_or_else(|| anyhow!("Unknown connector: {connector_name}"))?;
        self.read_edid_by_id(chosen.connector_id)
    }

    fn connector_info(&self, connector_id: u32) -> Result<ConnectorInfo> {
        let c = unsafe { drmModeGetConnector(self.fd, connector_id) };
        if c.is_null() {
            return Err(anyhow!("drmModeGetConnector failed for id {connector_id}"));
        }

        let (name, connected, mode_count, ctype, ctype_id, connection) = unsafe {
            (
                connector_type_name_from_shim((*c).connector_type),
                (*c).connection == kms_edid_drm_mode_connected(),
                (*c).count_modes.max(0) as usize,
                (*c).connector_type,
                (*c).connector_type_id,
                (*c).connection,
            )
        };

        let full_name = format!("{}-{}", name, ctype_id);
        let edid_available = self.find_edid_blob_id(connector_id)?.is_some();

        unsafe { drmModeFreeConnector(c) };

        let _ = (ctype, connection); // keep for future debugging

        Ok(ConnectorInfo {
            name: full_name,
            connected,
            edid_available,
            mode_count,
            connector_id,
        })
    }

    fn read_edid_by_id(&self, connector_id: u32) -> Result<Option<Vec<u8>>> {
        let blob_id = match self.find_edid_blob_id(connector_id)? {
            Some(id) => id,
            None => return Ok(None),
        };

        let blob = unsafe { drmModeGetPropertyBlob(self.fd, blob_id) };
        if blob.is_null() {
            return Err(anyhow!("drmModeGetPropertyBlob failed for blob id {blob_id}"));
        }

        let bytes = unsafe {
            let len = (*blob).length as usize;
            if len == 0 || (*blob).data.is_null() {
                drmModeFreePropertyBlob(blob);
                return Ok(None);
            }
            let data = std::slice::from_raw_parts((*blob).data as *const u8, len);
            let v = data.to_vec();
            drmModeFreePropertyBlob(blob);
            v
        };

        Ok(Some(bytes))
    }

    fn find_edid_blob_id(&self, connector_id: u32) -> Result<Option<u32>> {
        let object_type = unsafe { kms_edid_drm_mode_object_connector() };
        let props = unsafe { drmModeObjectGetProperties(self.fd, connector_id, object_type) };
        if props.is_null() {
            return Err(anyhow!("drmModeObjectGetProperties failed for connector {connector_id}"));
        }

        let result = unsafe {
            let count = (*props).count_props as usize;
            let prop_ids = std::slice::from_raw_parts((*props).props, count);
            let values = std::slice::from_raw_parts((*props).prop_values, count);

            let mut blob_id: Option<u32> = None;
            let blob_flag = kms_edid_drm_mode_prop_blob();

            for i in 0..count {
                let pid = prop_ids[i];
                let val = values[i];

                let p = drmModeGetProperty(self.fd, pid);
                if p.is_null() {
                    continue;
                }

                let pname = CStr::from_ptr((*p).name.as_ptr()).to_string_lossy().to_string();
                let flags = (*p).flags;

                drmModeFreeProperty(p);

                if pname == "EDID" && (flags & blob_flag) != 0 {
                    if val != 0 {
                        blob_id = Some(val as u32);
                    }
                    break;
                }
            }

            drmModeFreeObjectProperties(props);
            blob_id
        };

        Ok(result)
    }
}

pub fn auto_select(conns: &[ConnectorInfo]) -> Option<&ConnectorInfo> {
    let mut best: Option<&ConnectorInfo> = None;
    let mut best_score: i32 = -1;

    for c in conns.iter().filter(|c| c.connected) {
        let mut score = 0;

        if c.mode_count > 0 {
            score += 100;
        }
        if c.name.starts_with("HDMI-A-") || c.name.starts_with("HDMI-B-") {
            score += 30;
        } else if c.name.starts_with("DP-") {
            score += 20;
        } else if c.name.starts_with("eDP-") || c.name.starts_with("LVDS-") {
            score += 10;
        }
        if c.edid_available {
            score += 5;
        }

        if score > best_score {
            best_score = score;
            best = Some(c);
        }
    }

    best
}

fn connector_type_name_from_shim(t: u32) -> String {
    let mut buf = [0i8; 32];
    let ok = unsafe { kms_edid_connector_type_name(t, buf.as_mut_ptr(), buf.len() as u32) };
    if ok == 0 {
        return "Unknown".to_string();
    }
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .to_string()
}
