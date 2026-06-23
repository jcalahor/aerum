# aerum-rs — Claude Code guide

## Build

```bash
cargo build            # all crates
cargo build -p <crate> # single crate
```

## Crate layout

```
crates/
  aerum-core/   — Router, Transport, AerumClient, serve(), wire protocol
  aerum-rs/     — typed request/response structs, handler fns, shared router()
  aerum-server/ — binary: serve(router(), Transport::ipc())
  aerum-client/ — binary: AerumClient::with_router(router(), Transport::ipc())
```

## Public API surface (aerum-core)

### Server

```rust
use aerum_core::{Transport, serve};

serve(router, transport);
```

### Client

```rust
use aerum_core::{AerumClient, Transport};

let client = AerumClient::with_router(router, transport);
let resp: MyResponse = client.call("route-name", MyRequest { ... });
```

### Transport

```rust
Transport::ipc()                                          // shared memory, same machine
Transport::udp("localhost:20121", "localhost:20122")      // UDP, same machine
Transport::udp("0.0.0.0:20121",   "client_ip:20122")     // UDP server, cross-machine
Transport::udp("server_ip:20121", "0.0.0.0:20122")       // UDP client, cross-machine
```

### Router

```rust
use aerum_core::Router;

Router::new()
    .route("name", handler_fn)  // fn_id assigned by registration order
```

## Key types (aerum-core/src/lib.rs)

- **`Value`** — `Int(i64) | Float(f64)`. Wire-encodes as 9 bytes (1 tag + 8 data).
- **`Request`** — `{ a: Value, b: Value }`. Wire input; user code works with typed structs.
- **`Response`** — `{ result: Value }`. Wire output; user code works with typed structs.

`Command`, `FnId`, and `FunctionRegistry` are `pub(crate)` — infrastructure-internal.

## Adding a function (the full pattern)

Everything lives in `aerum-rs/src/lib.rs`.

**Step 1 — typed structs with From/Into wire impls:**

```rust
pub struct MulRequest  { pub a: i64, pub b: i64 }
pub struct MulResponse { pub result: i64 }

impl From<Request> for MulRequest {
    fn from(r: Request) -> Self {
        let a = match r.a { Value::Int(v) => v, _ => panic!("mul: a must be Int") };
        let b = match r.b { Value::Int(v) => v, _ => panic!("mul: b must be Int") };
        Self { a, b }
    }
}
impl Into<Request> for MulRequest {
    fn into(self) -> Request {
        Request { a: Value::Int(self.a), b: Value::Int(self.b) }
    }
}
impl From<Response> for MulResponse {
    fn from(r: Response) -> Self {
        Self { result: match r.result { Value::Int(v) => v, _ => panic!("mul: result must be Int") } }
    }
}
impl Into<Response> for MulResponse {
    fn into(self) -> Response {
        Response { result: Value::Int(self.result) }
    }
}
```

**Step 2 — handler function:**

```rust
pub fn mul(req: MulRequest) -> MulResponse {
    MulResponse { result: req.a * req.b }
}
```

**Step 3 — register in `router()`:**

```rust
pub fn router() -> Router {
    Router::new()
        .route("sum",  sum)
        .route("diff", diff)
        .route("mul",  mul)  // ← append; do NOT reorder existing routes
}
```

**Important:** fn_ids are assigned by position (0, 1, 2, …). Reordering existing routes breaks wire compatibility between server and client.

## Router internals

`Router` stores `(name, Box<dyn Fn(Value, Value) -> Value>)` pairs. The `.route()` builder adapts a typed `fn(Req) -> Resp` into the wire-level closure via `Req: From<Request>` and `Resp: Into<Response>`.

- `serve()` calls `router.into_registry()` — consumes the router, builds `FunctionRegistry`.
- `AerumClient::with_router()` calls `router.route_map()` — extracts `HashMap<String, u8>` for name→fn_id lookup, discards handlers.

## Transport internals

`Transport` generates two Aeron channel strings:

| | IPC | UDP |
|---|---|---|
| request channel | `aeron:ipc` | `aeron:udp?endpoint=<request_endpoint>` |
| response channel | `aeron:ipc` | `aeron:udp?endpoint=<response_endpoint>` |

Stream IDs are fixed: 10 (requests) and 11 (responses).

## Wire protocol (do not change without updating both sides)

`Command::WIRE_SIZE = 19`, `Response::WIRE_SIZE = 9`. Each `Value` is 9 bytes (1 tag + 8 data). Changing the layout requires updating `Value::encode`, `Value::decode`, and the slice ranges in `Command::encode`/`decode`.

## Client request/response flow

Sequential — one command sent, blocks until response received. No correlation ids needed. Adding concurrency later requires a correlation id field in both `Command` and `Response`.

## Performance notes

Polling loops use `std::thread::yield_now()` (not sleep). Replace with a tight spin (remove the yield) for lowest latency at the cost of a dedicated core per loop. On WSL2, busy-spin yields ~35k req/s; `yield_now()` yields ~29k req/s — WSL2's hypervisor is the ceiling, not the polling strategy.

## Aeron streams

| Stream | Direction | Purpose |
|---|---|---|
| 10 | client → server | Commands |
| 11 | server → client | Responses |

## Starting the stack (dev)

```bash
# Terminal 1 — media driver
java --add-opens java.base/sun.nio.ch=ALL-UNNAMED -cp aeron-all.jar io.aeron.driver.MediaDriver

# Terminal 2
cargo run -p aerum-server

# Terminal 3
cargo run -p aerum-client
```
