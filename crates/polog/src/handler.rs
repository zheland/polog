use core::fmt;

use crate::{
    DebuggableArgsBuilder, Descriptor, DynDisplayableArgs, SpanId, TakeSharedDisplayableArgs,
    default_log_related_panic,
};

/// A heterogeneous tuple of log and span arguments that supports inspecting,
/// synchronous formatting and conversion to an owned, sendable form.
///
/// This trait is automatically implemented for any type that is:
/// - Statically displayable via [`DynDisplayableMixedArgs<'a>`] where each
///   [`Arg<T>`] leaf of `MixedArgs` implements `Display`.
/// - Convertible to a sendable representation via [`IntoSendable`] where the
///   resulting type is itself [`DynIntoSendableDisplayable<'static>`].
///
/// The `'a` lifetime is the lifetime of any values borrowed by the tuple.
/// It bounds `Self` (`Self: 'a`) and determines the lifetime of the type-erased
/// `&dyn Display` references produced by [`DynMixedArgs::nth_dyn`].
///
/// [`Arg<T>`]: crate::Arg
/// [`DynMixedArgs::nth_dyn`]: crate::DynMixedArgs::nth_dyn
pub trait DynLogArgs<'a>: 'a + DynDisplayableArgs<'a> + TakeSharedDisplayableArgs<'a> {}
impl<'a, T> DynLogArgs<'a> for T where
    T: 'a + ?Sized + DynDisplayableArgs<'a> + TakeSharedDisplayableArgs<'a>
{
}

/// A heterogeneous tuple of log and span context arguments.
///
/// Context arguments are supplied by middleware [`Handler`] implementations
/// and flow through the handler chain.
/// They must be `'static + Send`, so they can be shared across threads.
///
/// This trait is automatically implemented for any type that is
/// `'static + Send + DebuggableMixedArgsBuilder<'static>`.
///
/// `DebuggableMixedArgsBuilder` is required so that middleware and backends can
/// format the full context when diagnosing enrichment, at the cost of requiring
/// every context value to implement `Debug`.
/// This is a deliberate trade: context values that cannot be formatted are
/// context values that are hard to diagnose when the middleware chain
/// misbehaves.
pub trait ContextArgs: 'static + Send + Sync + DebuggableArgsBuilder<'static> {}
impl<T> ContextArgs for T where T: ?Sized + 'static + Send + Sync + DebuggableArgsBuilder<'static> {}

/// Functionality common to all [`Handler`] implementations.
///
/// All methods are monomorphised over the argument types, enabling the compiler
/// to inline and optimize the entire call chain.
pub trait BaseHandler {
    /// Flushes any buffered records.
    ///
    /// The method may block and is intended for explicit, synchronous flushing.
    ///
    /// # For implementors
    ///
    /// This method is not called automatically by any default implementations
    /// or macros.
    /// It can be called manually on shut-down to ensure any in-flight records
    /// are flushed.
    fn flush_blocking(&self);

    /// Flushes any buffered records as part of a failure path.
    ///
    /// Called by [`LoggerExt::flush_and_panic`] and
    /// [`LoggerExt::panic_if_critical`] immediately before
    /// [`BaseHandler::panic`], and by user code from any cooperative failure
    /// context: a panic hook, an `atexit` callback, or a dedicated thread to
    /// which a signal has been routed for handling outside the signal handler.
    ///
    /// # For implementors
    ///
    /// The method runs in normal (non-signal) context, while no other thread
    /// holds a mutable borrow of this handler.
    /// It may allocate, take locks, format, and call `io::Write`.
    ///
    /// **It must not panic.** A panic inside `flush_on_panic` while another
    /// failure is in progress is a double fault, which aborts the process and
    /// loses every buffered record the method was trying to write.
    /// Any fallible operation — lock acquisition, allocation, `write` — must
    /// be handled with `let _ = …;`, `.ok()`, or an equivalent that does not
    /// propagate the failure as a panic.
    ///
    /// **It should be bounded.**
    /// Failure to flush is acceptable.
    /// Blocking indefinitely is not, because the caller is on a deadline.
    ///
    /// # Signal handlers
    ///
    /// `flush_on_panic` **cannot** be called from a real signal handler
    /// (SIGSEGV, SIGBUS, SIGABRT, etc.).
    /// Implementations are not required to use only `async-signal-safe`
    /// operations.
    /// A backend that supports signal-time flushing must expose a different
    /// interface for that purpose.
    ///
    /// [`LoggerExt::flush_and_panic`]: crate::LoggerExt::flush_and_panic
    /// [`LoggerExt::panic_if_critical`]: crate::LoggerExt::panic_if_critical
    fn flush_on_panic(&self);

    /// Returns whether a [`Level::Bug`] event should panic after being logged.
    ///
    /// [`LoggerExt::panic_if_critical`] and the `bug!` macro call this once per
    /// event at the [`Level::Bug`] level.
    /// Returning `true` causes the call to invoke [`BaseHandler::panic`] after
    /// the event has been emitted.
    ///
    /// The default implementation returns `cfg!(debug_assertions)`, so `bug!`
    /// panics in dev builds and logs without panicking in release builds when
    /// the default profile is used.
    ///
    /// [`Level::Bug`]: crate::Level::Bug
    /// [`LoggerExt::panic_if_critical`]: crate::LoggerExt::panic_if_critical
    #[inline]
    fn should_panic_on_bug(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: Option<SpanId>,
    ) -> bool {
        cfg!(debug_assertions)
    }

    /// Panics after a critical log event.
    ///
    /// Called by [`LoggerExt::flush_and_panic`] for [`Level::Fatal`] events and
    /// by [`LoggerExt::panic_if_critical`] when the event is at
    /// [`Level::Fatal`] or at [`Level::Bug`] with
    /// [`should_panic_on_bug`] returning `true`.
    ///
    /// [`flush_on_panic`] runs before this method is called, so any buffered
    /// events — including the one that triggered the panic — have had a
    /// best-effort chance to reach the sink.
    ///
    /// The default implementation produces the panic message from `descriptor`
    /// and `span_id` alone.
    /// Backends may override this to customize panic messages or cleanup.
    ///
    /// # Panics
    ///
    /// Always panics.
    ///
    /// [`flush_on_panic`]: Self::flush_on_panic
    /// [`should_panic_on_bug`]: Self::should_panic_on_bug
    /// [`Level::Bug`]: crate::Level::Bug
    /// [`Level::Fatal`]: crate::Level::Fatal
    /// [`LoggerExt::flush_and_panic`]: crate::LoggerExt::flush_and_panic
    /// [`LoggerExt::panic_if_critical`]: crate::LoggerExt::panic_if_critical
    #[inline]
    #[track_caller]
    fn panic(&self, descriptor: &'static Descriptor, span_id: Option<SpanId>) -> ! {
        default_log_related_panic(descriptor, span_id);
    }

    /// Formats a short, human-readable description of this handler.
    ///
    /// The default prints the concrete type name via
    /// [`core::any::type_name`].
    /// Handlers with meaningful internal state should override this method to
    /// include that state.
    ///
    /// # Errors
    ///
    /// Returns an error if the formatting failed.
    #[inline]
    fn debug_fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(core::any::type_name::<Self>())
    }
}

/// A backend or middleware log handler.
///
/// `Handler<Context>` is the central abstraction for building composable,
/// type‑rich event pipelines.
/// Each implementation may filter, record, or transform events, and may
/// optionally augment or inspect the accompanying context.
///
/// Use `Handler` when a handler must be type-erased — for example, to store
/// a span whose concrete backend type cannot be named in the containing
/// struct's type, while still emitting the span's exit event on drop. In every
/// other situation, bound on [`Handler`] or [`SharedHandler`] instead.
///
/// # Root context
///
/// `Context` is the incoming context type at the start of the handler chain.
/// The blanket [`Logger`] impl exists only for `Handler<()>`: the ergonomic
/// call-site API always starts from `()` and lets middleware enrich it.
/// A handler with a non-empty `Context` cannot be used through [`Logger`] and
/// must either be driven manually or wrapped by middleware that supplies that
/// context starting from `()`.
/// The context type is therefore an implementation detail of the backend
/// chain, not a parameter every log statement must name.
///
/// # Object safety
///
/// `Handler<Context>` is object-safe: it has no associated types, no
/// generic methods, and no `Self` in return position.
/// This allows trait /// objects such as `Box<dyn Handler<()> + Send +
/// Sync>` to be constructed /// and stored.
///
/// [`enter_poll_span`]: Self::enter_poll_span
/// [`pending_poll_span`]: Self::pending_poll_span
/// [`ready_poll_span`]: Self::ready_poll_span
/// [`is_enabled`]: crate::Handler::is_enabled
/// [`Handler::is_enabled`]: crate::Handler::is_enabled
/// [`log`]: crate::Handler::log
/// [`enter_span`]: crate::Handler::enter_span
/// [`Logger`]: crate::Logger
/// [`Handler::is_enabled`]: crate::Handler::is_enabled
pub trait Handler<Context>: BaseHandler
where
    Context: ContextArgs,
{
    /// Checks whether the handler accepts the event described by `descriptor`.
    ///
    /// Returns `true` if the event should be processed, or `false` if it should
    /// be silently dropped.
    ///
    /// Callers must invoke this method before constructing log arguments so
    /// that disabled events pay no per‑event cost.
    /// The logging macros perform this two‑step protocol automatically.
    ///
    /// [`Handler::log`]: Self::log
    /// [`Handler::enter_span`]: Self::enter_span
    fn is_enabled(&self, descriptor: &'static Descriptor, context: &Context) -> bool;

    /// Processes an event with the given structured arguments and enriched
    /// context.
    ///
    /// This method is only called when [`Handler::is_enabled`] has
    /// returned `true`.
    /// Implementations should not re‑check whether the event is enabled.
    fn log(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        span_id: Option<SpanId>,
        context: Context,
    );

    /// Begins a new execution span.
    ///
    /// This method is only called when [`Handler::is_enabled`] has
    /// returned `true`.
    /// Implementations should not re‑check whether the span is enabled.
    ///
    /// Spans model hierarchical regions of execution.
    /// The returned identifier should be supplied to subsequent calls to
    /// [`log`] and [`Handler::exit_span`] so that events can be correlated.
    ///
    /// [`log`]: Self::log
    fn enter_span(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        context: Context,
    );

    /// Finalizes a span previously created by [`Handler::enter_span`].
    ///
    /// After this call, `span_id` is no longer associated with an active span.
    ///
    /// The span was already accepted by [`Handler::is_enabled`] when it was
    /// entered, so this method should not re‑check whether the span is enabled.
    ///
    /// `span_kind` is the same value that was passed to [`Handler::enter_span`]
    /// for this span.
    fn exit_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context);

    /// Records that a poll of the future associated with `span_id` has begun.
    ///
    /// This is emitted by [`PollInstrumented`] before calling `Future::poll`.
    ///
    /// The span was already accepted by [`Handler::is_enabled`] when it was
    /// entered, so this method should not re‑check whether the span is enabled.
    ///
    /// [`PollInstrumented`]: crate::PollInstrumented
    fn enter_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context);

    /// Records that the future associated with `span_id` returned
    /// [`Poll::Pending`].
    ///
    /// The span was already accepted by [`Handler::is_enabled`] when it was
    /// entered, so this method should not re‑check whether the span is enabled.
    ///
    /// [`Poll::Pending`]: core::task::Poll::Pending
    fn pending_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context);

    /// Records that the future associated with `span_id` returned
    /// [`Poll::Ready`].
    ///
    /// The span was already accepted by [`Handler::is_enabled`] when it was
    /// entered, so this method should not re‑check whether the span is enabled.
    ///
    /// [`Poll::Ready`]: core::task::Poll::Ready
    fn ready_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context);
}

macro_rules! propagate_base_handler_impl {
    (
        impl ( $($tt:tt)* ) BaseHandler for $ty:ty where ( $($bounds:tt)* ),
        impl ($via:ty) $self:tt => $expr:expr $(,)?
    ) => {
        impl<$($tt)*> BaseHandler for $ty
        where
            $($bounds)*
        {
            #[inline]
            fn flush_blocking(&$self) {
                <$via as BaseHandler>::flush_blocking(&$expr);
            }

            #[inline]
            fn flush_on_panic(&$self) {
                <$via as BaseHandler>::flush_on_panic(&$expr);
            }

            #[inline]
            fn should_panic_on_bug(
                &$self,
                descriptor: &'static Descriptor,
                span_id: Option<SpanId>,
            ) -> bool {
                <$via as BaseHandler>::should_panic_on_bug(
                    &$expr,
                    descriptor,
                    span_id
                )
            }

            #[inline]
            fn panic(
                &$self,
                descriptor: &'static Descriptor,
                span_id: Option<SpanId>
            ) -> ! {
                <$via as BaseHandler>::panic(&$expr, descriptor, span_id);
            }
        }
    }
}

macro_rules! propagate_handler_impl {
    (
        impl ( $($tt:tt)* ) Handler<$context:ty> for $ty:ty where ( $($bounds:tt)* ),
        impl ($via:ty) $self:tt => $expr:expr $(,)?
    ) => {
        impl<$($tt)*> Handler<$context> for $ty
        where
            $($bounds)*
        {
            #[inline]
            fn is_enabled(
                &$self,
                descriptor: &'static Descriptor,
                context: &Context,
            ) -> bool {
                <$via as Handler<Context>>::is_enabled(
                    &$expr,
                    descriptor,
                    context,
                )
            }

            #[inline]
            fn log(
                &$self,
                descriptor: &'static Descriptor,
                args: &mut (dyn '_ + DynLogArgs<'_>),
                span_id: Option<SpanId>,
                context: Context,
            ) {
                <$via as Handler<Context>>::log(
                    &$expr,
                    descriptor,
                    args,
                    span_id,
                    context,
                );
            }

            #[inline]
            fn enter_span(
                &$self,
                descriptor: &'static Descriptor,
                args: &mut (dyn '_ + DynLogArgs<'_>),
                parent_span_id: Option<SpanId>,
                span_id: SpanId,
                context: Context,
            ) {
                <$via as Handler<Context>>::enter_span(
                    &$expr,
                    descriptor,
                    args,
                    parent_span_id,
                    span_id,
                    context,
                );
            }

            #[inline]
            fn exit_span(
                &$self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                <$via as Handler<Context>>::exit_span(
                    &$expr,
                    descriptor,
                    span_id,
                    context,
                );
            }


            #[inline]
            fn enter_poll_span(
                &$self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                <$via as Handler<Context>>::enter_poll_span(
                    &$expr,
                    descriptor,
                    span_id,
                    context,
                );
            }

            #[inline]
            fn pending_poll_span(
                &$self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                <$via as Handler<Context>>::pending_poll_span(
                    &$expr,
                    descriptor,
                    span_id,
                    context,
                );
            }

            #[inline]
            fn ready_poll_span(
                &$self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                <$via as Handler<Context>>::ready_poll_span(
                    &$expr,
                    descriptor,
                    span_id,
                    context,
                );
            }
        }
    }
}

propagate_base_handler_impl!(
    impl (H) BaseHandler for &H where (H: ?Sized + BaseHandler),
    impl (H) self => &**self
);

propagate_handler_impl!(
    impl (H, Context) Handler<Context> for &H
    where (
        H: ?Sized + Handler<Context>,
        Context: ContextArgs,
    ),
    impl (H) self => &**self
);

propagate_base_handler_impl!(
    impl (H) BaseHandler for &mut H where (H: ?Sized + BaseHandler),
    impl (H) self => &**self
);

propagate_handler_impl!(
    impl (H, Context) Handler<Context> for &mut H
    where (
        H: ?Sized + Handler<Context>,
        Context: ContextArgs,
    ),
    impl (H) self => &**self
);

#[cfg(feature = "alloc")]
mod alloc_impls {
    use alloc::boxed::Box;
    use alloc::sync::Arc;

    use crate::{BaseHandler, ContextArgs, Descriptor, DynLogArgs, Handler, SpanId};

    propagate_base_handler_impl!(
        impl (H) BaseHandler for Box<H> where (H: ?Sized + BaseHandler),
        impl (H) self => **self
    );

    propagate_handler_impl!(
        impl (H, Context) Handler<Context> for Box<H>
        where (
            H: ?Sized + Handler<Context>,
            Context: ContextArgs,
        ),
        impl (H) self => **self
    );

    propagate_base_handler_impl!(
        impl (H) BaseHandler for Arc<H> where (
            H: ?Sized + Send + Sync,
            H: BaseHandler,
        ),
        impl (H) self => &**self
    );

    propagate_handler_impl!(
        impl (H, Context) Handler<Context> for Arc<H>
        where (
            H: ?Sized + Send + Sync,
            H: Handler<Context>,
            Context: ContextArgs,
        ),
        impl (H) self => &**self
    );
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use alloc::sync::Arc;

    use crate::{
        BaseHandler, Descriptor, Discard, Level, Logger, SpanLevel, log, log_descriptor_ref, span,
    };

    #[test]
    #[should_panic(expected = "FATAL at root span")]
    fn test_handler_panic() {
        const DESC: &Descriptor = log_descriptor_ref!(Level::Fatal, "Descriptor");
        BaseHandler::panic(&Discard, DESC, None);
    }

    #[test]
    fn test_handler_by_ref() {
        let mut logger = Logger::new_concrete(Discard);
        log!(&mut logger, Level::Info, "Message");
        let mut span = span!(&mut logger, SpanLevel::Info, "Message");
        log!(&mut span, Level::Info, "Message");
        drop(span);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn test_handler_by_ref_alloc() {
        use crate::{Handler, SpanIdGenerator};

        const DESC: &Descriptor = log_descriptor_ref!(Level::Info, "Descriptor");

        let span_id_generator = SpanIdGenerator::new();

        log!(
            &mut Logger::new_concrete(Box::new(Discard)),
            Level::Info,
            "Message"
        );
        log!(
            &mut Logger::new_concrete(Arc::new(Discard)),
            Level::Info,
            "Message"
        );

        let mut logger = Logger::new_concrete(Box::new(Discard));
        let mut span = span!(&mut logger, SpanLevel::Info, "Message");
        log!(&mut span, Level::Info, "Message");
        drop(span);

        let mut logger = Logger::new_concrete(Arc::new(Discard));
        let mut span = span!(&mut logger, SpanLevel::Info, "Message");
        log!(&mut span, Level::Info, "Message");
        drop(span);

        let handler = &mut &Box::new(Arc::new(Discard));

        BaseHandler::flush_blocking(&handler); // No-op.
        BaseHandler::flush_on_panic(&handler); // No-op.
        assert_eq!(
            BaseHandler::should_panic_on_bug(&handler, DESC, None),
            cfg!(debug_assertions)
        );

        let span_id1 = span_id_generator.generate();
        let span_id2 = span_id_generator.generate();

        assert!(!Handler::is_enabled(&handler, DESC, &()));

        Handler::exit_span(&handler, DESC, span_id1, ());

        Handler::enter_poll_span(&handler, DESC, span_id2, ());
        Handler::pending_poll_span(&handler, DESC, span_id2, ());
        Handler::enter_poll_span(&handler, DESC, span_id2, ());
        Handler::ready_poll_span(&handler, DESC, span_id2, ());
    }
}
