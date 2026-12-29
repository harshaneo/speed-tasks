//! Names of far-away PCs that Windows still remembers, and fetching something from the internet when the person asks.

use super::{Handle, ended, last_error, text_at};
use std::collections::HashMap;
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr::{null, null_mut};

#[repr(C)]
struct Remembered {
    next: *mut Remembered,
    name: *mut u16,
    kind: u16,
    bytes: u16,
    flags: u32,
}

#[repr(C)]
struct Record {
    next: *const Record,
    name: *const u16,
    kind: u16,
    bytes: u16,
    flags: u32,
    keeps: [u32; 2],
    data: [u8; 16],
}

late! { "dnsapi.dll":
    fn DnsGetCacheDataTable(into: *mut *mut Remembered) -> i32, or 0;
    fn DnsQuery_W(name: *const u16, kind: u16, how: u32, more: *const c_void, into: *mut *mut Record, zero: *const c_void) -> i32, or 1;
    fn DnsFree(what: *mut c_void, how: i32) -> (), or ();
}

/// Which name belongs to which address, from what Windows looked up not long ago. Nothing is asked on the internet.
pub fn names() -> HashMap<IpAddr, String> {
    const ONLY_REMEMBERED: u32 = 0x10;
    let mut all = HashMap::new();
    // SAFETY: Windows gives a chain that is ours; each link is read, then given back once. Records are read as far as
    // their kind says.
    unsafe {
        let mut at = null_mut();
        if DnsGetCacheDataTable(&mut at) == 0 {
            return all;
        }
        while !at.is_null() {
            let one = &*at;
            let (next, name) = (one.next, text_at(one.name));
            if matches!(one.kind, 1 | 28) && !name.is_empty() {
                let mut first = null_mut();
                if DnsQuery_W(ended(&name).as_ptr(), one.kind, ONLY_REMEMBERED, null(), &mut first, null()) == 0 {
                    let mut record: *const Record = first;
                    while !record.is_null() {
                        // Only the bytes that are there may be touched.
                        let (kind, bytes, data) = ((*record).kind, (*record).bytes, (&raw const (*record).data).cast::<u8>());
                        let address = match (kind, bytes) {
                            (1, 4..) => Some(IpAddr::V4(Ipv4Addr::from(*data.cast::<[u8; 4]>()))),
                            (28, 16..) => Some(IpAddr::V6(Ipv6Addr::from(*data.cast::<[u8; 16]>()))),
                            _ => None,
                        };
                        if let Some(address) = address {
                            all.entry(address).or_insert_with(|| name.clone());
                        }
                        record = (*record).next;
                    }
                }
                if !first.is_null() {
                    DnsFree(first.cast(), 1);
                }
            }
            DnsFree(one.name.cast(), 0);
            DnsFree(at.cast(), 0);
            at = next;
        }
    }
    all
}

#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(who: *const u16, how: u32, proxy: *const u16, not: *const u16, flags: u32) -> Handle;
    fn WinHttpSetTimeouts(session: Handle, find: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(session: Handle, host: *const u16, port: u16, zero: u32) -> Handle;
    fn WinHttpOpenRequest(connection: Handle, verb: *const u16, path: *const u16, version: *const u16, from: *const u16, kinds: *const *const u16, flags: u32) -> Handle;
    fn WinHttpSendRequest(request: Handle, headers: *const u16, long: u32, body: *const c_void, bytes: u32, all: u32, context: usize) -> i32;
    fn WinHttpReceiveResponse(request: Handle, zero: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(request: Handle, what: u32, name: *const u16, into: *mut c_void, bytes: *mut u32, index: *mut u32) -> i32;
    fn WinHttpReadData(request: Handle, into: *mut c_void, bytes: u32, got: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: Handle) -> i32;
}

struct Http(Handle);

impl Drop for Http {
    fn drop(&mut self) {
        // SAFETY: ours, and closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn http(handle: Handle) -> Result<Http, u32> {
    if handle.is_null() { Err(last_error()) } else { Ok(Http(handle)) }
}

/// Always encrypted. Gives the answer's number and what came. `far` hears how many bytes there are so far, and of how
/// many if that is known, and says whether to go on.
pub fn fetch(host: &str, path: &str, headers: &str, most: usize, mut far: impl FnMut(usize, Option<usize>) -> bool) -> Result<(u32, Vec<u8>), u32> {
    const STOPPED: u32 = 1223;
    const ENCRYPTED: u32 = 0x0080_0000;
    let headers: Vec<u16> = headers.encode_utf16().collect();
    // SAFETY: texts end in 0 or are passed with their length, handles are closed in the right order, and spaces are
    // passed with their true size.
    unsafe {
        let session = http(WinHttpOpen(ended("Speed Tasks").as_ptr(), 4, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 8000, 8000, 15000, 15000);
        let connection = http(WinHttpConnect(session.0, ended(host).as_ptr(), 443, 0))?;
        let request = http(WinHttpOpenRequest(connection.0, ended("GET").as_ptr(), ended(path).as_ptr(), null(), null(), null(), ENCRYPTED))?;
        if WinHttpSendRequest(request.0, if headers.is_empty() { null() } else { headers.as_ptr() }, headers.len() as u32, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(last_error());
        }
        let number = |what: u32| {
            let (mut n, mut bytes) = (0u32, 4);
            (WinHttpQueryHeaders(request.0, what | 0x2000_0000, null(), (&raw mut n).cast(), &mut bytes, null_mut()) != 0).then_some(n)
        };
        let (status, long) = (number(19).unwrap_or(0), number(5).map(|n| n as usize));
        let (mut all, mut piece) = (Vec::new(), vec![0u8; 1 << 16]);
        loop {
            let mut got = 0;
            if WinHttpReadData(request.0, piece.as_mut_ptr().cast(), piece.len() as u32, &mut got) == 0 {
                return Err(last_error());
            }
            if got == 0 {
                break;
            }
            all.extend_from_slice(&piece[..got as usize]);
            if all.len() > most || !far(all.len(), long) {
                return Err(STOPPED);
            }
        }
        // A connection that ends early must not pass for a whole file.
        if long.is_some_and(|long| long != all.len()) {
            return Err(38);
        }
        Ok((status, all))
    }
}

#[repr(C)]
struct Blob {
    bytes: u32,
    at: *mut u8,
}

#[link(name = "crypt32")]
unsafe extern "system" {
    fn CryptProtectData(from: *const Blob, about: *const u16, more: *const Blob, zero: *const c_void, ask: *const c_void, flags: u32, into: *mut Blob) -> i32;
    fn CryptUnprotectData(from: *const Blob, about: *mut *mut u16, more: *const Blob, zero: *const c_void, ask: *const c_void, flags: u32, into: *mut Blob) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(what: *mut c_void) -> *mut c_void;
}

fn locked(from: &[u8], lock: bool) -> Option<Vec<u8>> {
    let given = Blob { bytes: from.len() as u32, at: from.as_ptr().cast_mut() };
    let mut out = Blob { bytes: 0, at: null_mut() };
    // SAFETY: what is given is only read. What comes back is copied and given back once. 1: ask nobody.
    unsafe {
        let worked = if lock { CryptProtectData(&given, null(), null(), null(), null(), 1, &mut out) } else { CryptUnprotectData(&given, null_mut(), null(), null(), null(), 1, &mut out) };
        if worked == 0 || out.at.is_null() {
            return None;
        }
        let all = std::slice::from_raw_parts(out.at, out.bytes as usize).to_vec();
        std::slice::from_raw_parts_mut(out.at, out.bytes as usize).fill(0);
        LocalFree(out.at.cast());
        Some(all)
    }
}

/// Locks something so that only this person can open it, on this PC. As letters and digits.
pub fn lock(secret: &str) -> Option<String> {
    Some(locked(secret.as_bytes(), true)?.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn unlock(kept: &str) -> Option<String> {
    let bytes = (0..kept.len() / 2).map(|n| u8::from_str_radix(kept.get(n * 2..n * 2 + 2)?, 16).ok()).collect::<Option<Vec<_>>>()?;
    String::from_utf8(locked(&bytes, false)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_comes_back() {
        let kept = lock("made up").unwrap();
        assert!(!kept.contains("made up") && kept.len() > 40);
        assert_eq!(unlock(&kept).as_deref(), Some("made up"));
        assert_eq!((unlock("zz"), unlock("00ff")), (None, None));
    }

    #[test]
    fn remembered_names() {
        // What is in there depends on the PC, but no names may be empty.
        let all = names();
        println!("{} names", all.len());
        assert!(all.values().all(|n| !n.is_empty()));
    }
}
