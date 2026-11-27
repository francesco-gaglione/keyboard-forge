//! Teensy HalfKay flashing (ErgoDox EZ) through hidraw.
//!
//! Sequence: open 0x16C0:0x0478, write
//! the image in 128-byte blocks from 0 to 0x7DFF as 131-byte reports, wait
//! 2 s after the first block and 10 ms after the others, then after 1 s
//! write address 0xFFFF to reboot.

use std::io::Write;
use std::thread;
use std::time::Duration;

use keyboard_forge_application::ports::{PortError, PortResult};
use keyboard_forge_domain::flash::{
    halfkay_reboot_report, halfkay_reports, HALFKAY_DELAY, HALFKAY_FIRST_DELAY, HALFKAY_REBOOT_DELAY,
    HALFKAY_RETRIES, HALFKAY_RETRY_DELAY,
};
use keyboard_forge_domain::usb::VENDOR_TEENSY;
use keyboard_forge_domain::{FlashPhase, FlashProgress};

use crate::hid::hidraw::{list_nodes, open_rw};

const HALFKAY_PRODUCT: u16 = 0x0478;

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("[HALFKAY] {e}"))
}

/// Transport seam: report writes and waits. The real one is `HidrawSink`.
trait ReportSink {
    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()>;
    fn sleep(&self, duration: Duration);
}

struct HidrawSink(std::fs::File);

impl ReportSink for HidrawSink {
    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.0.write_all(data)
    }
    fn sleep(&self, duration: Duration) {
        thread::sleep(duration);
    }
}

pub fn flash(image: &[(u32, Vec<u8>)], progress: &mut dyn FnMut(FlashProgress)) -> PortResult<()> {
    let node = list_nodes()
        .into_iter()
        .find(|n| n.vendor == VENDOR_TEENSY && n.product == HALFKAY_PRODUCT)
        .ok_or_else(|| err("couldn't open usb device: keyboard in reset mode not found"))?;
    let file = open_rw(&node.dev_path).map_err(|e| err(format!("couldn't open usb device: {e}")))?;
    run(&mut HidrawSink(file), image, progress)
}

fn run<S: ReportSink>(
    sink: &mut S,
    image: &[(u32, Vec<u8>)],
    progress: &mut dyn FnMut(FlashProgress),
) -> PortResult<()> {
    let reports = halfkay_reports(image);
    let total = reports.len() as u64 + 1;
    let write = |sink: &mut S, data: &[u8], ignore_errors: bool| -> PortResult<()> {
        let mut last = None;
        for _ in 0..HALFKAY_RETRIES {
            match sink.write_all(data) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    last = Some(e);
                    sink.sleep(HALFKAY_RETRY_DELAY);
                }
            }
        }
        if ignore_errors {
            Ok(())
        } else {
            Err(err(last.map(|e| e.to_string()).unwrap_or_default()))
        }
    };
    for (i, (addr, report)) in reports.iter().enumerate() {
        progress(FlashProgress { done: i as u64, total, phase: FlashPhase::HalfkayWriting { address: *addr } });
        write(sink, report, false)?;
        sink.sleep(if i == 0 { HALFKAY_FIRST_DELAY } else { HALFKAY_DELAY });
    }
    sink.sleep(HALFKAY_REBOOT_DELAY);
    progress(FlashProgress { done: total - 1, total, phase: FlashPhase::Rebooting });
    write(sink, &halfkay_reboot_report(), true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        writes: Vec<Vec<u8>>,
        sleeps: std::cell::RefCell<Vec<Duration>>,
        /// Fail every write whose 0-based index (attempts included) is in here.
        fail_from: Option<usize>,
    }

    impl ReportSink for Fake {
        fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
            if self.fail_from.is_some_and(|n| self.writes.len() >= n) {
                self.writes.push(vec![]);
                return Err(std::io::Error::other("boom"));
            }
            self.writes.push(data.to_vec());
            Ok(())
        }
        fn sleep(&self, d: Duration) {
            self.sleeps.borrow_mut().push(d);
        }
    }

    #[test]
    fn writes_all_reports_then_reboot() {
        let image = vec![(0u32, vec![1u8, 2, 3])];
        let reports = halfkay_reports(&image);
        let mut fake = Fake::default();
        let mut seen = Vec::new();
        run(&mut fake, &image, &mut |p| seen.push((p.done, p.total))).unwrap();

        let mut want: Vec<Vec<u8>> = reports.iter().map(|(_, r)| r.clone()).collect();
        want.push(halfkay_reboot_report());
        assert_eq!(fake.writes, want);
        assert_eq!(&fake.writes[0][..6], &[0, 0, 0, 1, 2, 3]);
        assert_eq!(fake.writes.last().unwrap()[1..3], [0xFF, 0xFF]);

        let sleeps = fake.sleeps.borrow();
        assert_eq!(sleeps[0], HALFKAY_FIRST_DELAY);
        assert_eq!(sleeps[1], HALFKAY_DELAY);
        assert_eq!(*sleeps.last().unwrap(), HALFKAY_REBOOT_DELAY);
        assert_eq!(sleeps.len(), reports.len() + 1);
        let total = reports.len() as u64 + 1;
        assert_eq!(*seen.last().unwrap(), (total - 1, total));
    }

    #[test]
    fn write_error_midway_is_propagated_after_retries() {
        let image = vec![(0u32, vec![9u8; 300])];
        let mut fake = Fake { fail_from: Some(2), ..Default::default() };
        let e = run(&mut fake, &image, &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("boom"));
        // 2 good writes, then HALFKAY_RETRIES failed attempts, nothing after.
        assert_eq!(fake.writes.len(), 2 + HALFKAY_RETRIES);
        assert_eq!(fake.sleeps.borrow().iter().filter(|d| **d == HALFKAY_RETRY_DELAY).count(), HALFKAY_RETRIES);
    }

    #[test]
    fn reboot_write_errors_are_ignored() {
        let image = vec![(0u32, vec![9u8; 4])];
        let n = halfkay_reports(&image).len();
        let mut fake = Fake { fail_from: Some(n), ..Default::default() };
        run(&mut fake, &image, &mut |_| {}).unwrap();
    }
}
