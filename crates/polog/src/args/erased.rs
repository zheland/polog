use core::fmt::{self, Display};

#[cfg(feature = "alloc")]
use alloc::sync::Arc;

use crate::{Args, DynArgs, DynDisplayableArgs, IntoSendable, private};

/// An `Option`-like slot holding a heterogeneous argument tuple.
///
/// The handler either formats the arguments in place (the slot stays
/// populated) or takes them into a sendable, type-erased form via
/// [`TakeSendable`] (the slot becomes empty).
/// Argument traits forward to the wrapped tuple.
/// An empty slot exposes zero arguments.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default, Debug)]
pub struct ArgsSlot<T>(pub Option<T>);

/// An `Option`-like slot holding arguments that have already been converted
/// to a `'static + Send + Sync` form.
///
/// Produced by [`TakeSendable::take_sendable`] from an [`ArgsSlot`], and
/// passed through handler chains without re-conversion.
/// Taking from a `SharedArgsSlot` is a no-op aside from moving the `Arc` out,
/// so fanout and offload share one allocation across `N` branches.
/// Argument traits forward to the wrapped tuple.
/// An empty slot exposes zero arguments.
///
/// Unlike [`ArgsSlot`], `SharedArgsSlot` is not `Copy` (it holds an `Arc`),
/// but cloning it only bumps a refcount.
#[derive(Clone, Default)]
pub struct SharedLogArgsSlot(pub Option<SharedLogArgs>);

/// The already-converted argument tuple, erased to its object-safe
/// [`DynDisplayableArgs`] view.
///
/// `'static + Send + Sync` is what makes it safe to hand to a worker on
/// another thread.
/// `Arc` is what makes it safe to hand the *same* tuple to several destinations
/// at once.
/// Fanout clones one `Arc` per branch.
/// An offloader holds one reference per in-flight event.
pub type SharedLogArgs = Arc<dyn 'static + Send + Sync + DynDisplayableArgs<'static>>;

/// Object-safe conversion of a borrowed argument tuple into a
/// `'static + Send + Sync` form suitable for deferred (off-thread) formatting.
///
/// `'a` is the lifetime of the borrowed input tuple.
/// Implemented by both slot kinds:
/// - [`ArgsSlot`] converts the tuple via [`IntoSendable`], consuming it and
///   leaving the slot empty.
/// - [`SharedArgsSlot`] is already in the converted form; taking from it is a
///   no-op aside from moving the `Arc` out.
///
/// Handlers that format the arguments in place never call this method.
pub trait TakeSharedLogArgs<'a>: private::Sealed {
    /// Takes the tuple into an `Arc`-shared sendable form.
    ///
    /// Fanout middleware clones the returned `Arc` per branch.
    /// An offloader sends it as-is to the worker.
    #[cfg(feature = "alloc")]
    #[must_use]
    fn take_shared_displayable_args(&mut self) -> SharedLogArgsSlot;

    /// Tries to cast the tuple as an `Arc`-shared sendable form.
    ///
    /// Returns `None` if the arguments are not yet in the shared form.
    /// Returns `Some(args)` if the arguments are already in the shared form.
    #[cfg(feature = "alloc")]
    #[must_use]
    fn try_as_shared_displayable_args(&self) -> &SharedLogArgsSlot;
}

impl<T> Args for ArgsSlot<T>
where
    T: Args,
{
    #[inline]
    fn num_args(&self) -> usize {
        self.0.as_ref().map_or(0, T::num_args)
    }

    #[inline]
    fn nth_arg_type_metadata(&self, index: usize) -> Option<crate::TypeMetadata> {
        self.0
            .as_ref()
            .and_then(|args| T::nth_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_static_arg_type_metadata(&self, index: usize) -> Option<crate::StaticTypeMetadata>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| T::nth_static_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_arg_as_dyn_any(&self, index: usize) -> Option<&dyn core::any::Any>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| T::nth_arg_as_dyn_any(args, index))
    }
}

impl Args for SharedLogArgsSlot {
    #[inline]
    fn num_args(&self) -> usize {
        self.0.as_ref().map_or(0, Args::num_args)
    }

    #[inline]
    fn nth_arg_type_metadata(&self, index: usize) -> Option<crate::TypeMetadata> {
        self.0
            .as_ref()
            .and_then(|args| Args::nth_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_static_arg_type_metadata(&self, index: usize) -> Option<crate::StaticTypeMetadata>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| Args::nth_static_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_arg_as_dyn_any(&self, index: usize) -> Option<&dyn core::any::Any>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| Args::nth_arg_as_dyn_any(args, index))
    }
}

impl<'a, T> DynArgs<dyn 'a + Display> for ArgsSlot<T>
where
    T: DynArgs<dyn 'a + Display>,
{
    #[inline]
    fn nth_dyn(&self, index: usize) -> Option<&(dyn 'a + Display)> {
        self.0.as_ref().and_then(|args| T::nth_dyn(args, index))
    }
}

impl<'a> DynArgs<dyn 'a + Display> for SharedLogArgsSlot {
    #[inline]
    fn nth_dyn(&self, index: usize) -> Option<&(dyn 'a + Display)> {
        self.0
            .as_ref()
            .and_then(|args| DynArgs::nth_dyn(args, index))
    }
}

impl<'a, T> DynDisplayableArgs<'a> for ArgsSlot<T>
where
    T: DynDisplayableArgs<'a>,
{
    #[inline]
    fn dyn_display_fmt_nth(
        &self,
        writer: &mut dyn fmt::Write,
        index: usize,
    ) -> Option<Result<(), fmt::Error>> {
        self.0
            .as_ref()
            .and_then(|args| T::dyn_display_fmt_nth(args, writer, index))
    }
}

impl DynDisplayableArgs<'_> for SharedLogArgsSlot {
    #[inline]
    fn dyn_display_fmt_nth(
        &self,
        writer: &mut dyn fmt::Write,
        index: usize,
    ) -> Option<Result<(), fmt::Error>> {
        self.0
            .as_ref()
            .and_then(|args| DynDisplayableArgs::dyn_display_fmt_nth(args, writer, index))
    }
}

impl<'a, T> TakeSharedLogArgs<'a> for ArgsSlot<T>
where
    T: 'a + DynDisplayableArgs<'a> + IntoSendable,
    T::Sendable: DynDisplayableArgs<'static>,
{
    #[cfg(feature = "alloc")]
    #[inline]
    fn take_shared_displayable_args(&mut self) -> SharedLogArgsSlot {
        SharedLogArgsSlot(self.0.take().map(
            |value| -> Arc<dyn 'static + Send + Sync + DynDisplayableArgs<'static>> {
                Arc::new(value.into_sendable())
            },
        ))
    }

    #[cfg(feature = "alloc")]
    #[inline]
    fn try_as_shared_displayable_args(&self) -> &SharedLogArgsSlot {
        &SharedLogArgsSlot(None)
    }
}

impl TakeSharedLogArgs<'_> for SharedLogArgsSlot {
    #[cfg(feature = "alloc")]
    #[inline]
    fn take_shared_displayable_args(&mut self) -> SharedLogArgsSlot {
        Self(self.0.take())
    }

    #[cfg(feature = "alloc")]
    #[inline]
    fn try_as_shared_displayable_args(&self) -> &SharedLogArgsSlot {
        self
    }
}

impl<T> private::Sealed for ArgsSlot<T> {}
impl private::Sealed for SharedLogArgsSlot {}

impl fmt::Debug for SharedLogArgsSlot {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Fmt<'a>(&'a (dyn 'static + Send + Sync + DynDisplayableArgs<'static>));

        impl fmt::Debug for Fmt<'_> {
            #[inline]
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut f = f.debug_struct("SharedArgs");
                let &mut _ = f.field("num_args", &self.0.num_args());
                f.finish_non_exhaustive()
            }
        }

        let mut f = f.debug_tuple("SharedArgs");
        let &mut _ = f.field(&self.0.as_ref().map(|value| Fmt(value)));
        f.finish()
    }
}
