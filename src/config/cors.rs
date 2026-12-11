use laravel::config;
use laravel::config::cors::{Allowed, Cors};
use laravel::http::header::HeaderName;
use laravel::time::ToSpan;

#[config::section]
fn cors() -> Cors {
    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::Any,
        origins: Allowed::Any,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: vec![
            HeaderName::from_static("x-workspace-id"),
            HeaderName::from_static("x-request-id"),
        ],
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
