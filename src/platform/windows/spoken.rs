//! What screen readers say about a slider. By themselves they read how far along it is, as a number.

use super::wide;
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_VALUECHANGE, OBJID_CLIENT};
use windows_sys::core::{GUID, HRESULT, PCWSTR};

/// The start of `IAccPropServices`, which windows-sys leaves out. The order is that of oleacc.h.
#[repr(C)]
struct Methods {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    others: [usize; 4],
    set_text: unsafe extern "system" fn(*mut c_void, HWND, u32, u32, GUID, PCWSTR) -> HRESULT,
    set_server: usize,
    clear: unsafe extern "system" fn(*mut c_void, HWND, u32, u32, *const GUID, i32) -> HRESULT,
}

const IID: GUID = GUID::from_u128(0x6e26e776_04f0_495d_80e4_3330352e3169);

/// Windows forgets the words when this ends, so it stays as long as the slider has them.
struct Services {
    object: *mut c_void,
    com: bool,
}

impl Services {
    fn new() -> Self {
        unsafe {
            let com = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;
            let mut object = ptr::null_mut();
            if CoCreateInstance(&CLSID_AccPropServices, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID, &mut object) < 0 {
                object = ptr::null_mut();
            }
            Self { object, com }
        }
    }

    fn methods(&self) -> Option<&Methods> {
        unsafe { self.object.cast::<*const Methods>().as_ref().map(|methods| &**methods) }
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        unsafe {
            if let Some(methods) = self.methods() {
                (methods.release)(self.object);
            }
            if self.com {
                CoUninitialize();
            }
        }
    }
}

thread_local! {
    static SERVICES: RefCell<Option<Rc<Services>>> = const { RefCell::new(None) };
}

/// Gives `control` a value in words. When this fails, the number stays.
pub fn set_value(control: HWND, value: &str) {
    if control.is_null() {
        return;
    }
    // Not borrowed during the calls, which may handle other messages.
    let services = SERVICES.with_borrow(Clone::clone).unwrap_or_else(|| Rc::new(Services::new()));
    SERVICES.set(Some(services.clone()));
    if let Some(methods) = services.methods() {
        unsafe {
            (methods.set_text)(services.object, control, OBJID_CLIENT as u32, 0, PROPID_ACC_VALUE, wide(value).as_ptr());
            // The slider told about its move before it had the new words.
            NotifyWinEvent(EVENT_OBJECT_VALUECHANGE, control, OBJID_CLIENT, 0);
        }
    }
}

/// Call this before `control` is destroyed.
pub fn clear(control: HWND) {
    if let Some(services) = SERVICES.take()
        && let Some(methods) = services.methods()
    {
        unsafe { (methods.clear)(services.object, control, OBJID_CLIENT as u32, 0, &PROPID_ACC_VALUE, 1) };
    }
}
