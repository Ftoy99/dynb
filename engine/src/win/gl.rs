//! WGL: one OpenGL context (ES 3.0, else desktop core 4.3, which accepts `#version 300 es`)
//! shared by all windows of the same pixel format, or drawing into a pbuffer (offscreen).

use std::{
    ffi::{CStr, CString, c_char, c_void},
    mem::{size_of, transmute, zeroed},
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::HMODULE,
    Graphics::{Gdi::*, OpenGL::*},
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    UI::WindowsAndMessaging::*,
};

use super::{create_window, register_class, wide};

const DRAW_TO_WINDOW: i32 = 0x2001;
const SUPPORT_OPENGL: i32 = 0x2010;
const DOUBLE_BUFFER: i32 = 0x2011;
const PIXEL_TYPE: i32 = 0x2013;
const TYPE_RGBA: i32 = 0x202B;
const RED_BITS: i32 = 0x2015;
const GREEN_BITS: i32 = 0x2017;
const BLUE_BITS: i32 = 0x2019;
const ALPHA_BITS: i32 = 0x201B;
const STENCIL_BITS: i32 = 0x2023;
const DRAW_TO_PBUFFER: i32 = 0x202D;
const SAMPLE_BUFFERS: i32 = 0x2041;
const MAJOR_VERSION: i32 = 0x2091;
const MINOR_VERSION: i32 = 0x2092;
const PROFILE_MASK: i32 = 0x9126;
const CORE_PROFILE: i32 = 1;
const ES_PROFILE: i32 = 4;
const PROGRAM_POINT_SIZE: u32 = 0x8642;

type ExtensionsFn = unsafe extern "system" fn(HDC) -> *const c_char;
type ChooseFn = unsafe extern "system" fn(HDC, *const i32, *const f32, u32, *mut i32, *mut u32) -> i32;
type ContextFn = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
type PbufferFn = unsafe extern "system" fn(HDC, i32, i32, i32, *const i32) -> *mut c_void;
type PbufferDcFn = unsafe extern "system" fn(*mut c_void) -> HDC;
type CurrentReadFn = unsafe extern "system" fn(HDC, HDC, HGLRC) -> i32;
type IntervalFn = unsafe extern "system" fn(i32) -> i32;

pub struct Wgl {
    opengl32: HMODULE,
    /// DC to be current on when there is no window: a hidden window's, or the pbuffer's
    home: HDC,
    ctx: HGLRC,
    format: i32,
    read: Option<CurrentReadFn>,
    interval: Option<IntervalFn>,
}

/// wglGetProcAddress (extensions, GL > 1.1), then the opengl32.dll exports (GL 1.1)
fn lookup(opengl32: HMODULE, name: &str) -> *const c_void {
    let Ok(n) = CString::new(name) else { return null() };
    unsafe {
        let p = wglGetProcAddress(n.as_ptr().cast()).map_or(0, |f| f as usize);
        // some drivers answer 1, 2, 3 or -1 for "no"
        if p > 3 && p != usize::MAX {
            return p as *const c_void;
        }
        GetProcAddress(opengl32, n.as_ptr().cast()).map_or(null(), |f| f as *const c_void)
    }
}

/// a hidden window of our own, for its DC
fn hidden_dc() -> HDC {
    unsafe extern "system" fn proc(h: windows_sys::Win32::Foundation::HWND, m: u32, w: usize, l: isize) -> isize {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    register_class("dynb_gl", Some(proc));
    unsafe { GetDC(create_window("dynb_gl", 0, WS_POPUP, [0, 0, 1, 1])) }
}

fn pfd() -> PIXELFORMATDESCRIPTOR {
    let mut p: PIXELFORMATDESCRIPTOR = unsafe { zeroed() };
    p.nSize = size_of::<PIXELFORMATDESCRIPTOR>() as u16;
    p.nVersion = 1;
    p.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    p.iPixelType = PFD_TYPE_RGBA;
    p.cColorBits = 32;
    p.cAlphaBits = 8;
    p.cStencilBits = 8;
    p
}

impl Wgl {
    /// `pbuffer`: offscreen surface of exactly this size, its pixels are ours (a hidden window's are not)
    pub fn new(pbuffer: Option<(u32, u32)>) -> Result<Self, String> {
        unsafe {
            let opengl32 = LoadLibraryW(wide("opengl32.dll").as_ptr());
            // a throwaway context, only to get the ARB functions (a window's format is set once)
            let dc = hidden_dc();
            let format = ChoosePixelFormat(dc, &pfd());
            if format == 0 || SetPixelFormat(dc, format, &pfd()) == 0 {
                return Err("no OpenGL pixel format".into());
            }
            let dummy = wglCreateContext(dc);
            if dummy.is_null() || wglMakeCurrent(dc, dummy) == 0 {
                return Err("no OpenGL context".into());
            }
            let get = |n: &str| {
                let p = lookup(opengl32, n);
                (!p.is_null()).then_some(p)
            };
            let extensions = get("wglGetExtensionsStringARB")
                .map(|p| transmute::<*const c_void, ExtensionsFn>(p)(dc))
                .filter(|s| !s.is_null())
                .map(|s| CStr::from_ptr(s).to_string_lossy().into_owned())
                .unwrap_or_default();
            let has = |e: &str| extensions.split(' ').any(|x| x == e);
            let choose: Option<ChooseFn> = get("wglChoosePixelFormatARB").map(|p| transmute(p));
            let create: Option<ContextFn> = get("wglCreateContextAttribsARB").map(|p| transmute(p));
            let (Some(choose), Some(create)) = (choose, create) else {
                return Err("the graphics driver is too old".into());
            };
            let read: Option<CurrentReadFn> =
                has("WGL_ARB_make_current_read").then(|| get("wglMakeContextCurrentARB")).flatten().map(|p| transmute(p));
            let interval: Option<IntervalFn> = get("wglSwapIntervalEXT").map(|p| transmute(p));
            let pb: Option<(PbufferFn, PbufferDcFn)> = get("wglCreatePbufferARB")
                .zip(get("wglGetPbufferDCARB"))
                .map(|(a, b)| (transmute::<*const c_void, PbufferFn>(a), transmute::<*const c_void, PbufferDcFn>(b)));

            let dc = hidden_dc();
            let mut attribs = vec![
                SUPPORT_OPENGL, 1, PIXEL_TYPE, TYPE_RGBA, RED_BITS, 8, GREEN_BITS, 8, BLUE_BITS, 8, ALPHA_BITS, 8,
                STENCIL_BITS, 8, SAMPLE_BUFFERS, 0,
            ];
            if pbuffer.is_some() {
                attribs.extend([DRAW_TO_PBUFFER, 1]);
            } else {
                attribs.extend([DRAW_TO_WINDOW, 1, DOUBLE_BUFFER, 1]);
            }
            attribs.push(0);
            let (mut format, mut n) = (0i32, 0u32);
            if choose(dc, attribs.as_ptr(), null(), 1, &mut format, &mut n) == 0 || n == 0 {
                return Err("no 8-bit RGBA pixel format with a stencil buffer".into());
            }
            let home = match pbuffer {
                None => {
                    if SetPixelFormat(dc, format, &pfd()) == 0 {
                        return Err("cannot set the pixel format".into());
                    }
                    dc
                }
                Some((w, h)) => {
                    let Some((make, get_dc)) = pb else { return Err("the graphics driver has no pbuffers".into()) };
                    let p = make(dc, format, w as i32, h as i32, [0].as_ptr());
                    if p.is_null() {
                        return Err(format!("cannot make a {w}x{h} offscreen surface"));
                    }
                    get_dc(p)
                }
            };

            let es = [MAJOR_VERSION, 3, MINOR_VERSION, 0, PROFILE_MASK, ES_PROFILE, 0];
            let core = [MAJOR_VERSION, 4, MINOR_VERSION, 3, PROFILE_MASK, CORE_PROFILE, 0];
            let mut ctx = null_mut();
            let mut desktop = false;
            if has("WGL_EXT_create_context_es2_profile") || has("WGL_EXT_create_context_es_profile") {
                ctx = create(home, null_mut(), es.as_ptr());
            }
            if ctx.is_null() {
                ctx = create(home, null_mut(), core.as_ptr());
                desktop = true;
            }
            if ctx.is_null() || wglMakeCurrent(home, ctx) == 0 {
                return Err("OpenGL ES 3.0 or OpenGL 4.3 is needed".into());
            }
            wglDeleteContext(dummy);
            if desktop {
                // always on in ES: the point sprites of the shader backgrounds need it
                glEnable(PROGRAM_POINT_SIZE);
            }
            Ok(Wgl { opengl32, home, ctx, format, read, interval })
        }
    }

    pub fn load(&self, name: &str) -> *const c_void {
        lookup(self.opengl32, name)
    }

    /// give a window's DC the pixel format of the context
    pub fn set_format(&self, dc: HDC) -> bool {
        unsafe { SetPixelFormat(dc, self.format, &pfd()) != 0 }
    }

    pub fn make_current(&self, dc: HDC) -> bool {
        unsafe { wglMakeCurrent(dc, self.ctx) != 0 }
    }

    pub fn make_home_current(&self) {
        self.make_current(self.home);
    }

    /// draw to one window while reading another (`--same`); false when the driver cannot
    pub fn make_current_read(&self, draw: HDC, read: HDC) -> bool {
        self.read.is_some_and(|f| unsafe { f(draw, read, self.ctx) != 0 })
    }

    /// not vsync; per window, call with it current
    pub fn no_vsync(&self) {
        if let Some(f) = self.interval {
            unsafe { f(0) };
        }
    }
}
