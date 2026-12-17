//! Property tests over the generator registry: every registered generator runs on random
//! seeds, sizes and parameter values without panicking, and the same settings always give
//! the same map.

use amaze::registry::{self, ParamKind, Settings, Value};
use proptest::prelude::*;

/// Returns a strategy for one value of a parameter of kind `kind`, sometimes out of range
/// so that clamping is exercised too.
fn value(kind: ParamKind) -> BoxedStrategy<Value> {
    match kind {
        ParamKind::Int { min, max } => (min.saturating_sub(2)..=max.saturating_add(2))
            .prop_map(Value::Int)
            .boxed(),
        ParamKind::Float { min, max } => ((min - 1.0)..=(max + 1.0)).prop_map(Value::Float).boxed(),
        ParamKind::Bool => any::<bool>().prop_map(Value::Bool).boxed(),
        ParamKind::Choice(options) => (0..=options.len()).prop_map(Value::Choice).boxed(),
    }
}

/// Returns a strategy for a registry index plus settings for that generator: small maps,
/// so the property stays fast across every generator.
fn generator_and_settings() -> impl Strategy<Value = (usize, Settings)> {
    (0..registry::all().len()).prop_flat_map(|index| {
        let generator = &registry::all()[index];
        let values: Vec<_> = generator
            .params
            .iter()
            .map(|param| value(param.kind))
            .collect();
        (any::<u64>(), 4..=24_usize, 4..=24_usize, values).prop_map(
            move |(seed, width, height, values)| {
                (
                    index,
                    Settings {
                        seed,
                        width,
                        height,
                        values,
                    },
                )
            },
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn every_generator_is_deterministic((index, settings) in generator_and_settings()) {
        let generator = &registry::all()[index];
        let first = generator.generate(&settings);
        let second = generator.generate(&settings);
        prop_assert!(first == second, "{} gave two maps for {settings:?}", generator.id);
    }
}
