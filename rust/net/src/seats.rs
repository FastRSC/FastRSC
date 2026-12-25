//! A bound on the connections a listener serves on threads of their own: so many in all, and so many from one host,
//! an IPv6 host being its /64. A connection is served while it holds a [`Seat`]; one that finds none free is closed.

use crate::Locked;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

/// The connections open, in all and by host.
pub struct Seats {
    most: usize,
    per_host: usize,
    open: Mutex<Open>,
}

#[derive(Default)]
struct Open {
    all: usize,
    by_host: HashMap<u128, usize>,
}

/// A connection's place, given back as it drops.
pub struct Seat {
    seats: Arc<Seats>,
    host: Option<u128>,
}

/// The host a bound counts `ip` as: an IPv4 address (an IPv4-mapped one too) alone, an IPv6 one by its /64.
fn host(ip: IpAddr) -> u128 {
    match ip {
        IpAddr::V4(v4) => u128::from(u32::from(v4)),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => u128::from(u32::from(v4)),
            None => u128::from(v6) & !((1u128 << 64) - 1),
        },
    }
}

impl Seats {
    /// `most` connections at once in all, `per_host` of them from one host.
    pub fn new(most: usize, per_host: usize) -> Arc<Seats> {
        Arc::new(Seats { most, per_host, open: Mutex::new(Open::default()) })
    }

    /// A seat for a connection from `from`, none when the bound is reached: counted in all and by its host, or in
    /// all alone for none (a peer whose word on its clients is taken, which speaks for many).
    pub fn take(self: &Arc<Seats>, from: Option<IpAddr>) -> Option<Seat> {
        let mut open = self.open.locked();
        if open.all >= self.most {
            return None;
        }
        let host = from.map(host);
        if let Some(h) = host {
            let n = open.by_host.entry(h).or_insert(0);
            if *n >= self.per_host {
                return None;
            }
            *n += 1;
        }
        open.all += 1;
        Some(Seat { seats: self.clone(), host })
    }

    /// The connections holding a seat.
    pub fn taken(&self) -> usize {
        self.open.locked().all
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut open = self.seats.open.locked();
        open.all -= 1;
        if let Some(h) = self.host
            && let Some(n) = open.by_host.get_mut(&h)
        {
            *n -= 1;
            if *n == 0 {
                open.by_host.remove(&h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Seats;
    use std::net::IpAddr;

    fn ip(s: &str) -> Option<IpAddr> {
        Some(s.parse().expect("an address"))
    }

    #[test]
    fn a_host_and_all_are_held_to_their_bounds_and_a_seat_dropped_is_free_again() {
        let seats = Seats::new(4, 2);
        let a = [seats.take(ip("192.0.2.1")), seats.take(ip("::ffff:192.0.2.1"))];
        assert!(a.iter().all(Option::is_some));
        assert!(seats.take(ip("192.0.2.1")).is_none(), "the host's bound");
        let v6 = seats.take(ip("2001:db8::1"));
        assert!(v6.is_some());
        let same_64 = seats.take(ip("2001:db8::ffff:2"));
        assert!(same_64.is_some());
        assert!(seats.take(ip("2001:db8::3")).is_none(), "an IPv6 host is its /64");
        assert!(seats.take(None).is_none(), "the bound in all");
        drop(same_64);
        let other = seats.take(ip("2001:db8:0:1::1"));
        assert!(other.is_some(), "another /64, a seat given back");
        assert_eq!(seats.taken(), 4);
        drop(a);
        assert!(seats.take(None).is_some());
    }
}
