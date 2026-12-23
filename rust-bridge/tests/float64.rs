// SPDX-License-Identifier: Apache-2.0

use std::{fs::File, path::PathBuf, sync::Arc};

use arrow_array::{Array, Float64Array, RecordBatch};
use arrow_rt_bridge::{read_stream, write_stream};
use arrow_schema::{DataType, Field, Schema};

const FIXTURE: &str = "data/arrow-ipc-stream/integration/cpp-21.0.0/generated_primitive.stream";

fn batch(array: Float64Array) -> RecordBatch {
    let schema = Arc::new(Schema::new(vec![Field::new(
        "value",
        DataType::Float64,
        true,
    )]));
    RecordBatch::try_new(schema, vec![Arc::new(array)]).unwrap()
}

// Independent scalar interpretation of the physical Arrow buffers for the bridge tests.
fn physical_results(
    values: &[f64],
    validity: Option<&[u8]>,
    offset: usize,
    length: usize,
    threshold: f64,
) -> (f64, usize, Vec<u8>) {
    let mut sum = 0.0;
    let mut count = 0;
    let mut bitmap = vec![0; length.div_ceil(8)];
    for (row, &value) in values[offset..][..length].iter().enumerate() {
        let index = offset + row;
        if validity.is_some_and(|bits| bits[index / 8] & (1 << (index % 8)) == 0) {
            continue;
        }
        sum += value;
        if value > threshold {
            count += 1;
            bitmap[row / 8] |= 1 << (row % 8);
        }
    }
    (sum, count, bitmap)
}

fn assert_same_value(actual: f64, expected: f64) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

fn assert_matches_rows(physical: (f64, usize, Vec<u8>), logical: &Float64Array, threshold: f64) {
    let (actual_sum, actual_count, bitmap) = physical;
    let expected_sum = logical.iter().flatten().fold(0.0, |sum, value| sum + value);
    assert_same_value(actual_sum, expected_sum);
    let mut expected_count = 0;
    for (row, value) in logical.iter().enumerate() {
        let expected = value.is_some_and(|value| value > threshold);
        assert_eq!(
            bitmap[row / 8] & (1 << (row % 8)) != 0,
            expected,
            "row {row}"
        );
        expected_count += usize::from(expected);
    }
    assert_eq!(actual_count, expected_count);
    assert_eq!(bitmap.len(), logical.len().div_ceil(8));
    if let Some(&last) = bitmap.last() {
        let trailing = logical.len() % 8;
        if trailing != 0 {
            assert_eq!(last >> trailing, 0);
        }
    }
}

fn assert_round_trip(array: Float64Array) {
    let original = batch(array);
    let mut bytes = Vec::new();
    write_stream(
        &mut bytes,
        original.schema_ref(),
        std::slice::from_ref(&original),
    )
    .unwrap();

    let decoded = read_stream(bytes.as_slice()).unwrap();
    assert_eq!(decoded.len(), 1);
    assert_eq!(decoded[0].schema_ref(), original.schema_ref());

    let expected = original
        .column(0)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    let actual = decoded[0]
        .column(0)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected.iter()) {
        match (actual, expected) {
            (Some(actual), Some(expected)) => assert_same_value(actual, expected),
            (None, None) => {}
            _ => panic!("validity changed on IPC round trip"),
        }
    }
}

fn check_slice(array: Float64Array, offset: usize, length: usize) {
    let sliced = array.slice(offset, length);
    for threshold in [0.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert_matches_rows(
            physical_results(
                array.values(),
                array.nulls().map(|nulls| nulls.validity()),
                offset,
                length,
                threshold,
            ),
            &sliced,
            threshold,
        );
    }
    assert_round_trip(sliced);
}

#[test]
fn empty_all_null_and_absent_validity() {
    check_slice(Float64Array::from(Vec::<f64>::new()), 0, 0);
    let all_null = Float64Array::new_null(68);
    assert_eq!(all_null.null_count(), 68);
    check_slice(all_null, 3, 65);

    let no_bitmap = Float64Array::from((0..68).map(f64::from).collect::<Vec<_>>());
    assert!(no_bitmap.nulls().is_none());
    assert_eq!(no_bitmap.null_count(), 0);
    check_slice(no_bitmap, 3, 65);
}

#[test]
fn offset_unaligned_tails_nan_and_infinity() {
    let values: Vec<_> = (0..68)
        .map(|i| match i % 11 {
            0 | 4 => None,
            1 => Some(f64::INFINITY),
            2 => Some(f64::NEG_INFINITY),
            3 => Some(f64::NAN),
            _ => Some(f64::from(i - 32)),
        })
        .collect();

    let array = Float64Array::from(values);
    assert_ne!(array.values()[3..].as_ptr().align_offset(64), 0);
    for length in [1, 7, 13, 65] {
        check_slice(array.clone(), 3, length);
    }
}

#[test]
fn apache_float64_ipc_stream() {
    let root = std::env::var_os("ARROW_TESTING_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.arrow-testing"),
        PathBuf::from,
    );
    let path = root.join(FIXTURE);
    let file = File::open(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}. Run scripts/fetch_arrow_testing.sh.",
            path.display()
        )
    });
    let batches = read_stream(file).unwrap();
    assert_eq!(batches.len(), 2);
    let expected = [
        (
            17,
            [
                ("float64_nullable", 5, -955.504),
                ("float64_nonnullable", 0, 471.617),
            ],
        ),
        (
            20,
            [
                ("float64_nullable", 8, -631.243),
                ("float64_nonnullable", 0, 92.698),
            ],
        ),
    ];
    for (batch, (length, columns)) in batches.into_iter().zip(expected) {
        for (name, null_count, first_value) in columns {
            let array = batch
                .column_by_name(name)
                .unwrap()
                .as_any()
                .downcast_ref::<Float64Array>()
                .unwrap();
            assert_eq!(array.len(), length);
            assert_eq!(array.null_count(), null_count);
            assert_eq!(array.iter().next(), Some(Some(first_value)));
            assert_matches_rows(
                physical_results(
                    array.values(),
                    array.nulls().map(|nulls| nulls.validity()),
                    0,
                    array.len(),
                    0.0,
                ),
                array,
                0.0,
            );
            assert_round_trip(array.clone());
        }
    }
}

#[cfg(all(target_os = "linux", feature = "native-tests"))]
mod native {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };

    use arrow_rt_bridge::memfd::spawn_with_stream;

    use super::*;

    fn differential(batches: &[RecordBatch], threshold: f64) {
        let runtime = std::env::var_os("ARROW_RT_NATIVE").expect("verified Rattle executable");
        let mut command = Command::new(runtime);
        command
            .arg(threshold.to_bits().to_string())
            .stdout(Stdio::piped());
        let output = spawn_with_stream(&mut command, batches[0].schema_ref(), batches)
            .unwrap()
            .wait_with_output()
            .unwrap();
        assert!(output.status.success(), "native exit {}", output.status);

        let mut results = output.stdout.as_slice();
        for batch in batches {
            let logical = batch
                .column(0)
                .as_any()
                .downcast_ref::<Float64Array>()
                .unwrap();
            let mut read_word = || {
                let mut bytes = [0; 8];
                results.read_exact(&mut bytes).unwrap();
                u64::from_le_bytes(bytes)
            };
            let sum = f64::from_bits(read_word());
            let selected = usize::try_from(read_word()).unwrap();
            let bitmap_len = usize::try_from(read_word()).unwrap();
            assert_eq!(bitmap_len, logical.len().div_ceil(8));
            let mut bitmap = vec![0; bitmap_len];
            results.read_exact(&mut bitmap).unwrap();
            assert_matches_rows((sum, selected, bitmap), logical, threshold);
        }
        assert!(results.is_empty(), "unexpected extra native results");
    }

    #[test]
    fn native_memfd_differential() {
        let mut batches = vec![
            batch(Float64Array::from(Vec::<f64>::new())),
            batch(Float64Array::new_null(68).slice(3, 65)),
            batch(Float64Array::from((0..68).map(f64::from).collect::<Vec<_>>()).slice(3, 65)),
        ];
        let mixed = Float64Array::from(
            (0..68)
                .map(|i| match i % 11 {
                    0 | 4 => None,
                    1 => Some(f64::INFINITY),
                    2 => Some(f64::NEG_INFINITY),
                    3 => Some(f64::NAN),
                    _ => Some(f64::from(i - 32)),
                })
                .collect::<Vec<_>>(),
        );
        for length in [1, 7, 13, 65] {
            batches.push(batch(mixed.slice(3, length)));
        }
        for threshold in [0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            differential(&batches, threshold);
        }
    }

    #[test]
    fn native_apache_float64_differential() {
        let root = std::env::var_os("ARROW_TESTING_DIR").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.arrow-testing"),
            PathBuf::from,
        );
        let fixture = read_stream(File::open(root.join(FIXTURE)).unwrap()).unwrap();
        let mut batches = Vec::new();
        for source in &fixture {
            for name in ["float64_nullable", "float64_nonnullable"] {
                let array = source.column_by_name(name).unwrap();
                batches.push(batch(
                    array
                        .as_any()
                        .downcast_ref::<Float64Array>()
                        .unwrap()
                        .clone(),
                ));
            }
        }
        differential(&batches, 0.0);
    }
}
