#![no_main]

use imgpipe::{DecodeOptions, MemoryBudget, decode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let mut opts = DecodeOptions::default().with_budget(MemoryBudget::bytes(2 << 20));
    opts.limits.max_input_bytes = 256 << 10;
    opts.limits.max_width = 512;
    opts.limits.max_height = 512;
    opts.limits.max_total_pixels = 512 * 512;
    opts.limits.max_alloc = 2 << 20;
    opts.limits.max_frames = 4;
    if let Ok(frames) = decode(bytes, &opts) {
        let info = frames.info();
        assert!(info.width <= opts.limits.max_width && info.height <= opts.limits.max_height);
        assert!(info.frames <= opts.limits.max_frames);
        assert!(info.pixels() <= opts.limits.max_total_pixels);
        assert!(info.bytes() <= opts.budget.effective());
    }
});
