use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::status;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/status", status::show);
}
