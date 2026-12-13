use core::fmt::{self, Display};

#[cfg(feature = "alloc")]
use alloc::sync::Arc;

use crate::{DynDisplayableMixedArgs, DynMixedArgs, IntoSendable, MixedArgs, private};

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
pub struct SharedArgsSlot(
    pub Option<Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>>,
);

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
pub trait TakeSendable<'a>: private::Sealed {
    /// Takes the tuple into an `Arc`-shared sendable form.
    ///
    /// Fanout middleware clones the returned `Arc` per branch; an offloader
    /// sends it as-is to the worker.
    #[cfg(feature = "alloc")]
    #[must_use]
    fn take_sendable(&mut self) -> SharedArgsSlot;
}

impl<T> MixedArgs for ArgsSlot<T>
where
    T: MixedArgs,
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

impl MixedArgs for SharedArgsSlot {
    #[inline]
    fn num_args(&self) -> usize {
        self.0.as_ref().map_or(0, MixedArgs::num_args)
    }

    #[inline]
    fn nth_arg_type_metadata(&self, index: usize) -> Option<crate::TypeMetadata> {
        self.0
            .as_ref()
            .and_then(|args| MixedArgs::nth_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_static_arg_type_metadata(&self, index: usize) -> Option<crate::StaticTypeMetadata>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| MixedArgs::nth_static_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_arg_as_dyn_any(&self, index: usize) -> Option<&dyn core::any::Any>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| MixedArgs::nth_arg_as_dyn_any(args, index))
    }
}

impl<'a, T> DynMixedArgs<dyn 'a + Display> for ArgsSlot<T>
where
    T: DynMixedArgs<dyn 'a + Display>,
{
    #[inline]
    fn nth_dyn(&self, index: usize) -> Option<&(dyn 'a + Display)> {
        self.0.as_ref().and_then(|args| T::nth_dyn(args, index))
    }
}

impl<'a> DynMixedArgs<dyn 'a + Display> for SharedArgsSlot {
    #[inline]
    fn nth_dyn(&self, index: usize) -> Option<&(dyn 'a + Display)> {
        self.0
            .as_ref()
            .and_then(|args| DynMixedArgs::nth_dyn(args, index))
    }
}

impl<'a, T> DynDisplayableMixedArgs<'a> for ArgsSlot<T>
where
    T: DynDisplayableMixedArgs<'a>,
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

impl DynDisplayableMixedArgs<'_> for SharedArgsSlot {
    #[inline]
    fn dyn_display_fmt_nth(
        &self,
        writer: &mut dyn fmt::Write,
        index: usize,
    ) -> Option<Result<(), fmt::Error>> {
        self.0
            .as_ref()
            .and_then(|args| DynDisplayableMixedArgs::dyn_display_fmt_nth(args, writer, index))
    }
}

impl<'a, T> TakeSendable<'a> for ArgsSlot<T>
where
    T: 'a + DynDisplayableMixedArgs<'a> + IntoSendable,
    T::Sendable: DynDisplayableMixedArgs<'static>,
{
    #[cfg(feature = "alloc")]
    #[inline]
    fn take_sendable(&mut self) -> SharedArgsSlot {
        SharedArgsSlot(self.0.take().map(
            |value| -> Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>> {
                Arc::new(value.into_sendable())
            },
        ))
    }
}

impl TakeSendable<'_> for SharedArgsSlot {
    #[cfg(feature = "alloc")]
    #[inline]
    fn take_sendable(&mut self) -> SharedArgsSlot {
        Self(self.0.take())
    }
}

impl<T> private::Sealed for ArgsSlot<T> {}
impl private::Sealed for SharedArgsSlot {}

impl fmt::Debug for SharedArgsSlot {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Fmt<'a>(&'a (dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>));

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
