//! Finding servers with the system's own DNS-SD (`dns_sd.h`, in libSystem), on iOS, tvOS and macOS. Asking the
//! multicast group from our own socket takes Apple's multicast entitlement; browsing through the system takes only
//! `NSBonjourServices` and `NSLocalNetworkUsageDescription` in the Info.plist.
//!
//! One thread, as on the other systems: it waits (`poll`) on the sockets of the browse, of the resolves in flight and
//! of the one that wakes it to stop, so nothing runs while nothing is heard. The system says when a server has gone, so
//! nothing here times servers out.

#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::net::{Ipv4Addr, UdpSocket};
use std::os::fd::AsRawFd;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use witty_shell::Waker;

use super::{List, Rules, make, text};

pub(crate) type Service = *mut c_void;
pub(crate) type Code = i32;

pub(crate) type BrowseReply =
    unsafe extern "C" fn(Service, u32, u32, Code, *const c_char, *const c_char, *const c_char, *mut c_void);
pub(crate) type ResolveReply =
    unsafe extern "C" fn(Service, u32, u32, Code, *const c_char, *const c_char, u16, u16, *const u8, *mut c_void);
type AddressReply = unsafe extern "C" fn(Service, u32, u32, Code, *const c_char, *const u8, u32, *mut c_void);

unsafe extern "C" {
    pub(crate) fn DNSServiceBrowse(
        service: *mut Service,
        flags: u32,
        interface: u32,
        kind: *const c_char,
        domain: *const c_char,
        reply: BrowseReply,
        context: *mut c_void,
    ) -> Code;
    pub(crate) fn DNSServiceResolve(
        service: *mut Service,
        flags: u32,
        interface: u32,
        name: *const c_char,
        kind: *const c_char,
        domain: *const c_char,
        reply: ResolveReply,
        context: *mut c_void,
    ) -> Code;
    fn DNSServiceGetAddrInfo(
        service: *mut Service,
        flags: u32,
        interface: u32,
        protocol: u32,
        host: *const c_char,
        reply: AddressReply,
        context: *mut c_void,
    ) -> Code;
    pub(crate) fn DNSServiceRefSockFD(service: Service) -> i32;
    pub(crate) fn DNSServiceProcessResult(service: Service) -> Code;
    pub(crate) fn DNSServiceRefDeallocate(service: Service);
    pub(crate) fn poll(fds: *mut PollFd, count: u32, timeout: i32) -> i32;
}

#[repr(C)]
pub(crate) struct PollFd {
    pub(crate) fd: i32,
    pub(crate) events: i16,
    pub(crate) revents: i16,
}

pub(crate) const POLL_IN: i16 = 1;
/// A browse answer that adds a server, and not one that takes it away.
pub(crate) const FLAG_ADD: u32 = 2;
/// Addresses of the first kind only (IPv4): that's what the servers announce.
const PROTOCOL_IPV4: u32 = 1;
const KIND: &str = "_wittymedia._tcp";
/// `kDNSServiceErr_PolicyDenied`: the person hasn't let the app look at the local network.
const DENIED: Code = -65570;

/// What the system's answers amount to, noted by the replies and taken by the loop.
enum Event {
    Denied,
    Browsed { add: bool, name: String, interface: u32, domain: String },
    Resolved { op: usize, host: String, port: u16, text: Vec<u8> },
    Address { op: usize, address: Ipv4Addr },
}

type Queue = RefCell<Vec<Event>>;

/// What a reply is told about itself: where to note what it heard, and which step it is.
struct Context {
    queue: *const Queue,
    op: usize,
}

pub(crate) fn string(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: the system passes a NUL-ended string that lasts for the call.
    unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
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
    // SAFETY: the context is the one made for this browse, and its queue outlives it.
    let queue = unsafe { &*(*context.cast::<Context>()).queue };
    if code == DENIED {
        queue.borrow_mut().push(Event::Denied);
    }
    if code != 0 {
        return;
    }
    queue.borrow_mut().push(Event::Browsed {
        add: flags & FLAG_ADD != 0,
        name: string(name),
        interface,
        domain: string(domain),
    });
}

unsafe extern "C" fn resolved(
    _: Service,
    _flags: u32,
    _interface: u32,
    code: Code,
    _full: *const c_char,
    host: *const c_char,
    port: u16,
    length: u16,
    record: *const u8,
    context: *mut c_void,
) {
    if code != 0 {
        return;
    }
    // SAFETY: as for `browsed`; the text is as long as the system says.
    let (context, record) = unsafe {
        let record =
            if record.is_null() { Vec::new() } else { std::slice::from_raw_parts(record, length.into()).to_vec() };
        (&*context.cast::<Context>(), record)
    };
    // SAFETY: the queue outlives the context.
    let queue = unsafe { &*context.queue };
    queue.borrow_mut().push(Event::Resolved {
        op: context.op,
        host: string(host),
        port: u16::from_be(port),
        text: record,
    });
}

unsafe extern "C" fn addressed(
    _: Service,
    _flags: u32,
    _interface: u32,
    code: Code,
    _host: *const c_char,
    address: *const u8,
    _ttl: u32,
    context: *mut c_void,
) {
    if code != 0 || address.is_null() {
        return;
    }
    // SAFETY: as for `browsed`; a socket address is at least eight bytes, with its length and family first, and for an
    // IPv4 one the port after them and then the four bytes of the address.
    let (context, bytes) = unsafe { (&*context.cast::<Context>(), std::slice::from_raw_parts(address, 8)) };
    if bytes[1] != 2 {
        return;
    }
    // SAFETY: the queue outlives the context.
    let queue = unsafe { &*context.queue };
    let address = Ipv4Addr::new(bytes[4], bytes[5], bytes[6], bytes[7]);
    queue.borrow_mut().push(Event::Address { op: context.op, address });
}

/// One thing the system was asked, and what it is for.
struct Op {
    id: usize,
    service: Service,
    context: *mut Context,
    /// Which server it is for, as the system names it.
    name: String,
    interface: u32,
    /// What is known of it before its address is.
    port: u16,
    pairs: Vec<(String, String)>,
}

impl Op {
    fn finish(self) {
        // SAFETY: the service and the context were made for this and are let go of once.
        unsafe {
            DNSServiceRefDeallocate(self.service);
            drop(Box::from_raw(self.context));
        }
    }
}

/// A server of the browse, and the identity it said once that is known.
struct Known {
    name: String,
    interface: u32,
    id: Option<String>,
}

pub(super) fn listen(
    socket: &UdpSocket,
    rules: Rules,
    found: &Mutex<List>,
    (stop, denied): (&AtomicBool, &AtomicBool),
    waker: &Waker,
) {
    let queue: Queue = RefCell::new(Vec::new());
    let kind = CString::new(KIND).unwrap_or_default();
    let browse_context = Box::into_raw(Box::new(Context { queue: &queue, op: 0 }));
    let mut browse: Service = std::ptr::null_mut();
    // SAFETY: the pointers are for this call or last as long as the browse, which ends before they do.
    let code =
        unsafe { DNSServiceBrowse(&mut browse, 0, 0, kind.as_ptr(), std::ptr::null(), browsed, browse_context.cast()) };
    if code != 0 {
        log::warn!("The system wouldn't look for servers: {code}");
        if code == DENIED {
            denied.store(true, Ordering::Relaxed);
            waker.wake();
        }
        // SAFETY: made above and not used by anything.
        drop(unsafe { Box::from_raw(browse_context) });
        return;
    }
    let mut ops: Vec<Op> = Vec::new();
    let mut known: Vec<Known> = Vec::new();
    let mut next = 1;
    while !stop.load(Ordering::Relaxed) {
        // Waits for the system, or for the one packet that says to stop. Nothing else wakes it.
        let mut fds = vec![PollFd { fd: socket.as_raw_fd(), events: POLL_IN, revents: 0 }];
        // SAFETY: the services are alive until they are let go of below.
        fds.push(PollFd { fd: unsafe { DNSServiceRefSockFD(browse) }, events: POLL_IN, revents: 0 });
        fds.extend(ops.iter().map(|op| PollFd {
            // SAFETY: as above.
            fd: unsafe { DNSServiceRefSockFD(op.service) },
            events: POLL_IN,
            revents: 0,
        }));
        // SAFETY: `fds` is as long as said.
        let ready = unsafe { poll(fds.as_mut_ptr(), fds.len() as u32, -1) };
        if ready < 0 || stop.load(Ordering::Relaxed) {
            if ready >= 0 {
                break;
            }
            continue;
        }
        // The ones that have something are read. Their replies note events, which are dealt with after.
        let mut order: Vec<Service> = vec![browse];
        order.extend(ops.iter().map(|op| op.service));
        for (service, fd) in order.into_iter().zip(&fds[1..]) {
            if fd.revents & POLL_IN != 0 {
                // SAFETY: the service is alive; its replies run here and only note into the queue.
                let code = unsafe { DNSServiceProcessResult(service) };
                if code != 0 {
                    log::debug!("The system's search for servers said {code}");
                }
            }
        }
        let mut changed = false;
        for event in queue.take() {
            match event {
                Event::Denied => changed |= !denied.swap(true, Ordering::Relaxed),
                Event::Browsed { add: true, name, interface, domain } => {
                    let op = next;
                    next += 1;
                    // It was let after all.
                    changed |= denied.swap(false, Ordering::Relaxed);
                    let context = Box::into_raw(Box::new(Context { queue: &queue, op }));
                    let (instance, domain) = (CString::new(name.clone()), CString::new(domain));
                    let mut service: Service = std::ptr::null_mut();
                    let code = match (&instance, &domain) {
                        // SAFETY: the strings last for the call, and the context until the op is finished.
                        (Ok(instance), Ok(domain)) => unsafe {
                            DNSServiceResolve(
                                &mut service,
                                0,
                                interface,
                                instance.as_ptr(),
                                kind.as_ptr(),
                                domain.as_ptr(),
                                resolved,
                                context.cast(),
                            )
                        },
                        _ => -1,
                    };
                    if code == 0 {
                        known.push(Known { name: name.clone(), interface, id: None });
                        ops.push(Op { id: op, service, context, name, interface, port: 0, pairs: Vec::new() });
                    } else {
                        // SAFETY: made above and not used by anything.
                        drop(unsafe { Box::from_raw(context) });
                    }
                }
                Event::Browsed { add: false, name, interface, .. } => {
                    if let Some(at) = known.iter().position(|one| one.name == name && one.interface == interface)
                        && let (Some(id), Ok(mut list)) = (known.remove(at).id, found.lock())
                    {
                        changed |= list.remove(&id);
                    }
                }
                Event::Resolved { op, host, port, text: record } => {
                    let Some(at) = ops.iter().position(|one| one.id == op) else { continue };
                    let done = ops.remove(at);
                    // The resolve is over; the address is asked of the system next.
                    let (name, interface, pairs) = (done.name.clone(), done.interface, text(&record));
                    done.finish();
                    let (Ok(host), id) = (CString::new(host), op) else { continue };
                    let context = Box::into_raw(Box::new(Context { queue: &queue, op: id }));
                    let mut service: Service = std::ptr::null_mut();
                    // SAFETY: as above.
                    let code = unsafe {
                        DNSServiceGetAddrInfo(
                            &mut service,
                            0,
                            interface,
                            PROTOCOL_IPV4,
                            host.as_ptr(),
                            addressed,
                            context.cast(),
                        )
                    };
                    if code == 0 {
                        ops.push(Op { id, service, context, name, interface, port, pairs });
                    } else {
                        // SAFETY: made above and not used by anything.
                        drop(unsafe { Box::from_raw(context) });
                    }
                }
                Event::Address { op, address } => {
                    let Some(at) = ops.iter().position(|one| one.id == op) else { continue };
                    let done = ops.remove(at);
                    let value =
                        |key: &str| done.pairs.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
                    let speaks = value("api").is_none_or(|api| api == super::API);
                    let server = value("id").filter(|_| speaks).and_then(|id| {
                        make(
                            id,
                            value("name").unwrap_or_default(),
                            address,
                            done.port.into(),
                            value("tls") == Some("1"),
                            rules,
                        )
                    });
                    let (name, interface) = (done.name.clone(), done.interface);
                    done.finish();
                    if let Some(server) = server {
                        if let Some(one) = known.iter_mut().find(|one| one.name == name && one.interface == interface) {
                            one.id = Some(server.id.clone());
                        }
                        if let Ok(mut list) = found.lock() {
                            changed |= list.heard(server, Instant::now());
                        }
                    }
                }
            }
        }
        if changed && !stop.load(Ordering::Relaxed) {
            waker.wake();
        }
        // The packet that woke the thread to stop is read, and any other that came is let go.
        if fds[0].revents & POLL_IN != 0 {
            let mut scrap = [0_u8; 16];
            let _ = socket.set_nonblocking(true);
            let _ = socket.recv_from(&mut scrap);
        }
    }
    for op in ops {
        op.finish();
    }
    // SAFETY: made above, and the replies that used it are over.
    unsafe {
        DNSServiceRefDeallocate(browse);
        drop(Box::from_raw(browse_context));
    }
}
