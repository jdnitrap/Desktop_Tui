#[cfg(feature = "gbm-probe")]
pub mod gbm {
    use std::ffi::CStr;
    use libloading::{Library, Symbol};

    #[repr(C)]
    union GbmBoHandle {
        ptr: *mut std::ffi::c_void,
        s32: i32,
        u32: u32,
    }

    pub struct GbmStatus {
        pub gbm_status: String,
        pub gbm_device: Option<String>,
        pub gbm_bo_status: String,
        pub gbm_bo: Option<String>,
    }

    pub struct EglStatus {
        pub egl_status: String,
        pub egl_extensions: Option<String>,
    }

    pub fn probe_gbm(render_fd: i32) -> GbmStatus {
        match unsafe { probe_gbm_impl(render_fd) } {
            Ok((device_ptr, bo_status, bo_info)) => GbmStatus {
                gbm_status: "ok".to_string(),
                gbm_device: Some(format!("0x{:x}", device_ptr)),
                gbm_bo_status: bo_status,
                gbm_bo: bo_info,
            },
            Err(e) => GbmStatus {
                gbm_status: format!("unavailable: {}", e),
                gbm_device: None,
                gbm_bo_status: "unavailable: device creation failed".to_string(),
                gbm_bo: None,
            },
        }
    }

    pub fn probe_egl() -> EglStatus {
        match unsafe { probe_egl_impl() } {
            Ok(extensions) => {
                let truncated = if extensions.len() > 80 {
                    extensions.chars().take(80).collect::<String>() + "..."
                } else {
                    extensions
                };
                EglStatus {
                    egl_status: "ok".to_string(),
                    egl_extensions: Some(truncated),
                }
            }
            Err(e) => EglStatus {
                egl_status: format!("unavailable: {}", e),
                egl_extensions: None,
            },
        }
    }

    unsafe fn probe_gbm_impl(render_fd: i32) -> Result<(usize, String, Option<String>), String> {
        let lib = Library::new("libgbm.so.1")
            .or_else(|_| Library::new("libgbm.so"))
            .map_err(|e| format!("dlopen failed: {}", e))?;

        type GbmCreateDeviceFn = unsafe extern "C" fn(i32) -> *mut std::ffi::c_void;
        type GbmDeviceDestroyFn = unsafe extern "C" fn(*mut std::ffi::c_void);
        type GbmBoCreateFn = unsafe extern "C" fn(*mut std::ffi::c_void, u32, u32, u32, u32) -> *mut std::ffi::c_void;
        type GbmBoDestroyFn = unsafe extern "C" fn(*mut std::ffi::c_void);
        type GbmBoGetWidthFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> u32;
        type GbmBoGetHeightFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> u32;
        type GbmBoGetStrideFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> u32;
        type GbmBoGetHandleFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> GbmBoHandle;

        let gbm_create_device: Symbol<GbmCreateDeviceFn> = lib
            .get(b"gbm_create_device")
            .map_err(|e| format!("gbm_create_device not found: {}", e))?;

        let gbm_device_destroy: Symbol<GbmDeviceDestroyFn> = lib
            .get(b"gbm_device_destroy")
            .map_err(|e| format!("gbm_device_destroy not found: {}", e))?;

        let gbm_bo_create: Symbol<GbmBoCreateFn> = lib
            .get(b"gbm_bo_create")
            .map_err(|e| format!("gbm_bo_create not found: {}", e))?;

        let gbm_bo_destroy: Symbol<GbmBoDestroyFn> = lib
            .get(b"gbm_bo_destroy")
            .map_err(|e| format!("gbm_bo_destroy not found: {}", e))?;

        let gbm_bo_get_width: Symbol<GbmBoGetWidthFn> = lib
            .get(b"gbm_bo_get_width")
            .map_err(|e| format!("gbm_bo_get_width not found: {}", e))?;

        let gbm_bo_get_height: Symbol<GbmBoGetHeightFn> = lib
            .get(b"gbm_bo_get_height")
            .map_err(|e| format!("gbm_bo_get_height not found: {}", e))?;

        let gbm_bo_get_stride: Symbol<GbmBoGetStrideFn> = lib
            .get(b"gbm_bo_get_stride")
            .map_err(|e| format!("gbm_bo_get_stride not found: {}", e))?;

        let gbm_bo_get_handle: Symbol<GbmBoGetHandleFn> = lib
            .get(b"gbm_bo_get_handle")
            .map_err(|e| format!("gbm_bo_get_handle not found: {}", e))?;

        let device = gbm_create_device(render_fd);
        if device.is_null() {
            return Err("gbm_create_device returned null".to_string());
        }

        let device_ptr = device as usize;

        const GBM_FORMAT_XRGB8888: u32 = 0x34325258;
        const GBM_BO_USE_RENDERING: u32 = 1 << 2;

        let bo = gbm_bo_create(device, 64, 64, GBM_FORMAT_XRGB8888, GBM_BO_USE_RENDERING);

        let (bo_status, bo_info) = if bo.is_null() {
            (
                "unavailable: gbm_bo_create returned null".to_string(),
                None,
            )
        } else {
            let width = gbm_bo_get_width(bo);
            let height = gbm_bo_get_height(bo);
            let stride = gbm_bo_get_stride(bo);
            let handle_union = gbm_bo_get_handle(bo);
            let handle = unsafe { handle_union.u32 };
            gbm_bo_destroy(bo);
            (
                "ok".to_string(),
                Some(format!("{}x{} stride={} handle={}", width, height, stride, handle)),
            )
        };

        gbm_device_destroy(device);

        Ok((device_ptr, bo_status, bo_info))
    }

    unsafe fn probe_egl_impl() -> Result<String, String> {
        let lib = Library::new("libEGL.so.1")
            .or_else(|_| Library::new("libEGL.so"))
            .map_err(|e| format!("dlopen failed: {}", e))?;

        type EglGetDisplayFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> *mut std::ffi::c_void;
        type EglInitializeFn = unsafe extern "C" fn(*mut std::ffi::c_void, *mut i32, *mut i32) -> i32;
        type EglQueryStringFn = unsafe extern "C" fn(*mut std::ffi::c_void, i32) -> *const u8;
        type EglTerminateFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> i32;

        let egl_get_display: Symbol<EglGetDisplayFn> = lib
            .get(b"eglGetDisplay")
            .map_err(|e| format!("eglGetDisplay not found: {}", e))?;

        let egl_initialize: Symbol<EglInitializeFn> = lib
            .get(b"eglInitialize")
            .map_err(|e| format!("eglInitialize not found: {}", e))?;

        let egl_query_string: Symbol<EglQueryStringFn> = lib
            .get(b"eglQueryString")
            .map_err(|e| format!("eglQueryString not found: {}", e))?;

        let egl_terminate: Symbol<EglTerminateFn> = lib
            .get(b"eglTerminate")
            .map_err(|e| format!("eglTerminate not found: {}", e))?;

        const EGL_EXTENSIONS: i32 = 0x3055;

        let display = egl_get_display(std::ptr::null_mut());
        if display.is_null() {
            return Err("eglGetDisplay returned null".to_string());
        }

        let mut major = 0;
        let mut minor = 0;
        let init_result = egl_initialize(display, &mut major, &mut minor);
        if init_result == 0 {
            return Err("eglInitialize failed".to_string());
        }

        let ext_ptr = egl_query_string(display, EGL_EXTENSIONS);
        let extensions = if ext_ptr.is_null() {
            "".to_string()
        } else {
            CStr::from_ptr(ext_ptr as *const i8)
                .to_string_lossy()
                .to_string()
        };

        egl_terminate(display);

        Ok(extensions)
    }
}

#[cfg(not(feature = "gbm-probe"))]
pub mod gbm {
    pub struct GbmStatus {
        pub gbm_status: String,
        pub gbm_device: Option<String>,
        pub gbm_bo_status: String,
        pub gbm_bo: Option<String>,
    }

    pub struct EglStatus {
        pub egl_status: String,
        pub egl_extensions: Option<String>,
    }

    pub fn probe_gbm(_render_fd: i32) -> GbmStatus {
        GbmStatus {
            gbm_status: "feature_disabled".to_string(),
            gbm_device: None,
            gbm_bo_status: "feature_disabled".to_string(),
            gbm_bo: None,
        }
    }

    pub fn probe_egl() -> EglStatus {
        EglStatus {
            egl_status: "feature_disabled".to_string(),
            egl_extensions: None,
        }
    }
}
