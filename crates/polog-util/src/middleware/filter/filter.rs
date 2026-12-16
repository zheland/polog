use polog::{BaseHandler, ContextArgs, Descriptor, Handler, LevelFilter, LogArgs, SpanId};

use crate::{BaseExternalHandler, ExternalArgs, ExternalDescriptor, ExternalHandler};

/// Handler middleware that filters events and spans by a [`FilterFn`].
///
/// An event or span is only propagated to the wrapped [`Handler`] when the
/// filter accepts it.
/// Because the filter runs inside [`BaseHandler::is_enabled`], filtered-out events
/// do not cause the argument tuple to be constructed by the caller, and
/// per-event context is not built by the wrapped handler.
///
/// # Usage
///
/// ```rust
/// use polog::LevelFilter;
/// use polog_util::Filter;
/// use polog_util::filters::MaxLevel;
/// # let mut handler = polog::Discard;
///
/// let handler = Filter::new(handler, MaxLevel(LevelFilter::Info));
/// ```
///
/// Filters compose:
///
/// ```rust
/// use polog::LevelFilter;
/// use polog_util::Filter;
/// use polog_util::filters::{All, MaxLevel, Not, TargetPrefix};
/// # let mut handler = polog::Discard;
///
/// let filter = Not(All((MaxLevel(LevelFilter::Debug), TargetPrefix("my_app"))));
/// ```
///
/// For configuration-driven filtering (command-line arguments, config files,
/// environment variables), see [`FilterRules`], which parses a
/// `RUST_LOG`-style string:
///
/// ```rust
/// use polog_util::{Filter, FilterRules};
/// # let mut handler = polog::Discard;
///
/// let rules = FilterRules::parse("info,my_crate=debug,my_crate::noisy=trace")
///     .expect("invalid filter specification");
/// let handler = Filter::new(handler, rules);
/// ```
///
/// [`FilterRules`]: crate::FilterRules
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default, Debug)]
pub struct Filter<H, F> {
    /// The wrapped handler.
    pub handler: H,

    /// The filtering predicate.
    pub filter: F,
}

/// A predicate that decides whether a `polog` descriptor should be processed.
///
/// Implemented by every built‑in filter and by every closure
/// `Fn(&'static Descriptor) -> bool`.
/// Used by [`Filter`] to short‑circuit `is_enabled` before constructing any
/// per‑event data.
pub trait FilterFn {
    /// Returns `true` if the descriptor passes the filter.
    fn is_enabled(&self, descriptor: &'static Descriptor) -> bool;

    /// The highest‑severity [`LevelFilter`] this filter will accept.
    ///
    /// Returning a tighter filter than `LevelFilter::ALL` lets the wrapped
    /// handler (or a foreign facade that consults this value) skip entire
    /// levels at the call site, before `is_enabled` is even reached.
    /// Returning `LevelFilter::ALL` means "no early‑out hint available".
    fn max_level(&self) -> LevelFilter;
}

/// A predicate that decides whether an event from a foreign facade should be
/// processed.
///
/// Implemented by every built‑in filter and by every closure
/// `Fn(&'ExternalDescriptor<'_>) -> bool`.
/// Can be used to filter events that arrive from `log`, `slog`, or `tracing`.
///
/// [`FilterFn`]: crate::FilterFn
pub trait ExternalFilterFn: FilterFn {
    /// Returns `true` if the descriptor passes the filter.
    fn is_enabled_external<Desc>(&self, descriptor: &Desc) -> bool
    where
        Desc: ExternalDescriptor;
}

impl<H, F> Filter<H, F> {
    /// Creates a new filtering middleware.
    #[inline]
    #[must_use]
    pub const fn new(handler: H, filter: F) -> Self {
        Self { handler, filter }
    }
}

impl<F> FilterFn for F
where
    F: Fn(&'static Descriptor) -> bool,
{
    #[inline]
    fn is_enabled(&self, descriptor: &'static Descriptor) -> bool {
        (self)(descriptor)
    }

    #[inline]
    fn max_level(&self) -> LevelFilter {
        LevelFilter::ALL
    }
}

impl<H, F> BaseHandler for Filter<H, F>
where
    H: BaseHandler,
    F: FilterFn,
{
    #[inline]
    fn is_enabled(&self, descriptor: &'static Descriptor) -> bool {
        self.filter.is_enabled(descriptor) && H::is_enabled(&self.handler, descriptor)
    }

    #[inline]
    fn flush_blocking(&self) {
        H::flush_blocking(&self.handler);
    }

    #[inline]
    fn flush_on_panic(&self) {
        H::flush_on_panic(&self.handler);
    }

    #[inline]
    fn should_panic_on_bug(
        &self,
        descriptor: &'static Descriptor,
        span_id: Option<SpanId>,
    ) -> bool {
        H::should_panic_on_bug(&self.handler, descriptor, span_id)
    }

    #[inline]
    fn panic(&self, descriptor: &'static Descriptor, span_id: Option<SpanId>) -> ! {
        H::panic(&self.handler, descriptor, span_id);
    }
}

impl<H, F, Context> Handler<Context> for Filter<H, F>
where
    H: Handler<Context>,
    F: FilterFn,
    Context: ContextArgs,
{
    #[inline]
    fn log(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + LogArgs<'_>),
        span_id: Option<SpanId>,
        context: Context,
    ) {
        H::log(&self.handler, descriptor, args, span_id, context);
    }

    #[inline]
    fn enter_span(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + LogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        context: Context,
    ) {
        H::enter_span(
            &self.handler,
            descriptor,
            args,
            parent_span_id,
            span_id,
            context,
        );
    }

    #[inline]
    fn exit_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        H::exit_span(&self.handler, descriptor, span_id, context);
    }

    #[inline]
    fn enter_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        H::enter_poll_span(&self.handler, descriptor, span_id, context);
    }

    #[inline]
    fn pending_poll_span(
        &self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        context: Context,
    ) {
        H::pending_poll_span(&self.handler, descriptor, span_id, context);
    }

    #[inline]
    fn ready_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        H::ready_poll_span(&self.handler, descriptor, span_id, context);
    }
}

impl<H, F> BaseExternalHandler for Filter<H, F>
where
    H: BaseExternalHandler,
    F: ExternalFilterFn,
{
    #[inline]
    fn max_level_external(&self) -> LevelFilter {
        self.filter
            .max_level()
            .min(H::max_level_external(&self.handler))
    }

    #[inline]
    fn is_enabled_external<Desc>(&self, descriptor: &Desc) -> bool
    where
        Desc: ExternalDescriptor,
    {
        self.filter.is_enabled_external(&descriptor)
            && H::is_enabled_external(&self.handler, &descriptor)
    }
}

impl<H, F, Context> ExternalHandler<Context> for Filter<H, F>
where
    H: ExternalHandler<Context>,
    F: ExternalFilterFn,
    Context: ContextArgs,
{
    #[inline]
    fn log_external<Desc, Args>(
        &self,
        descriptor: &Desc,
        args: &Args,
        span_id: Option<SpanId>,
        context: Context,
    ) where
        Desc: ExternalDescriptor,
        Args: ExternalArgs,
    {
        H::log_external(&self.handler, descriptor, args, span_id, context);
    }

    #[inline]
    fn new_span_external<Desc, Args>(
        &self,
        descriptor: &Desc,
        args: &Args,
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        context: Context,
    ) where
        Desc: ExternalDescriptor,
        Args: ExternalArgs,
    {
        H::new_span_external(
            &self.handler,
            descriptor,
            args,
            parent_span_id,
            span_id,
            context,
        );
    }

    #[inline]
    fn enter_span_external<Desc, Args>(
        &self,
        descriptor: &Desc,
        args: &Args,
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        context: Context,
    ) where
        Desc: ExternalDescriptor,
        Args: ExternalArgs,
    {
        H::enter_span_external(
            &self.handler,
            descriptor,
            args,
            parent_span_id,
            span_id,
            context,
        );
    }

    #[inline]
    fn exit_span_external<Desc>(&self, descriptor: &Desc, span_id: SpanId, context: Context)
    where
        Desc: ExternalDescriptor,
    {
        H::exit_span_external(&self.handler, descriptor, span_id, context);
    }

    #[inline]
    fn close_span_external<Desc>(&self, descriptor: &Desc, span_id: SpanId, context: Context)
    where
        Desc: ExternalDescriptor,
    {
        H::close_span_external(&self.handler, descriptor, span_id, context);
    }

    #[inline]
    fn record_span_external<Desc, Args>(
        &self,
        descriptor: &Desc,
        args: &Args,
        span_id: SpanId,
        context: Context,
    ) where
        Desc: ExternalDescriptor,
        Args: ExternalArgs,
    {
        H::record_span_external(&self.handler, descriptor, args, span_id, context);
    }

    #[expect(clippy::similar_names, reason = "better than alternatives")]
    #[inline]
    fn link_span_external<Desc>(
        &self,
        descriptor: &Desc,
        followed_span_id: SpanId,
        follower_span_id: SpanId,
        context: Context,
    ) where
        Desc: ExternalDescriptor,
    {
        H::link_span_external(
            &self.handler,
            descriptor,
            followed_span_id,
            follower_span_id,
            context,
        );
    }
}

#[cfg(feature = "shared-filter")]
#[cfg_attr(docsrs, doc(cfg(feature = "shared-filter")))]
impl<T> FilterFn for alloc::sync::Arc<parking_lot::RwLock<T>>
where
    T: FilterFn,
{
    #[inline]
    fn is_enabled(&self, descriptor: &'static Descriptor) -> bool {
        T::is_enabled(&*self.read(), descriptor)
    }

    #[inline]
    fn max_level(&self) -> LevelFilter {
        T::max_level(&*self.read())
    }
}

#[cfg(feature = "shared-filter")]
#[cfg_attr(docsrs, doc(cfg(feature = "shared-filter")))]
impl<T> ExternalFilterFn for alloc::sync::Arc<parking_lot::RwLock<T>>
where
    T: ExternalFilterFn,
{
    #[inline]
    fn is_enabled_external<Desc>(&self, descriptor: &Desc) -> bool
    where
        Desc: ExternalDescriptor,
    {
        T::is_enabled_external(&*self.read(), descriptor)
    }
}

#[cfg(test)]
mod tests {
    use polog::{
        Descriptor, Handler, Level, LevelFilter, LogArgsSlot, Logger, SpanIdGenerator,
        log_descriptor_ref,
    };
    use polog_test_helpers::panic::catch_unwind_on_thread;
    use polog_test_helpers::tracker::Tracker;

    use crate::filters::{Always, Never};
    use crate::{Filter, FilterFn};

    #[test]
    fn test_filter_accepts_and_rejects() {
        let tracker = Tracker::default();

        let handler = Filter::new(tracker.clone(), Always);
        let logger = Logger::new(handler);
        polog::info!(&logger, "Message");
        assert_eq!(tracker.take_events(), ["try_enable", "log"]);

        let handler = Filter::new(tracker.clone(), Never);
        let logger = Logger::new(handler);
        polog::info!(&logger, "Message");
        assert_eq!(tracker.take_events(), [""; 0]);
    }

    #[test]
    fn test_filter_closure() {
        let tracker = Tracker::default();
        let filter = |d: &'static Descriptor| d.level == Level::Info;
        let handler = Filter::new(tracker.clone(), filter);
        let logger = Logger::new(handler);

        polog::warn!(&logger, "Message");
        assert_eq!(tracker.take_events(), [""; 0]);

        polog::info!(&logger, "Message");
        assert_eq!(tracker.take_events(), ["try_enable", "log"]);

        polog::debug!(&logger, "Message");
        assert_eq!(tracker.take_events(), [""; 0]);

        assert_eq!(FilterFn::max_level(&filter), LevelFilter::ALL);
    }

    #[test]
    fn test_either_low_level() {
        const TRACE_DESC: &Descriptor = log_descriptor_ref!(Level::Trace, "Trace message");

        let tracker = Tracker::default();
        let handler = Filter::new(tracker.clone(), Always);
        let span_id_generator = SpanIdGenerator::new();
        let span_id = span_id_generator.generate();
        assert_eq!(tracker.take_events(), ["generate_span_id"]);

        handler.log(TRACE_DESC, &mut LogArgsSlot(Some(())), None, ());
        handler.enter_span(TRACE_DESC, &mut LogArgsSlot(Some(())), None, span_id, ());
        handler.exit_span(TRACE_DESC, span_id, ());
        handler.exit_span(TRACE_DESC, span_id, ());
        handler.exit_span(TRACE_DESC, span_id, ());
        assert_eq!(
            tracker.take_events(),
            [
                "log",
                "log_static",
                "log_borrowed",
                "log",
                "enter_span(nested)",
                "exit_span(nested)",
                "enter_span_static(nested)",
                "exit_span(nested)",
                "enter_span_borrowed(nested)",
                "exit_span(nested)",
            ]
        );

        handler.enter_span(TRACE_DESC, &mut LogArgsSlot(Some(())), None, span_id, ());
        handler.enter_poll_span(TRACE_DESC, span_id, ());
        handler.pending_poll_span(TRACE_DESC, span_id, ());
        handler.enter_poll_span(TRACE_DESC, span_id, ());
        handler.ready_poll_span(TRACE_DESC, span_id, ());
        handler.exit_span(TRACE_DESC, span_id, ());
        assert_eq!(
            tracker.take_events(),
            [
                "enter_span(nested)",
                "enter_poll_span",
                "pending_poll_span",
                "enter_poll_span",
                "ready_poll_span",
                "exit_span(nested)",
            ]
        );
    }

    #[test]
    fn test_filter_flush_and_panic_predicate() {
        const BUG_DESC: &Descriptor = log_descriptor_ref!(Level::Bug, "Bug message");

        let tracker = Tracker::default();
        let handler = Filter::new(tracker.clone(), Always);
        let logger = Logger::new(handler);

        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.handler().should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions),
        );
        assert_eq!(
            tracker.take_events(),
            ["flush_blocking", "flush_on_panic", "should_panic_on_bug"],
        );
    }

    #[test]
    fn test_filter_panic() {
        const FATAL_DESC: &Descriptor = log_descriptor_ref!(Level::Fatal, "Fatal message");

        let tracker = Tracker::default();
        let handler = Filter::new(tracker.clone(), Always);
        let logger = Logger::new(handler);

        let _unused = catch_unwind_on_thread(|| {
            logger.handler().panic(FATAL_DESC, None);
        })
        .unwrap_err();
        assert_eq!(tracker.take_events(), ["panic"]);
    }

    #[cfg(feature = "shared-filter")]
    #[test]
    fn test_shared_filter() {
        use alloc::sync::Arc;

        use parking_lot::RwLock;

        use crate::filters::MaxLevel;

        let inner = Arc::new(RwLock::new(MaxLevel(LevelFilter::Info)));
        let filter = Arc::clone(&inner);

        let info_desc = polog::log_descriptor_ref!(Level::Info);
        let debug_desc = polog::log_descriptor_ref!(Level::Debug);

        assert!(FilterFn::is_enabled(&filter, info_desc));
        assert!(!FilterFn::is_enabled(&filter, debug_desc));
        assert_eq!(FilterFn::max_level(&filter), LevelFilter::Info);

        *inner.write() = MaxLevel(LevelFilter::Off);
        assert!(!FilterFn::is_enabled(&filter, info_desc));

        *inner.write() = MaxLevel(LevelFilter::Trace);
        assert!(FilterFn::is_enabled(&filter, debug_desc));
    }

    #[cfg(feature = "shared-filter")]
    #[test]
    fn test_shared_external_filter() {
        use alloc::borrow::Cow;
        use alloc::sync::Arc;

        use parking_lot::RwLock;

        use crate::filters::MaxLevel;
        use crate::{ExternalFilterFn, TypeErasedExternalDescriptor};

        let inner = Arc::new(RwLock::new(MaxLevel(LevelFilter::Info)));
        let filter = Arc::clone(&inner);

        let desc = |level| TypeErasedExternalDescriptor {
            message: Some(Cow::Borrowed("name")),
            level,
            target: Some(Cow::Borrowed("target")),
            module_path: None,
            file: None,
            line: None,
            column: None,
        };

        assert!(ExternalFilterFn::is_enabled_external(
            &filter,
            &desc(Level::Warn)
        ));
        assert!(ExternalFilterFn::is_enabled_external(
            &filter,
            &desc(Level::Info)
        ));
        assert!(!ExternalFilterFn::is_enabled_external(
            &filter,
            &desc(Level::Debug)
        ));
    }
}
