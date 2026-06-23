use std::ffi::CString;
use std::slice;

use aeron_rs::aeron::Aeron;
use aeron_rs::concurrent::atomic_buffer::{AlignedBuffer, AtomicBuffer};
use aeron_rs::concurrent::logbuffer::header::Header;
use aeron_rs::context::Context;
use aeron_rs::utils::types::Index;

use crate::{Command, Response, router::Router, transport::Transport};

const REQUEST_STREAM:  i32 = 10;
const RESPONSE_STREAM: i32 = 11;
const FRAGMENT_LIMIT:  i32 = 10;

fn str_to_c(val: &str) -> CString {
    CString::new(val).expect("Error converting str to CString")
}

pub fn serve(router: Router, transport: Transport) {
    let registry         = router.into_registry();
    let request_channel  = transport.request_channel();
    let response_channel = transport.response_channel();

    let mut aeron = Aeron::new(Context::new()).expect("failed to connect to aeron media driver");

    let sub_id = aeron
        .add_subscription(str_to_c(&request_channel), REQUEST_STREAM)
        .expect("add subscription");
    let pub_id = aeron
        .add_publication(str_to_c(&response_channel), RESPONSE_STREAM)
        .expect("add publication");

    let subscription = loop {
        if let Ok(s) = aeron.find_subscription(sub_id) {
            break s;
        }
        std::thread::yield_now();
    };

    let publication = loop {
        if let Ok(p) = aeron.find_publication(pub_id) {
            break p;
        }
        std::thread::yield_now();
    };

    println!("aerum-server ready — stream {} → {}", REQUEST_STREAM, RESPONSE_STREAM);

    loop {
        let mut handler = |buffer: &AtomicBuffer, offset: Index, length: Index, _: &Header| {
            let bytes = unsafe {
                slice::from_raw_parts(buffer.buffer().offset(offset as isize), length as usize)
            };

            if let Some(cmd) = Command::decode(bytes) {
                if let Some(result) = registry.call(cmd.fn_id, cmd.request.a, cmd.request.b) {
                    println!(
                        "{}({}, {}) = {}",
                        registry.name(cmd.fn_id),
                        cmd.request.a,
                        cmd.request.b,
                        result
                    );

                    let encoded = Response { result }.encode();
                    let aligned = AlignedBuffer::with_capacity(Response::WIRE_SIZE as Index);
                    let buf = AtomicBuffer::from_aligned(&aligned);
                    buf.put_bytes(0, &encoded);
                    let _ = publication
                        .lock()
                        .unwrap()
                        .offer_part(buf, 0, Response::WIRE_SIZE as Index);
                } else {
                    eprintln!("unknown fn_id: {}", cmd.fn_id.0);
                }
            }
        };

        subscription.lock().unwrap().poll(&mut handler, FRAGMENT_LIMIT);
    }
}
