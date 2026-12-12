#![forbid(unsafe_code)]

mod errors;
mod gate;
mod members;
mod node;
mod routes;
mod server;

pub use errors::RegistryError;
pub use gate::{GateEntry, GateState, GateVerdict, HubGate};
pub use members::{
    CallPool, Forwarder, LocalMember, MemberInfo, MemberLink, MemberRegistry, MemberRoute, MemberServer, PendingGuard,
    PollGuard,
};
pub use node::{
    EmptyNode, ExclusiveListener, HubConfig, HubNode, HubRole, HubSupervisor, InstanceId, Jitter, LinkEnd, LocalNode,
    NodeRunner, RoleCell, ServeFn, ServeHandle,
};
pub use routes::{DocsPage, ModRoutes, OpenApiDoc, ProblemReply};
pub use server::{
    HubServer, HubSessions, HubTools, InstancePick, RequestGuard, SessionsError, ToolOffer, ToolOffers, ToolOutcome,
    ToolWatch,
};
