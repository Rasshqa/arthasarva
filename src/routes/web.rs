use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{settlements, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route
        .get("/approvals/one-click/{notification_id}", settlements::one_click_verify)
        .middleware(ValidateSignature);

    route.fallback(async || laravel::abort(404));
}
