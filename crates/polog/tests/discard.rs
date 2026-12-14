#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]

use polog::{Discard, Logger};
use polog_test_helpers::check_handler;

#[test]
fn test_discard() {
    check_handler::check_basic_handler_fns(&Discard);
    check_handler::check_basic_logger_fns(&Logger::new_concrete(Discard));
    check_handler::check_basic_logger_fns(&Logger::new(Discard));
}
