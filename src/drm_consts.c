#include <stdint.h>
#include <string.h>

#if __has_include(<xf86drmMode.h>)
  #include <xf86drmMode.h>
#elif __has_include(<libdrm/xf86drmMode.h>)
  #include <libdrm/xf86drmMode.h>
#else
  #error "xf86drmMode.h not found. Install libdrm headers."
#endif

#if __has_include(<drm_mode.h>)
  #include <drm_mode.h>
#elif __has_include(<libdrm/drm_mode.h>)
  #include <libdrm/drm_mode.h>
#else
  #error "drm_mode.h not found. Install libdrm headers."
#endif

uint32_t kms_edid_drm_mode_object_connector(void) {
    return (uint32_t)DRM_MODE_OBJECT_CONNECTOR;
}

uint32_t kms_edid_drm_mode_prop_blob(void) {
    return (uint32_t)DRM_MODE_PROP_BLOB;
}

uint32_t kms_edid_drm_mode_connected(void) {
    return (uint32_t)DRM_MODE_CONNECTED;
}

int kms_edid_connector_type_name(uint32_t connector_type, char *buf, uint32_t buflen) {
    if (buf == NULL || buflen == 0) {
        return 0;
    }

    const char *name = "Unknown";

    switch (connector_type) {
        case DRM_MODE_CONNECTOR_VGA: name = "VGA"; break;
        case DRM_MODE_CONNECTOR_DVII: name = "DVI-I"; break;
        case DRM_MODE_CONNECTOR_DVID: name = "DVI-D"; break;
        case DRM_MODE_CONNECTOR_DVIA: name = "DVI-A"; break;
        case DRM_MODE_CONNECTOR_Composite: name = "Composite"; break;
        case DRM_MODE_CONNECTOR_SVIDEO: name = "SVIDEO"; break;
        case DRM_MODE_CONNECTOR_LVDS: name = "LVDS"; break;
        case DRM_MODE_CONNECTOR_Component: name = "Component"; break;
        case DRM_MODE_CONNECTOR_9PinDIN: name = "DIN"; break;
        case DRM_MODE_CONNECTOR_DisplayPort: name = "DP"; break;
        case DRM_MODE_CONNECTOR_HDMIA: name = "HDMI-A"; break;
        case DRM_MODE_CONNECTOR_HDMIB: name = "HDMI-B"; break;
        case DRM_MODE_CONNECTOR_TV: name = "TV"; break;
        case DRM_MODE_CONNECTOR_eDP: name = "eDP"; break;
        case DRM_MODE_CONNECTOR_VIRTUAL: name = "Virtual"; break;
        case DRM_MODE_CONNECTOR_DSI: name = "DSI"; break;
        case DRM_MODE_CONNECTOR_DPI: name = "DPI"; break;
#ifdef DRM_MODE_CONNECTOR_WRITEBACK
        case DRM_MODE_CONNECTOR_WRITEBACK: name = "Writeback"; break;
#endif
#ifdef DRM_MODE_CONNECTOR_SPI
        case DRM_MODE_CONNECTOR_SPI: name = "SPI"; break;
#endif
#ifdef DRM_MODE_CONNECTOR_USB
        case DRM_MODE_CONNECTOR_USB: name = "USB"; break;
#endif
        default: name = "Unknown"; break;
    }

    size_t n = strlen(name);
    if (n + 1 > (size_t)buflen) {
        n = (size_t)buflen - 1;
    }
    memcpy(buf, name, n);
    buf[n] = '\0';
    return 1;
}
