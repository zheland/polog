use polog::{
    Arg, ArgsSlot, Descriptor, Handler, Level, Logger, SpanIdGenerator, log_descriptor_ref,
};

#[inline]
pub fn check_basic_handler_fns<H>(handler: &H)
where
    H: ?Sized + 'static + Send + Sync + Handler<()>,
{
    const PANIC_DESC: &Descriptor = log_descriptor_ref!(Level::Fatal, "Message");

    const INFO_DESC: &Descriptor = log_descriptor_ref!(
        Level::Info, "Message", keys: &["foo", "bar"]
    );

    let span_id_generator = SpanIdGenerator::new();

    handler.flush_blocking();
    handler.flush_on_panic();

    assert_eq!(
        handler.should_panic_on_bug(PANIC_DESC, None),
        cfg!(debug_assertions)
    );

    let span_id1 = span_id_generator.generate();
    let span_id2 = span_id_generator.generate();
    assert_ne!(span_id1, span_id2);

    let _: bool = handler.is_enabled(INFO_DESC, &());
    handler.log(
        INFO_DESC,
        &mut ArgsSlot(Some((Arg(123), Arg(456)))),
        None,
        (),
    );

    handler.enter_span(
        INFO_DESC,
        &mut ArgsSlot(Some((Arg(123), Arg(456)))),
        None,
        span_id1,
        (),
    );

    handler.enter_poll_span(INFO_DESC, span_id1, ());
    handler.pending_poll_span(INFO_DESC, span_id1, ());
    handler.enter_poll_span(INFO_DESC, span_id1, ());
    handler.ready_poll_span(INFO_DESC, span_id1, ());

    handler.exit_span(INFO_DESC, span_id1, ());
}

#[inline]
pub fn check_basic_logger_fns<H>(logger: &Logger<H>)
where
    H: ?Sized + 'static + Send + Sync + Handler<()>,
{
    polog::info!(logger, "First"; key1 = "value1", key2 = 123);
    let span = polog::info_span!(logger, "Second"; key1 = ? (123, 234));
    polog::info!(&span, "Third"; 1 + 2 + 3);
}
