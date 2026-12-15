use crate::DebuggableArgsBuilder;

/// A heterogeneous tuple of log and span context arguments.
///
/// Context arguments are supplied by middleware [`Handler`] implementations
/// and flow through the handler chain.
/// They must be `'static + Send + Sync`, so they can be shared across threads.
///
/// This trait is automatically implemented for any type that is
/// `'static + Send + Sync + DebuggableArgsBuilder<'static>`.
///
/// `DebuggableArgsBuilder` is required so that middleware and backends can
/// format the full context when diagnosing enrichment, at the cost of requiring
/// every context value to implement `Debug`.
/// This is a deliberate trade: context values that cannot be formatted are
/// context values that are hard to diagnose when the middleware chain
/// misbehaves.
///
/// [`Handler`]: crate::Handler
pub trait ContextArgs: 'static + Send + Sync + DebuggableArgsBuilder<'static> {}
impl<T> ContextArgs for T where T: ?Sized + 'static + Send + Sync + DebuggableArgsBuilder<'static> {}
