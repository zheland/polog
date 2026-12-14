use core::array;

use polog::{BaseHandler, ContextArgs, Descriptor, Handler, LevelFilter, SpanId, TakeSendable};

use crate::{BaseExternalHandler, ExternalArgs, ExternalDescriptor, ExternalHandler};

/// A [`Handler`] that forwards every accepted event and span to all wrapped
/// handlers, sharing arguments through an `Arc` when necessary.
///
/// `Fanout<(T1, T2, ..., Tn), N>` implements [`Handler<Context>`] when every
/// `Ti` does, and behaves as the union of all branches: an event is accepted
/// if any branch accepts it, and the per‑branch acceptance state is stored in
/// `EnrichedContext = (Option<T1::EnrichedContext>, ...,
/// Option<Tn::EnrichedContext>)`.
///
/// When more than one branch accepts, arguments are converted once to
/// `Args::Sendable` and shared through an `Arc`.
/// Each branch then receives `Arc<Args::Sendable>` through
/// [`Handler::log_static`] / [`Handler::enter_span_static`].
/// When exactly one branch accepts, arguments pass to that branch unchanged,
/// with no allocation.
///
/// # Arity
///
/// `N` must equal the number of elements in `Hs`.
/// Aliases [`Fanout1`] … [`Fanout4`] cover arities 1 through 4 without
/// needing the second parameter.
/// Larger arities are supported by nesting: wrap a `Fanout` in a `Fanout`.
///
/// # Relation to `Fanout`
///
/// [`Fanout`] is a specialization of the same idea for branches that
/// implement [`BorrowingHandler`].
/// It avoids the `Arc` allocation entirely by dispatching through
/// [`BorrowingHandler::log_borrowed`].
/// Use `Fanout` when every branch implements `BorrowingHandler`, and
/// `Fanout` otherwise.
///
/// # Panic and span‑ID behavior
///
/// `generate_span_id` uses the first branch's generator.
/// All branches see the same `SpanId` for the same event.
///
/// `should_panic_on_bug` returns `true` if any branch returns `true`.
/// `panic` is delegated only to the first branch.
///
/// [`Fanout`]: crate::Fanout
#[derive(Clone, Debug)]
pub struct Fanout<Hs, const N: usize> {
    handlers: Hs,
    entered_spans: [dashmap::DashSet<SpanId>; N],
}

/// One‑branch [`Fanout`]: `Fanout<(H1,), 1>`.
pub type Fanout1<H1> = Fanout<(H1,), 1>;

/// Two‑branch [`Fanout`]: `Fanout<(H1, H2), 2>`.
pub type Fanout2<H1, H2> = Fanout<(H1, H2), 2>;

/// Three‑branch [`Fanout`]: `Fanout<(H1, H2, H3), 3>`.
pub type Fanout3<H1, H2, H3> = Fanout<(H1, H2, H3), 3>;

/// Four‑branch [`Fanout`]: `Fanout<(H1, H2, H3, H4), 4>`.
pub type Fanout4<H1, H2, H3, H4> = Fanout<(H1, H2, H3, H4), 4>;

impl<Hs, const N: usize> Fanout<Hs, N> {
    /// Creates a `Fanout` from a tuple of handlers.
    ///
    /// The tuple's arity must equal `N`.
    /// Aliases [`Fanout1`] … [`Fanout4`] cover arities 1 through 4 without
    /// requiring the second parameter.
    #[inline]
    #[must_use]
    pub fn new(handlers: Hs) -> Self {
        Self {
            handlers,
            entered_spans: array::from_fn(|_| dashmap::DashSet::new()),
        }
    }
}

impl<Hs, const N: usize> Default for Fanout<Hs, N>
where
    Hs: Default,
{
    #[inline]
    fn default() -> Self {
        Self {
            handlers: Hs::default(),
            entered_spans: array::from_fn(|_| dashmap::DashSet::new()),
        }
    }
}

impl<T1> BaseHandler for Fanout<(T1,), 1>
where
    T1: BaseHandler,
{
    #[inline]
    fn flush_blocking(&self) {
        <T1>::flush_blocking(&self.handlers.0);
    }

    #[inline]
    fn flush_on_panic(&self) {
        <T1>::flush_on_panic(&self.handlers.0);
    }

    #[inline]
    fn should_panic_on_bug(
        &self,
        descriptor: &'static Descriptor,
        span_id: Option<SpanId>,
    ) -> bool {
        <T1>::should_panic_on_bug(&self.handlers.0, descriptor, span_id)
    }

    #[inline]
    fn panic(&self, descriptor: &'static Descriptor, span_id: Option<SpanId>) -> ! {
        <T1>::panic(&self.handlers.0, descriptor, span_id)
    }
}

impl<T1, Context> Handler<Context> for Fanout<(T1,), 1>
where
    T1: Handler<Context>,
    Context: Clone + ContextArgs,
{
    #[inline]
    fn is_enabled(&self, descriptor: &'static Descriptor, context: &Context) -> bool {
        <T1>::is_enabled(&self.handlers.0, descriptor, context)
    }

    #[inline]
    fn log(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + polog::DynLogArgs<'_>),
        span_id: Option<SpanId>,
        context: Context,
    ) {
        <T1>::log(&self.handlers.0, descriptor, args, span_id, context);
    }

    #[inline]
    fn enter_span(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + polog::DynLogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        context: Context,
    ) {
        <T1>::enter_span(
            &self.handlers.0,
            descriptor,
            args,
            parent_span_id,
            span_id,
            context,
        );
    }

    #[inline]
    fn exit_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        <T1>::exit_span(&self.handlers.0, descriptor, span_id, context);
    }

    #[inline]
    fn enter_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        <T1>::enter_poll_span(&self.handlers.0, descriptor, span_id, context);
    }

    #[inline]
    fn pending_poll_span(
        &self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        context: Context,
    ) {
        <T1>::pending_poll_span(&self.handlers.0, descriptor, span_id, context);
    }

    #[inline]
    fn ready_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        <T1>::ready_poll_span(&self.handlers.0, descriptor, span_id, context);
    }
}

impl<T1> BaseExternalHandler for Fanout<(T1,), 1>
where
    T1: BaseExternalHandler,
{
    #[inline]
    fn max_level_external(&self) -> LevelFilter {
        T1::max_level_external(&self.handlers.0)
    }

    #[inline]
    fn is_enabled_external<Desc>(&self, descriptor: &Desc) -> bool
    where
        Desc: ExternalDescriptor,
    {
        <T1>::is_enabled_external(&self.handlers.0, descriptor)
    }
}

impl<T1, Context> ExternalHandler<Context> for Fanout<(T1,), 1>
where
    T1: ExternalHandler<Context>,
    Context: Clone + ContextArgs,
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
        <T1>::log_external(&self.handlers.0, descriptor, args, span_id, context);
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
        <T1>::new_span_external(
            &self.handlers.0,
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
        <T1>::enter_span_external(
            &self.handlers.0,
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
        <T1>::exit_span_external(&self.handlers.0, descriptor, span_id, context);
    }

    #[inline]
    fn close_span_external<Desc>(&self, descriptor: &Desc, span_id: SpanId, context: Context)
    where
        Desc: ExternalDescriptor,
    {
        <T1>::close_span_external(&self.handlers.0, descriptor, span_id, context);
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
        <T1>::record_span_external(&self.handlers.0, descriptor, args, span_id, context);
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
        <T1>::link_span_external(
            &self.handlers.0,
            descriptor,
            followed_span_id,
            follower_span_id,
            context,
        );
    }
}

macro_rules! impl_variadics {
    ( [ $( $args:tt )* ] [] ) => {};
    ( [ $( $args:tt )* ] [ $next:tt $( $rest:tt )* ] ) => {
        impl_variadic!( [ $( $args )* ] [ $next ] [ $( $rest )* ] );
        impl_variadics!( [ $( $args )* $next ] [ $( $rest )* ] );
    };
}

macro_rules! impl_variadic {
    (
        []
        [ ( $field_n:tt $type_n:ident ) ]
        [ $( $rest:tt )* ]
    ) => {
    };
    (
        [ ( $field_1:tt $type_1:ident ) $( ( $field_i:tt $type_i:ident ) )* ]
        [ ( $field_n:tt $type_n:ident ) ]
        [ $( $rest:tt )* ]
    ) => {
        impl< $type_1 $(, $type_i )*, $type_n > BaseHandler
            for Fanout<
                ( $type_1, $( $type_i, )* $type_n, ),
                { count!( $field_1 $($field_i)* $field_n ) }
            >
        where
            $type_1: BaseHandler,
            $( $type_i: BaseHandler, )*
            $type_n: BaseHandler,
        {
            #[inline]
            fn flush_blocking(&self) {
                <$type_1>::flush_blocking(&self.handlers.$field_1);
                $( <$type_i>::flush_blocking(&self.handlers.$field_i); )*
                <$type_n>::flush_blocking(&self.handlers.$field_n);
            }

            #[inline]
            fn flush_on_panic(&self) {
                <$type_1>::flush_on_panic(&self.handlers.$field_1);
                $( <$type_i>::flush_on_panic(&self.handlers.$field_i); )*
                <$type_n>::flush_on_panic(&self.handlers.$field_n);
            }

            #[inline]
            fn should_panic_on_bug(
                &self,
                descriptor: &'static Descriptor,
                span_id: Option<SpanId>,
            ) -> bool {
                <$type_1>::should_panic_on_bug(
                    &self.handlers.$field_1,
                    descriptor, span_id
                )
                $( || <$type_i>::should_panic_on_bug(
                    &self.handlers.$field_i,
                    descriptor, span_id
                ) )*
                || <$type_n>::should_panic_on_bug(
                    &self.handlers.$field_n,
                    descriptor, span_id
                )
            }

            #[inline]
            fn panic(&self, descriptor: &'static Descriptor, span_id: Option<SpanId>) -> ! {
                <$type_1>::panic(&self.handlers.$field_1, descriptor, span_id)
            }
        }

        impl< $type_1 $(, $type_i )*, $type_n , Context> Handler<Context>
            for Fanout<
                ( $type_1, $( $type_i, )* $type_n, ),
                { count!( $field_1 $($field_i)* $field_n ) }
            >
        where
            $type_1: Handler<Context>,
            $( $type_i: Handler<Context>, )*
            $type_n: Handler<Context>,
            Context: Clone + ContextArgs,
        {

            #[inline]
            fn is_enabled(&self,descriptor: &'static Descriptor, context: &Context) -> bool {
                <$type_1>::is_enabled(
                    &self.handlers.$field_1,
                    descriptor,
                    context,
                )
                $( || <$type_i>::is_enabled(
                    &self.handlers.$field_i,
                    descriptor,
                    context,
                ) )*
                || <$type_n>::is_enabled(
                    &self.handlers.$field_n,
                    descriptor,
                    context,
                )
            }

            #[inline]
            fn log(
                &self,
                descriptor: &'static Descriptor,
                args: &mut (dyn '_ + polog::DynLogArgs<'_>),
                span_id: Option<SpanId>,
                context: Context,
            ) {
                let is_enabled = [
                    <$type_1>::is_enabled(
                        &self.handlers.$field_1,
                        descriptor,
                        &context,
                    ),
                    $( <$type_i>::is_enabled(
                        &self.handlers.$field_i,
                        descriptor,
                        &context,
                    ), )*
                    <$type_n>::is_enabled(
                        &self.handlers.$field_n,
                        descriptor,
                        &context,
                    ),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::log(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::log(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::log(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    }
                } else if num_enabled > 1 {
                    let shared = TakeSendable::take_sendable(args);
                    if is_enabled[$field_1] {
                        let mut args = shared.clone();
                        <$type_1>::log(
                            &self.handlers.$field_1,
                            descriptor,
                            &mut args,
                            span_id,
                            context.clone(),
                        );
                    }
                    $( if is_enabled[$field_i] {
                        let mut args = shared.clone();
                        <$type_i>::log(
                            &self.handlers.$field_i,
                            descriptor,
                            &mut args,
                            span_id,
                            context.clone(),
                        );
                    } )*
                    if is_enabled[$field_n] {
                        let mut args = shared.clone();
                        <$type_n>::log(
                            &self.handlers.$field_n,
                            descriptor,
                            &mut args,
                            span_id,
                            context,
                        );
                    }
                }
            }

            #[inline]
            fn enter_span(
                &self,
                descriptor: &'static Descriptor,
                args: &mut (dyn '_ + polog::DynLogArgs<'_>),
                parent_span_id: Option<SpanId>,
                span_id: SpanId,
                context: Context,
            ) {
                let is_enabled = [
                    <$type_1>::is_enabled(
                        &self.handlers.$field_1,
                        descriptor,
                        &context,
                    ),
                    $( <$type_i>::is_enabled(
                        &self.handlers.$field_i,
                        descriptor,
                        &context,
                    ), )*
                    <$type_n>::is_enabled(
                        &self.handlers.$field_n,
                        descriptor,
                        &context,
                    ),
                ];

                if is_enabled[$field_1] {
                    let _is_newly_inserted: bool =
                        self.entered_spans[$field_1].insert(span_id);
                }
                $( if is_enabled[$field_i] {
                    let _is_newly_inserted: bool =
                        self.entered_spans[$field_i].insert(span_id);
                } )*
                if is_enabled[$field_n] {
                    let _is_newly_inserted: bool =
                        self.entered_spans[$field_n].insert(span_id);
                }

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::enter_span(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::enter_span(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::enter_span(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                } else if num_enabled > 1 {
                    let shared = TakeSendable::take_sendable(args);
                    if is_enabled[$field_1] {
                        let mut args = shared.clone();
                        <$type_1>::enter_span(
                            &self.handlers.$field_1,
                            descriptor,
                            &mut args,
                            parent_span_id,
                            span_id,
                            context.clone(),
                        );
                    }
                    $( if is_enabled[$field_i] {
                        let mut args = shared.clone();
                        <$type_i>::enter_span(
                            &self.handlers.$field_i,
                            descriptor,
                            &mut args,
                            parent_span_id,
                            span_id,
                            context.clone(),
                        );
                    } )*
                    if is_enabled[$field_n] {
                        let mut args = shared.clone();
                        <$type_n>::enter_span(
                            &self.handlers.$field_n,
                            descriptor,
                            &mut args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                }
            }

            #[inline]
            fn exit_span(
                &self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                let is_entered = [
                    self.entered_spans[ $field_1 ].remove(&span_id).is_some(),
                    $( self.entered_spans[ $field_i ].remove(&span_id).is_some(), )*
                    self.entered_spans[ $field_n ].remove(&span_id).is_some(),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_entered[$field_1])
                    $( + usize::from(is_entered[$field_i]) )*
                    + usize::from(is_entered[$field_n])
                );

                if num_enabled == 1 {
                    if is_entered[$field_1] {
                        <$type_1>::exit_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( else if is_entered[$field_i] {
                        <$type_i>::exit_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    else if is_entered[$field_n] {
                        <$type_n>::exit_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                } else if num_enabled > 1 {
                    if is_entered[$field_1] {
                        let context = context.clone();
                        <$type_1>::exit_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( if is_entered[$field_i] {
                        let context = context.clone();
                        <$type_i>::exit_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    if is_entered[$field_n] {
                        <$type_n>::exit_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                }
            }

            #[inline]
            fn enter_poll_span(
                &self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                let is_entered = [
                    self.entered_spans[ $field_1 ].contains(&span_id),
                    $( self.entered_spans[ $field_i ].contains(&span_id), )*
                    self.entered_spans[ $field_n ].contains(&span_id),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_entered[$field_1])
                    $( + usize::from(is_entered[$field_i]) )*
                    + usize::from(is_entered[$field_n])
                );

                if num_enabled == 1 {
                    if is_entered[$field_1] {
                        <$type_1>::enter_poll_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( else if is_entered[$field_i] {
                        <$type_i>::enter_poll_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    else if is_entered[$field_n] {
                        <$type_n>::enter_poll_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                } else if num_enabled > 1 {
                    if is_entered[$field_1] {
                        let context = context.clone();
                        <$type_1>::enter_poll_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( if is_entered[$field_i] {
                        let context = context.clone();
                        <$type_i>::enter_poll_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    if is_entered[$field_n] {
                        <$type_n>::enter_poll_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                }
            }

            #[inline]
            fn pending_poll_span(
                &self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                let is_entered = [
                    !self.entered_spans[ $field_1 ].contains(&span_id),
                    $( !self.entered_spans[ $field_i ].contains(&span_id), )*
                    !self.entered_spans[ $field_n ].contains(&span_id),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_entered[$field_1])
                    $( + usize::from(is_entered[$field_i]) )*
                    + usize::from(is_entered[$field_n])
                );

                if num_enabled == 1 {
                    if is_entered[$field_1] {
                        <$type_1>::pending_poll_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( else if is_entered[$field_i] {
                        <$type_i>::pending_poll_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    else if is_entered[$field_n] {
                        <$type_n>::pending_poll_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                } else if num_enabled > 1 {
                    if is_entered[$field_1] {
                        let context = context.clone();
                        <$type_1>::pending_poll_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( if is_entered[$field_i] {
                        let context = context.clone();
                        <$type_i>::pending_poll_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    if is_entered[$field_n] {
                        <$type_n>::pending_poll_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                }
            }

            #[inline]
            fn ready_poll_span(
                &self,
                descriptor: &'static Descriptor,
                span_id: SpanId,
                context: Context,
            ) {
                let is_entered = [
                    !self.entered_spans[ $field_1 ].contains(&span_id),
                    $( !self.entered_spans[ $field_i ].contains(&span_id), )*
                    !self.entered_spans[ $field_n ].contains(&span_id),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_entered[$field_1])
                    $( + usize::from(is_entered[$field_i]) )*
                    + usize::from(is_entered[$field_n])
                );

                if num_enabled == 1 {
                    if is_entered[$field_1] {
                        <$type_1>::ready_poll_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( else if is_entered[$field_i] {
                        <$type_i>::ready_poll_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    else if is_entered[$field_n] {
                        <$type_n>::ready_poll_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                } else if num_enabled > 1 {
                    if is_entered[$field_1] {
                        let context = context.clone();
                        <$type_1>::ready_poll_span(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( if is_entered[$field_i] {
                        let context = context.clone();
                        <$type_i>::ready_poll_span(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    if is_entered[$field_n] {
                        <$type_n>::ready_poll_span(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                }
            }
        }

        impl< $type_1 $(, $type_i )*, $type_n> BaseExternalHandler
            for Fanout<
                ( $type_1, $( $type_i, )* $type_n, ),
                { count!( $field_1 $($field_i)* $field_n ) }
            >
        where
            $type_1: BaseExternalHandler,
            $( $type_i: BaseExternalHandler, )*
            $type_n: BaseExternalHandler,
        {
            #[inline]
            fn max_level_external(&self) -> LevelFilter {
                <$type_1>::max_level_external(&self.handlers.$field_1)
                $( .max(<$type_i>::max_level_external(&self.handlers.$field_i)) )*
                .max(<$type_n>::max_level_external(&self.handlers.$field_n))
            }

            #[inline]
            fn is_enabled_external<Desc>(&self, descriptor: &Desc) -> bool
            where
                Desc: ExternalDescriptor,
            {
                <$type_1>::is_enabled_external(
                    &self.handlers.$field_1,
                    descriptor
                )
                $( || <$type_i>::is_enabled_external(
                    &self.handlers.$field_i,
                    descriptor
                ) )*
                || <$type_n>::is_enabled_external(
                    &self.handlers.$field_n,
                    descriptor
                )
            }
        }

        impl< $type_1 $(, $type_i )*, $type_n , Context> ExternalHandler<Context>
            for Fanout<
                ( $type_1, $( $type_i, )* $type_n, ),
                { count!( $field_1 $($field_i)* $field_n ) }
            >
        where
            $type_1: ExternalHandler<Context>,
            $( $type_i: ExternalHandler<Context>, )*
            $type_n: ExternalHandler<Context>,
            Context: Clone + ContextArgs,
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
                let is_enabled = [
                    <$type_1>::is_enabled_external(
                        &self.handlers.$field_1,
                        descriptor
                    ),
                    $( <$type_i>::is_enabled_external(
                        &self.handlers.$field_i,
                        descriptor
                    ), )*
                    <$type_n>::is_enabled_external(
                        &self.handlers.$field_n,
                        descriptor
                    ),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::log_external(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::log_external(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::log_external(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    }
                } else if num_enabled > 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::log_external(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            span_id,
                            context.clone(),
                        );
                    }
                    $( if is_enabled[$field_i] {
                        <$type_i>::log_external(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            span_id,
                            context.clone(),
                        );
                    } )*
                    if is_enabled[$field_n] {
                        <$type_n>::log_external(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            span_id,
                            context,
                        );
                    }
                }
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
                let is_enabled = [
                    <$type_1>::is_enabled_external(
                        &self.handlers.$field_1,
                        descriptor
                    ),
                    $( <$type_i>::is_enabled_external(
                        &self.handlers.$field_i,
                        descriptor
                    ), )*
                    <$type_n>::is_enabled_external(
                        &self.handlers.$field_n,
                        descriptor
                    ),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::new_span_external(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::new_span_external(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::new_span_external(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                } else if num_enabled > 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::new_span_external(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context.clone(),
                        );
                    }
                    $( if is_enabled[$field_i] {
                        <$type_i>::new_span_external(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context.clone(),
                        );
                    } )*
                    if is_enabled[$field_n] {
                        <$type_n>::new_span_external(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                }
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
                let is_enabled = [
                    <$type_1>::is_enabled_external(
                        &self.handlers.$field_1,
                        descriptor
                    ),
                    $( <$type_i>::is_enabled_external(
                        &self.handlers.$field_i,
                        descriptor
                    ), )*
                    <$type_n>::is_enabled_external(
                        &self.handlers.$field_n,
                        descriptor
                    ),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::enter_span_external(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::enter_span_external(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::enter_span_external(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                } else if num_enabled > 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::enter_span_external(
                            &self.handlers.$field_1,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context.clone(),
                        );
                    }
                    $( if is_enabled[$field_i] {
                        <$type_i>::enter_span_external(
                            &self.handlers.$field_i,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context.clone(),
                        );
                    } )*
                    if is_enabled[$field_n] {
                        <$type_n>::enter_span_external(
                            &self.handlers.$field_n,
                            descriptor,
                            args,
                            parent_span_id,
                            span_id,
                            context,
                        );
                    }
                }
            }

            #[inline]
            fn exit_span_external<Desc>(
                &self,
                descriptor: &Desc,
                span_id: SpanId,
                context: Context
            )
            where
                Desc: ExternalDescriptor,
            {
                let is_entered = [
                    self.entered_spans[$field_1].remove(&span_id).is_none(),
                    $( self.entered_spans[$field_i].remove(&span_id).is_none(), )*
                    self.entered_spans[$field_n].remove(&span_id).is_none(),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_entered[$field_1])
                    $( + usize::from(is_entered[$field_i]) )*
                    + usize::from(is_entered[$field_n])
                );

                if num_enabled == 1 {
                    if is_entered[$field_1] {
                        <$type_1>::exit_span_external(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( else if is_entered[$field_i] {
                        <$type_i>::exit_span_external(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    else if is_entered[$field_n] {
                        <$type_n>::exit_span_external(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                } else if num_enabled > 1 {
                    if is_entered[$field_1] {
                        let context = context.clone();
                        <$type_1>::exit_span_external(
                            &self.handlers.$field_1,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                    $( if is_entered[$field_i] {
                        let context = context.clone();
                        <$type_i>::exit_span_external(
                            &self.handlers.$field_i,
                            descriptor,
                            span_id,
                            context
                        );
                    } )*
                    if is_entered[$field_n] {
                        <$type_n>::exit_span_external(
                            &self.handlers.$field_n,
                            descriptor,
                            span_id,
                            context
                        );
                    }
                }
            }

            #[inline]
            fn close_span_external<Desc>(&self, descriptor: &Desc, span_id: SpanId, context: Context)
            where
                Desc: ExternalDescriptor,
            {
                let is_entered = [
                    self.entered_spans[$field_1].remove(&span_id).is_none(),
                    $( self.entered_spans[$field_i].remove(&span_id).is_none(), )*
                    self.entered_spans[$field_n].remove(&span_id).is_none(),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_entered[$field_1])
                    $( + usize::from(is_entered[$field_i]) )*
                    + usize::from(is_entered[$field_n])
                );

                if num_enabled == 1 {
                    if is_entered[$field_1] {
                        <$type_1>::close_span_external(&self.handlers.$field_1, descriptor, span_id, context);
                    }
                    $( else if is_entered[$field_i] {
                        <$type_i>::close_span_external(&self.handlers.$field_i, descriptor, span_id, context);
                    } )*
                    else if is_entered[$field_n] {
                        <$type_n>::close_span_external(&self.handlers.$field_n, descriptor, span_id, context);
                    }
                } else if num_enabled > 1 {
                    if is_entered[$field_1] {
                        let context = context.clone();
                        <$type_1>::close_span_external(&self.handlers.$field_1, descriptor, span_id, context);
                    }
                    $( if is_entered[$field_i] {
                        let context = context.clone();
                        <$type_i>::close_span_external(&self.handlers.$field_i, descriptor, span_id, context);
                    } )*
                    if is_entered[$field_n] {
                        <$type_n>::close_span_external(&self.handlers.$field_n, descriptor, span_id, context);
                    }
                }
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
                let is_enabled = [
                    !self.entered_spans[$field_1].contains(&span_id),
                    $( !self.entered_spans[$field_i].contains(&span_id), )*
                    !self.entered_spans[$field_n].contains(&span_id),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::record_span_external(&self.handlers.$field_1, descriptor, args, span_id, context);
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::record_span_external(&self.handlers.$field_i, descriptor, args, span_id, context);
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::record_span_external(&self.handlers.$field_n, descriptor, args, span_id, context);
                    }
                } else if num_enabled > 1 {
                    if is_enabled[$field_1] {
                        let context = context.clone();
                        <$type_1>::record_span_external(&self.handlers.$field_1, descriptor, args, span_id, context);
                    }
                    $( if is_enabled[$field_i] {
                        let context = context.clone();
                        <$type_i>::record_span_external(&self.handlers.$field_i, descriptor, args, span_id, context);
                    } )*
                    if is_enabled[$field_n] {
                        <$type_n>::record_span_external(&self.handlers.$field_n, descriptor, args, span_id, context);
                    }
                }
            }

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
                let is_enabled = [
                    !self.entered_spans[$field_1].contains(&follower_span_id),
                    $( !self.entered_spans[$field_i].contains(&follower_span_id), )*
                    !self.entered_spans[$field_n].contains(&follower_span_id),
                ];

                #[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
                let num_enabled = (
                    usize::from(is_enabled[$field_1])
                    $( + usize::from(is_enabled[$field_i]) )*
                    + usize::from(is_enabled[$field_n])
                );

                if num_enabled == 1 {
                    if is_enabled[$field_1] {
                        <$type_1>::link_span_external(&self.handlers.$field_1, descriptor, followed_span_id, follower_span_id, context);
                    }
                    $( else if is_enabled[$field_i] {
                        <$type_i>::link_span_external(&self.handlers.$field_i, descriptor, followed_span_id, follower_span_id, context);
                    } )*
                    else if is_enabled[$field_n] {
                        <$type_n>::link_span_external(&self.handlers.$field_n, descriptor, followed_span_id, follower_span_id, context);
                    }
                } else if num_enabled > 1 {
                    if is_enabled[$field_1] {
                        let context = context.clone();
                        <$type_1>::link_span_external(&self.handlers.$field_1, descriptor, followed_span_id, follower_span_id, context);
                    }
                    $( if is_enabled[$field_i] {
                        let context = context.clone();
                        <$type_i>::link_span_external(&self.handlers.$field_i, descriptor, followed_span_id, follower_span_id, context);
                    } )*
                    if is_enabled[$field_n] {
                        <$type_n>::link_span_external(&self.handlers.$field_n, descriptor, followed_span_id, follower_span_id, context);
                    }
                }
            }
        }
    };
}

macro_rules! count {
    () => {
        0
    };
    ( $tt:tt ) => {
        1
    };
    ( $first:tt $($rest:tt)* ) => {
        1 + count!( $($rest)* )
    };
}

// Generate impls for tuples of 2..=4 elements.
impl_variadics! {
    [] [ (0 T1) (1 T2) (2 T3) (3 T4) ]
}

#[cfg(test)]
mod tests {
    use polog::{
        BaseHandler, Descriptor, Discard, Handler, Level, LevelFilter, PollInstrument,
        log_descriptor_ref,
    };
    use polog_test_helpers::accept_all::AcceptAll;
    use polog_test_helpers::panic::catch_unwind_on_thread;
    use polog_util_test_helpers::tracker::Tracker;

    use crate::filters::MaxLevel;
    use crate::{Fanout1, Fanout2, Fanout3, Fanout4, Filter};

    const BASIC: &[&str] = &[
        "try_enable",
        "log",
        "try_enable",
        // The span id is generated by the other logger.
        "enter_span(nested)",
        "exit_span(nested)",
    ];

    const BASIC_AND_GEN: &[&str] = &[
        "try_enable",
        "log",
        "try_enable",
        "generate_span_id",
        "enter_span(nested)",
        "exit_span(nested)",
    ];

    const STATIC: &[&str] = &[
        "try_enable",
        "log_static",
        "try_enable",
        // The span id is generated by the other logger.
        "enter_span_static(nested)",
        "exit_span(nested)",
    ];

    const STATIC_AND_GEN: &[&str] = &[
        "try_enable",
        "log_static",
        "try_enable",
        "generate_span_id",
        "enter_span_static(nested)",
        "exit_span(nested)",
    ];

    const BORROWED: &[&str] = &[
        "try_enable",
        "log_borrowed",
        "try_enable",
        // The span id is generated by the other logger.
        "enter_span_borrowed(nested)",
        "exit_span(nested)",
    ];

    const BORROWED_AND_GEN: &[&str] = &[
        "try_enable",
        "log_borrowed",
        "try_enable",
        "generate_span_id",
        "enter_span_borrowed(nested)",
        "exit_span(nested)",
    ];

    #[test]
    fn test_fanout1() {
        let tracker1 = Tracker::default();

        let handler: Fanout1<Discard> = Fanout1::default();
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), [""; 0]);

        let handler = Fanout1::new((tracker1.clone(),));
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC_AND_GEN);

        let handler = Fanout2::new((Fanout1::new((tracker1.clone(),)), AcceptAll));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BORROWED_AND_GEN);

        let handler = Fanout2::new((Fanout1::new((tracker1.clone(),)), AcceptAll));
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
    }

    #[test]
    fn test_fanout2() {
        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();

        let handler: Fanout2<Discard, Discard> = Fanout2::default();
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);

        let handler = Fanout2::new((tracker1.clone(), tracker2.clone()));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);

        let handler = Fanout2::new((tracker1.clone(), Discard));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC_AND_GEN);

        let handler = Fanout2::new((Discard, tracker1.clone()));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC);
    }

    #[test]
    fn test_fanout3() {
        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();

        let handler: Fanout3<Discard, Discard, Discard> = Fanout3::default();
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);

        let handler = Fanout3::new((tracker1.clone(), tracker2.clone(), tracker3.clone()));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);

        let handler = Fanout3::new((tracker1.clone(), Discard, Discard));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC_AND_GEN);

        let handler = Fanout3::new((Discard, tracker1.clone(), Discard));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC);

        let handler = Fanout3::new((Discard, Discard, tracker1.clone()));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC);
    }

    #[test]
    fn test_fanout4() {
        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let mut logger: Fanout4<Discard, Discard, Discard, Discard> = Fanout4::default();
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);

        let handler = Fanout4::new((
            tracker1.clone(),
            tracker2.clone(),
            tracker3.clone(),
            tracker4.clone(),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);
        assert_eq!(tracker4.take_events(), STATIC);

        let handler = Fanout4::new((tracker1.clone(), Discard, Discard, Discard));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC_AND_GEN);

        let handler = Fanout4::new((Discard, tracker1.clone(), Discard, Discard));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC);

        let handler = Fanout4::new((Discard, Discard, tracker1.clone(), Discard));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC);

        let handler = Fanout4::new((Discard, Discard, Discard, tracker1.clone()));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), BASIC);
    }

    #[test]
    fn test_fanout2_nested() {
        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let handler = Fanout2::new((
            Fanout2::new((tracker1.clone(), tracker2.clone())),
            Fanout2::new((tracker3.clone(), tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), BORROWED);
        assert_eq!(tracker4.take_events(), BORROWED);

        let handler = Fanout2::new((
            Fanout2::new((tracker1.clone(), tracker2.clone())),
            Fanout2::new((tracker3.clone(), tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);
        assert_eq!(tracker4.take_events(), STATIC);

        let handler = Fanout2::new((
            Fanout2::new((tracker1.clone(), Discard)),
            Fanout2::new((tracker2.clone(), Discard)),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);

        let handler = Fanout2::new((
            Fanout2::new((Discard, tracker1.clone())),
            Fanout2::new((Discard, tracker2.clone())),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC);
        assert_eq!(tracker2.take_events(), STATIC);
    }

    #[test]
    fn test_fanout4_nested() {
        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let handler = Fanout4::new((
            Fanout4::new((tracker1.clone(), Discard, Discard, Discard)),
            Fanout4::new((Discard, tracker2.clone(), Discard, Discard)),
            Fanout4::new((Discard, Discard, tracker3.clone(), Discard)),
            Fanout4::new((Discard, Discard, Discard, tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);
        assert_eq!(tracker4.take_events(), STATIC);

        let handler = Fanout4::new((
            Fanout4::new((tracker1.clone(), Discard, Discard, Discard)),
            Fanout4::new((Discard, tracker2.clone(), Discard, Discard)),
            Fanout4::new((Discard, Discard, tracker3.clone(), Discard)),
            Fanout4::new((Discard, Discard, Discard, tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        polog::info!(&mut logger, "Message");
        let span = polog::info_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);
        assert_eq!(tracker4.take_events(), STATIC);
    }

    #[expect(clippy::unwrap_used, reason = "okay in tests")]
    #[tokio::test]
    async fn test_fanout_async() {
        const BASIC: &[&str] = &[
            "try_enable",
            // The span id is generated by the other logger.
            "enter_span(detached)",
            "enter_poll_span",
            "try_enable",
            "log",
            "pending_poll_span",
            "enter_poll_span",
            "try_enable",
            "log",
            "ready_poll_span",
            "exit_span(detached)",
        ];

        const BASIC_AND_GEN: &[&str] = &[
            "try_enable",
            "generate_span_id",
            "enter_span(detached)",
            "enter_poll_span",
            "try_enable",
            "log",
            "pending_poll_span",
            "enter_poll_span",
            "try_enable",
            "log",
            "ready_poll_span",
            "exit_span(detached)",
        ];

        const STATIC: &[&str] = &[
            "try_enable",
            // The span id is generated by the other logger.
            "enter_span_static(detached)",
            "enter_poll_span",
            "try_enable",
            "log_static",
            "pending_poll_span",
            "enter_poll_span",
            "try_enable",
            "log_static",
            "ready_poll_span",
            "exit_span(detached)",
        ];

        const STATIC_AND_GEN: &[&str] = &[
            "try_enable",
            "generate_span_id",
            "enter_span_static(detached)",
            "enter_poll_span",
            "try_enable",
            "log_static",
            "pending_poll_span",
            "enter_poll_span",
            "try_enable",
            "log_static",
            "ready_poll_span",
            "exit_span(detached)",
        ];

        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let handler = Fanout1::new((tracker1.clone(),));
        let mut logger = Logger::new(handler);
        let deferred = polog::deferred_info_span!(&mut logger, "Polled");
        let task = tokio::task::spawn(example_async_fn.poll_instrument(deferred));
        task.await.unwrap();

        assert_eq!(tracker1.take_events(), BASIC_AND_GEN);

        let handler = Fanout4::new((
            Fanout4::new((tracker1.clone(), Discard, Discard, Discard)),
            Fanout4::new((Discard, tracker2.clone(), Discard, Discard)),
            Fanout4::new((Discard, Discard, tracker3.clone(), Discard)),
            Fanout4::new((Discard, Discard, Discard, tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        let deferred = polog::deferred_info_span!(&mut logger, "Polled");
        let task = tokio::task::spawn(example_async_fn.poll_instrument(deferred));
        task.await.unwrap();
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);
        assert_eq!(tracker4.take_events(), STATIC);

        let handler = Fanout4::new((
            Fanout4::new((tracker1.clone(), Discard, Discard, Discard)),
            Fanout4::new((Discard, tracker2.clone(), Discard, Discard)),
            Fanout4::new((Discard, Discard, tracker3.clone(), Discard)),
            Fanout4::new((Discard, Discard, Discard, tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        let deferred = polog::deferred_info_span!(&mut logger, "Polled");
        let task = tokio::task::spawn(example_async_fn.poll_instrument(deferred));
        task.await.unwrap();
        assert_eq!(tracker1.take_events(), STATIC_AND_GEN);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), STATIC);
        assert_eq!(tracker4.take_events(), STATIC);

        let handler = Fanout4::new((
            Fanout4::new((Discard, Discard, Discard, Discard)),
            Fanout4::new((Discard, Discard, Discard, Discard)),
            Fanout4::new((Discard, Discard, Discard, Discard)),
            Fanout4::new((Discard, Discard, Discard, tracker1.clone())),
        ));
        let mut logger = Logger::new(handler);
        let deferred = polog::deferred_info_span!(&mut logger, "Polled");
        let task = tokio::task::spawn(example_async_fn.poll_instrument(deferred));
        task.await.unwrap();

        assert_eq!(tracker1.take_events(), BASIC);
    }

    async fn example_async_fn(mut logger: Logger) {
        polog::info!(&mut logger, "Some warn!"; 3 * 4);
        tokio::task::yield_now().await;
        polog::info!(&mut logger, "Another warn!"; 4 * 5);
    }

    #[test]
    fn test_fanout_disabled_span() {
        const STATIC: &[&str] = &[
            "try_enable",
            "enter_span_static(nested)",
            "exit_span(nested)",
        ];

        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let filtered = |tracker: Tracker, level: LevelFilter| Filter::new(tracker, MaxLevel(level));

        let handler = Fanout1::new((filtered(tracker1.clone(), LevelFilter::Info),));
        let span = polog::debug_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), [""; 0]);

        let handler = Fanout4::new((
            filtered(tracker1.clone(), LevelFilter::Info),
            filtered(tracker2.clone(), LevelFilter::Trace),
            filtered(tracker3.clone(), LevelFilter::Info),
            filtered(tracker4.clone(), LevelFilter::Trace),
        ));
        let span = polog::debug_span!(&mut logger, "Span");
        drop(span);
        assert_eq!(tracker1.take_events(), ["generate_span_id"]);
        assert_eq!(tracker2.take_events(), STATIC);
        assert_eq!(tracker3.take_events(), [""; 0]);
        assert_eq!(tracker4.take_events(), STATIC);
    }

    #[test]
    fn test_fanout1_low_level() {
        const TRACE_DESC: &Descriptor = log_descriptor_ref!(Level::Trace, "Trace message");
        const DISABLED: (Option<()>,) = (None,);
        const ENABLED: (Option<()>,) = (Some(()),);

        let tracker1 = Tracker::default();

        let filtered = |tracker: Tracker, level: LevelFilter| Filter::new(tracker, MaxLevel(level));

        let handler = Fanout1::new((filtered(tracker1.clone(), LevelFilter::Info),));

        let span_id = logger.span_id_generator();
        assert_eq!(tracker1.take_events(), ["generate_span_id"]);

        // Pass disabled enriched context.

        logger.log(TRACE_DESC, (), None, DISABLED);
        logger.log_static(TRACE_DESC, (), None, DISABLED);
        logger.log_borrowed(TRACE_DESC, &(), None, &DISABLED);
        logger.log(TRACE_DESC, (), None, DISABLED);
        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, DISABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_static(TRACE_DESC, (), None, span_id, SpanKind::Nested, DISABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_borrowed(TRACE_DESC, &(), None, span_id, SpanKind::Nested, &DISABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        assert_eq!(tracker1.take_events(), [""; 0]);

        // Pass enabled enriched context.

        logger.log(TRACE_DESC, (), None, ENABLED);
        logger.log_static(TRACE_DESC, (), None, ENABLED);
        logger.log_borrowed(TRACE_DESC, &(), None, &ENABLED);
        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, ENABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_static(TRACE_DESC, (), None, span_id, SpanKind::Nested, ENABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_borrowed(TRACE_DESC, &(), None, span_id, SpanKind::Nested, &ENABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        assert_eq!(
            tracker1.take_events(),
            [
                "log",
                "log_static",
                "log_borrowed",
                "enter_span(nested)",
                "exit_span(nested)",
                "enter_span_static(nested)",
                "exit_span(nested)",
                "enter_span_borrowed(nested)",
                "exit_span(nested)",
            ]
        );

        // Pass disabled enriched context.

        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, DISABLED);
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.pending_poll_span(TRACE_DESC, span_id, ());
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.ready_poll_span(TRACE_DESC, span_id, ());
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        assert_eq!(tracker1.take_events(), [""; 0]);

        // Pass enabled enriched context.

        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, ENABLED);
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.pending_poll_span(TRACE_DESC, span_id, ());
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.ready_poll_span(TRACE_DESC, span_id, ());
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        assert_eq!(
            tracker1.take_events(),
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
    fn test_fanout4_low_level() {
        const TRACE_DESC: &Descriptor = log_descriptor_ref!(Level::Trace, "Trace message");
        const DISABLED: (Option<()>, Option<()>, Option<()>, Option<()>) = (None, None, None, None);
        const ENABLED: (Option<()>, Option<()>, Option<()>, Option<()>) =
            (Some(()), Some(()), Some(()), Some(()));

        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let filtered = |tracker: Tracker, level: LevelFilter| Filter::new(tracker, MaxLevel(level));

        let handler = Fanout4::new((
            filtered(tracker1.clone(), LevelFilter::Info),
            filtered(tracker2.clone(), LevelFilter::Info),
            filtered(tracker3.clone(), LevelFilter::Info),
            filtered(tracker4.clone(), LevelFilter::Info),
        ));

        let span_id = logger.span_id_generator();
        assert_eq!(tracker1.take_events(), ["generate_span_id"]);

        // Pass disabled enriched context.

        logger.log(TRACE_DESC, (), None, DISABLED);
        logger.log_static(TRACE_DESC, (), None, DISABLED);
        logger.log_borrowed(TRACE_DESC, &(), None, &DISABLED);
        logger.log(TRACE_DESC, (), None, DISABLED);
        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, DISABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_static(TRACE_DESC, (), None, span_id, SpanKind::Nested, DISABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_borrowed(TRACE_DESC, &(), None, span_id, SpanKind::Nested, &DISABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        assert_eq!(tracker1.take_events(), [""; 0]);
        assert_eq!(tracker2.take_events(), [""; 0]);
        assert_eq!(tracker3.take_events(), [""; 0]);
        assert_eq!(tracker4.take_events(), [""; 0]);

        // Pass enabled enriched context.

        logger.log(TRACE_DESC, (), None, ENABLED);
        logger.log_static(TRACE_DESC, (), None, ENABLED);
        logger.log_borrowed(TRACE_DESC, &(), None, &ENABLED);
        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, ENABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_static(TRACE_DESC, (), None, span_id, SpanKind::Nested, ENABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        logger.enter_span_borrowed(TRACE_DESC, &(), None, span_id, SpanKind::Nested, &ENABLED);
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        for tracker in [&tracker1, &tracker2, &tracker3, &tracker4] {
            assert_eq!(
                tracker.take_events(),
                [
                    "log_static",
                    "log_static",
                    "log_borrowed",
                    "enter_span_static(nested)",
                    "exit_span(nested)",
                    "enter_span_static(nested)",
                    "exit_span(nested)",
                    "enter_span_borrowed(nested)",
                    "exit_span(nested)",
                ]
            );
        }

        // Pass disabled enriched context.

        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, DISABLED);
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.pending_poll_span(TRACE_DESC, span_id, ());
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.ready_poll_span(TRACE_DESC, span_id, ());
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        assert_eq!(tracker1.take_events(), [""; 0]);
        assert_eq!(tracker2.take_events(), [""; 0]);
        assert_eq!(tracker3.take_events(), [""; 0]);
        assert_eq!(tracker4.take_events(), [""; 0]);

        // Pass enabled enriched context.

        logger.enter_span(TRACE_DESC, (), None, span_id, SpanKind::Nested, ENABLED);
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.pending_poll_span(TRACE_DESC, span_id, ());
        logger.enter_poll_span(TRACE_DESC, span_id, ());
        logger.ready_poll_span(TRACE_DESC, span_id, ());
        logger.exit_span(TRACE_DESC, span_id, SpanKind::Nested, ());
        for tracker in [&tracker1, &tracker2, &tracker3, &tracker4] {
            assert_eq!(
                tracker.take_events(),
                [
                    "enter_span_static(nested)",
                    "enter_poll_span",
                    "pending_poll_span",
                    "enter_poll_span",
                    "ready_poll_span",
                    "exit_span(nested)",
                ]
            );
        }
    }

    #[test]
    fn test_fanout_flush_and_panic_predicate() {
        const BUG_DESC: &Descriptor = log_descriptor_ref!(Level::Bug, "Bug message");
        const FB_FOP: &[&str] = &["flush_blocking", "flush_on_panic"];
        const FB_FOP_SPOB: &[&str] = &["flush_blocking", "flush_on_panic", "should_panic_on_bug"];
        const FB_FOP_REL_SPOB: &[&str] = if cfg!(debug_assertions) {
            FB_FOP
        } else {
            FB_FOP_SPOB
        };

        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let handler = Fanout1::new((tracker1.clone(),));
        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions)
        );
        assert_eq!(tracker1.take_events(), FB_FOP_SPOB);

        let handler = Fanout2::new((tracker1.clone(), tracker2.clone()));
        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions)
        );
        assert_eq!(tracker1.take_events(), FB_FOP_SPOB);
        assert_eq!(tracker2.take_events(), FB_FOP_REL_SPOB);

        let handler = Fanout3::new((tracker1.clone(), tracker2.clone(), tracker3.clone()));
        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions)
        );
        assert_eq!(tracker1.take_events(), FB_FOP_SPOB);
        assert_eq!(tracker2.take_events(), FB_FOP_REL_SPOB);
        assert_eq!(tracker3.take_events(), FB_FOP_REL_SPOB);

        let handler = Fanout4::new((
            tracker1.clone(),
            tracker2.clone(),
            tracker3.clone(),
            tracker4.clone(),
        ));
        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions)
        );
        assert_eq!(tracker1.take_events(), FB_FOP_SPOB);
        assert_eq!(tracker2.take_events(), FB_FOP_REL_SPOB);
        assert_eq!(tracker3.take_events(), FB_FOP_REL_SPOB);
        assert_eq!(tracker4.take_events(), FB_FOP_REL_SPOB);

        let handler = Fanout2::new((
            Fanout2::new((tracker1.clone(), tracker2.clone())),
            Fanout2::new((tracker3.clone(), tracker4.clone())),
        ));
        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions)
        );
        assert_eq!(tracker1.take_events(), FB_FOP_SPOB);
        assert_eq!(tracker2.take_events(), FB_FOP_REL_SPOB);
        assert_eq!(tracker3.take_events(), FB_FOP_REL_SPOB);
        assert_eq!(tracker4.take_events(), FB_FOP_REL_SPOB);

        let logger = Fanout4::new((
            tracker1.clone(),
            tracker2.clone(),
            tracker3.clone(),
            tracker4.clone(),
        ));
        tracker1.set_should_panic_on_bug(Some(false));
        tracker2.set_should_panic_on_bug(Some(false));
        tracker3.set_should_panic_on_bug(Some(false));
        tracker4.set_should_panic_on_bug(Some(false));
        assert!(!logger.should_panic_on_bug(BUG_DESC, None));
        for bits in 1..0b1111 {
            tracker1.set_should_panic_on_bug(Some((bits & 1) == 1));
            tracker2.set_should_panic_on_bug(Some(((bits >> 1) & 1) == 1));
            tracker3.set_should_panic_on_bug(Some(((bits >> 2) & 1) == 1));
            tracker4.set_should_panic_on_bug(Some(((bits >> 3) & 1) == 1));
            assert!(logger.should_panic_on_bug(BUG_DESC, None));
        }
    }

    #[test]
    fn test_fanout_panic() {
        const FATAL_DESC: &Descriptor = log_descriptor_ref!(Level::Fatal, "Fatal message");

        let tracker1 = Tracker::default();
        let tracker2 = Tracker::default();
        let tracker3 = Tracker::default();
        let tracker4 = Tracker::default();

        let handler = Fanout1::new((tracker1.clone(),));
        let mut logger = Logger::new(handler);
        let _unused = catch_unwind_on_thread(move || {
            logger.panic(FATAL_DESC, None);
        })
        .unwrap_err();
        assert_eq!(tracker1.take_events(), ["panic"]);

        let handler = Fanout2::new((tracker1.clone(), tracker2.clone()));
        let mut logger = Logger::new(handler);
        let _unused = catch_unwind_on_thread(move || {
            logger.panic(FATAL_DESC, None);
        })
        .unwrap_err();
        assert_eq!(tracker1.take_events(), ["panic"]);
        assert_eq!(tracker2.take_events(), [""; 0]);

        let handler = Fanout4::new((
            tracker1.clone(),
            tracker2.clone(),
            tracker3.clone(),
            tracker4.clone(),
        ));
        let mut logger = Logger::new(handler);
        let _unused = catch_unwind_on_thread(move || {
            logger.panic(FATAL_DESC, None);
        })
        .unwrap_err();
        assert_eq!(tracker1.take_events(), ["panic"]);
        assert_eq!(tracker2.take_events(), [""; 0]);
        assert_eq!(tracker3.take_events(), [""; 0]);
        assert_eq!(tracker4.take_events(), [""; 0]);

        let handler = Fanout2::new((
            Fanout2::new((tracker1.clone(), tracker2.clone())),
            Fanout2::new((tracker3.clone(), tracker4.clone())),
        ));
        let mut logger = Logger::new(handler);
        let _unused = catch_unwind_on_thread(move || {
            logger.panic(FATAL_DESC, None);
        })
        .unwrap_err();
        assert_eq!(tracker1.take_events(), ["panic"]);
        assert_eq!(tracker2.take_events(), [""; 0]);
        assert_eq!(tracker3.take_events(), [""; 0]);
        assert_eq!(tracker4.take_events(), [""; 0]);
    }
}
