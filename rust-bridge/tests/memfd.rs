// SPDX-License-Identifier: Apache-2.0
#![cfg(target_os = "linux")]

use std::{
    os::unix::net::UnixDatagram,
    process::{Command, Stdio},
    sync::Arc,
};

use arrow_array::{Float64Array, RecordBatch};
use arrow_rt_bridge::{
    memfd::{receive_stream, send_stream, spawn_with_stream},
    read_stream,
};
use arrow_schema::{DataType, Field, Schema};

fn float64_batch() -> RecordBatch {
    let schema = Arc::new(Schema::new(vec![Field::new(
        "value",
        DataType::Float64,
        true,
    )]));
    RecordBatch::try_new(
        schema,
        vec![Arc::new(Float64Array::from(vec![Some(7.0), None]))],
    )
    .unwrap()
}

#[test]
fn sealed_ipc_stream_over_scm_rights() {
    let (sender, receiver) = UnixDatagram::pair().unwrap();
    let batch = float64_batch();
    let schema = batch.schema();
    let batches = [batch.clone(), batch];
    send_stream(&sender, &schema, &batches).unwrap();
    assert_eq!(receive_stream(&receiver, 64 * 1024).unwrap(), batches);

    send_stream(&sender, &schema, &batches).unwrap();
    assert!(receive_stream(&receiver, 1).is_err());

    sender.send(&[1]).unwrap();
    assert!(receive_stream(&receiver, 64 * 1024).is_err());
}

#[test]
fn streams_to_another_process_on_stdin() {
    let batch = float64_batch();
    let schema = batch.schema();
    let batches = [batch];
    let mut command = Command::new("cat");
    command.stdout(Stdio::piped());
    let output = spawn_with_stream(&mut command, &schema, &batches)
        .unwrap()
        .wait_with_output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(read_stream(output.stdout.as_slice()).unwrap(), batches);
}
