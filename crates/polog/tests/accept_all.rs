#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]

use polog::Logger;
use polog_test_helpers::accept_all::AcceptAll;
use polog_test_helpers::check_handler;

#[test]
fn test_accept_all() {
    check_handler::check_basic_handler_fns(&AcceptAll);
    check_handler::check_basic_logger_fns(&Logger::new_concrete(AcceptAll));
    check_handler::check_basic_logger_fns(&Logger::new(AcceptAll));
}
