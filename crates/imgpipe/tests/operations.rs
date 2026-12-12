//! Custom operations through the public API.

use imgpipe::config::PipelineFile;
use imgpipe::{
    Ctx, Error, ExtendedStep, FrameInfo, Frames, MemoryBudget, Operation, Pipeline, Rgba8,
    StepEffect, StepError,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "op", deny_unknown_fields)]
enum Mark {
    #[serde(rename = "app.mark")]
    Pixel { x: u32 },
}

impl Operation for Mark {
    fn op(&self) -> &'static str {
        "app.mark"
    }

    fn id(&self) -> Option<&str> {
        Some("marker")
    }

    fn effect(&self, input: FrameInfo) -> Result<StepEffect, StepError> {
        let Self::Pixel { x } = *self;
        if x >= input.width {
            return Err("outside image".into());
        }
        Ok(StepEffect {
            output: input,
            scratch_bytes: 0,
        })
    }

    fn apply(&self, frames: Frames, _: &Ctx<'_>) -> Result<Frames, StepError> {
        self.effect(frames.info())?;
        let Self::Pixel { x } = *self;
        frames.map_images(|mut image| {
            image.set_pixel(x, 0, [255; 4]);
            Ok(image)
        })
    }
}

type Mixed = ExtendedStep<Mark>;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn large_seeds_survive_version_last() {
    #[derive(Debug, Deserialize, PartialEq)]
    struct Seeded {
        seed: u128,
    }

    let steps = r#"[{"seed":18446744073709551617}]"#;
    let direct: Pipeline<Seeded> =
        serde_json::from_str(&format!(r#"{{"version":1,"steps":{steps}}}"#)).unwrap();
    assert_eq!(direct.steps[0].seed, (1 << 64) + 1);
    let buffered: Pipeline<Seeded> =
        serde_json::from_str(&format!(r#"{{"steps":{steps},"version":1}}"#)).unwrap();
    assert_eq!(buffered, direct);

    let json = format!(
        r#"{{"steps":{steps},"outputs":[{{"name":"a.png","format":"png","tail":{steps}}}],"version":1}}"#
    );
    let file: PipelineFile<Seeded> = serde_json::from_str(&json).unwrap();
    assert_eq!(file.pipeline, direct);
    assert_eq!(file.outputs[0].tail, direct);
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn mixed_pipeline_round_trips_and_runs_in_order() {
    let json = r#"{
        "steps":[{"op":"rotate","degrees":90,"id":"turn"},{"op":"app.mark","x":1}],
        "outputs":[{"name":"a.png","format":"png","tail":[{"op":"app.mark","x":0}]}],
        "version":1
    }"#;
    assert!(serde_json::from_str::<PipelineFile>(json).is_err());
    let file: PipelineFile<Mixed> = serde_json::from_str(json).unwrap();
    let saved = serde_json::to_string(&file).unwrap();
    assert_eq!(
        serde_json::from_str::<PipelineFile<Mixed>>(&saved).unwrap(),
        file
    );
    let toml = toml::to_string(&file).unwrap();
    assert_eq!(toml::from_str::<PipelineFile<Mixed>>(&toml).unwrap(), file);

    let input = Frames::still(Rgba8::new(1, 2));
    let cx = Ctx::new();
    let plan = file.pipeline.validate(&input.info(), &cx.limits).unwrap();
    assert_eq!(plan.steps[0].id.as_deref(), Some("turn"));
    assert_eq!(plan.steps[1].id.as_deref(), Some("marker"));
    let base = file.pipeline.run(input, &cx).unwrap();
    assert_eq!(base.first().pixel(1, 0), [255; 4]);
    assert_eq!(base.first().pixel(0, 0), [0; 4]);
    let output = file.outputs[0].tail.run(base, &cx).unwrap();
    assert_eq!(output.first().pixel(0, 0), [255; 4]);
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn validation_identifies_the_custom_step() {
    let pipeline: Pipeline<Mixed> = serde_json::from_str(
        r#"{"version":1,"steps":[{"op":"rotate","degrees":90},{"op":"app.mark","x":1}]}"#,
    )
    .unwrap();
    let input = Frames::still(Rgba8::new(2, 1));
    let Error::Invalid(errors) = pipeline.run(input, &Ctx::new()).unwrap_err() else {
        panic!("expected a validation error");
    };
    assert_eq!(errors[0].to_string(), "step 1 (app.mark): outside image");
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn runtime_only_operation_obeys_budget() {
    struct Scratch;
    impl Operation for Scratch {
        fn op(&self) -> &'static str {
            "scratch"
        }
        fn effect(&self, input: FrameInfo) -> Result<StepEffect, StepError> {
            Ok(StepEffect {
                output: input,
                scratch_bytes: 100,
            })
        }
        fn apply(&self, _: Frames, _: &Ctx<'_>) -> Result<Frames, StepError> {
            panic!("budget should be checked first")
        }
    }
    let cx = Ctx::new().with_budget(MemoryBudget::bytes(107));
    let input = Frames::still(Rgba8::new(1, 1));
    assert!(matches!(
        Pipeline::new(vec![Scratch]).run(input, &cx),
        Err(Error::Budget { needed: 108, .. })
    ));
}

#[cfg(feature = "schemars")]
#[test]
fn schema_includes_both_sets_of_steps() {
    let schema = serde_json::to_string(&schemars::schema_for!(PipelineFile<Mixed>)).unwrap();
    assert!(schema.contains("app.mark"));
    assert!(schema.contains("rotate"));
}
