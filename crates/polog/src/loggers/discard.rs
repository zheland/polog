use crate::{BaseHandler, ContextArgs, Descriptor, DynLogArgs, Handler, SpanId};

/// A no-op [`Handler`] that discards every event and span.
///
/// [`Handler::try_enable`] always returns `None`, so the logging macros skip
/// argument construction entirely: a call site that logs through `Discard`
/// costs only the [`try_enable`] call itself.
/// Every other lifecycle method (`log`, `enter_span`, `exit_span`, and the poll
/// callbacks) is a no-op.
///
/// `Discard` is the recommended default for tests, benchmarks, and
/// applications where logging is optional and log statements should be as
/// cheap as possible.
///
/// [`try_enable`]: Handler::try_enable
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default, Debug)]
pub struct Discard;

impl BaseHandler for Discard {
    #[inline]
    fn flush_blocking(&self) {}

    #[inline]
    fn flush_on_panic(&self) {}
}

impl<Context> Handler<Context> for Discard
where
    Context: ContextArgs,
{
    #[inline]
    fn is_enabled(&self, _descriptor: &'static Descriptor, _context: &Context) -> bool {
        false
    }

    #[inline]
    fn log(
        &self,
        _descriptor: &'static Descriptor,
        _args: &mut (dyn '_ + DynLogArgs<'_>),
        _span_id: Option<SpanId>,
        _context: Context,
    ) {
    }

    #[inline]
    fn enter_span(
        &self,
        _descriptor: &'static Descriptor,
        _args: &mut (dyn '_ + DynLogArgs<'_>),
        _parent_span_id: Option<SpanId>,
        _span_id: SpanId,
        _context: Context,
    ) {
    }

    #[inline]
    fn exit_span(&self, _descriptor: &'static Descriptor, _span_id: SpanId, _context: Context) {}

    #[inline]
    fn enter_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
    }

    #[inline]
    fn pending_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
    }

    #[inline]
    fn ready_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
    }
}
