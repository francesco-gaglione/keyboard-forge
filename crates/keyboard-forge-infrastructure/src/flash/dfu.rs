//! USB DFU (DfuSe) flashing for STM32/GD32 keyboards, through `nusb`
//! (pure Rust usbfs access, no libusb).
//!
//! Sequence: check the status
//! (clear a dfuERROR once), erase every 2 KiB page the firmware will use,
//! then for each 2 KiB chunk "set address" + download, wait 1 s, set the
//! start address and send an empty download to leave DFU and reboot.

use std::thread;
use std::time::Duration;

use keyboard_forge_application::ports::{PortError, PortResult};
use keyboard_forge_domain::flash::{
    dfu_image_or_raw, DfuPlan, DFU_CMD_ERASE, DFU_CMD_SET_ADDRESS, DFU_MIN_POLL, DFU_SETTLE,
    DFU_STATE_DNBUSY, DFU_STATE_ERROR,
};
use keyboard_forge_domain::{Device, FlashPhase, FlashProgress};
use nusb::transfer::{Control, ControlType, Recipient};

const DFU_DNLOAD: u8 = 1;
const DFU_GETSTATUS: u8 = 3;
const DFU_CLRSTATUS: u8 = 4;
const TIMEOUT: Duration = Duration::from_secs(5);

struct Status {
    status: u8,
    poll: Duration,
    state: u8,
}

/// Transport seam: control transfers and waits. The real one is `NusbTransport`.
trait DfuTransport {
    fn control_in(&self, request: u8, value: u16, buf: &mut [u8]) -> Result<usize, String>;
    fn control_out(&self, request: u8, value: u16, data: &[u8]) -> Result<(), String>;
    fn sleep(&self, duration: Duration);
}

struct NusbTransport {
    iface: nusb::Interface,
}

impl DfuTransport for NusbTransport {
    fn control_in(&self, request: u8, value: u16, buf: &mut [u8]) -> Result<usize, String> {
        self.iface.control_in_blocking(ctl(request, value), buf, TIMEOUT).map_err(|e| e.to_string())
    }
    fn control_out(&self, request: u8, value: u16, data: &[u8]) -> Result<(), String> {
        self.iface.control_out_blocking(ctl(request, value), data, TIMEOUT).map(|_| ()).map_err(|e| e.to_string())
    }
    fn sleep(&self, duration: Duration) {
        thread::sleep(duration);
    }
}

struct Dfu<T: DfuTransport> {
    t: T,
}

fn ctl(request: u8, value: u16) -> Control {
    Control { control_type: ControlType::Class, recipient: Recipient::Interface, request, value, index: 0 }
}

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("[DFU] {e}"))
}

impl Dfu<NusbTransport> {
    fn open(device: &Device) -> PortResult<Self> {
        let info = nusb::list_devices()
            .map_err(err)?
            .find(|d| d.vendor_id() == device.usb.vendor && d.product_id() == device.usb.product)
            .ok_or_else(|| err("keyboard in reset mode not found"))?;
        let dev = info.open().map_err(|e| err(format!("couldn't open the usb device: {e}")))?;
        let iface = dev
            .detach_and_claim_interface(0)
            .map_err(|e| err(format!("couldn't claim the usb device: {e}")))?;
        Ok(Self { t: NusbTransport { iface } })
    }
}

impl<T: DfuTransport> Dfu<T> {

    fn get_status(&self) -> PortResult<Status> {
        let mut buf = [0u8; 6];
        let n = self.t.control_in(DFU_GETSTATUS, 0, &mut buf).map_err(err)?;
        if n < 5 {
            return Err(err("short status reply"));
        }
        let poll = u32::from_le_bytes([buf[1], buf[2], buf[3], 0]);
        Ok(Status { status: buf[0], poll: Duration::from_millis(poll as u64), state: buf[4] })
    }

    fn clear_status(&self) -> PortResult<()> {
        self.t.control_out(DFU_CLRSTATUS, 0, &[]).map_err(err)?;
        Ok(())
    }

    /// Wait while the device is busy (state 4), polling no faster than
    /// every 100 ms, then fail on dfuERROR.
    fn wait_idle(&self) -> PortResult<()> {
        let mut st = self.get_status()?;
        let mut tries = 0;
        while st.state == DFU_STATE_DNBUSY && tries < 500 {
            self.t.sleep(st.poll.max(DFU_MIN_POLL));
            st = self.get_status()?;
            tries += 1;
        }
        if st.state == DFU_STATE_ERROR {
            return Err(err(format!("device reported an error (status {:#04x})", st.status)));
        }
        Ok(())
    }

    fn download(&self, block: u16, data: &[u8]) -> PortResult<()> {
        self.t.control_out(DFU_DNLOAD, block, data).map_err(err)?;
        self.wait_idle()
    }

    fn command(&self, command: u8, address: u32) -> PortResult<()> {
        let mut payload = vec![command];
        payload.extend_from_slice(&address.to_le_bytes());
        self.download(0, &payload)
    }
}

pub fn flash(device: &Device, file: &[u8], progress: &mut dyn FnMut(FlashProgress)) -> PortResult<()> {
    // Oryx files hold one image per product id, each ended by a DFU suffix;
    // a plain .bin (built with QMK in the layout editor) is used whole.
    let firmware = dfu_image_or_raw(file, device.usb.product).map_err(|e| err(e.to_string()))?;
    let plan = DfuPlan::new(firmware.len(), device.model).map_err(|e| err(e.to_string()))?;
    progress(FlashProgress { done: 0, total: plan.total, phase: FlashPhase::Connecting });
    let dfu = Dfu::open(device)?;
    run(&dfu, firmware, &plan, progress)
}

fn run<T: DfuTransport>(
    dfu: &Dfu<T>,
    firmware: &[u8],
    plan: &DfuPlan,
    progress: &mut dyn FnMut(FlashProgress),
) -> PortResult<()> {
    let mut done = 0u64;
    let mut report = |done: u64, phase: FlashPhase| progress(FlashProgress { done, total: plan.total, phase });
    let st = dfu.get_status()?;
    if st.state == DFU_STATE_ERROR {
        dfu.clear_status()?;
        if dfu.get_status()?.state == DFU_STATE_ERROR {
            return Err(err("the device is stuck in an error state, unplug it and try again"));
        }
    }

    for &block in &plan.erase_blocks {
        report(done, FlashPhase::DfuErasing { address: block });
        dfu.command(DFU_CMD_ERASE, block)?;
        done += keyboard_forge_domain::flash::DFU_BLOCK as u64;
    }
    for chunk in &plan.chunks {
        report(done, FlashPhase::DfuWriting { address: chunk.address });
        dfu.command(DFU_CMD_SET_ADDRESS, chunk.address)?;
        dfu.download(2, &firmware[chunk.offset..chunk.offset + chunk.len])?;
        done += chunk.len as u64;
    }
    report(plan.total, FlashPhase::Rebooting);
    dfu.t.sleep(DFU_SETTLE);
    dfu.command(DFU_CMD_SET_ADDRESS, plan.start)?;
    // Leave DFU: empty download, then a status read starts the manifest
    // phase. The device resets, so errors from here on are expected.
    let _ = dfu.t.control_out(DFU_DNLOAD, 2, &[]);
    match dfu.get_status() {
        Ok(st) if st.state == DFU_STATE_ERROR => {
            Err(err("the keyboard refused to reboot"))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    #[derive(Debug, PartialEq, Clone)]
    enum Call {
        In(u8, u16),
        Out(u8, u16, Vec<u8>),
        Sleep(Duration),
    }

    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<Call>>,
        /// (state, status) replies in order; once empty, state 2 (dfuIDLE).
        replies: RefCell<VecDeque<(u8, u8)>>,
    }

    impl DfuTransport for Fake {
        fn control_in(&self, request: u8, value: u16, buf: &mut [u8]) -> Result<usize, String> {
            self.calls.borrow_mut().push(Call::In(request, value));
            let (state, status) = self.replies.borrow_mut().pop_front().unwrap_or((2, 0));
            buf.fill(0);
            buf[0] = status;
            buf[4] = state;
            Ok(6)
        }
        fn control_out(&self, request: u8, value: u16, data: &[u8]) -> Result<(), String> {
            self.calls.borrow_mut().push(Call::Out(request, value, data.to_vec()));
            Ok(())
        }
        fn sleep(&self, d: Duration) {
            self.calls.borrow_mut().push(Call::Sleep(d));
        }
    }

    fn plan_for(len: usize) -> DfuPlan {
        DfuPlan::new(len, keyboard_forge_domain::KeyboardModel::Unknown).unwrap()
    }

    fn cmd(c: u8, addr: u32) -> Call {
        let mut p = vec![c];
        p.extend_from_slice(&addr.to_le_bytes());
        Call::Out(DFU_DNLOAD, 0, p)
    }

    #[test]
    fn sequence_and_progress() {
        let fw: Vec<u8> = (0..3000u32).map(|i| i as u8).collect();
        let plan = plan_for(fw.len());
        let dfu = Dfu { t: Fake::default() };
        let mut seen = Vec::new();
        let mut phases = Vec::new();
        run(&dfu, &fw, &plan, &mut |p| {
            seen.push(p.done);
            phases.push(p.phase);
        })
        .unwrap();

        let mut expected = Vec::new();
        for call in dfu.t.calls.borrow().iter().filter(|c| !matches!(c, Call::In(..))) {
            expected.push(call.clone());
        }
        let mut want = Vec::new();
        for &b in &plan.erase_blocks {
            want.push(cmd(DFU_CMD_ERASE, b));
        }
        for c in &plan.chunks {
            want.push(cmd(DFU_CMD_SET_ADDRESS, c.address));
            want.push(Call::Out(DFU_DNLOAD, 2, fw[c.offset..c.offset + c.len].to_vec()));
        }
        want.push(Call::Sleep(DFU_SETTLE));
        want.push(cmd(DFU_CMD_SET_ADDRESS, plan.start));
        want.push(Call::Out(DFU_DNLOAD, 2, vec![]));
        assert_eq!(expected, want);
        // Progress grows through erase and write, never past the total, and ends on it.
        assert!(seen.windows(2).all(|w| w[0] <= w[1]));
        assert!(seen.iter().all(|&d| d <= plan.total));
        assert_eq!(*seen.last().unwrap(), plan.total);
        let erased: Vec<u32> = plan.erase_blocks.clone();
        let want_phases: Vec<FlashPhase> = erased
            .iter()
            .map(|&address| FlashPhase::DfuErasing { address })
            .chain(plan.chunks.iter().map(|c| FlashPhase::DfuWriting { address: c.address }))
            .chain([FlashPhase::Rebooting])
            .collect();
        assert_eq!(phases, want_phases);
    }

    #[test]
    fn busy_device_is_polled_with_minimum_delay() {
        let plan = plan_for(100);
        let dfu = Dfu { t: Fake::default() };
        // initial status ok, then first erase answers busy once.
        dfu.t.replies.borrow_mut().extend([(2, 0), (DFU_STATE_DNBUSY, 0)]);
        run(&dfu, &[1; 100], &plan, &mut |_| {}).unwrap();
        assert!(dfu.t.calls.borrow().contains(&Call::Sleep(DFU_MIN_POLL)));
    }

    #[test]
    fn error_state_stops_writing() {
        let plan = plan_for(3000);
        let dfu = Dfu { t: Fake::default() };
        // initial status ok; first erase answers dfuERROR.
        dfu.t.replies.borrow_mut().extend([(2, 0), (DFU_STATE_ERROR, 0x0b)]);
        let e = run(&dfu, &[7; 3000], &plan, &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("device reported an error"));
        let outs = dfu.t.calls.borrow().iter().filter(|c| matches!(c, Call::Out(..))).count();
        assert_eq!(outs, 1);
    }

    #[test]
    fn stuck_error_state_fails_before_any_write() {
        let plan = plan_for(100);
        let dfu = Dfu { t: Fake::default() };
        dfu.t.replies.borrow_mut().extend([(DFU_STATE_ERROR, 1), (DFU_STATE_ERROR, 1)]);
        assert!(run(&dfu, &[1; 100], &plan, &mut |_| {}).is_err());
        let calls = dfu.t.calls.borrow();
        assert!(calls.contains(&Call::Out(DFU_CLRSTATUS, 0, vec![])));
        assert!(!calls.iter().any(|c| matches!(c, Call::Out(r, ..) if *r == DFU_DNLOAD)));
    }
}
