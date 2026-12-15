// See files:
// - `crates/polog/src/macros/log.rs` for log macro expansion details.
// - `crates/polog/src/macros/span.rs` for span macro expansion details.
// - `crates/polog/src/macros/arguments.rs` for argument parsing details.
// - `crates/polog/src/macros/descriptor.rs` for descriptor expansion details.

/// Defines a level-specific logging macro in terms of a generic macro.
///
/// - `$d` is the `$` token.
/// - `$macro` is the generated macro name;
/// - `$level_kind::$level` is the level path.
/// - `$fn` is the macro to delegate to.
/// - `$desc` and `$and` are doc text segments.
/// - `$extra_doc` is appended verbatim.
macro_rules! define_level_macro {
    (
        $d:tt, $macro:ident, $level_kind:ident::$level:ident,
        $fn:ident, $desc_tail:literal
        $(, $extra_doc:literal, $should_panic:literal )?
    ) => {
        #[doc = concat!(
            "Logs a message at the ", stringify!($level), " level", $desc_tail
        )]
        ///
        /// # Syntax
        ///
        /// The macro syntax is:
        #[doc = concat!(
            "- `",
            stringify!($macro),
            "!( $logger:expr, $( target: $target:expr, )? ",
            "$message:expr $(; $( $arg ),* $(,)? )? )`."
        )]
        ///
        /// This macro syntax is similar to the `log!` macro.
        /// For the detailed syntax documentation, please see the [`log!`] macro documentation.
        ///
        /// # Examples
        ///
        #[doc = concat!("```rust" $(, ",", $should_panic )? )]
        /// # use polog_test_helpers::accept_all::AcceptAll;
        /// # let logger = polog::Logger::new(AcceptAll); // Enables args construction.
        /// # {
        /// let logger = polog::Logger::new(polog::Discard);
        /// # }
        #[doc = concat!(
            "polog::", ::core::stringify!($macro),
            "!(&logger, \"Message on ", stringify!($level), " level\");"
        )]
        #[doc = "```"]
        ///
        #[doc = concat!("```rust" $(, ",", $should_panic )? )]
        /// # use polog_test_helpers::accept_all::AcceptAll;
        /// # let logger = polog::Logger::new(AcceptAll); // Enables args construction.
        /// # {
        /// let logger = polog::Logger::new(polog::Discard);
        /// # }
        /// let string = String::from("foo");
        /// let non_static_str_ref = string.as_str();
        #[doc = concat!("polog::", ::core::stringify!($macro), "!(")]
        ///     &logger, "Message";
        ///     arg1 = "value",
        ///     arg2 = :t non_static_str_ref,
        ///     arg3 = ? (123, true, 'a')
        /// );
        #[doc = "```"]
        ///
        /// [`log!`]: crate::log!
        $( #[doc = $extra_doc] )?
        #[macro_export]
        macro_rules! $macro {
            ( $d logger:expr $d (, $d ($d tt:tt)* )? ) => {
                $crate::$fn!(
                    $d logger,
                    $crate::$level_kind::$level
                    $d (, $d ($d tt)* )?
                )
            };
            ( $d logger:expr $d (; $d ($d tt:tt)* )? ) => {
                $crate::$fn!(
                    $d logger,
                    $crate::$level_kind::$level
                    $d (; $d ($d tt)* )?
                )
            };
        }
    };
}

define_level_macro!(
    $, fatal, Level::Fatal, __log_fatal_impl, " and panics.",
    "\n# Panics\n\nAlways panics.", "should_panic"
);

define_level_macro!(
    $, bug, Level::Bug, log,
    " and panics if the handler's `should_panic_on_bug` returns `true`.",
    "\n# Panics\n\nPanics if the handler's `should_panic_on_bug` returns `true`.\n\
     If not overridden by the `Handler` implementation, it returns \
     `cfg!(debug_assertions)` and therefore panics on dev builds and does not \
     panic on release builds when default profile options are used.
    ", "ignore"
);

define_level_macro!($, error, Level::Error, log, ".");
define_level_macro!($, warn, Level::Warn, log, ".");
define_level_macro!($, info, Level::Info, log, ".");
define_level_macro!($, debug, Level::Debug, log, ".");
define_level_macro!($, trace, Level::Trace, log, ".");

/// Defines a level-specific logging or span macro in terms of a generic macro.
///
/// - `$d` is the `$` token.
/// - `$macro` is the generated macro name;
/// - `$level_kind::$level` is the level path.
/// - `$fn` is the macro to delegate to.
/// - `$desc` and `$and` are doc text segments.
/// - `$extra_doc` is appended verbatim.
macro_rules! define_level_macro {
    ( $d:tt, $macro:ident, $level_kind:ident::$level:ident ) => {
        #[doc = concat!("Constructs a span at the ", stringify!($level), " level.")]
        ///
        /// # Syntax
        ///
        /// The macro syntax is:
        #[doc = concat!(
            "- `",
            stringify!($macro),
            "!( $logger:expr, $( target: $target:expr, )? ",
            "$message:expr $(; $( $arg ),* $(,)? )? )`."
        )]
        ///
        /// This macro syntax is similar to the `log!` macro.
        /// For the detailed syntax documentation, please see the [`log!`] macro documentation.
        ///
        /// # Examples
        ///
        /// ```rust
        /// # use polog_test_helpers::accept_all::AcceptAll;
        /// # let logger = polog::Logger::new(AcceptAll); // Enables args construction.
        /// # {
        /// let logger = polog::Logger::new(polog::Discard);
        /// # }
        #[doc = concat!(
            "let logger = polog::", ::core::stringify!($macro),
            "!(&logger, \"Message on ", stringify!($level), " level\");"
        )]
        /// ```
        ///
        /// ```rust
        /// # use polog_test_helpers::accept_all::AcceptAll;
        /// # let logger = polog::Logger::new(AcceptAll); // Enables args construction.
        /// # {
        /// let logger = polog::Logger::new(polog::Discard);
        /// # }
        /// let string = String::from("foo");
        /// let non_static_str_ref = string.as_str();
        #[doc = concat!("let logger = polog::", ::core::stringify!($macro), "!(")]
        ///     &logger, "Message";
        ///     arg1 = "value",
        ///     arg2 = :t non_static_str_ref,
        ///     arg3 = ? (123, true, 'a')
        /// );
        /// ```
        ///
        /// [`log!`]: crate::log!
        #[macro_export]
        macro_rules! $macro {
            /* This comment fixes https://github.com/rust-lang/rustfmt/issues/5044 rustfmt issue */
            ( $d logger:expr $d (, $d ($d tt:tt)* )? ) => {
                $crate::span!(
                    $d logger,
                    $crate::$level_kind::$level
                    $d (, $d ($d tt)* )?
                )
            };
            ( $d logger:expr $d (; $d ($d tt:tt)* )? ) => {
                $crate::span!(
                    $d logger,
                    $crate::$level_kind::$level
                    $d (; $d ($d tt)* )?
                )
            };
        }
    };
}

define_level_macro!($, error_span, SpanLevel::Error);
define_level_macro!($, warn_span, SpanLevel::Warn);
define_level_macro!($, info_span, SpanLevel::Info);
define_level_macro!($, debug_span, SpanLevel::Debug);
define_level_macro!($, trace_span, SpanLevel::Trace);
