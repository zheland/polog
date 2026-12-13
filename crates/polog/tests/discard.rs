#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]

use core::num::NonZero;

use polog::{Descriptor, Discard, Handler, Level, SpanId, log_descriptor_ref};
use polog_test_helpers::check_handler;

#[test]
fn test_discard() {
    const INFO_DESC: &Descriptor = log_descriptor_ref!(
        Level::Info, "Message", keys: &["foo", "bar"]
    );

    let span_id_generator = SpanIdGenerator::new();

    check_handler::check_basic_handler_fns(Discard);

    let handler = Discard;
    let span_id1 = span_id_generator.generate();

    handler.enter_poll_span(INFO_DESC, span_id1, ());
    handler.pending_poll_span(INFO_DESC, span_id1, ());
    handler.enter_poll_span(INFO_DESC, span_id1, ());
    handler.ready_poll_span(INFO_DESC, span_id1, ());

    handler.exit_span(INFO_DESC, span_id1, ());
}
