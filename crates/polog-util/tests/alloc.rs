#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]

use std::borrow::Cow;
use std::boxed::Box;

use polog::{Level, LevelFilter, SpanIdGenerator};
use polog_util::{BaseExternalHandler, ExternalHandler, TypeErasedExternalDescriptor};
use polog_util_test_helpers::tracker::Tracker;

#[test]
fn test_external_handler() {
    use BaseExternalHandler as Bex;
    use ExternalHandler as Ex;
    use Tracker as Tr;

    const DESC: TypeErasedExternalDescriptor = TypeErasedExternalDescriptor {
        message: Some(Cow::Borrowed("message")),
        level: Level::Info,
        target: Some(Cow::Borrowed("target")),
        module_path: Some(Cow::Borrowed("module_path")),
        file: Some(Cow::Borrowed("file.rs")),
        line: Some(12),
        column: Some(23),
    };

    let tracker = Tracker::default();
    let span_id_generator = SpanIdGenerator::new();
    let span_id1 = span_id_generator.generate();
    let span_id2 = span_id_generator.generate();
    assert_eq!(tracker.take_events(), &["generate_span_id"; 2]);

    let tr1 = tracker.clone();
    let tr2o = tracker.clone();
    let tr2 = &tr2o;
    let mut tr3o = tracker.clone();
    let tr3 = &mut tr3o;
    let tr4 = Box::new(tracker.clone());

    assert_eq!(<Tr as Bex>::max_level_external(&tr1), LevelFilter::Trace);
    assert_eq!(<&Tr as Bex>::max_level_external(&tr2), LevelFilter::Trace);
    assert_eq!(
        <&mut Tr as Bex>::max_level_external(&tr3),
        LevelFilter::Trace
    );
    assert_eq!(
        <Box<Tr> as Bex>::max_level_external(&tr4),
        LevelFilter::Trace
    );
    assert_eq!(tracker.take_events(), &["max_level_external"; 4]);

    assert!(<Tr as Bex>::is_enabled_external(&tr1, &DESC));
    assert!(<&Tr as Bex>::is_enabled_external(&tr2, &DESC));
    assert!(<&mut Tr as Bex>::is_enabled_external(&tr3, &DESC));
    assert!(<Box<Tr> as Bex>::is_enabled_external(&tr4, &DESC));
    assert_eq!(tracker.take_events(), &["is_enabled_external"; 4]);

    <Tr as Ex<_>>::log_external(&tr1, &DESC, &(), Some(span_id1), ());
    <&Tr as Ex<_>>::log_external(&tr2, &DESC, &(), Some(span_id1), ());
    <&mut Tr as Ex<_>>::log_external(&tr3, &DESC, &(), Some(span_id1), ());
    <Box<Tr> as Ex<_>>::log_external(&tr4, &DESC, &(), Some(span_id1), ());
    assert_eq!(tracker.take_events(), &["log_external"; 4]);

    <Tr as Ex<_>>::new_span_external(&tr1, &DESC, &(), Some(span_id1), span_id2, ());
    <&Tr as Ex<_>>::new_span_external(&tr2, &DESC, &(), Some(span_id1), span_id2, ());
    <&mut Tr as Ex<_>>::new_span_external(&tr3, &DESC, &(), Some(span_id1), span_id2, ());
    <Box<Tr> as Ex<_>>::new_span_external(&tr4, &DESC, &(), Some(span_id1), span_id2, ());
    assert_eq!(tracker.take_events(), &["new_span_external"; 4]);

    <Tr as Ex<_>>::enter_span_external(&tr1, &DESC, &(), Some(span_id1), span_id2, ());
    <&Tr as Ex<_>>::enter_span_external(&tr2, &DESC, &(), Some(span_id1), span_id2, ());
    <&mut Tr as Ex<_>>::enter_span_external(&tr3, &DESC, &(), Some(span_id1), span_id2, ());
    <Box<Tr> as Ex<_>>::enter_span_external(&tr4, &DESC, &(), Some(span_id1), span_id2, ());
    assert_eq!(tracker.take_events(), &["enter_span_external"; 4]);

    <Tr as Ex<_>>::exit_span_external(&tr1, &DESC, span_id1, ());
    <&Tr as Ex<_>>::exit_span_external(&tr2, &DESC, span_id1, ());
    <&mut Tr as Ex<_>>::exit_span_external(&tr3, &DESC, span_id1, ());
    <Box<Tr> as Ex<_>>::exit_span_external(&tr4, &DESC, span_id1, ());
    assert_eq!(tracker.take_events(), &["exit_span_external"; 4]);

    <Tr as Ex<_>>::close_span_external(&tr1, &DESC, span_id1, ());
    <&Tr as Ex<_>>::close_span_external(&tr2, &DESC, span_id1, ());
    <&mut Tr as Ex<_>>::close_span_external(&tr3, &DESC, span_id1, ());
    <Box<Tr> as Ex<_>>::close_span_external(&tr4, &DESC, span_id1, ());
    assert_eq!(tracker.take_events(), &["close_span_external"; 4]);

    <Tr as Ex<_>>::record_span_external(&tr1, &DESC, &(), span_id1, ());
    <&Tr as Ex<_>>::record_span_external(&tr2, &DESC, &(), span_id1, ());
    <&mut Tr as Ex<_>>::record_span_external(&tr3, &DESC, &(), span_id1, ());
    <Box<Tr> as Ex<_>>::record_span_external(&tr4, &DESC, &(), span_id1, ());
    assert_eq!(tracker.take_events(), &["record_span_external"; 4]);

    <Tr as Ex<_>>::link_span_external(&tr1, &DESC, span_id1, span_id2, ());
    <&Tr as Ex<_>>::link_span_external(&tr2, &DESC, span_id1, span_id2, ());
    <&mut Tr as Ex<_>>::link_span_external(&tr3, &DESC, span_id1, span_id2, ());
    <Box<Tr> as Ex<_>>::link_span_external(&tr4, &DESC, span_id1, span_id2, ());
    assert_eq!(tracker.take_events(), &["link_span_external"; 4]);
}
