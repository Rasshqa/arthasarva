mod handle_inertia_requests;
mod workspace_context;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use workspace_context::{
    WORKSPACE_HEADER, parse_workspace_header, require_workspace_header, resolve_scoped_workspace,
};
