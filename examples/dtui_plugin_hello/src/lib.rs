use std::os::raw::c_char;
use std::ffi::CStr;

#[no_mangle]
pub extern "C" fn dtui_plugin_hello() -> *const c_char {
    b"plugin-abi-v0:hello\0".as_ptr() as *const c_char
}
