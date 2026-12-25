//! A television and the phone beside it finding each other through the system's Bonjour, on Apple's systems. It needs
//! only `_p2p._udp` under `NSBonjourServices` and `NSLocalNetworkUsageDescription` in the Info.plist. The helper says
//! what to announce and takes what was found: nothing here reads the records, and everything in them is untrusted.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::discover::apple::{
    Code, DNSServiceBrowse, DNSServiceProcessResult, DNSServiceRefDeallocate, DNSServiceRefSockFD, DNSServiceResolve,
    FLAG_ADD, POLL_IN, PollFd, Service, poll, string,
};

const KIND: &str = "_p2p._udp";
/// The most devices asked about at once: anything on the network can announce itself.
const MOST: usize = 32;
/// How often the thread sees whether it is still wanted, in milliseconds. It runs only while a television is being set up.
const LOOK: i32 = 250;

type RegisterReply =
    unsafe extern "C" fn(Service, u32, Code, *const c_char, *const c_char, *const c_char, *mut c_void);

unsafe extern "C" {
    fn DNSServiceRegister(
        service: *mut Service,
        flags: u32,
        interface: u32,
        name: *const c_char,
        kind: *const c_char,
        domain: *const c_char,
        host: *const c_char,
        port: u16,
        length: u16,
        record: *const u8,
        reply: Option<RegisterReply>,
        context: *mut c_void,
    ) -> Code;
}

/// A TXT record of these strings, each after its length. One too long for a record is left out.
fn record(entries: &[String]) -> Vec<u8> {
    let mut record = Vec::new();
    for entry in entries {
        let Ok(length) = u8::try_from(entry.len()) else { continue };
        if record.len() + 1 + entry.len() > usize::from(u16::MAX) {
            break;
        }
        record.push(length);
        record.extend_from_slice(entry.as_bytes());
    }
    record
}

/// The strings of a TXT record.
fn entries(mut record: &[u8]) -> Vec<String> {
    let mut entries = Vec::new();
    while let Some((&length, rest)) = record.split_first() {
        let Some((entry, rest)) = rest.split_at_checked(length.into()) else { break };
        if let Ok(entry) = std::str::from_utf8(entry)
            && !entry.is_empty()
        {
            entries.push(entry.to_owned());
        }
        record = rest;
    }
    entries
}

/// What is announced, for as long as this is held.
pub(super) struct Announced(Service);

// SAFETY: the service is used by nothing but its owner, which only lets it go.
unsafe impl Send for Announced {}

impl Announced {
    pub(super) fn new(service: &str, name: &str, port: u16, txt: &[String]) -> Option<Self> {
        let (kind, name) = (CString::new(service).ok()?, CString::new(name).ok()?);
        let record = record(txt);
        let length = u16::try_from(record.len()).ok()?;
        let mut made: Service = std::ptr::null_mut();
        // SAFETY: the strings and the record last for the call, which copies them. With no reply asked for, the system
        // keeps the registration until the service is let go of, and nothing has to be read from it.
        let code = unsafe {
            DNSServiceRegister(
                &mut made,
                0,
                0,
                name.as_ptr(),
                kind.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                port.to_be(),
                length,
                record.as_ptr(),
                None,
                std::ptr::null_mut(),
            )
        };
        if code != 0 {
            log::warn!("The system wouldn't announce this device: {code}");
            return None;
        }
        Some(Self(made))
    }
}

impl Drop for Announced {
    fn drop(&mut self) {
        // SAFETY: made by `new`, and let go of once.
        unsafe { DNSServiceRefDeallocate(self.0) };
    }
}

/// What the replies note, for the loop to take.
#[derive(Default)]
struct Heard {
    /// Instances that came (`true`) or went: name, network interface and domain.
    browsed: Vec<(bool, String, u32, String)>,
    records: Vec<Vec<u8>>,
}

unsafe extern "C" fn browsed(
    _: Service,
    flags: u32,
    interface: u32,
    code: Code,
    name: *const c_char,
    _kind: *const c_char,
    domain: *const c_char,
    context: *mut c_void,
) {
    if code != 0 {
        return;
    }
    // SAFETY: the context is the cell `look` made, which outlives every service; replies run on its thread only.
    let heard = unsafe { &*context.cast::<RefCell<Heard>>() };
    heard.borrow_mut().browsed.push((flags & FLAG_ADD != 0, string(name), interface, string(domain)));
}

unsafe extern "C" fn resolved(
    _: Service,
    _flags: u32,
    _interface: u32,
    code: Code,
    _full: *const c_char,
    _host: *const c_char,
    _port: u16,
    length: u16,
    record: *const u8,
    context: *mut c_void,
) {
    if code != 0 || record.is_null() {
        return;
    }
    // SAFETY: as for `browsed`; the record is as long as the system says.
    let (heard, record) = unsafe {
        (&*context.cast::<RefCell<Heard>>(), std::slice::from_raw_parts(record, length.into()).to_vec())
    };
    heard.borrow_mut().records.push(record);
}

/// Looking for devices that announce themselves, until this is let go of.
pub(super) struct Looking(Arc<AtomicBool>);

impl Looking {
    /// `found` is given the TXT strings of each device, on a thread of its own, and again when they change.
    pub(super) fn start(found: impl Fn(Vec<String>) + Send + 'static) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let watched = Arc::clone(&stop);
        let started = std::thread::Builder::new().name("witty-near".into()).spawn(move || look(&watched, &found));
        match started {
            Ok(_) => Some(Self(stop)),
            Err(error) => {
                log::error!("No thread to look for televisions: {error}");
                None
            }
        }
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn look(stop: &AtomicBool, found: &dyn Fn(Vec<String>)) {
    let heard = RefCell::new(Heard::default());
    let context = std::ptr::from_ref(&heard).cast_mut().cast::<c_void>();
    let Ok(kind) = CString::new(KIND) else { return };
    let mut browse: Service = std::ptr::null_mut();
    // SAFETY: the context outlives the browse, which is let go of at the end of this function.
    let code =
        unsafe { DNSServiceBrowse(&mut browse, 0, 0, kind.as_ptr(), std::ptr::null(), browsed, context) };
    if code != 0 {
        log::warn!("The system wouldn't look for televisions: {code}");
        return;
    }
    let mut asked: Vec<(String, u32, Service)> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let services: Vec<Service> = std::iter::once(browse).chain(asked.iter().map(|(.., service)| *service)).collect();
        let mut fds: Vec<PollFd> = services
            .iter()
            // SAFETY: every service here is alive.
            .map(|&service| PollFd { fd: unsafe { DNSServiceRefSockFD(service) }, events: POLL_IN, revents: 0 })
            .collect();
        // SAFETY: `fds` is as long as said.
        if unsafe { poll(fds.as_mut_ptr(), fds.len() as u32, LOOK) } <= 0 {
            continue;
        }
        for (&service, fd) in services.iter().zip(&fds) {
            if fd.revents & POLL_IN != 0 {
                // SAFETY: the service is alive; its replies run here and only note what was heard.
                let code = unsafe { DNSServiceProcessResult(service) };
                if code != 0 {
                    log::debug!("The system's search for televisions said {code}");
                }
            }
        }
        let now = heard.take();
        for record in now.records {
            let entries = entries(&record);
            if !entries.is_empty() && !stop.load(Ordering::Relaxed) {
                found(entries);
            }
        }
        for (came, name, interface, domain) in now.browsed {
            let at = asked.iter().position(|(known, on, _)| *known == name && *on == interface);
            if !came {
                if let Some(at) = at {
                    // SAFETY: taken from the list, so let go of once.
                    unsafe { DNSServiceRefDeallocate(asked.remove(at).2) };
                }
                continue;
            }
            if at.is_some() || asked.len() >= MOST {
                continue;
            }
            let (Ok(instance), Ok(domain)) = (CString::new(name.as_str()), CString::new(domain)) else { continue };
            let mut service: Service = std::ptr::null_mut();
            // SAFETY: the strings last for the call, and the context as above.
            let code = unsafe {
                DNSServiceResolve(
                    &mut service,
                    0,
                    interface,
                    instance.as_ptr(),
                    kind.as_ptr(),
                    domain.as_ptr(),
                    resolved,
                    context,
                )
            };
            if code == 0 {
                asked.push((name, interface, service));
            }
        }
    }
    for (.., service) in asked {
        // SAFETY: each is alive and let go of once.
        unsafe { DNSServiceRefDeallocate(service) };
    }
    // SAFETY: as above.
    unsafe { DNSServiceRefDeallocate(browse) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_keeps_every_string_and_takes_no_broken_one() {
        let strings = vec!["dnsaddr=/ip4/192.0.2.1".to_owned(), "dnsaddr=/ip4/192.0.2.2".to_owned()];
        assert_eq!(entries(&record(&strings)), strings);
        assert!(record(&["x".repeat(300)]).is_empty());
        assert!(entries(&[9, b'a']).is_empty());
    }

    /// The system's own Bonjour: what one announces, the other finds with its strings.
    #[test]
    fn what_is_announced_is_found() {
        let text = vec![format!("dnsaddr=test-{}-a", std::process::id()), "dnsaddr=test-b".to_owned()];
        let _announced = Announced::new(KIND, &format!("witty-test-{}", std::process::id()), 9, &text).unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        let _looking = Looking::start(move |found| drop(tell.send(found))).unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let found = told.recv_timeout(until.saturating_duration_since(std::time::Instant::now())).expect("found");
            if found == text {
                break;
            }
        }
    }
}
