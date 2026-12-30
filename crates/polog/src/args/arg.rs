use core::error::Error;
use core::fmt;

/// A newtype wrapper that marks a value as a leaf within a heterogeneous
/// argument tuple.
///
/// Wrapping every value in `Arg` prevents conflicting trait implementations
/// (e.g. a tuple `(i32, i32)` would collide with blanket impls for tuples) and
/// makes the boundary between a leaf value and a nested sub-tuple explicit.
///
/// `Arg<T>` implements the relevant argument traits (for example
/// [`ArgsBuilder`], [`DynArgsBuilder`], and
/// [`DebuggableArgsBuilder`]) so that a nested tuple like `(Arg(A),
/// (Arg(B), ((),), Arg(C)))` behaves as a flat list of three arguments.
///
/// [`ArgsBuilder`]: crate::ArgsBuilder
/// [`DynArgsBuilder`]: crate::DynArgsBuilder
/// [`DebuggableArgsBuilder`]: crate::DebuggableArgsBuilder
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(transparent)]
pub struct Arg<T>(
    /// The wrapped value.
    pub T,
);

/// Enables a leaf value (inside [`Arg`]) to be viewed as `&T`, where `T` is
/// typically a trait object such as `dyn fmt::Display`.
pub trait DynArg<T>
where
    T: ?Sized,
{
    /// Returns `self` as `&T`.
    fn as_dyn(&self) -> &T;
}

/// Formats the wrapped value using its [`Display`] implementation.
///
/// `Arg` is transparent for formatting: the output is identical to formatting
/// the wrapped value directly.
/// This impl lets an [`Arg`] appear in user-written format expressions and in
/// helpers that accept the already-wrapped argument type.
///
/// [`Display`]: ::core::fmt::Display
impl<T> fmt::Display for Arg<T>
where
    T: fmt::Display,
{
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// Formats the wrapped value using its [`Debug`] implementation.
///
/// `Arg` is transparent for formatting: the output is identical to formatting
/// the wrapped value directly.
impl<T> fmt::Debug for Arg<T>
where
    T: fmt::Debug,
{
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl<'a, T> DynArg<dyn fmt::Display + 'a> for T
where
    T: 'a + fmt::Display,
{
    #[inline]
    fn as_dyn(&self) -> &(dyn fmt::Display + 'a) {
        self
    }
}

impl<'a, T> DynArg<dyn fmt::Debug + 'a> for T
where
    T: 'a + fmt::Debug,
{
    #[inline]
    fn as_dyn(&self) -> &(dyn fmt::Debug + 'a) {
        self
    }
}

impl<'a, T> DynArg<dyn Error + 'a> for T
where
    T: 'a + Error,
{
    #[inline]
    fn as_dyn(&self) -> &(dyn Error + 'a) {
        self
    }
}
