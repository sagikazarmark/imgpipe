#![no_main]

use imgpipe::{Ctx, Frames, Limits, MemoryBudget, Rgba8, config::PipelineFile};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    let mut limits = Limits::default();
    limits.max_pipeline_bytes = 16 << 10;
    limits.max_steps = 16;
    limits.max_variants = 4;
    limits.max_width = 64;
    limits.max_height = 64;
    limits.max_total_pixels = 4096;
    let parsed: [Result<PipelineFile, _>; 2] = [
        PipelineFile::parse_with_limits(text, &limits, serde_json::from_str),
        PipelineFile::parse_with_limits(text, &limits, toml::from_str),
    ];
    let cx = Ctx::new()
        .with_limits(limits)
        .with_budget(MemoryBudget::bytes(256 << 10));
    for file in parsed.into_iter().flatten() {
        let input = Frames::still(Rgba8::filled(16, 12, [12, 34, 56, 128]));
        // run validates against these limits before applying any step. A
        // content-dependent step (trim, crop) can still fail after validation.
        if let Ok(base) = file.pipeline.run(input, &cx) {
            assert!(base.info().pixels() <= limits.max_total_pixels);
            for output in file.outputs {
                if let Ok(result) = output.tail.run(base.clone(), &cx) {
                    assert!(result.info().pixels() <= limits.max_total_pixels);
                }
            }
        }
    }
});
