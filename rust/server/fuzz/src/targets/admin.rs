//! The admin API's inputs ahead of its secret: an HTTP request's bytes on its port, and the JSON its bodies are read
//! as.

use fastrsc_admin::http::{Exchange, Handler, Response, Server};
use fastrsc_admin::json;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// JSON of any bytes: read, written and read again to the same value, its fields asked as the API asks them.
pub fn admin_json(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let Ok(v) = json::read(text) else { return };
    let written = json::write(&v);
    let again = json::read(&written).unwrap_or_else(|e| panic!("{written:?}, written, does not read: {e:?}"));
    assert_eq!(json::write(&again), written, "a value written and read again");
    for key in ["user", "id", "name", "realm", "limit", "after"] {
        if let Some(f) = v.get(key) {
            let _ = (f.as_str(), f.as_long(), f.as_bool(), f.as_list(), f.as_map(), f.is_null());
        }
    }
}

/// A handler that reads the body to its end, as each of the API's does, then answers with its length.
fn server() -> SocketAddr {
    static S: OnceLock<(Server, SocketAddr)> = OnceLock::new();
    S.get_or_init(|| {
        let handler: Arc<Handler> = Arc::new(|x: &mut Exchange<'_>| {
            let _ = (x.method(), x.raw_path(), x.raw_query(), x.header("content-type"), x.chunked());
            let mut buf = [0u8; 4096];
            let mut n = 0usize;
            while let Ok(k) = x.read_body(&mut buf) {
                if k == 0 {
                    break;
                }
                n += k;
            }
            Response { status: 200, headers: Vec::new(), body: Some(n.to_string().into_bytes()) }
        });
        let s = Server::start("127.0.0.1:0".parse().expect("an address"), handler).expect("the admin API's port");
        let a = s.address();
        (s, a)
    })
    .1
}

/// An HTTP request's bytes, sent whole on a connection to the API's server, which is then half-closed and read to
/// its end.
pub fn admin_http(data: &[u8]) {
    let Ok(mut c) = TcpStream::connect(server()) else { return };
    let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = c.write_all(data);
    let _ = c.shutdown(Shutdown::Write);
    let mut answer = Vec::new();
    let _ = c.read_to_end(&mut answer);
}
