use aerum_core::{AerumClient, Transport};
use aerum_rs::{DiffRequest, DiffResponse, SumRequest, SumResponse};

const WARMUP: u64 = 5_000;
const RUNS:   u64 = 100_000;

fn main() {
    let client = AerumClient::with_router(aerum_rs::router(), Transport::ipc());
    println!("aerum-client connected\n");

    // sanity check
    let r: SumResponse   = client.call("sum",  SumRequest  { a: 10,  b: 5   });
    let r2: DiffResponse = client.call("diff", DiffRequest { a: 10.0, b: 5.0 });
    println!("sum(10, 5)       = {}", r.result);
    println!("diff(10.0, 5.0)  = {}\n", r2.result);

    // warmup
    for _ in 0..WARMUP {
        let _: SumResponse = client.call("sum", SumRequest { a: 1, b: 2 });
    }

    // benchmark
    let start = std::time::Instant::now();
    for _ in 0..RUNS {
        let _: SumResponse = client.call("sum", SumRequest { a: 1, b: 2 });
    }
    let elapsed = start.elapsed();

    let rps    = RUNS as f64 / elapsed.as_secs_f64();
    let avg_us = elapsed.as_micros() as f64 / RUNS as f64;

    println!("{RUNS} requests in {elapsed:.2?}");
    println!("  {rps:.0} req/s  |  {avg_us:.1} µs avg round-trip");
}
