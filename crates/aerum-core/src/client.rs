use std::collections::HashMap;
use std::ffi::CString;
use std::slice;
use std::sync::{Arc, Mutex};

use aeron_rs::aeron::Aeron;
use aeron_rs::concurrent::atomic_buffer::{AlignedBuffer, AtomicBuffer};
use aeron_rs::concurrent::logbuffer::header::Header;
use aeron_rs::context::Context;
use aeron_rs::publication::Publication;
use aeron_rs::subscription::Subscription;
use aeron_rs::utils::types::Index;

use crate::{Command, FnId, Request, Response, router::Router, transport::Transport};

const REQUEST_STREAM:  i32 = 10;
const RESPONSE_STREAM: i32 = 11;
const FRAGMENT_LIMIT:  i32 = 10;

fn str_to_c(val: &str) -> CString {
    CString::new(val).expect("Error converting str to CString")
}

pub struct AerumClient {
    _aeron:       Aeron, // must outlive publication and subscription
    publication:  Arc<Mutex<Publication>>,
    subscription: Arc<Mutex<Subscription>>,
    route_map:    HashMap<String, u8>,
}

impl AerumClient {
    pub fn with_router(router: Router, transport: Transport) -> Self {
        Self::build(router.route_map(), transport)
    }

    fn build(route_map: HashMap<String, u8>, transport: Transport) -> Self {
        let request_channel  = transport.request_channel();
        let response_channel = transport.response_channel();

        let mut aeron =
            Aeron::new(Context::new()).expect("failed to connect to aeron media driver");

        let pub_id = aeron
            .add_publication(str_to_c(&request_channel), REQUEST_STREAM)
            .expect("add publication");
        let sub_id = aeron
            .add_subscription(str_to_c(&response_channel), RESPONSE_STREAM)
            .expect("add subscription");

        let publication = loop {
            if let Ok(p) = aeron.find_publication(pub_id) {
                break p;
            }
            std::thread::yield_now();
        };

        let subscription = loop {
            if let Ok(s) = aeron.find_subscription(sub_id) {
                break s;
            }
            std::thread::yield_now();
        };

        Self { _aeron: aeron, publication, subscription, route_map }
    }

    pub fn call<Req, Resp>(&self, name: &str, req: Req) -> Resp
    where
        Req: Into<Request>,
        Resp: From<Response>,
    {
        let &fn_id_byte = self.route_map
            .get(name)
            .unwrap_or_else(|| panic!("unknown route: {name}"));
        let wire_resp = self.raw_call(FnId(fn_id_byte), req.into());
        Resp::from(wire_resp)
    }

    fn raw_call(&self, fn_id: FnId, request: Request) -> Response {
        self.send(Command { fn_id, request });
        self.recv()
    }

    fn send(&self, cmd: Command) {
        let encoded = cmd.encode();
        let aligned = AlignedBuffer::with_capacity(Command::WIRE_SIZE as Index);
        let buf = AtomicBuffer::from_aligned(&aligned);
        buf.put_bytes(0, &encoded);
        let _ = self
            .publication
            .lock()
            .unwrap()
            .offer_part(buf, 0, Command::WIRE_SIZE as Index);
    }

    fn recv(&self) -> Response {
        loop {
            let mut result: Option<Response> = None;
            {
                let mut handler =
                    |buffer: &AtomicBuffer, offset: Index, length: Index, _: &Header| {
                        let bytes = unsafe {
                            slice::from_raw_parts(
                                buffer.buffer().offset(offset as isize),
                                length as usize,
                            )
                        };
                        if let Some(resp) = Response::decode(bytes) {
                            result = Some(resp);
                        }
                    };
                self.subscription
                    .lock()
                    .unwrap()
                    .poll(&mut handler, FRAGMENT_LIMIT);
            }
            if let Some(resp) = result {
                return resp;
            }
        }
    }
}
