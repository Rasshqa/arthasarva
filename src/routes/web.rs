use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{settlements, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route
        .get(
            "/approvals/one-click/{notification_id}",
            settlements::show_one_click_page,
        )
        .middleware(ValidateSignature);

    route
        .post("/approvals/one-click/{notification_id}", settlements::one_click_verify)
        .middleware(ValidateSignature);

    route
        .get(
            "/approvals/one-click/{notification_id}/download",
            settlements::one_click_download,
        )
        .middleware(ValidateSignature);

    route.fallback(async || laravel::abort(404));
}
