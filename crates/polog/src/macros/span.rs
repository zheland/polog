/// Constructs a span at the specified level.
///
/// # Syntax
///
/// Accepted forms include:
/// - `span!( $logger:expr, $(:dyn)? $level:expr, $message:expr $(, $arg )*
///   $(,)? )`,
/// - `span!( $logger:expr, descriptor: $descriptor:expr $(,)? )`,
/// - `span!( $logger:expr, descriptor_ref: $descriptor_ref:expr $(,)? )`.
///
/// This macro syntax is similar to the `log!` macro.
/// For the detailed syntax documentation, please see the [`log!`] macro
/// documentation.
///
/// # Examples
///
/// ```rust
/// # use polog_test_helpers::accept_all::AcceptAll;
/// # let mut logger = AcceptAll; // Enables args construction.
/// # {
/// let mut logger = polog::Discard;
/// # }
/// let logger = polog::span!(&mut logger, polog::SpanLevel::Info, "Message on Info level");
/// ```
///
/// ```rust
/// # use polog_test_helpers::accept_all::AcceptAll;
/// # let mut logger = AcceptAll; // Enables args construction.
/// # {
/// let mut logger = polog::Discard;
/// # }
/// let string = String::from("foo");
/// let non_static_str_ref = string.as_str();
/// let logger = polog::span!(
///     &mut logger, polog::SpanLevel::Debug, "Message";
///     arg1 = "value",
///     arg2 = :t non_static_str_ref,
///     arg3 = ? (123, true, 'a')
/// );
/// ```
///
/// # Argument evaluation
///
/// The argument list is constructed only when
/// [`LoggerExt::is_enabled`] returns `Some` for this span.
/// When the span is disabled, a transparent borrowing span is returned that
/// propagates the parent [`SpanId`] to events and child spans without
/// evaluating the arguments or emitting any enter/exit events.
///
/// [`log!`]: crate::log!
/// [`LoggerExt::is_enabled`]: crate::LoggerExt::is_enabled
/// [`SpanId`]: crate::SpanId
#[macro_export]
macro_rules! span {
    ( $logger:expr $(, $($args:tt)* )? ) => {{
        let descriptor: &'static $crate::Descriptor =
            $crate::span_descriptor_ref!( $($($args)*)? );
        let logger = &mut *$logger;
        #[allow(clippy::allow_attributes, unreachable_code, reason = "macro-generated")]
        if $crate::Logger::is_enabled(logger, descriptor) {
            let mut args = $crate::ArgsSlot(Some(
                $crate::locate_and_parse_values!( $($($args)*)? )
            ));
            $crate::Logger::span(
                logger,
                descriptor,
                &mut args,
            )
        } else {
            $crate::LoggerExt::transparent_borrowing_span(logger)
        }
    }};
}
