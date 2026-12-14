#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]
#![expect(clippy::unwrap_used, reason = "okay in tests")]

use polog::{Handler, Logger, PollInstrument};
use polog_test_helpers::tracker::Tracker;

async fn example<H>(mut logger: Logger<H>)
where
    H: ?Sized + 'static + Send + Sync + Handler<()>,
{
    polog::info!(&mut logger, "Some warn!"; 3 * 4);
    tokio::task::yield_now().await;
    polog::info!(&mut logger, "Another warn!"; 4 * 5);
}

#[tokio::test]
async fn test_instrumented() {
    let mut tracker = Logger::new_concrete(Tracker::default());
    let polled = polog::info_span!(&mut tracker, "Polled");
    let task = tokio::task::spawn(example.poll_instrument(polled));
    task.await.unwrap();
    assert_eq!(
        tracker.handler().take_events(),
        &[
            "is_enabled",
            "enter_span",
            "enter_poll_span",
            "is_enabled",
            "log",
            "pending_poll_span",
            "enter_poll_span",
            "is_enabled",
            "log",
            "ready_poll_span",
            "exit_span"
        ]
    );
}
