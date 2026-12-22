// WASM plugin hello toehold
// Exports dtui_plugin_hello that returns a static string with plugin-abi-v0: prefix

static HELLO_STR: &[u8] = b"plugin-abi-v0:wasm-hello";

#[no_mangle]
pub extern "C" fn dtui_plugin_hello() -> *const u8 {
    HELLO_STR.as_ptr()
}

#[no_mangle]
pub extern "C" fn dtui_plugin_hello_len() -> usize {
    HELLO_STR.len()
}

#[no_mangle]
pub extern "C" fn dtui_plugin_add(a: i32, b: i32) -> i32 {
    a + b
}

extern "C" {
    fn dtui_host_abi_version() -> i32;
}

#[no_mangle]
pub extern "C" fn dtui_plugin_host_abi() -> i32 {
    unsafe { dtui_host_abi_version() }
}
