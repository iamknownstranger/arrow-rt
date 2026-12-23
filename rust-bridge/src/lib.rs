// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::io::{Read, Write};

use arrow_array::RecordBatch;
use arrow_ipc::{reader::StreamReader, writer::StreamWriter};
use arrow_schema::{ArrowError, Schema};

#[cfg(target_os = "linux")]
pub mod memfd;

/// Write one complete, uncompressed Arrow IPC stream, including its schema and end marker.
pub fn write_stream(
    writer: impl Write,
    schema: &Schema,
    batches: &[RecordBatch],
) -> Result<(), ArrowError> {
    if batches
        .iter()
        .any(|batch| batch.schema_ref().as_ref() != schema)
    {
        return Err(ArrowError::SchemaError(
            "record batch schema differs from the IPC stream schema".into(),
        ));
    }
    let mut stream = StreamWriter::try_new(writer, schema)?;
    for batch in batches {
        stream.write(batch)?;
    }
    stream.finish()
}

/// Read an Arrow IPC stream using arrow-rs validation.
pub fn read_stream(reader: impl Read) -> Result<Vec<RecordBatch>, ArrowError> {
    StreamReader::try_new(reader, None)?.collect()
}
