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
        let url = super::connect::connect_url(
            "http://127.0.0.1:9",
            "tok",
            super::connect::Interactions::Answer,
        );
        assert!(url.contains("interactions=answer"));
    }
}
