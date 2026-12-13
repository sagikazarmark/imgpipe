use imgpipe::{
    Ctx, DecodeOptions, EncodeOptions, Encoders, Error, Format, Frames, Limits, Rgba8,
    config::PipelineFile, decode,
};

#[test]
fn file_bytes_before_parse_and_steps_across_tails() {
    let text = r#"{"version":1,"steps":[{"op":"resize","width":4}],"outputs":[{"name":"x","format":"png","tail":[{"op":"resize","width":2}]}]}"#;
    let mut limits = Limits::default();
    limits.max_pipeline_bytes = text.len() as u64 - 1;
    let parse = |limits: &Limits| {
        PipelineFile::<imgpipe::Step>::parse_with_limits(text, limits, serde_json::from_str)
    };
    assert!(parse(&limits).unwrap_err().contains("bytes"));
    limits.max_pipeline_bytes += 1;
    limits.max_steps = 1;
    assert!(parse(&limits).unwrap_err().contains("steps"));
    limits.max_steps = 2;
    limits.max_variants = 0;
    assert!(parse(&limits).unwrap_err().contains("variants"));
    limits.max_variants = 1;
    let file = parse(&limits).unwrap();
    limits.max_steps = 0;
    assert!(
        file.pipeline
            .run(
                Frames::still(Rgba8::new(4, 4)),
                &Ctx::new().with_limits(limits)
            )
            .is_err()
    );
}

#[test]
fn compressed_size_precedes_sniffing() {
    let mut opts = DecodeOptions::default();
    opts.limits.max_input_bytes = 1;
    assert!(matches!(decode(b"??", &opts), Err(Error::Limit(_))));
    assert!(matches!(decode(b"?", &opts), Err(Error::Decode(_))));
}

#[cfg(feature = "png")]
#[test]
fn decode_step_and_encoding_have_separate_size_limits() {
    let encoders = Encoders::builtin();
    let png = EncodeOptions::new(Format::Png);
    let bytes = encoders
        .encode(&Frames::still(Rgba8::new(8, 8)), &png)
        .unwrap();
    let mut limits = Limits::default();
    limits.max_decode_size = Some([7, 8]);
    let read = |limits| decode(&bytes, &DecodeOptions::default().with_limits(limits));
    assert!(matches!(read(limits), Err(Error::Limit(_))));
    limits.max_decode_size = Some([8, 8]);
    limits.max_frame_size = Some([4, 4]);
    limits.max_encode_size = Some([2, 2]);
    let input = read(limits).unwrap();
    let resize = |width| {
        imgpipe::Step::Resize(imgpipe::steps::Resize {
            width: Some(width),
            ..Default::default()
        })
    };
    let cx = Ctx::new().with_limits(limits);
    assert!(
        imgpipe::Pipeline::new(vec![resize(5)])
            .validate(&input.info(), &limits)
            .is_err()
    );
    let intermediate = imgpipe::Pipeline::new(vec![resize(4)])
        .run(input, &cx)
        .unwrap();
    assert!(matches!(
        encoders.encode_with_limits(&intermediate, &png, &limits),
        Err(Error::Limit(_))
    ));
    let output = imgpipe::Pipeline::new(vec![resize(2)])
        .run(intermediate, &cx)
        .unwrap();
    encoders.encode_with_limits(&output, &png, &limits).unwrap();
}
