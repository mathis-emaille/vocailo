//! Déclarations FFI vers le pont Objective-C (`bridge.m`), compilé uniquement sur macOS.

use std::ffi::{c_char, c_void};

pub type InputDeviceCb = unsafe extern "C" fn(ud: *mut c_void, uid: *const c_char, name: *const c_char, is_default: bool);
pub type AudioAppCb = unsafe extern "C" fn(ud: *mut c_void, exe: *const c_char, name: *const c_char, active: bool);
pub type SampleCb = unsafe extern "C" fn(ud: *mut c_void, samples: *const f32, count: usize);

extern "C" {
    pub fn vocailo_mac_free(ptr: *mut c_void);

    pub fn vocailo_mac_list_input_devices(cb: InputDeviceCb, ud: *mut c_void) -> i32;
    pub fn vocailo_mac_list_audio_apps(cb: AudioAppCb, ud: *mut c_void) -> i32;
    pub fn vocailo_mac_exe_path(exe_key: *const c_char, buf: *mut c_char, cap: usize) -> bool;
    pub fn vocailo_mac_app_proc_fingerprint(exe_key: *const c_char) -> u64;

    pub fn vocailo_mac_capture_start(
        kind: i32,
        target: *const c_char,
        cb: SampleCb,
        ud: *mut c_void,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut c_void;
    pub fn vocailo_mac_capture_stop(handle: *mut c_void);

    pub fn vocailo_mac_extract_icon_png(path: *const c_char, out_len: *mut usize) -> *mut u8;

    pub fn vocailo_mac_gpu_info(name_buf: *mut c_char, name_cap: usize, out_vram_mb: *mut u64, out_integrated: *mut bool) -> bool;
    pub fn vocailo_mac_ram_mb() -> u64;

    pub fn vocailo_mac_foreground_pid() -> i32;
    pub fn vocailo_mac_restore_foreground(pid: i32);
    pub fn vocailo_mac_anchor(out_x: *mut i32, out_y: *mut i32, out_caret: *mut bool) -> bool;
    pub fn vocailo_mac_clipboard_snapshot() -> *mut c_void;
    pub fn vocailo_mac_clipboard_restore(snap: *mut c_void);
    pub fn vocailo_mac_clipboard_drop_snapshot(snap: *mut c_void);
    pub fn vocailo_mac_clipboard_set_text(utf8: *const c_char) -> bool;
    pub fn vocailo_mac_wait_modifiers_up();
    pub fn vocailo_mac_send_cmd_v() -> bool;
    pub fn vocailo_mac_duck_start(factor: f32) -> *mut c_void;
    pub fn vocailo_mac_duck_stop(handle: *mut c_void);
}
