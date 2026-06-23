use std::collections::HashMap;

use crate::{FunctionRegistry, Request, Response, Value};

pub struct Router {
    routes: Vec<(&'static str, Box<dyn Fn(Value, Value) -> Value + Send + Sync>)>,
}

impl Router {
    pub fn new() -> Self {
        Self { routes: Vec::new() }
    }

    pub fn route<F, Req, Resp>(mut self, name: &'static str, handler: F) -> Self
    where
        F: Fn(Req) -> Resp + Send + Sync + 'static,
        Req: From<Request> + 'static,
        Resp: Into<Response> + 'static,
    {
        self.routes.push((
            name,
            Box::new(move |a: Value, b: Value| {
                handler(Req::from(Request { a, b })).into().result
            }),
        ));
        self
    }

    pub(crate) fn route_map(&self) -> HashMap<String, u8> {
        self.routes
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.to_string(), i as u8))
            .collect()
    }

    pub(crate) fn into_registry(self) -> FunctionRegistry {
        let mut registry = FunctionRegistry::new();
        for (i, (name, f)) in self.routes.into_iter().enumerate() {
            registry.register(i as u8, name, f);
        }
        registry
    }
}
