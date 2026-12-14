use std::thread;
use std::time::{Duration, Instant};

use macbar::mac::Failure;

mod common;

use common::FakeMac;

/// A race, so a regression fails most runs rather than every run. Each read
/// opens its pipes while others start commands that outlive it by more than
/// the output grace; a command started between a pipe's creation and its
/// close-on-exec flag would hold that read's output open. This is its own
/// test binary so its load cannot slow the timing tests beside it.
#[test]
fn a_command_started_beside_another_does_not_hold_its_output() {
    let fast = FakeMac::new("beside-fast", "echo '[]'");
    let slow = FakeMac::new("beside-slow", "sleep 1.2\necho '[]'");
    let until = Instant::now() + Duration::from_secs(3);
    let failures: Vec<Failure> = thread::scope(|scope| {
        for _ in 0..64 {
            let slow = slow.mac(Duration::from_secs(10));
            scope.spawn(move || {
                while Instant::now() < until {
                    let _ = slow.doctor();
                }
            });
        }
        let readers: Vec<_> = (0..64)
            .map(|_| {
                let fast = fast.mac(Duration::from_secs(10));
                scope.spawn(move || {
                    let mut failures = Vec::new();
                    while Instant::now() < until {
                        if let Err(failure) = fast.doctor() {
                            failures.push(failure);
                        }
                    }
                    failures
                })
            })
            .collect();
        readers
            .into_iter()
            .flat_map(|reader| reader.join().expect("reader"))
            .collect()
    });
    assert!(failures.is_empty(), "{failures:?}");
}
