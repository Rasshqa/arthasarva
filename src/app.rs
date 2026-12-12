use laravel::foundation::ApplicationBuilder;
use laravel::http::IntoResponse;
use laravel::url::InvalidSignature;
use laravel::{Application, inertia, model};

use crate::http::middleware::HandleInertiaRequests;
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .with_errors(|errors, _| {
            errors.render(|invalid: &InvalidSignature, request, status| {
                if request.wants_json() {
                    return None;
                }
                let link_state = match invalid {
                    InvalidSignature::Expired => "EXPIRED",
                    InvalidSignature::Incorrect | _ => "INVALID_SIGNATURE",
                };
                let page = request.inertia()?.render(
                    "ApprovalVerify",
                    inertia::props! {
                        linkState => link_state,
                    },
                );
                Some((status, page).into_response())
            });
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
