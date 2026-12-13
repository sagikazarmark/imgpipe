//! Reuse an existing golden and derive a small sample for each still format.
use imgpipe::{DecodeOptions, EncodeOptions, Encoders, Format, decode};
use std::{fs, path::Path};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = root.join("corpus/decode");
    fs::create_dir_all(&corpus).unwrap();
    let source = include_bytes!("../../crates/imgpipe/tests/golden/resize-linear.png");
    let frames = decode(source, &DecodeOptions::default()).unwrap();
    for format in [Format::Png, Format::Jpeg, Format::Webp] {
        let opts = EncodeOptions::new(format).lossless(format == Format::Webp);
        let bytes = Encoders::builtin().encode(&frames, &opts).unwrap();
        fs::write(corpus.join(format.extension()), bytes).unwrap();
    }
    let gif =
        b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0;";
    decode(gif, &DecodeOptions::default()).unwrap();
    fs::write(corpus.join("gif"), gif).unwrap();
    let pipelines = root.join("corpus/pipeline");
    fs::create_dir_all(&pipelines).unwrap();
    for entry in fs::read_dir(root.join("seeds/pipeline")).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), pipelines.join(entry.file_name())).unwrap();
    }
}
