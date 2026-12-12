//! Remote transport: a Backend that speaks the Host gateway protocol.
//!
//! Modules split by wire concern: connect (launch-token exchange for the
//! signed API cookie), rpc (unary Connection envelopes over HTTP), mux
//! (the multiplexed WebSocket), events ($events ready/waterfalls), mapping
//! (Bridge method names to gateway endpoints), and follow (session journal
//! streams). Pure envelope and cookie helpers live beside the network calls
//! that use them so they stay unit-testable without a host.

pub(super) mod backend;
pub(super) mod connect;
pub(super) mod events;
#[cfg(test)]
mod fixture_tests;
pub(super) mod follow;
pub(super) mod mapping;
#[cfg(test)]
mod mapping_tests;
pub(super) mod mux;
pub(super) mod read_aloud_stream;
pub(super) mod rpc;

#[cfg(test)]
mod tests {
    #[test]
    fn remote_modules_wire() {
        // Compile-time proof the pure helpers are reachable from the parent.
        let url = super::connect::connect_url(
            "http://127.0.0.1:9",
            "tok",
            super::connect::Interactions::Answer,
        );
        assert!(url.contains("interactions=answer"));
    }
}
