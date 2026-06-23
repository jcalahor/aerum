# aerum-rs

Function-as-a-service over [Aeron](https://github.com/real-logic/aeron). Register typed handlers on the server; call them from the client at near-zero latency using lock-free shared memory (IPC) or UDP.

The API is intentionally Axum-like — if you know Axum, the patterns are immediately recognizable.

## Architecture

```
aerum-client  ──[stream 10]──▶  aerum-server
              ◀─[stream 11]──
```

| Crate | Role |
|---|---|
| `aerum-core` | `Router`, `Transport`, `AerumClient`, `serve()`, wire protocol |
| `aerum-rs` | Typed request/response structs, handler functions, shared `router()` |
| `aerum-server` | Binary — starts the server |
| `aerum-client` | Binary — connects and calls functions |

## Quick start

### 1. Define your functions (`aerum-rs/src/lib.rs`)

```rust
use aerum_core::{Request, Response, Router, Value};

pub struct SumRequest  { pub a: i64, pub b: i64 }
pub struct SumResponse { pub result: i64 }

// From/Into wire impls (one per type) ...

pub fn sum(req: SumRequest) -> SumResponse {
    SumResponse { result: req.a + req.b }
}

// Single source of truth — server and client both use this
pub fn router() -> Router {
    Router::new()
        .route("sum",  sum)
        .route("diff", diff)
}
```

### 2. Start the server (`aerum-server/src/main.rs`)

```rust
use aerum_core::{Transport, serve};

fn main() {
    serve(aerum_rs::router(), Transport::ipc());
}
```

### 3. Call from the client (`aerum-client/src/main.rs`)

```rust
use aerum_core::{AerumClient, Transport};
use aerum_rs::{SumRequest, SumResponse};

fn main() {
    let client = AerumClient::with_router(aerum_rs::router(), Transport::ipc());

    let r: SumResponse = client.call("sum", SumRequest { a: 10, b: 5 });
    println!("sum(10, 5) = {}", r.result); // 15
}
```

## Transport modes

### IPC — shared memory, same machine

```rust
Transport::ipc()
```

Lowest possible latency. Uses `aeron:ipc` — lock-free shared memory, no network stack.

### UDP loopback — same machine, network stack

```rust
Transport::udp("localhost:20121", "localhost:20122")
```

Useful for benchmarking how much the network stack costs vs IPC.

### UDP cross-machine

```rust
// Server at 192.168.1.100:
serve(router(), Transport::udp("0.0.0.0:20121", "192.168.1.200:20122"));

// Client at 192.168.1.200:
AerumClient::with_router(router(), Transport::udp("192.168.1.100:20121", "0.0.0.0:20122"));
```

Both machines must run the Aeron media driver. Requests flow through one port, responses through the other.

## Adding a new function

**1. Add types and handler in `aerum-rs/src/lib.rs`:**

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
        let result = match r.result { Value::Int(v) => v, _ => panic!("mul: result must be Int") };
        Self { result }
    }
}
impl Into<Response> for MulResponse {
    fn into(self) -> Response {
        Response { result: Value::Int(self.result) }
    }
}

pub fn mul(req: MulRequest) -> MulResponse {
    MulResponse { result: req.a * req.b }
}
```

**2. Register it in `router()`:**

```rust
pub fn router() -> Router {
    Router::new()
        .route("sum",  sum)
        .route("diff", diff)
        .route("mul",  mul)  // ← add here
}
```

**3. Call it from the client:**

```rust
let r: MulResponse = client.call("mul", MulRequest { a: 6, b: 7 });
println!("{}", r.result); // 42
```

The `router()` function is the single source of truth — route order determines the wire fn_id, so server and client must use the same definition.

## Wire protocol

Fixed-size, little-endian binary. Each `Value` encodes as 9 bytes: 1 tag byte (`0 = Int`, `1 = Float`) + 8 bytes of data.

**Command (19 bytes)**
```
[0]      u8 — fn_id  (assigned by registration order in router())
[1..10]  9b — a (Value)
[10..19] 9b — b (Value)
```

**Response (9 bytes)**
```
[0..9]   9b — result (Value)
```

## Performance (WSL2, sequential client, busy-spin)

| Transport | req/s | avg round-trip |
|---|---|---|
| IPC (shared memory) | ~35 000 | ~28 µs |
| UDP loopback (est.) | ~5 000–10 000 | ~100–200 µs |
| Axum HTTP/1.1 (est.) | ~1 500–3 000 | ~300–600 µs |
| gRPC unary (est.) | ~2 000–5 000 | ~200–450 µs |

On bare-metal Linux, IPC latency drops to ~1–5 µs, pushing sequential throughput to 200k–500k req/s.

## Running

Three terminals required. Start the media driver first.

### Prerequisites

**Install Java (one-time):**
```bash
sudo apt install openjdk-21-jre-headless
```

**Download the Aeron media driver jar (one-time):**
```bash
curl -L -o aeron-all.jar \
  https://repo1.maven.org/maven2/io/aeron/aeron-all/1.37.0/aeron-all-1.37.0.jar
```

### Step 1 — Aeron media driver

```bash
java --add-opens java.base/sun.nio.ch=ALL-UNNAMED -cp aeron-all.jar io.aeron.driver.MediaDriver
```

### Step 2 — Server

```bash
cargo run -p aerum-server
```

```
aerum-server ready — stream 10 → 11
```

### Step 3 — Client

```bash
cargo run -p aerum-client
```

```
aerum-client connected

sum(10, 5)       = 15
diff(10.0, 5.0)  = 5

100000 requests in 2.88s
  34672 req/s  |  28.8 µs avg round-trip
```

## Aeron streams

| Stream | Direction | Purpose |
|---|---|---|
| 10 | client → server | Commands |
| 11 | server → client | Responses |
