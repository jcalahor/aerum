use aerum_core::{Request, Response, Router, Value};

// ── Sum ──────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub struct SumRequest { pub a: i64, pub b: i64 }

impl From<Request> for SumRequest {
    fn from(r: Request) -> Self {
        let a = match r.a { Value::Int(v) => v, _ => panic!("sum: a must be Int") };
        let b = match r.b { Value::Int(v) => v, _ => panic!("sum: b must be Int") };
        Self { a, b }
    }
}

impl Into<Request> for SumRequest {
    fn into(self) -> Request {
        Request { a: Value::Int(self.a), b: Value::Int(self.b) }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SumResponse { pub result: i64 }

impl From<Response> for SumResponse {
    fn from(r: Response) -> Self {
        let result = match r.result { Value::Int(v) => v, _ => panic!("sum: result must be Int") };
        Self { result }
    }
}

impl Into<Response> for SumResponse {
    fn into(self) -> Response {
        Response { result: Value::Int(self.result) }
    }
}

pub fn sum(req: SumRequest) -> SumResponse {
    SumResponse { result: req.a + req.b }
}

// ── Diff ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub struct DiffRequest { pub a: f64, pub b: f64 }

impl From<Request> for DiffRequest {
    fn from(r: Request) -> Self {
        let a = match r.a { Value::Float(v) => v, _ => panic!("diff: a must be Float") };
        let b = match r.b { Value::Float(v) => v, _ => panic!("diff: b must be Float") };
        Self { a, b }
    }
}

impl Into<Request> for DiffRequest {
    fn into(self) -> Request {
        Request { a: Value::Float(self.a), b: Value::Float(self.b) }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DiffResponse { pub result: f64 }

impl From<Response> for DiffResponse {
    fn from(r: Response) -> Self {
        let result = match r.result { Value::Float(v) => v, _ => panic!("diff: result must be Float") };
        Self { result }
    }
}

impl Into<Response> for DiffResponse {
    fn into(self) -> Response {
        Response { result: Value::Float(self.result) }
    }
}

pub fn diff(req: DiffRequest) -> DiffResponse {
    DiffResponse { result: req.a - req.b }
}

// ── Router ───────────────────────────────────────────────────────────────────

pub fn router() -> Router {
    Router::new()
        .route("sum", sum)
        .route("diff", diff)
}
