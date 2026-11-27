//! Firmware flashing rules (what gets written where, and in which order).
//!
//! DFU (DfuSe) and HalfKay flashing parameters; see PROTOCOL.md.

use std::time::Duration;

use crate::model::KeyboardModel;

/// DFU transfer and erase block size.
pub const DFU_BLOCK: u32 = 0x800;
/// Normal firmware start address (after the ZSA bootloader).
pub const DFU_START: u32 = 0x0800_2000;
/// End address used for every known board.
pub const DFU_END: u32 = 0x0804_2000;
/// End of the Voyager's flash: STM32F303xB, 128 KiB (QMK `zsa/voyager/ld/voyager.ld`,
/// firmware at 0x08002000, 128k - 0x2000 long).
pub const DFU_END_VOYAGER: u32 = 0x0802_0000;
/// Start/end used when the board model is unknown (generic STM32).
pub const DFU_START_UNKNOWN: u32 = 0x0800_0000;
pub const DFU_END_UNKNOWN: u32 = 0x0804_0000;
/// DfuSe commands sent as DNLOAD payloads.
pub const DFU_CMD_SET_ADDRESS: u8 = 0x21;
pub const DFU_CMD_ERASE: u8 = 0x41;
/// `bState` value meaning "dfuERROR".
pub const DFU_STATE_ERROR: u8 = 10;
/// Pause before the final "set address + leave" (1 s).
pub const DFU_SETTLE: Duration = Duration::from_secs(1);

/// Shortest wait between DFU status polls.
pub const DFU_MIN_POLL: Duration = Duration::from_millis(100);
/// DFU state "dfuDNBUSY": keep polling while the device reports it.
pub const DFU_STATE_DNBUSY: u8 = 4;
/// Length of a DFU file suffix.
pub const DFU_SUFFIX_LEN: usize = 16;

pub const HALFKAY_BLOCK: u32 = 0x80;
/// Last address written is the block starting at or below this.
pub const HALFKAY_LAST: u32 = 0x7DFF;
pub const HALFKAY_REPORT_LEN: usize = 0x83;
pub const HALFKAY_FIRST_DELAY: Duration = Duration::from_secs(2);
pub const HALFKAY_DELAY: Duration = Duration::from_millis(10);
pub const HALFKAY_REBOOT_DELAY: Duration = Duration::from_secs(1);
/// Pause before writing, once the bootloader and the file are both known
pub const FLASH_START_DELAY: Duration = Duration::from_secs(1);

/// Write attempts per HalfKay report and pause between them.
pub const HALFKAY_RETRIES: usize = 5;
pub const HALFKAY_RETRY_DELAY: Duration = Duration::from_millis(500);

/// Images inside a DFU firmware file, by product id.
///
/// The file is scanned byte by byte for 16-byte DFU suffixes (signature
/// bytes `U`,`F`,`D` at offsets 8..=10, product id little-endian at offset 2).
/// The image for a product is everything from the end of the previous suffix
/// to the start of its own; only the first image per product is kept, and
/// product id 0 is ignored.
pub fn dfu_images(data: &[u8]) -> Vec<(u16, std::ops::Range<usize>)> {
    let mut suffixes = Vec::new();
    let mut i = 0;
    while i + DFU_SUFFIX_LEN <= data.len() {
        if &data[i + 8..i + 11] == b"UFD" {
            let pid = u16::from_le_bytes([data[i + 2], data[i + 3]]);
            suffixes.push((pid, i));
        }
        i += 1;
    }
    let mut out: Vec<(u16, std::ops::Range<usize>)> = Vec::new();
    let mut start = 0;
    for (pid, at) in suffixes {
        if pid == 0 || out.iter().any(|(p, _)| *p == pid) || at < start {
            continue;
        }
        out.push((pid, start..at));
        start = at + DFU_SUFFIX_LEN;
    }
    out
}

/// Like [`dfu_image_for`], but a file with no DFU suffix at all (a plain
/// `.bin` as `qmk compile` makes it) is used whole. Such files are
/// accepted here so firmware built in the layout editor can
/// be flashed.
pub fn dfu_image_or_raw(data: &[u8], product: u16) -> Result<&[u8], FlashError> {
    if data.is_empty() {
        return Err(FlashError::EmptyFirmware);
    }
    if dfu_images(data).is_empty() {
        return Ok(data);
    }
    dfu_image_for(data, product)
}

/// The firmware bytes to write to a bootloader with this product id.
pub fn dfu_image_for(data: &[u8], product: u16) -> Result<&[u8], FlashError> {
    let images = dfu_images(data);
    if images.is_empty() {
        return Err(FlashError::EmptyFirmware);
    }
    images
        .into_iter()
        .find(|(pid, _)| *pid == product)
        .map(|(_, r)| &data[r])
        .ok_or_else(|| FlashError::BadFirmware(format!("no firmware for this keyboard (product {product:#06x}) in the file")))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashError {
    EmptyFirmware,
    TooBig { size: u32, max: u32 },
    BadFirmware(String),
}

impl std::fmt::Display for FlashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlashError::EmptyFirmware => write!(f, "No valid firmware data found"),
            FlashError::TooBig { size, max } => {
                write!(f, "Firmware is too big ({size} bytes, at most {max})")
            }
            FlashError::BadFirmware(e) => write!(f, "Invalid firmware file: {e}"),
        }
    }
}

/// One block to write: address and byte range of the firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DfuChunk {
    pub address: u32,
    pub offset: usize,
    pub len: usize,
}

/// Everything a DFU flash will do, computed before touching the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DfuPlan {
    pub start: u32,
    pub erase_blocks: Vec<u32>,
    pub chunks: Vec<DfuChunk>,
    /// Progress units: erased bytes + written bytes.
    pub total: u64,
}

impl DfuPlan {
    pub fn new(firmware_len: usize, model: KeyboardModel) -> Result<Self, FlashError> {
        if firmware_len == 0 {
            return Err(FlashError::EmptyFirmware);
        }
        let (start, end) = match model {
            KeyboardModel::Unknown => (DFU_START_UNKNOWN, DFU_END_UNKNOWN),
            KeyboardModel::Voyager
            | KeyboardModel::IgnitionVoyagerStm32
            | KeyboardModel::IgnitionVoyagerGd32 => (DFU_START, DFU_END_VOYAGER),
            _ => (DFU_START, DFU_END),
        };
        let max = end - start - DFU_BLOCK;
        let size = u32::try_from(firmware_len).unwrap_or(u32::MAX);
        let erase_end = match start.checked_add(size).and_then(|v| v.checked_add(DFU_BLOCK)) {
            Some(v) if v <= end => v,
            _ => return Err(FlashError::TooBig { size, max }),
        };
        let erase_blocks: Vec<u32> = (start..erase_end).step_by(DFU_BLOCK as usize).collect();
        // Progress counts every erased block whole, then every written byte.
        let total = erase_blocks.len() as u64 * DFU_BLOCK as u64 + firmware_len as u64;
        let chunks = (0..firmware_len)
            .step_by(DFU_BLOCK as usize)
            .map(|offset| DfuChunk {
                address: start + offset as u32,
                offset,
                len: (firmware_len - offset).min(DFU_BLOCK as usize),
            })
            .collect();
        Ok(Self {
            start,
            erase_blocks,
            chunks,
            total,
        })
    }
}

/// HalfKay: 131-byte reports `[0, addr_lo, addr_hi, 128 bytes]`, unused bytes 0xFF.
pub fn halfkay_reports(image: &[(u32, Vec<u8>)]) -> Vec<(u32, Vec<u8>)> {
    let byte_at = |addr: u32| -> u8 {
        for (start, data) in image {
            if addr >= *start {
                if let Some(&b) = data.get((addr - start) as usize) {
                    return b;
                }
            }
        }
        0xFF
    };
    let mut out = Vec::new();
    let mut addr = 0u32;
    while addr <= HALFKAY_LAST {
        let mut report = vec![0u8; HALFKAY_REPORT_LEN];
        report[1] = (addr & 0xFF) as u8;
        report[2] = ((addr >> 8) & 0xFF) as u8;
        for i in 0..HALFKAY_BLOCK {
            report[3 + i as usize] = byte_at(addr + i);
        }
        out.push((addr, report));
        addr += HALFKAY_BLOCK;
    }
    out
}

/// The final HalfKay report that reboots into the new firmware.
pub fn halfkay_reboot_report() -> Vec<u8> {
    let mut r = vec![0u8; HALFKAY_REPORT_LEN];
    r[1] = 0xFF;
    r[2] = 0xFF;
    r
}

/// The steps the flashing screen walks through.
#[derive(Debug, Clone, PartialEq)]
pub enum FlashStep {
    /// Waiting for a keyboard in reset mode.
    WaitingForBootloader,
    /// Bootloader found; waiting for the person to pick a file.
    SelectFirmware,
    Flashing { done: u64, total: u64, phase: FlashPhase },
    Complete,
    Failed(String),
}

impl FlashStep {
    pub fn index(&self) -> usize {
        match self {
            FlashStep::WaitingForBootloader => 0,
            FlashStep::SelectFirmware => 1,
            FlashStep::Flashing { .. } => 2,
            FlashStep::Complete | FlashStep::Failed(_) => 3,
        }
    }

    pub fn fraction(&self) -> f32 {
        match self {
            FlashStep::Flashing { done, total, .. } if *total > 0 => {
                (*done as f32 / *total as f32).clamp(0.0, 1.0)
            }
            FlashStep::Complete => 1.0,
            _ => 0.0,
        }
    }
}

/// What a flasher is doing right now (the wording lives in presentation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashPhase {
    /// Before the flasher starts.
    Preparing,
    Connecting,
    DfuErasing { address: u32 },
    DfuWriting { address: u32 },
    HalfkayWriting { address: u32 },
    /// Demo flasher: block `n` of `of`.
    Block { n: u64, of: u64 },
    Rebooting,
}

/// Progress reported by a flasher while it works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashProgress {
    pub done: u64,
    pub total: u64,
    pub phase: FlashPhase,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dfu_plan_blocks() {
        let plan = DfuPlan::new(0x1000, KeyboardModel::Moonlander).unwrap();
        assert_eq!(plan.start, 0x0800_2000);
        assert_eq!(plan.erase_blocks, vec![0x0800_2000, 0x0800_2800, 0x0800_3000]);
        assert_eq!(plan.chunks.len(), 2);
        assert_eq!(plan.total, 0x2000 + 0x800);
        let last = DfuPlan::new(0x900, KeyboardModel::Moonlander).unwrap();
        assert_eq!(last.chunks[1].len, 0x100);
        // Not a multiple of the block: the erase rounds up, and so does the total.
        let odd = DfuPlan::new(3000, KeyboardModel::Voyager).unwrap();
        assert_eq!(odd.erase_blocks.len(), 3);
        assert_eq!(odd.total, 3 * 0x800 + 3000);
        assert_eq!(DfuPlan::new(0x900, KeyboardModel::Unknown).unwrap().start, 0x0800_0000);
    }

    #[test]
    fn dfu_rejects_too_big() {
        assert!(matches!(DfuPlan::new(0x40000, KeyboardModel::Moonlander), Err(FlashError::TooBig { .. })));
        assert_eq!(DfuPlan::new(0, KeyboardModel::Moonlander), Err(FlashError::EmptyFirmware));
    }

    #[test]
    fn voyager_stops_at_its_flash_end() {
        // 128 KiB chip, firmware from 0x08002000; one spare page is erased after it.
        let max = (DFU_END_VOYAGER - DFU_START - DFU_BLOCK) as usize;
        for model in [KeyboardModel::Voyager, KeyboardModel::IgnitionVoyagerStm32, KeyboardModel::IgnitionVoyagerGd32] {
            let plan = DfuPlan::new(max, model).unwrap();
            assert!(plan.erase_blocks.iter().all(|&b| b + DFU_BLOCK <= DFU_END_VOYAGER));
            assert_eq!(
                DfuPlan::new(max + 1, model),
                Err(FlashError::TooBig { size: max as u32 + 1, max: max as u32 })
            );
        }
        // The Oryx firmware for this layout (65,472 bytes) fits.
        assert!(DfuPlan::new(65_472, KeyboardModel::IgnitionVoyagerStm32).is_ok());
    }

    #[test]
    fn finds_dfu_images_by_product() {
        let suffix = |pid: u16| {
            let mut s = vec![0u8; 16];
            s[2..4].copy_from_slice(&pid.to_le_bytes());
            s[8..11].copy_from_slice(b"UFD");
            s
        };
        let mut file = vec![1u8, 2, 3];
        file.extend(suffix(0xDF11));
        file.extend([9u8, 9]);
        file.extend(suffix(0x0791));
        assert_eq!(dfu_image_for(&file, 0xDF11).unwrap(), &[1, 2, 3]);
        assert_eq!(dfu_image_for(&file, 0x0791).unwrap(), &[9, 9]);
        assert!(dfu_image_for(&file, 0x1234).is_err());
        assert_eq!(dfu_image_for(&[1, 2, 3], 0xDF11), Err(FlashError::EmptyFirmware));
        assert_eq!(dfu_image_or_raw(&[1, 2, 3], 0xDF11).unwrap(), &[1, 2, 3]);
        assert!(dfu_image_or_raw(&file, 0x1234).is_err());
    }

    #[test]
    fn dfu_huge_or_malformed_inputs_do_not_panic() {
        assert!(matches!(DfuPlan::new(usize::MAX, KeyboardModel::Moonlander), Err(FlashError::TooBig { .. })));
        assert!(matches!(DfuPlan::new(u32::MAX as usize, KeyboardModel::Unknown), Err(FlashError::TooBig { .. })));
        // Shorter than a DFU suffix, or a suffix at the very end.
        assert!(dfu_images(b"UFD").is_empty());
        assert!(dfu_images(&[]).is_empty());
        assert_eq!(dfu_image_for(&[0u8; 15], 0xDF11), Err(FlashError::EmptyFirmware));
        assert!(dfu_image_or_raw(&[], 0xDF11).is_err());
        // Segment near the end of the address space.
        let reports = halfkay_reports(&[(u32::MAX - 1, vec![1, 2, 3, 4]), (0, vec![])]);
        assert_eq!(reports.len(), 0x7E00 / 0x80);
    }

    #[test]
    fn halfkay_covers_flash() {
        let reports = halfkay_reports(&[(0, vec![1, 2, 3])]);
        assert_eq!(reports.len(), 0x7E00 / 0x80);
        assert_eq!(&reports[0].1[..6], &[0, 0, 0, 1, 2, 3]);
        assert_eq!(reports[0].1[6], 0xFF);
        assert_eq!(reports[1].1[1..3], [0x80, 0x00]);
    }
}
