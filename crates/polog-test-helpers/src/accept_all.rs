use polog::{BaseHandler, ContextArgs, Descriptor, DynLogArgs, Handler, SpanId};

/// A no-op [`Handler`] for tests that accepts every event but emits
/// nothing.
///
/// [`Handler::is_enabled`] always returns `true`, so `polog` macros construct
/// the argument tuple and pass it through the handler chain, just as they would
/// for a real backend.
/// Every other lifecycle method — `log`, `enter_span`, `exit_span`, and the
/// poll callbacks — is a no-op, so nothing is ever emitted or recorded.
///
/// # Relation to `Discard`
///
/// [`Discard`] returns `false` from `is_enabled`, letting the macros skip
/// argument construction entirely.
/// `AcceptAll` is its counterpart: it accepts every event specifically so that
/// the argument tuple is built.
/// That is what a test needs when the argument-construction path — not the
/// emitted event — is what is being exercised.
///
/// Use `AcceptAll` in tests that verify a call site type-checks end to
/// end, for example that a value's `IntoSendable` and `Display`
/// implementations compose at the call site.
/// Use `Discard` in production code, or in tests where argument construction is
/// not part of what is being verified.
///
/// [`Discard`]: polog::Discard
/// [`is_enabled`]: Handler::is_enabled
#[doc(hidden)]
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default, Debug)]
pub struct AcceptAll;

impl BaseHandler for AcceptAll {
    #[inline]
    fn flush_blocking(&self) {}

    #[inline]
    fn flush_on_panic(&self) {}
}

impl<Context> Handler<Context> for AcceptAll
where
    Context: ContextArgs,
{
    #[inline]
    fn is_enabled(&self, _descriptor: &'static Descriptor, _context: &Context) -> bool {
        true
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
