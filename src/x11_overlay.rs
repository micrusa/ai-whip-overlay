//! Native X11 override-redirect shaped overlay window with server-side Pixmap caching.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::process::Command;
use std::ptr;

const INPUT_OUTPUT: c_uint = 1;
const CW_BACK_PIXEL: c_ulong = 1 << 1;
const CW_BORDER_PIXEL: c_ulong = 1 << 3;
const CW_OVERRIDE_REDIRECT: c_ulong = 1 << 9;
const CW_EVENT_MASK: c_ulong = 1 << 11;

const BUTTON_PRESS_MASK: c_long = 1 << 2;
const EXPOSURE_MASK: c_long = 1 << 15;
const STRUCTURE_NOTIFY_MASK: c_long = 1 << 17;

const BUTTON_PRESS: c_int = 4;
const BUTTON1: c_uint = 1;

const Z_PIXMAP: c_int = 2;
const SHAPE_BOUNDING: c_int = 0;
const SHAPE_SET: c_int = 0;

#[repr(C)]
struct XSetWindowAttributes {
    background_pixmap: c_ulong,
    background_pixel: c_ulong,
    border_pixmap: c_ulong,
    border_pixel: c_ulong,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    event_mask: c_long,
    do_not_propagate_mask: c_long,
    override_redirect: c_int,
    colormap: c_ulong,
    cursor: c_ulong,
}

#[repr(C)]
struct XImage {
    width: c_int,
    height: c_int,
    xoffset: c_int,
    format: c_int,
    data: *mut c_char,
    byte_order: c_int,
    bitmap_unit: c_int,
    bitmap_bit_order: c_int,
    bitmap_pad: c_int,
    depth: c_int,
    bytes_per_line: c_int,
    bits_per_pixel: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
    obdata: *mut c_void,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct XButtonEvent {
    r#type: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    state: c_uint,
    button: c_uint,
    same_screen: c_int,
}

#[repr(C)]
union XEvent {
    r#type: c_int,
    xbutton: XButtonEvent,
    pad: [c_long; 24],
}

extern "C" {
    fn XOpenDisplay(display_name: *const c_char) -> *mut c_void;
    fn XCloseDisplay(display: *mut c_void) -> c_int;
    fn XDefaultScreen(display: *mut c_void) -> c_int;
    fn XRootWindow(display: *mut c_void, screen_number: c_int) -> c_ulong;
    fn XDefaultVisual(display: *mut c_void, screen_number: c_int) -> *mut c_void;
    fn XDefaultDepth(display: *mut c_void, screen_number: c_int) -> c_int;

    fn XCreateWindow(
        display: *mut c_void,
        parent: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        depth: c_int,
        class: c_uint,
        visual: *mut c_void,
        valuemask: c_ulong,
        attributes: *mut XSetWindowAttributes,
    ) -> c_ulong;
    fn XDestroyWindow(display: *mut c_void, w: c_ulong) -> c_int;

    fn XCreateGC(
        display: *mut c_void,
        d: c_ulong,
        valuemask: c_ulong,
        values: *mut c_void,
    ) -> *mut c_void;
    fn XFreeGC(display: *mut c_void, gc: *mut c_void) -> c_int;

    fn XMapRaised(display: *mut c_void, w: c_ulong) -> c_int;
    fn XUnmapWindow(display: *mut c_void, w: c_ulong) -> c_int;
    fn XMoveResizeWindow(
        display: *mut c_void,
        w: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
    fn XPending(display: *mut c_void) -> c_int;
    fn XNextEvent(display: *mut c_void, event_return: *mut XEvent) -> c_int;

    fn XCreatePixmap(
        display: *mut c_void,
        d: c_ulong,
        width: c_uint,
        height: c_uint,
        depth: c_uint,
    ) -> c_ulong;
    fn XCopyArea(
        display: *mut c_void,
        src: c_ulong,
        dest: c_ulong,
        gc: *mut c_void,
        src_x: c_int,
        src_y: c_int,
        width: c_uint,
        height: c_uint,
        dest_x: c_int,
        dest_y: c_int,
    ) -> c_int;

    fn XCreateImage(
        display: *mut c_void,
        visual: *mut c_void,
        depth: c_uint,
        format: c_int,
        offset: c_int,
        data: *mut c_char,
        width: c_uint,
        height: c_uint,
        bitmap_pad: c_int,
        bytes_per_line: c_int,
    ) -> *mut XImage;
    fn XPutImage(
        display: *mut c_void,
        d: c_ulong,
        gc: *mut c_void,
        image: *mut XImage,
        src_x: c_int,
        src_y: c_int,
        dest_x: c_int,
        dest_y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XCreateBitmapFromData(
        display: *mut c_void,
        d: c_ulong,
        data: *const c_char,
        width: c_uint,
        height: c_uint,
    ) -> c_ulong;
    fn XFreePixmap(display: *mut c_void, pixmap: c_ulong) -> c_int;
    fn XFree(data: *mut c_void) -> c_int;

    fn XShapeCombineMask(
        display: *mut c_void,
        dest: c_ulong,
        dest_kind: c_int,
        x_off: c_int,
        y_off: c_int,
        src: c_ulong,
        op: c_int,
    );
}

/// Server-side cached X11 frame (color Pixmap + 1-bit XShape mask Pixmap).
#[derive(Copy, Clone)]
pub struct CachedFrame {
    pub color_pixmap: c_ulong,
    pub mask_pixmap: c_ulong,
    pub width: u32,
    pub height: u32,
}

/// Return (x, y, width, height) of the chosen or primary monitor via `xrandr --current` (no EDID probe).
pub fn get_monitor_geometry(monitor_name: Option<&str>) -> (i32, i32, u32, u32) {
    let out = match Command::new("xrandr").arg("--current").output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => return (0, 0, 1920, 1080),
    };

    let mut fallback: Option<(i32, i32, u32, u32)> = None;
    let mut primary: Option<(i32, i32, u32, u32)> = None;

    for line in out.lines() {
        let mut parts = line.split_whitespace();
        let name = match parts.next() {
            Some(n) => n,
            None => continue,
        };
        if parts.next() != Some("connected") {
            continue;
        }
        let next = match parts.next() {
            Some(tok) => tok,
            None => continue,
        };
        let (is_primary, geom_tok) = if next == "primary" {
            match parts.next() {
                Some(g) => (true, g),
                None => continue,
            }
        } else {
            (false, next)
        };

        if let Some(geom) = parse_xrandr_geom(geom_tok) {
            if monitor_name == Some(name) {
                return geom;
            }
            if is_primary {
                primary = Some(geom);
            }
            if fallback.is_none() {
                fallback = Some(geom);
            }
        }
    }

    primary.or(fallback).unwrap_or((0, 0, 1920, 1080))
}

fn parse_xrandr_geom(tok: &str) -> Option<(i32, i32, u32, u32)> {
    let (wh, xy) = tok.split_once('+')?;
    let (w_s, h_s) = wh.split_once('x')?;
    let (x_s, y_s) = xy.split_once('+')?;
    Some((
        x_s.parse().ok()?,
        y_s.parse().ok()?,
        w_s.parse().ok()?,
        h_s.parse().ok()?,
    ))
}

pub struct X11ShapedOverlay {
    dpy: *mut c_void,
    win: c_ulong,
    gc: *mut c_void,
    visual: *mut c_void,
    depth: c_int,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    visible: bool,
    allocated_pixmaps: Vec<c_ulong>,
}

impl X11ShapedOverlay {
    pub fn new(width: u32, height: u32, x: i32, y: i32) -> Result<Self, String> {
        unsafe {
            let dpy = XOpenDisplay(ptr::null());
            if dpy.is_null() {
                return Err("Cannot open X11 display (is DISPLAY set?)".to_string());
            }
            let screen = XDefaultScreen(dpy);
            let root = XRootWindow(dpy, screen);
            let visual = XDefaultVisual(dpy, screen);
            let depth = XDefaultDepth(dpy, screen);

            let mut attrs = XSetWindowAttributes {
                background_pixmap: 0,
                background_pixel: 0,
                border_pixmap: 0,
                border_pixel: 0,
                bit_gravity: 0,
                win_gravity: 0,
                backing_store: 0,
                backing_planes: 0,
                backing_pixel: 0,
                save_under: 0,
                event_mask: EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK | BUTTON_PRESS_MASK,
                do_not_propagate_mask: 0,
                override_redirect: 1,
                colormap: 0,
                cursor: 0,
            };

            let mask = CW_OVERRIDE_REDIRECT | CW_BACK_PIXEL | CW_BORDER_PIXEL | CW_EVENT_MASK;
            let win = XCreateWindow(
                dpy,
                root,
                x as c_int,
                y as c_int,
                width as c_uint,
                height as c_uint,
                0,
                depth,
                INPUT_OUTPUT,
                visual,
                mask,
                &mut attrs,
            );
            let gc = XCreateGC(dpy, win, 0, ptr::null_mut());
            XFlush(dpy);

            Ok(Self {
                dpy,
                win,
                gc,
                visual,
                depth,
                x,
                y,
                width,
                height,
                visible: false,
                allocated_pixmaps: Vec::new(),
            })
        }
    }

    /// Upload a rendered BGRA frame ONCE into server-side X11 Pixmaps (color + 1-bit shape mask).
    pub fn upload_frame(&mut self, bgra: &[u8], width: u32, height: u32) -> CachedFrame {
        let row_bytes = ((width + 7) / 8) as usize;
        let mut mask_buf = vec![0u8; row_bytes * (height as usize)];

        let w_usize = width as usize;
        let h_usize = height as usize;
        for y in 0..h_usize {
            let src_row = y * w_usize * 4;
            let dst_row = y * row_bytes;
            for x in 0..w_usize {
                if bgra[src_row + x * 4 + 3] >= 85 {
                    mask_buf[dst_row + (x >> 3)] |= 1u8 << (x & 7);
                }
            }
        }

        unsafe {
            let mask_pixmap = XCreateBitmapFromData(
                self.dpy,
                self.win,
                mask_buf.as_ptr() as *const c_char,
                width as c_uint,
                height as c_uint,
            );
            let color_pixmap = XCreatePixmap(
                self.dpy,
                self.win,
                width as c_uint,
                height as c_uint,
                self.depth as c_uint,
            );

            let ximg = XCreateImage(
                self.dpy,
                self.visual,
                self.depth as c_uint,
                Z_PIXMAP,
                0,
                bgra.as_ptr() as *mut c_char,
                width as c_uint,
                height as c_uint,
                32,
                (width * 4) as c_int,
            );
            if !ximg.is_null() {
                XPutImage(
                    self.dpy,
                    color_pixmap,
                    self.gc,
                    ximg,
                    0,
                    0,
                    0,
                    0,
                    width as c_uint,
                    height as c_uint,
                );
                (*ximg).data = ptr::null_mut();
                XFree(ximg as *mut c_void);
            }

            if mask_pixmap != 0 {
                self.allocated_pixmaps.push(mask_pixmap);
            }
            if color_pixmap != 0 {
                self.allocated_pixmaps.push(color_pixmap);
            }

            CachedFrame {
                color_pixmap,
                mask_pixmap,
                width,
                height,
            }
        }
    }

    pub fn move_resize(&mut self, x: i32, y: i32, width: u32, height: u32) {
        if (x, y, width, height) != (self.x, self.y, self.width, self.height) {
            self.x = x;
            self.y = y;
            self.width = width;
            self.height = height;
            unsafe {
                XMoveResizeWindow(
                    self.dpy,
                    self.win,
                    x as c_int,
                    y as c_int,
                    width as c_uint,
                    height as c_uint,
                );
            }
        }
    }

    /// Blit a pre-uploaded server-side frame (zero Cairo work, zero pixel transfer).
    pub fn present_cached(&mut self, frame: &CachedFrame) {
        unsafe {
            if frame.mask_pixmap != 0 {
                XShapeCombineMask(
                    self.dpy,
                    self.win,
                    SHAPE_BOUNDING,
                    0,
                    0,
                    frame.mask_pixmap,
                    SHAPE_SET,
                );
            }
            if frame.color_pixmap != 0 {
                XCopyArea(
                    self.dpy,
                    frame.color_pixmap,
                    self.win,
                    self.gc,
                    0,
                    0,
                    frame.width as c_uint,
                    frame.height as c_uint,
                    0,
                    0,
                );
            }
            XFlush(self.dpy);
        }
    }

    pub fn show(&mut self) {
        if !self.visible {
            unsafe {
                XMapRaised(self.dpy, self.win);
                XFlush(self.dpy);
            }
            self.visible = true;
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                XUnmapWindow(self.dpy, self.win);
                XFlush(self.dpy);
            }
            self.visible = false;
        }
    }

    /// Drain pending X11 events and return how many left-button clicks occurred on the drawn pixels.
    pub fn poll_left_clicks(&mut self) -> u32 {
        let mut clicks = 0u32;
        unsafe {
            let mut ev = XEvent { pad: [0; 24] };
            while XPending(self.dpy) > 0 {
                XNextEvent(self.dpy, &mut ev);
                if ev.r#type == BUTTON_PRESS && ev.xbutton.button == BUTTON1 {
                    clicks += 1;
                }
            }
        }
        clicks
    }
}

impl Drop for X11ShapedOverlay {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe {
                for &pm in &self.allocated_pixmaps {
                    XFreePixmap(self.dpy, pm);
                }
                XFreeGC(self.dpy, self.gc);
                XDestroyWindow(self.dpy, self.win);
                XCloseDisplay(self.dpy);
            }
            self.dpy = ptr::null_mut();
        }
    }
}
