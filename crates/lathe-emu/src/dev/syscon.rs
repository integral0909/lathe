//! SiFive-style test device used to power off with an exit code.
//!
//! Writing `0x5555` powers off with code 0, `(code << 16) | 0x3333` powers
//! off with `code`, and `0x7777` requests a reset.

pub const BASE: u64 = 0x0010_0000;
pub const SIZE: u64 = 0x1000;

pub const FINISHER_PASS: u32 = 0x5555;
pub const FINISHER_FAIL: u32 = 0x3333;
pub const FINISHER_RESET: u32 = 0x7777;

/// What a write to the device asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Poweroff(u32),
    Reset,
}

pub fn write(off: u64, v: u64) -> Option<Request> {
    if off != 0 {
        return None;
    }
    let v = v as u32;
    match v & 0xffff {
        FINISHER_PASS => Some(Request::Poweroff(0)),
        FINISHER_FAIL => Some(Request::Poweroff(v >> 16)),
        FINISHER_RESET => Some(Request::Reset),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert_eq!(write(0, 0x5555), Some(Request::Poweroff(0)));
        assert_eq!(write(0, (7 << 16) | 0x3333), Some(Request::Poweroff(7)));
        assert_eq!(write(0, 0x7777), Some(Request::Reset));
        assert_eq!(write(0, 0x1234), None);
        assert_eq!(write(4, 0x5555), None);
    }
}
