//! The Undergrowth age program guest: a v0.4 actor entrypoint over the host-tested handler.
use lee_core::program::{ReceiveInput, Response};
use undergrowth_age_core::Message;

lee_core::actor_entrypoint!(handle);

fn handle(input: &ReceiveInput, message: Message) -> Response {
    undergrowth_age_core::handle(input, message)
}
